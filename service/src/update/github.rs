//! Mises à jour par GitHub : la dernière Release publique du dépôt
//! `veldra-opensource/veldra-mesh`.
//!
//! Chaque Release contient, pour chaque système, un petit fichier
//! `maj-<plateforme>.json` (numéro de version, empreinte SHA-256 et taille
//! de chaque binaire) et les binaires eux-mêmes (`maj-<plateforme>-<nom>`),
//! ajoutés par le workflow « Paquets ». Chaque fichier téléchargé est vérifié
//! contre ce manifeste avant d'être installé.
//!
//! Contrairement au pair à pair, ce manifeste n'est pas signé par la clé du
//! créateur : la confiance repose sur HTTPS et sur le compte GitHub du dépôt.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use veldra_core::release::{is_sha256, Package, ReleaseFile, MAX_FILES, MAX_FILE_BYTES};

/// Dépôt public d'où viennent les versions.
pub const REPO: &str = "veldra-opensource/veldra-mesh";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_API_BYTES: u64 = 2 * 1024 * 1024;
/// Seuls ces fichiers peuvent être remplacés par une mise à jour GitHub.
const ALLOWED: [&str; 4] = ["veldra", "veldrad", "veldra.exe", "veldrad.exe"];

/// Manifeste `maj-<plateforme>.json` d'une Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub build: u64,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub notes: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Nom dans le dossier d'installation.
    pub name: String,
    pub sha256: String,
    pub size: u64,
    /// Nom du fichier joint à la Release.
    pub asset: String,
}

impl Manifest {
    /// Refuse un manifeste mal formé : trop de fichiers, nom inattendu,
    /// empreinte invalide, fichier trop lourd.
    pub fn check(&self) -> Result<(), String> {
        if self.files.is_empty() || self.files.len() > MAX_FILES {
            return Err("manifeste GitHub : nombre de fichiers invalide".into());
        }
        for f in &self.files {
            if !ALLOWED.contains(&f.name.as_str())
                || !is_sha256(&f.sha256)
                || f.size == 0
                || f.size > MAX_FILE_BYTES
                || f.asset.is_empty()
                || f.asset.contains(['/', '\\'])
            {
                return Err(format!("manifeste GitHub : fichier refusé ({})", f.name));
            }
        }
        Ok(())
    }

    pub fn package(&self, platform: &str) -> Package {
        Package {
            platform: platform.to_owned(),
            files: self
                .files
                .iter()
                .map(|f| ReleaseFile {
                    name: f.name.clone(),
                    sha256: f.sha256.clone(),
                    size: f.size,
                })
                .collect(),
        }
    }
}

/// Dernière Release trouvée pour ce système.
pub struct Found {
    pub tag: String,
    pub published_at: u64,
    pub manifest: Manifest,
    /// Nom du fichier joint → adresse de téléchargement.
    pub assets: HashMap<String, String>,
}

/// Pourquoi GitHub n'a pas répondu.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// Le dépôt n'existe plus ou n'est plus public : inutile d'insister.
    RepoGone,
    /// GitHub ne répond pas (réseau, panne) : peut-être passager.
    Unreachable(String),
    /// Autre souci (limite de requêtes, Release incomplète…) : on réessaiera.
    Other(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::RepoGone => write!(f, "dépôt GitHub inaccessible"),
            Failure::Unreachable(e) => write!(f, "GitHub injoignable : {e}"),
            Failure::Other(e) => write!(f, "{e}"),
        }
    }
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

