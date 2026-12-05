//! Fichiers privés : lisibles par le seul utilisateur du système.

use std::fs;
use std::io::Write;
use std::path::Path;

#[cfg(unix)]
pub fn create_private(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
pub fn create_private(path: &Path) -> std::io::Result<fs::File> {
    // Sous Windows, le dossier de données de l'application (%APPDATA%) est
    // déjà réservé à l'utilisateur.
    fs::File::create(path)
}

/// Écriture atomique d'un fichier privé : fichier temporaire puis renommage.
pub fn write_private(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = create_private(&tmp)?;
        f.write_all(content)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}
