//! Reprise après un arrêt brutal (coupure de courant, plantage, PC éteint
//! de force).
//!
//! Le moteur garde la liste des torrents dans `session.json`, un fichier
//! `<empreinte>.torrent` et l'état des morceaux reçus (`<empreinte>.bitv`)
//! par téléchargement. Il sait déjà refaire une vérification complète quand
//! un `.bitv` est faux ou tronqué, mais un `session.json` illisible
//! l'empêche de démarrer du tout : le service ne se lançait plus.
//!
//! Avant le démarrage, on écarte donc un `session.json` illisible et les
//! restes d'écritures interrompues ; après, on reconstruit la liste à partir
//! des `.torrent` (le moteur revérifie entièrement les fichiers partiels déjà
//! sur le disque et ne retélécharge que ce qui manque ou est abîmé), ou l'on
//! range les restes de téléchargements retirés.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::{AddTorrent, AddTorrentOptions, Session};

const SESSION: &str = "session.json";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Prepared {
    /// La liste des torrents est à reconstruire après le démarrage.
    pub rebuild: bool,
}

/// À appeler avant d'ouvrir la session du moteur.
pub fn prepare(dir: &Path) -> Prepared {
    remove_leftovers(dir);
    let session = dir.join(SESSION);
    let has_torrents = !torrent_files(dir).is_empty();
    match std::fs::read(&session) {
        Ok(raw) if serde_json::from_slice::<serde_json::Value>(&raw).is_ok() => {
            Prepared { rebuild: false }
        }
        Ok(_) => {
            let aside = dir.join("session.json.illisible");
            eprintln!("liste des torrents illisible : reconstruite à partir des .torrent");
            if std::fs::rename(&session, &aside).is_err() {
                let _ = std::fs::remove_file(&session);
            }
            Prepared { rebuild: true }
        }
        Err(_) => Prepared {
            rebuild: has_torrents,
        },
    }
}

/// À appeler une fois la session ouverte. `keep` : empreintes à ne jamais
/// toucher (Mes partages, recréés à part). Renvoie le nombre de
/// téléchargements récupérés.
pub async fn finish(
    session: &Arc<Session>,
    dir: &Path,
    prepared: &Prepared,
    download_dir: &Path,
    keep: &HashSet<String>,
) -> usize {
    let mut recovered = 0;
    for (hash, file) in torrent_files(dir) {
        if keep.contains(&hash) || known(session, &hash) {
            continue;
        }
        if !prepared.rebuild {
            // Reste d'un téléchargement retiré pendant un arrêt brutal.
            let _ = std::fs::remove_file(&file);
            let _ = std::fs::remove_file(dir.join(format!("{hash}.bitv")));
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        // L'état des morceaux date peut-être d'avant la coupure, et le
        // moteur ne le contrôle que par sondage : vérification complète.
        let _ = std::fs::remove_file(dir.join(format!("{hash}.bitv")));
        let opts = AddTorrentOptions {
            output_folder: Some(download_dir.to_string_lossy().into_owned()),
            // Les fichiers partiels existent déjà : on les reprend.
            overwrite: true,
            ..Default::default()
        };
        match session
            .add_torrent(AddTorrent::from_bytes(bytes), Some(opts))
            .await
        {
            Ok(_) => recovered += 1,
            Err(e) => eprintln!("téléchargement {hash} non récupéré : {e:#}"),
        }
    }
    for (hash, file) in bitv_files(dir) {
        if !keep.contains(&hash) && !known(session, &hash) {
            let _ = std::fs::remove_file(file);
        }
    }
    recovered
}

fn known(session: &Session, hash: &str) -> bool {
    hash.parse()
        .is_ok_and(|h| session.get(TorrentIdOrHash::Hash(h)).is_some())
}

/// Fichiers temporaires laissés par une écriture interrompue.
fn remove_leftovers(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".tmp") || name.contains(".json.tmp.") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn torrent_files(dir: &Path) -> Vec<(String, PathBuf)> {
    by_extension(dir, "torrent")
}

fn bitv_files(dir: &Path) -> Vec<(String, PathBuf)> {
    by_extension(dir, "bitv")
}

/// Fichiers `<empreinte de 40 caractères hexadécimaux>.<ext>` du dossier.
fn by_extension(dir: &Path, ext: &str) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
            (stem.len() == 40 && stem.bytes().all(|b| b.is_ascii_hexdigit())).then_some((stem, p))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("veldra-recov-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn session_illisible_mise_de_cote() {
        let dir = scratch("illisible");
        std::fs::write(dir.join(SESSION), b"{\"torrents\": {\"0\": ").unwrap();
        std::fs::write(dir.join("session.json.tmp"), b"x").unwrap();
        assert_eq!(prepare(&dir), Prepared { rebuild: true });
        assert!(!dir.join(SESSION).exists());
        assert!(dir.join("session.json.illisible").exists());
        assert!(!dir.join("session.json.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn session_saine_gardee() {
        let dir = scratch("saine");
        std::fs::write(dir.join(SESSION), b"{\"torrents\":{}}").unwrap();
        assert_eq!(prepare(&dir), Prepared { rebuild: false });
        assert!(dir.join(SESSION).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn session_absente_avec_torrents() {
        let dir = scratch("absente");
        assert_eq!(prepare(&dir), Prepared { rebuild: false });
        std::fs::write(dir.join(format!("{HASH}.torrent")), b"d").unwrap();
        std::fs::write(dir.join("notes.torrent"), b"d").unwrap();
        assert_eq!(prepare(&dir), Prepared { rebuild: true });
        assert_eq!(torrent_files(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