pub fn client() -> Result<reqwest::Client, String> {
    crate::vpn::client()
        .user_agent(concat!("veldra-mesh/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())
}

pub fn manifest_name(platform: &str) -> String {
    format!("maj-{platform}.json")
}

/// Lit la dernière Release du dépôt. `Ok(None)` : le dépôt répond mais n'a
/// pas encore de version pour ce système.
pub async fn latest(client: &reqwest::Client, platform: &str) -> Result<Option<Found>, Failure> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| Failure::Unreachable(e.to_string()))?;
    match resp.status().as_u16() {
        200 => {}
        // Pas de Release, ou plus de dépôt : on regarde lequel des deux.
        404 => return repo_exists(client).await.map(|()| None),
        451 => return Err(Failure::RepoGone),
        403 | 429 => {
            return Err(Failure::Other(
                "GitHub limite les requêtes, nouvel essai plus tard".into(),
            ))
        }
        s if s >= 500 => return Err(Failure::Unreachable(format!("GitHub répond {s}"))),
        s => return Err(Failure::Other(format!("GitHub répond {s}"))),
    }
    let raw = read_limited(resp, MAX_API_BYTES)
        .await
        .map_err(Failure::Unreachable)?;
    let release: ApiRelease = serde_json::from_slice(&raw)
        .map_err(|e| Failure::Other(format!("réponse GitHub illisible : {e}")))?;
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    let assets: HashMap<String, String> = release
        .assets
        .into_iter()
        .filter(|a| a.browser_download_url.starts_with(&prefix))
        .map(|a| (a.name, a.browser_download_url))
        .collect();
    let Some(manifest_url) = assets.get(&manifest_name(platform)) else {
        return Ok(None);
    };
    let raw = download(client, manifest_url, MAX_MANIFEST_BYTES)
        .await
        .map_err(Failure::Unreachable)?;
    let manifest: Manifest = serde_json::from_slice(&raw)
        .map_err(|e| Failure::Other(format!("manifeste GitHub illisible : {e}")))?;
    manifest.check().map_err(Failure::Other)?;
    if let Some(missing) = manifest
        .files
        .iter()
        .find(|f| !assets.contains_key(&f.asset))
    {
        return Err(Failure::Other(format!(
            "Release GitHub incomplète : {} manquant",
            missing.asset
        )));
    }
    Ok(Some(Found {
        tag: release.tag_name,
        published_at: release.published_at.as_deref().map(parse_date).unwrap_or(0),
        manifest,
        assets,
    }))
}

async fn repo_exists(client: &reqwest::Client) -> Result<(), Failure> {
    let resp = client
        .get(format!("https://api.github.com/repos/{REPO}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| Failure::Unreachable(e.to_string()))?;
    match resp.status().as_u16() {
        200 => Ok(()),
        404 | 410 | 451 => Err(Failure::RepoGone),
        s => Err(Failure::Other(format!("GitHub répond {s}"))),
    }
}

/// Télécharge un fichier joint (au plus `max` octets).
pub async fn download(client: &reqwest::Client, url: &str, max: u64) -> Result<Vec<u8>, String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(600))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    read_limited(resp, max).await
}

async fn read_limited(mut resp: reqwest::Response, max: u64) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        raw.extend_from_slice(&chunk);
        if raw.len() as u64 > max {
            return Err("réponse trop lourde".into());
        }
    }
    Ok(raw)
}

/// « 2026-12-05T14:55:26Z » → secondes depuis 1970 (0 si illisible).
fn parse_date(text: &str) -> u64 {
    let parse = || -> Option<u64> {
        let (date, time) = text.trim_end_matches('Z').split_once('T')?;
        let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
        let (y, m, day) = (d.next()??, d.next()??, d.next()??);
        let mut t = time.split(':').map(|p| p.parse::<i64>().ok());
        let (h, min, s) = (t.next()??, t.next()??, t.next()??);
        // Jours depuis 1970 (algorithme de Howard Hinnant).
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        u64::try_from(days * 86_400 + h * 3600 + min * 60 + s).ok()
    };
    parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> ManifestFile {
        ManifestFile {
            name: name.into(),
            sha256: "a".repeat(64),
            size: 10,
            asset: format!("maj-linux-x86_64-{name}"),
        }
    }

    #[test]
    fn manifeste_verifie() {
        let mut m = Manifest {
            build: 1,
            commit: "abc".into(),
            notes: String::new(),
            files: vec![file("veldra"), file("veldrad")],
        };
        assert!(m.check().is_ok());
        m.files.push(file("../etc/passwd"));
        assert!(m.check().is_err());
        m.files.pop();
        m.files[0].sha256 = "zz".into();
        assert!(m.check().is_err());
    }

    #[test]
    fn date_github() {
        assert_eq!(parse_date("1970-01-01T00:00:00Z"), 0);
        assert_eq!(parse_date("2026-12-05T14:55:26Z"), 1_796_482_526);
        assert_eq!(parse_date("n'importe quoi"), 0);
    }
}
