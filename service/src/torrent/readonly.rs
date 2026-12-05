//! Stockage en lecture seule pour les torrents de Mes partages.
//!
//! Le moteur ouvre d'habitude chaque fichier en lecture-écriture (et le crée
//! s'il manque). Pour un partage, l'appli n'a jamais à écrire : on ouvre en
//! lecture seule, ce qui marche aussi sur des fichiers qui ne sont pas à
//! l'utilisateur (bibliothèque Jellyfin, partage réseau…) et ne peut ni
//! créer ni abîmer un fichier.
//!
//! Le stockage par défaut de la session choisit selon l'empreinte : partage
//! connu → lecture seule dans son dossier, sinon stockage normal
//! (téléchargements). Les partages sont enregistrés avant que la session ne
//! recharge ses torrents au démarrage.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use librqbit::dht::Id20;
use librqbit::storage::filesystem::FilesystemStorageFactory;
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};

/// Dossier de sortie de chaque partage, par empreinte.
pub type ShareFolders = Arc<RwLock<HashMap<Id20, PathBuf>>>;

#[derive(Clone)]
pub struct Factory {
    pub shares: ShareFolders,
}

impl StorageFactory for Factory {
    type Storage = Box<dyn TorrentStorage>;

    fn create(
        &self,
        shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<Self::Storage> {
        let folder = self
            .shares
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&shared.info_hash)
            .cloned();
        Ok(match folder {
            Some(folder) => Box::new(ReadOnly {
                folder,
                files: Vec::new(),
            }),
            None => Box::new(FilesystemStorageFactory::default().create(shared, metadata)?),
        })
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }

    /// La sauvegarde de session du moteur n'accepte que le stockage sur
    /// disque normal ; le nôtre en est un (mêmes fichiers, mêmes dossiers),
    /// et c'est lui qui servira à la relecture au démarrage.
    fn is_type_id(&self, type_id: std::any::TypeId) -> bool {
        type_id == std::any::TypeId::of::<FilesystemStorageFactory>()
            || type_id == std::any::TypeId::of::<Self>()
    }
}

struct ReadOnly {
    folder: PathBuf,
    /// `None` : fichier de remplissage (que des zéros, absent du disque).
    files: Vec<Option<Arc<File>>>,
}

impl ReadOnly {
    fn file(&self, id: usize) -> anyhow::Result<Option<&Arc<File>>> {
        self.files
            .get(id)
            .map(Option::as_ref)
            .ok_or_else(|| anyhow::anyhow!("fichier {id} inconnu"))
    }
}

impl TorrentStorage for ReadOnly {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        let mut files = Vec::new();
        for info in metadata.file_infos.iter() {
            if info.attrs.padding {
                files.push(None);
                continue;
            }
            let path = self.folder.join(&info.relative_filename);
            let file = File::open(&path)
                .map_err(|e| anyhow::anyhow!("lecture impossible de {path:?} : {e}"))?;
            files.push(Some(Arc::new(file)));
        }
        self.files = files;
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        match self.file(file_id)? {
            Some(f) => read_at(f, offset, buf),
            None => {
                buf.fill(0);
                Ok(())
            }
        }
    }

    fn pwrite_all(&self, _file_id: usize, _offset: u64, _buf: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("partage en lecture seule : les fichiers ne correspondent pas au torrent")
    }

    fn remove_file(&self, _file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        anyhow::bail!("les fichiers d'un partage ne sont jamais supprimés")
    }

    fn remove_directory_if_empty(&self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        let Some(f) = self.file(file_id)? else {
            return Ok(());
        };
        let actual = f.metadata()?.len();
        anyhow::ensure!(
            actual == length,
            "taille différente : {actual} octets au lieu de {length}"
        );
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            folder: self.folder.clone(),
            files: self.files.clone(),
        }))
    }
}

#[cfg(unix)]
fn read_at(f: &File, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
    use std::os::unix::fs::FileExt;
    Ok(f.read_exact_at(buf, offset)?)
}

#[cfg(windows)]
fn read_at(f: &File, mut offset: u64, mut buf: &mut [u8]) -> anyhow::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = f.seek_read(buf, offset)?;
        anyhow::ensure!(n > 0, "fin de fichier inattendue");
        offset += n as u64;
        buf = &mut buf[n..];
    }
    Ok(())
}

/// Dossier de sortie d'un partage pour le moteur : le dossier lui-même pour
/// un torrent à plusieurs fichiers, le parent pour un fichier seul.
pub fn output_folder(path: &Path, multi_file: bool) -> Option<PathBuf> {
    if multi_file {
        Some(path.to_owned())
    } else {
        path.parent().map(Path::to_owned)
    }
}
