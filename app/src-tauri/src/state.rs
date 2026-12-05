//! État partagé entre les commandes : profils, session, trousseau et lien
//! avec le service.

use std::sync::{Arc, Mutex};

use veldra_core::secrets::{Remembered, SecretStore};
use veldra_core::{paths, NetworkRegistry, ProfileStore, PseudoRegistry, Session};

use crate::service::ServiceLink;
use veldra_core::keychain::Keychain;

pub struct AppState {
    pub store: Arc<ProfileStore>,
    pub registry: Arc<dyn PseudoRegistry>,
    pub secrets: Arc<dyn SecretStore>,
    pub remembered: Arc<Remembered>,
    pub session: Mutex<Option<Session>>,
    pub service: ServiceLink,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            store: Arc::new(ProfileStore::new(paths::profiles_dir())),
            // Réservation des pseudos sur le réseau, via le service.
            registry: Arc::new(NetworkRegistry),
            secrets: Arc::new(Keychain),
            remembered: Arc::new(Remembered::new(paths::remembered_file())),
            session: Mutex::new(None),
            service: ServiceLink::new(),
        }
    }
}
