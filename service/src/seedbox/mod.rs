//! Seedbox de l'utilisateur (qBittorrent WebUI, Transmission RPC, Deluge
//! web) : état des torrents, débits, ratio et place libre, et envoi d'un
//! magnet. L'adresse et l'identifiant sont dans `seedbox.json` ; le mot de
//! passe reste dans le trousseau du système, jamais dans un fichier.

pub mod api;
mod deluge;
mod qbittorrent;
mod transmission;

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use veldra_core::keychain::Keychain;
use veldra_core::secrets::SecretStore;

const FILE: &str = "seedbox.json";
const SECRET: &str = "seedbox:password";
const TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Qbittorrent,
    Transmission,
    Deluge,
}

/// Réglage enregistré (sans le mot de passe).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub kind: Kind,
    /// Adresse de l'interface web, par exemple `https://ma-seedbox.net:8080/qbittorrent/`.
    pub url: String,
    #[serde(default)]
    pub username: String,
}

/// Un torrent de la seedbox, présenté de la même façon pour les trois logiciels.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Torrent {
    pub hash: String,
    pub name: String,
    pub size: u64,
    /// De 0 à 1.
    pub progress: f64,
    pub down_bps: u64,
    pub up_bps: u64,
    pub ratio: f64,
    /// « telechargement », « partage », « pause », « verification », « attente » ou « erreur ».
    pub state: &'static str,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub down_bps: u64,
    pub up_bps: u64,
    pub free_bytes: Option<u64>,
    pub uploaded: u64,
    pub downloaded: u64,
    /// Ratio global : envoyé / reçu.
    pub ratio: Option<f64>,
    pub torrents: Vec<Torrent>,
}

/// Jeton de session gardé entre deux appels (cookie ou identifiant RPC).
static SESSION: Mutex<Option<String>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    veldra_core::paths::data_dir().join(FILE)
}

pub fn load() -> Option<Config> {
    let raw = std::fs::read(path()).ok()?;
    serde_json::from_slice(&raw).ok()
}

/// Vérifie et nettoie l'adresse : http ou https, avec un nom d'hôte, finie par « / ».
pub fn clean_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let with_scheme = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("http://{raw}")
    };
    let mut url =
        url::Url::parse(&with_scheme).map_err(|_| "Adresse de la seedbox invalide.".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("L'adresse doit commencer par http:// ou https://.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(
            "Mettez l'identifiant et le mot de passe dans leurs champs, pas dans l'adresse.".into(),
        );
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    Ok(url.to_string())
}

pub fn save(config: &Config, password: Option<&str>) -> Result<(), String> {
    let raw = serde_json::to_vec_pretty(config).map_err(|e| e.to_string())?;
    veldra_core::fsutil::write_private(&path(), &raw)
        .map_err(|_| "Impossible d'enregistrer la seedbox.".to_owned())?;
    if let Some(p) = password {
        Keychain.set(SECRET, p).map_err(|e| e.to_string())?;
    }
    reset_session();
    Ok(())
}

pub fn forget() -> Result<(), String> {
    let _ = std::fs::remove_file(path());
    reset_session();
    Keychain.delete(SECRET).map_err(|e| e.to_string())
}

pub fn has_password() -> bool {
    matches!(Keychain.get(SECRET), Ok(Some(_)))
}

fn password() -> Result<String, String> {
    Ok(Keychain
        .get(SECRET)
        .map_err(|e| e.to_string())?
        .unwrap_or_default())
}

fn reset_session() {
    *SESSION.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn session() -> Option<String> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_session(token: Option<String>) {
    *SESSION.lock().unwrap_or_else(|e| e.into_inner()) = token;
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(Duration::from_secs(6))
        .user_agent("VeldraMesh")
        .build()
        .map_err(|e| e.to_string())
}

/// Ce qu'on demande à la seedbox.
pub enum Ask<'a> {
    Status,
    Add(&'a str),
}

pub enum Answer {
    Status(Status),
    Added,
}

/// Interroge la seedbox enregistrée (appel bloquant, hors de tokio).
pub fn run(rt: &tokio::runtime::Handle, ask: Ask<'_>) -> Result<Answer, String> {
    let config = load().ok_or("Aucune seedbox n'est configurée.")?;
    let password = password()?;
    let client = client()?;
    let base = url::Url::parse(&config.url).map_err(|_| "Adresse de la seedbox invalide.")?;
    let login = Login {
        client: &client,
        base: &base,
        user: &config.username,
        password: &password,
    };
    rt.block_on(async {
        match config.kind {
            Kind::Qbittorrent => qbittorrent::run(&login, ask).await,
            Kind::Transmission => transmission::run(&login, ask).await,
            Kind::Deluge => deluge::run(&login, ask).await,
        }
    })
}

pub(crate) struct Login<'a> {
    pub client: &'a reqwest::Client,
    pub base: &'a url::Url,
    pub user: &'a str,
    pub password: &'a str,
}

impl Login<'_> {
    fn url(&self, path: &str) -> Result<url::Url, String> {
        self.base
            .join(path)
            .map_err(|_| "Adresse de la seedbox invalide.".to_owned())
    }
}

/// Message lisible pour une erreur réseau.
fn net_error(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "La seedbox ne répond pas (délai dépassé).".into()
    } else if e.is_connect() {
        "Impossible de joindre la seedbox : vérifiez l'adresse et le port.".into()
    } else if e.is_decode() {
        "Réponse inattendue : est-ce le bon logiciel et la bonne adresse ?".into()
    } else {
        format!("Seedbox injoignable : {e}")
    }
}

fn bad_login() -> String {
    "La seedbox refuse l'identifiant ou le mot de passe.".into()
}

/// Valide un lien magnet avant de l'envoyer.
pub fn check_magnet(magnet: &str) -> Result<(), String> {
    let ok = magnet.starts_with("magnet:?")
        && magnet.len() < 8192
        && magnet.to_ascii_lowercase().contains("xt=urn:btih:");
    if ok {
        Ok(())
    } else {
        Err("Ce n'est pas un lien magnet valide.".into())
    }
}

fn ratio(up: u64, down: u64) -> Option<f64> {
    (down > 0).then(|| up as f64 / down as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_cleaned() {
        assert_eq!(
            clean_url("box.example:8080").unwrap(),
            "http://box.example:8080/"
        );
        assert_eq!(
            clean_url("https://box.example/qbittorrent?x=1#y").unwrap(),
            "https://box.example/qbittorrent/"
        );
        assert!(clean_url("ftp://box.example").is_err());
        assert!(clean_url("https://moi:secret@box.example").is_err());
    }

    #[test]
    fn magnets_are_checked() {
        assert!(
            check_magnet("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567").is_ok()
        );
        assert!(check_magnet("https://example.org/a.torrent").is_err());
    }
}
