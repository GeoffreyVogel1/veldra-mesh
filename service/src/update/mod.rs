//! Mises à jour de pair à pair (voir `veldra_core::release`).
//!
//! - Chaque service sert, sur son serveur public de fiches, la dernière
//!   fiche de version qu'il connaît (`/v1/maj`) et ses fichiers
//!   (`/v1/maj/fichier/<sha256>`).
//! - Régulièrement, il demande la leur aux autres Veldra du rendez-vous,
//!   garde la plus récente signée par le créateur, télécharge les fichiers de
//!   sa plateforme en vérifiant chaque empreinte, les installe puis redémarre.
//! - Sur le PC du créateur (sa clé est dans le trousseau), le service publie
//!   lui-même chaque nouvelle version qu'il exécute.
//! - L'utilisateur peut aussi choisir les Releases GitHub (voir `github`), ou
//!   couper les mises à jour (voir `source`). Si GitHub reste injoignable, le
//!   choix repasse au pair à pair et une notification le dit sur l'Accueil.

mod apply;
pub mod github;
pub mod notes;
pub mod public;
mod publish;
pub mod source;
mod store;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use veldra_core::keychain::Keychain;
use veldra_core::release::{self, Release};

use crate::peers::PeerList;
use source::Source;
use store::Store;

const FIRST_CHECK_AFTER: Duration = Duration::from_secs(120);
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
const MAX_RELEASE_BYTES: usize = 256 * 1024;
/// Code de sortie qui demande au démarrage automatique de relancer le service.
const RESTART_CODE: i32 = 75;
/// Échecs de suite (GitHub injoignable) avant de repasser au pair à pair.
const GITHUB_FAILURES_BEFORE_OFF: u32 = 3;

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub build: u64,
    pub commit: &'static str,
    pub platform: String,
    /// Le logiciel contient une clé de créateur : les mises à jour marchent.
    pub enabled: bool,
    /// La clé du créateur est sur ce PC.
    pub creator: bool,
    /// Ce PC s'installe tout seul (faux pour une version compilée à la main).
    pub self_update: bool,
    /// Dernière version connue (publiée ou reçue).
    pub latest: Option<Latest>,
    pub state: &'static str,
    pub message: String,
    pub checked_at: u64,
    /// Source choisie : « pair », « github » ou « aucune ».
    pub source: &'static str,
    /// Dernière version trouvée sur GitHub.
    pub github: Option<Latest>,
}

#[derive(Clone, Serialize)]
pub struct Latest {
    pub build: u64,
    pub commit: String,
    pub published_at: u64,
    pub notes: String,
}

pub struct Updater {
    store: Store,
    status: Mutex<Status>,
    busy: Mutex<()>,
    source_file: PathBuf,
    source: Mutex<Source>,
    github_failures: AtomicU32,
}

impl Updater {
    pub fn new() -> Arc<Self> {
        if let Some(dir) = apply::install_dir() {
            apply::cleanup(&dir);
        }
        let updater = Self::in_dir(veldra_core::paths::data_dir().join("maj"));
        updater.refresh_latest();
        updater
    }

    /// Sans trousseau ni nettoyage du dossier d'installation (tests).
    pub fn in_dir(dir: std::path::PathBuf) -> Arc<Self> {
        let source_file = source::file(&dir);
        let chosen = source::load(&source_file);
        let store = Store::new(dir);
        let dir = apply::install_dir();
        let status = Status {
            build: release::current_build(),
            commit: release::COMMIT,
            platform: release::platform(),
            enabled: release::creator_key().is_some(),
            self_update: dir.is_some(),
            state: if chosen == Source::Aucune {
                "desactivees"
            } else {
                "a_jour"
            },
            source: chosen.as_str(),
            ..Status::default()
        };
        Arc::new(Self {
            store,
            status: Mutex::new(status),
            busy: Mutex::new(()),
            source_file,
            source: Mutex::new(chosen),
            github_failures: AtomicU32::new(0),
        })
    }

    pub fn source(&self) -> Source {
        self.source.lock().map(|s| *s).unwrap_or_default()
    }

    /// Réglages › Mises à jour : d'où viennent les nouvelles versions.
    pub fn set_source(&self, chosen: Source) -> Result<(), String> {
        source::save(&self.source_file, chosen).map_err(|e| e.to_string())?;
        if let Ok(mut s) = self.source.lock() {
            *s = chosen;
        }
        self.github_failures.store(0, Ordering::Relaxed);
        if let Ok(mut s) = self.status.lock() {
            s.source = chosen.as_str();
            if chosen != Source::Github {
                s.github = None;
            }
            s.state = if chosen == Source::Aucune {
                "desactivees"
            } else {
                "a_jour"
            };
            s.message.clear();
        }
        Ok(())
    }

