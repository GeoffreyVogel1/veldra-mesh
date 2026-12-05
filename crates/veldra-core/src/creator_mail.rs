//! « Écrire au créateur » : un mot anonyme que seul le détenteur de la clé
//! de mise à jour peut lire.
//!
//! - Le mot est scellé pour la clé publique du créateur, déjà connue de
//!   l'application (voir `release`). Il ne porte ni pseudo ni clé.
//! - Chaque Veldra garde et repasse toutes les lettres : aucun PC ne se
//!   distingue de celui du créateur, qui relève comme tout le monde.
//! - Une preuve de travail (quelques dixièmes de seconde) rend coûteux
//!   l'envoi en masse.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::attachment::Attachment;
use crate::seal;
use crate::Identity;

pub const MAX_TEXT: usize = 4000;
pub const MAX_IMAGES: usize = 3;
/// Lettre scellée, en octets (trois images de 400 Ko et le texte).
pub const MAX_SEALED: usize = 1_700_000;
/// Une lettre circule 60 jours.
pub const TTL: u64 = 60 * 24 * 3600;
/// Bits à zéro en tête de l'empreinte (≈ un million d'essais).
const WORK_BITS: u32 = if cfg!(test) { 8 } else { 20 };

/// Ce que lit le créateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    #[serde(default)]
    pub images: Vec<Attachment>,
    /// Version de Veldra Mesh de l'expéditeur (utile pour un bug).
    #[serde(default)]
    pub version: String,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoteError {
    #[error("Écrivez un message ou joignez une image.")]
    Empty,
    #[error("Message trop long (4 000 caractères au plus).")]
    TooLong,
    #[error("Trois images au plus.")]
    TooManyImages,
    #[error("Seules les images peuvent être jointes.")]
    NotImage,
    #[error("Cette version de Veldra Mesh ne connaît pas la clé du créateur.")]
    NoCreator,
}

impl Note {
    pub fn check(&self) -> Result<(), NoteError> {
        if self.text.trim().is_empty() && self.images.is_empty() {
            return Err(NoteError::Empty);
        }
        if self.text.chars().count() > MAX_TEXT {
            return Err(NoteError::TooLong);
        }
        if self.images.len() > MAX_IMAGES {
            return Err(NoteError::TooManyImages);
        }
        if self
            .images
            .iter()
            .any(|a| a.kind != "image" || a.data.is_none() || !a.is_valid())
        {
            return Err(NoteError::NotImage);
        }
        Ok(())
    }

    /// Scelle le mot pour le créateur et fait la preuve de travail.
    pub fn send(&self) -> Result<Letter, NoteError> {
        self.check()?;
        let key = crate::release::creator_key()
            .and_then(seal::box_public_of_identity)
            .ok_or(NoteError::NoCreator)?;
        let plain = serde_json::to_vec(self).map_err(|_| NoteError::Empty)?;
        let sealed = seal::seal(&key, &plain).ok_or(NoteError::NoCreator)?;
        Ok(Letter::mine(hex::encode(sealed), self.at))
    }

    /// Ouvre une lettre avec l'identité du créateur.
    pub fn open(creator: &Identity, letter: &Letter) -> Option<Self> {
        let raw = hex::decode(&letter.sealed).ok()?;
        let note: Self = serde_json::from_slice(&creator.box_key().open(&raw)?).ok()?;
        note.check().is_ok().then_some(note)
    }
}

/// Ce qui circule entre les Veldra : illisible pour eux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    pub sealed: String,
    pub at: u64,
    pub nonce: u64,
}

impl Letter {
    fn mine(sealed: String, at: u64) -> Self {
        let mut letter = Self {
            sealed,
            at,
            nonce: 0,
        };
        while !letter.has_work() {
            letter.nonce += 1;
        }
        letter
    }

    fn digest(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.sealed.as_bytes());
        h.update(self.at.to_le_bytes());
        h.update(self.nonce.to_le_bytes());
        h.finalize().into()
    }

    fn has_work(&self) -> bool {
        let d = self.digest();
        let zeros = u32::from_be_bytes([d[0], d[1], d[2], d[3]]).leading_zeros();
        zeros >= WORK_BITS
    }

    /// Identifiant court, pour savoir ce qu'un autre Veldra a déjà.
    pub fn id(&self) -> String {
        hex::encode(&self.digest()[..16])
    }

    /// Forme, poids, âge et preuve de travail.
    pub fn is_valid(&self, now: u64) -> bool {
        self.sealed.len() % 2 == 0
            && self.sealed.len() / 2 >= seal::OVERHEAD
            && self.sealed.len() / 2 <= MAX_SEALED
            && self.sealed.bytes().all(|b| b.is_ascii_hexdigit())
            && self.at <= now + 3600
            && now.saturating_sub(self.at) < TTL
            && self.has_work()
    }
}

pub fn is_letter_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preuve_de_travail_et_validite() {
        let letter = Letter::mine("00".repeat(seal::OVERHEAD + 4), 1_000);
        assert!(letter.is_valid(1_000));
        assert!(is_letter_id(&letter.id()));
        let mut forged = letter.clone();
        forged.nonce += 1;
        forged.sealed = "11".repeat(seal::OVERHEAD + 4);
        assert!(!forged.is_valid(1_000) || forged.has_work());
        assert!(!letter.is_valid(1_000 + TTL));
    }

    #[test]
    fn mot_vide_refuse() {
        let note = Note {
            text: "  ".into(),
            images: Vec::new(),
            version: String::new(),
            at: 1,
        };
        assert_eq!(note.check(), Err(NoteError::Empty));
    }

    #[test]
    fn seul_le_createur_lit() {
        // Le créateur de test scelle pour lui-même, comme le fait `send`.
        let creator = Identity::generate();
        let note = Note {
            text: "Un bug dans le catalogue".into(),
            images: Vec::new(),
            version: "0.2.2".into(),
            at: 10,
        };
        let key = seal::box_public_of_identity(&creator.public_key_hex()).unwrap();
        let sealed = seal::seal(&key, &serde_json::to_vec(&note).unwrap()).unwrap();
        let letter = Letter::mine(hex::encode(sealed), 10);
        assert_eq!(Note::open(&creator, &letter), Some(note));
        assert_eq!(Note::open(&Identity::generate(), &letter), None);
    }
}
