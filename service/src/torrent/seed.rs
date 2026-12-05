//! Torrents de Mes partages : création, protection et lecture seule.

use std::path::Path;
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::dht::Id20;
use librqbit::{AddTorrent, AddTorrentOptions, Magnet};

use super::{parse_hash, Engine, Seeded};

impl Engine {
    /// Crée le torrent d'un dossier (ou d'un fichier) et le partage. Le
    /// calcul des empreintes lit tout le contenu : à lancer hors du fil de l'API.
    pub async fn seed(
        &self,
        path: &Path,
        progress: Arc<crate::maketorrent::Progress>,
    ) -> anyhow::Result<Seeded> {
        let owned = path.to_owned();
        let created =
            tokio::task::spawn_blocking(move || crate::maketorrent::create(&owned, &progress))
                .await??;
        let id = Id20::new(created.info_hash);
        let total_bytes = created.total_bytes;
        let info_hash = id.as_string();
        self.protect(&info_hash);
        self.read_only(id, created.output_folder.clone());
        let opts = AddTorrentOptions {
            output_folder: Some(created.output_folder.to_string_lossy().into_owned()),
            overwrite: true,
            ..Default::default()
        };
        if self.session.get(TorrentIdOrHash::Hash(id)).is_none() {
            self.session
                .add_torrent(AddTorrent::from_bytes(created.torrent), Some(opts))
                .await?;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let magnet = Magnet::from_id20(id, Vec::new(), None).to_string();
        let magnet = if name.is_empty() {
            magnet
        } else {
            format!("{magnet}&dn={}", crate::import::text::encode(&name))
        };
        Ok(Seeded {
            info_hash,
            magnet,
            total_bytes,
        })
    }

    /// Marque un torrent comme partage (voir `shared`).
    pub fn protect(&self, hash: &str) {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(hash.to_owned());
    }

    pub(super) fn is_shared(&self, hash: &str) -> bool {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(hash)
    }

    pub fn has(&self, hash: &str) -> bool {
        parse_hash(hash).is_ok_and(|h| self.session.get(TorrentIdOrHash::Hash(h)).is_some())
    }

    /// Arrête de partager un torrent sans toucher aux fichiers.
    /// Le moteur lira les fichiers de ce torrent dans `folder`, sans jamais
    /// y écrire.
    pub fn read_only(&self, id: Id20, folder: std::path::PathBuf) {
        self.folders
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, folder);
    }

    pub async fn unseed(&self, hash: &str) {
        if let Ok(h) = parse_hash(hash) {
            let _ = self.session.delete(TorrentIdOrHash::Hash(h), false).await;
            self.folders
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&h);
        }
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(hash);
    }
}