    /// GitHub reste injoignable : retour au pair à pair, et on prévient
    /// l'utilisateur sur l'Accueil.
    fn github_off(&self, reason: &str) {
        if self.source() != Source::Github {
            return;
        }
        if let Err(e) = self.set_source(Source::Pair) {
            eprintln!("mise à jour : retour au pair à pair impossible : {e}");
        }
        eprintln!("mise à jour : GitHub désactivé ({reason}), retour au pair à pair");
        crate::home::notify::push("maj_github_off", &[], Some("reglages:s-maj"));
    }

    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn release(&self) -> Option<Release> {
        self.store.release()
    }

    pub(crate) fn file(&self, sha256: &str) -> Option<std::path::PathBuf> {
        self.store.file(sha256)
    }

    fn set(&self, state: &'static str, message: impl Into<String>) {
        if let Ok(mut s) = self.status.lock() {
            s.state = state;
            s.message = message.into();
        }
    }

    /// Relit la dernière version connue, et si ce PC est celui du créateur.
    /// Le trousseau ne se lit pas depuis une tâche asynchrone (sa
    /// bibliothèque lance son propre moteur et planterait) : `check` passe
    /// donc par `refresh_release`, qui ne le touche pas.
    fn refresh_latest(&self) {
        let creator = release::stored_creator(&Keychain).is_some();
        if let Ok(mut s) = self.status.lock() {
            s.creator = creator;
        }
        self.refresh_release();
    }

    fn refresh_release(&self) {
        let latest = self.store.release().map(|r| Latest {
            build: r.body.build,
            commit: r.body.commit.clone(),
            published_at: r.body.published_at,
            notes: r.body.notes.clone(),
        });
        if let Ok(mut s) = self.status.lock() {
            s.latest = latest;
        }
    }

    /// Le créateur donne sa clé : elle n'est gardée que si c'est la bonne.
    pub fn set_creator(&self, secret: &str) -> Result<(), String> {
        release::store_creator(&Keychain, secret).map_err(|e| e.to_string())?;
        self.refresh_latest();
        Ok(())
    }

    pub fn forget_creator(&self) -> Result<(), String> {
        release::forget_creator(&Keychain).map_err(|e| e.to_string())?;
        self.refresh_latest();
        Ok(())
    }

    /// Publie la version en cours si elle est plus récente que la dernière
    /// connue. Ne fait rien hors du PC du créateur.
    pub fn publish_if_new(&self) -> Result<bool, String> {
        let Some(creator) = release::stored_creator(&Keychain) else {
            return Ok(false);
        };
        let _busy = self.busy.lock().map_err(|_| "occupé")?;
        let current = release::current_build();
        match self.store.release() {
            // Même version : republiée seulement si un paquet d'un autre
            // système (Windows, compilé sur GitHub) est arrivé depuis.
            Some(r)
                if r.body.build == current
                    && r.body.packages.len() > publish::extra_ready()
                    && r.body.notes == notes::current() =>
            {
                return Ok(false)
            }
            Some(r) if r.newer_than(current) => {
                return Err("une version plus récente est déjà publiée".into())
            }
            _ => {}
        }
        let published = publish::publish(&self.store, &creator)?;
        let keep: Vec<String> = published
            .body
            .packages
            .iter()
            .flat_map(|p| p.files.iter().map(|f| f.sha256.clone()))
            .collect();
        self.store.prune(&keep);
        self.refresh_latest();
        self.set(
            "publiee",
            format!("Version {} publiée.", published.body.commit),
        );
        eprintln!("mise à jour : version {} publiée", published.body.commit);
        Ok(true)
    }

    /// Cherche une nouvelle version à la source choisie et l'installe.
    async fn check(&self, peers: &PeerList) {
        match self.source() {
            Source::Pair => self.check_peers(peers).await,
            Source::Github => self.check_github().await,
            Source::Aucune => {
                self.set("desactivees", "");
                if let Some(s) = self.status.lock().ok().as_mut() {
                    s.checked_at = crate::import::text::now();
                }
            }
        }
    }

