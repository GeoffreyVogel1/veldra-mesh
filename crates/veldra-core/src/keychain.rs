//! Trousseau du système (Secret Service, Windows, macOS) derrière
//! l'interface `SecretStore`.
//! Les appels sont bloquants : on les fait toujours hors du fil principal.

use crate::paths::APP_ID;
use crate::secrets::{SecretError, SecretStore};

pub struct Keychain;

fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
    if relay() {
        return Err(SecretError("pas de trousseau sur un serveur relais".into()));
    }
    keyring::Entry::new(APP_ID, key).map_err(|e| SecretError(e.to_string()))
}

/// Relais sur un serveur (Réglages › Serveur) : aucun trousseau de bureau,
/// on n'essaie même pas de le joindre.
fn relay() -> bool {
    std::env::var_os("VELDRA_RELAIS").is_some()
}

impl SecretStore for Keychain {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        if relay() {
            return Ok(None);
        }
        match entry(key)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        entry(key)?
            .set_password(value)
            .map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
}
