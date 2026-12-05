//! Emplacements des fichiers de Veldra, communs au service et au client.
//!
//! Même dossier que celui que Tauri attribue à l'application :
//! `~/.local/share/org.veldra.app` sous Linux, `%APPDATA%\org.veldra.app`
//! sous Windows.

use std::path::PathBuf;

pub const APP_ID: &str = "org.veldra.app";

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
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