    /// Demande la dernière Release à GitHub ; l'installe si elle est plus récente.
    async fn check_github(&self) {
        let client = match github::client() {
            Ok(c) => c,
            Err(e) => return self.set("erreur", e),
        };
        let platform = release::platform();
        let found = github::latest(&client, &platform).await;
        if let Some(s) = self.status.lock().ok().as_mut() {
            s.checked_at = crate::import::text::now();
        }
        let found = match found {
            Ok(found) => {
                self.github_failures.store(0, Ordering::Relaxed);
                found
            }
            Err(github::Failure::RepoGone) => return self.github_off("dépôt introuvable"),
            Err(github::Failure::Unreachable(e)) => {
                let n = self.github_failures.fetch_add(1, Ordering::Relaxed) + 1;
                if n >= GITHUB_FAILURES_BEFORE_OFF {
                    return self.github_off(&e);
                }
                return self.set(
                    "erreur",
                    format!("GitHub injoignable ({n}/{GITHUB_FAILURES_BEFORE_OFF}) : {e}"),
                );
            }
            Err(github::Failure::Other(e)) => return self.set("erreur", e),
        };
        let Some(found) = found else {
            // Le dépôt répond, mais rien encore pour ce système.
            if let Ok(mut s) = self.status.lock() {
                s.github = None;
                s.state = "a_jour";
            }
            return;
        };
        let m = &found.manifest;
        if let Ok(mut s) = self.status.lock() {
            s.github = Some(Latest {
                build: m.build,
                commit: if m.commit.is_empty() {
                    found.tag.clone()
                } else {
                    m.commit.clone()
                },
                published_at: found.published_at,
                notes: m.notes.clone(),
            });
            if s.state == "erreur" {
                s.state = "a_jour";
                s.message.clear();
            }
        }
        if m.build <= release::current_build() {
            return;
        }
        if let Err(e) = self.install_github(&client, &found).await {
            self.set("erreur", e);
        }
    }

    async fn install_github(
        &self,
        client: &reqwest::Client,
        found: &github::Found,
    ) -> Result<(), String> {
        let package = found.manifest.package(&release::platform());
        let Some((dir, package)) = self.target(package) else {
            return Ok(());
        };
        let label = &found.tag;
        self.set(
            "telechargement",
            format!("Téléchargement de la version {label} depuis GitHub…"),
        );
        for f in &package.files {
            if self.store.file(&f.sha256).is_some() {
                continue;
            }
            let asset = found
                .manifest
                .files
                .iter()
                .find(|m| m.name == f.name)
                .and_then(|m| found.assets.get(&m.asset))
                .ok_or_else(|| format!("{} absent de la Release GitHub", f.name))?;
            let bytes = github::download(client, asset, f.size)
                .await
                .map_err(|e| format!("{} : {e}", f.name))?;
            self.store
                .receive(&f.sha256, f.size, bytes.as_slice())
                .map_err(|e| format!("{} : {e}", f.name))?;
        }
        self.apply(&package, &dir, label)
    }

    /// Dossier où installer et fichiers à remplacer, ou `None` quand ce PC
    /// ne s'installe pas tout seul.
    fn target(
        &self,
        mut package: veldra_core::release::Package,
    ) -> Option<(PathBuf, veldra_core::release::Package)> {
        let status = self.status();
        if status.creator || !status.self_update {
            return None;
        }
        let dir = apply::install_dir()?;
        // Un relais n'a que le service : pas de fenêtre à installer.
        if crate::relais::active() {
            package.files.retain(|f| f.name.starts_with("veldrad"));
        }
        Some((dir, package))
    }

    fn apply(
        &self,
        package: &veldra_core::release::Package,
        dir: &std::path::Path,
        label: &str,
    ) -> Result<(), String> {
        apply::install(&self.store, package, dir)
            .map_err(|e| format!("installation impossible : {e}"))?;
        self.set(
            "installee",
            format!("Version {label} installée, redémarrage…"),
        );
        eprintln!("mise à jour : version {label} installée, redémarrage");
        restart_soon(dir);
        Ok(())
    }

    /// Demande la dernière version aux pairs ; l'installe si elle est plus récente.
    async fn check_peers(&self, peers: &PeerList) {
        let list: Vec<_> = peers.read().map(|p| p.clone()).unwrap_or_default();
        let client = match crate::vpn::client()
            .timeout(Duration::from_secs(20))
            .build()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut best = self.store.release();
        let mut holders = Vec::new();
        for peer in list.iter().take(50) {
            let Ok(r) = fetch_release(&client, &format!("http://{peer}/v1/maj")).await else {
                continue;
            };
            if r.verify().is_err() {
                continue;
            }
            match &best {
                Some(b) if r.body.build < b.body.build => continue,
                // Même version republiée avec d'autres systèmes : la plus récente l'emporte.
                Some(b)
                    if r.body.build == b.body.build
                        && r.body.published_at <= b.body.published_at =>
                {
                    if r == *b {
                        holders.push(*peer);
                    }
                }
                _ => {
                    holders = vec![*peer];
                    best = Some(r);
                }
            }
        }
        if let Some(s) = self.status.lock().ok().as_mut() {
            s.checked_at = crate::import::text::now();
        }
        let Some(best) = best else { return };
        if self.store.release().as_ref() != Some(&best) {
            let _ = self.store.save_release(&best);
            self.refresh_release();
        }
        if !best.newer_than(release::current_build()) {
            return;
        }
        if let Err(e) = self.install(&client, &best, &holders).await {
            self.set("erreur", e);
        }
    }

