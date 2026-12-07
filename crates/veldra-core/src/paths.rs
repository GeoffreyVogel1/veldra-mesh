//! Emplacements des fichiers de Veldra, communs au service et au client.
//!
//! Même dossier que celui que Tauri attribue à l'application :
//! `~/.local/share/org.veldra.app` sous Linux, `%APPDATA%\org.veldra.app`
//! sous Windows.
//!
//! Version portable : quand un fichier `portable` se trouve à côté de
//! l'exécutable, toutes les données vont dans le dossier `donnees` à côté de
//! lui (clé USB, dossier copié tel quel), et rien dans le profil Windows.

use std::path::PathBuf;
use std::sync::OnceLock;

pub const APP_ID: &str = "org.veldra.app";
/// Fichier qui active le mode portable, à côté de `veldra` et `veldrad`.
pub const PORTABLE_MARKER: &str = "portable";
/// Dossier des données en mode portable, à côté de l'exécutable.
pub const PORTABLE_DATA: &str = "donnees";

/// Dossier des données de la version portable, ou `None` si ce n'en est pas une.
pub fn portable_dir() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        dir.join(PORTABLE_MARKER)
            .is_file()
            .then(|| dir.join(PORTABLE_DATA))
    })
    .clone()
}

pub fn is_portable() -> bool {
    portable_dir().is_some()
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = portable_dir() {
        return dir;
    }
    // Jamais le dossier temporaire commun : un autre compte du PC pourrait
    // y créer le dossier d'avance et y glisser un jeton connu.
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
}

pub fn profiles_dir() -> PathBuf {
    data_dir().join("profiles")
}

pub fn api_token_file() -> PathBuf {
    data_dir().join("api-token")
}

pub fn remembered_file() -> PathBuf {
    data_dir().join("remembered")
}

pub fn interface_file() -> PathBuf {
    data_dir().join("interface.json")
}
