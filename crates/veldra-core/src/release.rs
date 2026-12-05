//! Mises à jour du logiciel, sans serveur : le créateur signe chaque version
//! avec sa clé (Ed25519), les pairs se passent la fiche de version et les
//! fichiers, et chacun vérifie avant d'installer.
//!
//! - La clé publique du créateur est écrite dans le code (`createur.pub`) :
//!   seule une version signée par la clé privée correspondante est acceptée.
//! - Chaque fichier est désigné par son empreinte SHA-256, inscrite dans la
//!   fiche signée : un pair ne peut pas glisser un autre contenu.
//! - Une version n'est acceptée que si elle est plus récente (numéro de
//!   compilation) : impossible de faire revenir quelqu'un en arrière.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::identity::{verify_hex, Identity};
use crate::secrets::{SecretError, SecretStore};

/// Clé publique du créateur, en hexadécimal (vide : mises à jour coupées).
const CREATOR_FILE: &str = include_str!("../createur.pub");
/// Numéro de cette compilation (date du commit), 0 sans git.
pub const BUILD: &str = env!("VELDRA_BUILD");
pub const COMMIT: &str = env!("VELDRA_COMMIT");
/// Titre du dernier commit : ce que la version apporte.
pub const NOTES: &str = env!("VELDRA_NOTES");

pub const MAX_FILES: usize = 8;
pub const MAX_FILE_BYTES: u64 = 300 * 1024 * 1024;
/// Taille des « Nouveautés » d'une version, en octets.
pub const MAX_NOTES: usize = 2000;
const SECRET_ENTRY: &str = "createur";

pub fn creator_key() -> Option<&'static str> {
    let key = CREATOR_FILE.trim();
    (key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())).then_some(key)
}

pub fn current_build() -> u64 {
    BUILD.parse().unwrap_or(0)
}

/// Plateforme de cette compilation (« linux-x86_64 », « windows-x86_64 »…).
pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    /// Nom dans le dossier d'installation (« veldrad », « veldra.exe »…).
    pub name: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub platform: String,
    pub files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseBody {
    pub build: u64,
    pub commit: String,
    pub published_at: u64,
    pub notes: String,
    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub body: ReleaseBody,
    pub signature: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReleaseError {
    #[error("aucune clé de créateur dans cette version du logiciel")]
    NoCreator,
    #[error("signature du créateur invalide")]
    Signature,
    #[error("fiche de version mal formée : {0}")]
    Invalid(&'static str),
    #[error("cette clé n'est pas celle du créateur")]
    NotCreator,
}

impl ReleaseBody {
    fn signed_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("une fiche de version se sérialise toujours")
    }

    fn validate(&self) -> Result<(), ReleaseError> {
        if self.notes.len() > MAX_NOTES || self.commit.len() > 40 || self.packages.len() > 8 {
            return Err(ReleaseError::Invalid("trop longue"));
        }
        for p in &self.packages {
            if p.platform.is_empty()
                || p.platform.len() > 40
                || p.files.is_empty()
                || p.files.len() > MAX_FILES
            {
                return Err(ReleaseError::Invalid("paquet"));
            }
            for f in &p.files {
                if !safe_name(&f.name)
                    || !is_sha256(&f.sha256)
                    || f.size == 0
                    || f.size > MAX_FILE_BYTES
                {
                    return Err(ReleaseError::Invalid("fichier"));
                }
            }
        }
        Ok(())
    }

    pub fn sign(self, creator: &Identity) -> Result<Release, ReleaseError> {
        self.validate()?;
        let signature = hex::encode(creator.sign(&self.signed_bytes()).to_bytes());
        Ok(Release {
            body: self,
            signature,
        })
    }
}

impl Release {
    /// Vérifie la forme et la signature du créateur. À appeler sur toute
    /// fiche reçue d'un pair.
    pub fn verify(&self) -> Result<(), ReleaseError> {
        let key = creator_key().ok_or(ReleaseError::NoCreator)?;
        self.verify_with(key)
    }

    fn verify_with(&self, key: &str) -> Result<(), ReleaseError> {
        self.body.validate()?;
        verify_hex(key, &self.body.signed_bytes(), &self.signature)
            .then_some(())
            .ok_or(ReleaseError::Signature)
    }

    pub fn package(&self, platform: &str) -> Option<&Package> {
        self.body.packages.iter().find(|p| p.platform == platform)
    }

    /// Plus récente que `build` (et donc à installer ou à transmettre).
    pub fn newer_than(&self, build: u64) -> bool {
        self.body.build > build
    }
}

/// Nom de fichier simple, sans dossier ni chemin relatif.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_. ".contains(&b))
}

pub fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

// --- Clé du créateur -----------------------------------------------------

/// Lit une clé privée de créateur (64 caractères hexadécimaux) et vérifie
/// qu'elle correspond bien à la clé publique écrite dans le logiciel.
pub fn parse_creator_secret(text: &str) -> Result<Identity, ReleaseError> {
    let key = creator_key().ok_or(ReleaseError::NoCreator)?;
    let identity = identity_from_hex(text).ok_or(ReleaseError::NotCreator)?;
    (identity.public_key_hex() == key)
        .then_some(identity)
        .ok_or(ReleaseError::NotCreator)
}

fn identity_from_hex(text: &str) -> Option<Identity> {
    let bytes: [u8; 32] = hex::decode(text.trim()).ok()?.try_into().ok()?;
    Some(Identity::from_secret(&bytes))
}

/// Clé du créateur rangée dans le trousseau de ce PC, si elle y est.
pub fn stored_creator(store: &dyn SecretStore) -> Option<Identity> {
    let text = store.get(SECRET_ENTRY).ok()??;
    parse_creator_secret(&text).ok()
}

pub fn store_creator(store: &dyn SecretStore, text: &str) -> Result<(), ReleaseError> {
    let identity = parse_creator_secret(text)?;
    store
        .set(SECRET_ENTRY, &hex::encode(identity.secret_bytes()))
        .map_err(|SecretError(_)| ReleaseError::Invalid("trousseau indisponible"))
}

pub fn forget_creator(store: &dyn SecretStore) -> Result<(), SecretError> {
    store.delete(SECRET_ENTRY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> ReleaseBody {
        ReleaseBody {
            build: 1_765_000_000,
            commit: "abc123".into(),
            published_at: 1,
            notes: String::new(),
            packages: vec![Package {
                platform: "linux-x86_64".into(),
                files: vec![ReleaseFile {
                    name: "veldrad".into(),
                    sha256: sha256_hex(b"x"),
                    size: 1,
                }],
            }],
        }
    }

    #[test]
    fn signee_par_le_createur_seulement() {
        let creator = Identity::generate();
        let key = creator.public_key_hex();
        let release = body().sign(&creator).unwrap();
        assert!(release.verify_with(&key).is_ok());
        let other = body().sign(&Identity::generate()).unwrap();
        assert_eq!(other.verify_with(&key), Err(ReleaseError::Signature));
        let mut changed = release.clone();
        changed.body.build += 1;
        assert_eq!(changed.verify_with(&key), Err(ReleaseError::Signature));
    }

    #[test]
    fn refuse_les_noms_dangereux() {
        let mut b = body();
        b.packages[0].files[0].name = "../../.bashrc".into();
        assert!(b.sign(&Identity::generate()).is_err());
        assert!(safe_name("Veldra Mesh.exe"));
        assert!(!safe_name("a/b"));
    }

    #[test]
    fn plus_recente_seulement() {
        let r = body().sign(&Identity::generate()).unwrap();
        assert!(r.newer_than(1));
        assert!(!r.newer_than(r.body.build));
    }
}