    async fn install(
        &self,
        client: &reqwest::Client,
        r: &Release,
        holders: &[std::net::SocketAddrV4],
    ) -> Result<(), String> {
        let Some(package) = r.package(&release::platform()).cloned() else {
            return Ok(()); // Pas encore de version pour ce système.
        };
        let Some((dir, package)) = self.target(package) else {
            return Ok(());
        };
        self.set(
            "telechargement",
            format!("Téléchargement de la version {}…", r.body.commit),
        );
        for f in &package.files {
            if self.store.file(&f.sha256).is_some() {
                continue;
            }
            let mut ok = false;
            for peer in holders {
                let url = format!("http://{peer}/v1/maj/fichier/{}", f.sha256);
                if let Ok(bytes) = fetch_file(client, &url, f.size).await {
                    if self
                        .store
                        .receive(&f.sha256, f.size, bytes.as_slice())
                        .is_ok()
                    {
                        ok = true;
                        break;
                    }
                }
            }
            if !ok {
                return Err(format!(
                    "{} : aucun pair ne l'a fourni, nouvel essai plus tard",
                    f.name
                ));
            }
        }
        self.apply(&package, &dir, &r.body.commit)
    }
}

impl Updater {
    /// Un fichier de la dernière version pour un autre système (le service
    /// Linux d'un relais installé depuis Windows, par exemple), pris dans
    /// les fichiers de ce PC ou demandé aux autres Veldra, empreinte vérifiée.
    pub async fn package_file(
        &self,
        platform: &str,
        name: &str,
        peers: &PeerList,
    ) -> Result<std::path::PathBuf, String> {
        let release = self
            .store
            .release()
            .ok_or("Aucune version publiée n'est encore connue de ce PC.")?;
        let file = release
            .package(platform)
            .and_then(|p| p.files.iter().find(|f| f.name == name))
            .cloned()
            .ok_or_else(|| format!("La dernière version n'existe pas encore pour {platform}."))?;
        if let Some(path) = self.store.file(&file.sha256) {
            return Ok(path);
        }
        let client = crate::vpn::client()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?;
        for peer in crate::peers::usable(peers).iter().take(50) {
            let url = format!("http://{peer}/v1/maj/fichier/{}", file.sha256);
            if let Ok(bytes) = fetch_file(&client, &url, file.size).await {
                if self
                    .store
                    .receive(&file.sha256, file.size, bytes.as_slice())
                    .is_ok()
                {
                    if let Some(path) = self.store.file(&file.sha256) {
                        return Ok(path);
                    }
                }
            }
        }
        Err("Aucun autre Veldra en ligne n'a fourni ce fichier : réessayez plus tard.".into())
    }
}

pub fn start(rt: &tokio::runtime::Handle, updater: Arc<Updater>, peers: PeerList) {
    rt.spawn(async move {
        publish_in_background(&updater).await;
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            if updater.status().enabled {
                publish_in_background(&updater).await;
                updater.check(&peers).await;
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// `publish_if_new` lit le trousseau : hors des tâches asynchrones.
async fn publish_in_background(updater: &Arc<Updater>) {
    let u = updater.clone();
    let result = tokio::task::spawn_blocking(move || u.publish_if_new()).await;
    if let Ok(Err(e)) = result {
        updater.set("erreur", e);
    }
}

/// Vérifie tout de suite (bouton « Rechercher une mise à jour »).
pub fn check_now(rt: &tokio::runtime::Handle, updater: Arc<Updater>, peers: PeerList) {
    rt.spawn(async move { updater.check(&peers).await });
}

async fn fetch_release(client: &reqwest::Client, url: &str) -> anyhow::Result<Release> {
    let bytes = fetch_file(client, url, MAX_RELEASE_BYTES as u64).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

async fn fetch_file(client: &reqwest::Client, url: &str, max: u64) -> anyhow::Result<Vec<u8>> {
    let mut resp = client
        .get(url)
        .timeout(Duration::from_secs(600))
        .send()
        .await?
        .error_for_status()?;
    let mut raw = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        raw.extend_from_slice(&chunk);
        anyhow::ensure!(raw.len() as u64 <= max, "réponse trop lourde");
    }
    Ok(raw)
}

/// Relance le service sur place (réglage réseau changé, VPN coupé ou revenu).
pub(crate) fn restart_in_place() {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(std::path::Path::to_path_buf))
    {
        restart_soon(&dir);
    }
}

/// Relance le service sur ses nouveaux fichiers. Sous Linux, systemd le
/// relance de lui-même ; sous Windows, un nouveau `veldrad` attend que
/// l'ancien ait libéré le port.
fn restart_soon(dir: &std::path::Path) {
    let exe = dir.join(format!("veldrad{}", std::env::consts::EXE_SUFFIX));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        if cfg!(windows) {
            let _ = std::process::Command::new(exe).arg("relance").spawn();
        }
        std::process::exit(RESTART_CODE);
    });
}
