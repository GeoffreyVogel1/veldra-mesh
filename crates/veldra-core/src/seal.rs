//! Enveloppes scellées : chiffrer pour une clé publique, sans échange préalable.
//!
//! Chaque enveloppe tire une clé X25519 éphémère, calcule le secret partagé
//! avec la clé du destinataire, en dérive une clé (HKDF-SHA256) et chiffre
//! avec XChaCha20-Poly1305. Seul le détenteur de la clé privée du
//! destinataire peut l'ouvrir ; l'expéditeur lui-même ne le peut plus.
//!
//! Format : clé éphémère (32 octets) ‖ nonce (24) ‖ texte chiffré + étiquette (16).
//!
//! Une identité Ed25519 donne directement sa clé X25519 (même courbe, autre
//! forme) : écrire à quelqu'un ne demande que sa clé publique d'identité.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use curve25519_dalek::montgomery::MontgomeryPoint;
use ed25519_dalek::VerifyingKey;
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use sha2::Sha256;
use zeroize::Zeroizing;

const INFO: &[u8] = b"veldra-mesh scelle v1";
const HEADER: usize = 32 + 24;
pub const OVERHEAD: usize = HEADER + 16;

/// Clé privée X25519.
pub struct BoxKey {
    secret: Zeroizing<[u8; 32]>,
}

impl BoxKey {
    pub fn generate() -> Self {
        let mut secret = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(secret.as_mut());
        Self { secret }
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self {
            secret: Zeroizing::new(bytes),
        }
    }

    pub fn secret_bytes(&self) -> Zeroizing<[u8; 32]> {
        self.secret.clone()
    }

    pub fn public(&self) -> [u8; 32] {
        MontgomeryPoint::mul_base_clamped(*self.secret).to_bytes()
    }

    pub fn public_hex(&self) -> String {
        hex::encode(self.public())
    }

    /// Ouvre une enveloppe adressée à cette clé ; `None` si elle a été
    /// abîmée ou n'est pas pour nous.
    pub fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < OVERHEAD {
            return None;
        }
        let ephemeral: [u8; 32] = sealed[..32].try_into().ok()?;
        let shared = MontgomeryPoint(ephemeral).mul_clamped(*self.secret);
        let cipher = cipher(&shared, &ephemeral, &self.public())?;
        let nonce = XNonce::from_slice(&sealed[32..HEADER]);
        cipher.decrypt(nonce, &sealed[HEADER..]).ok()
    }
}

/// Chiffre `plaintext` pour la clé publique X25519 `recipient`.
pub fn seal(recipient: &[u8; 32], plaintext: &[u8]) -> Option<Vec<u8>> {
    let ephemeral = BoxKey::generate();
    let ephemeral_public = ephemeral.public();
    let shared = MontgomeryPoint(*recipient).mul_clamped(*ephemeral.secret);
    let cipher = cipher(&shared, &ephemeral_public, recipient)?;
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let body = cipher.encrypt(XNonce::from_slice(&nonce), plaintext).ok()?;
    let mut out = Vec::with_capacity(OVERHEAD + plaintext.len());
    out.extend_from_slice(&ephemeral_public);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&body);
    Some(out)
}

/// Clé X25519 qui correspond à une identité Ed25519 donnée en hexadécimal.
pub fn box_public_of_identity(public_key_hex: &str) -> Option<[u8; 32]> {
    let bytes: [u8; 32] = hex::decode(public_key_hex).ok()?.try_into().ok()?;
    let key = VerifyingKey::from_bytes(&bytes).ok()?;
    if key.is_weak() {
        return None;
    }
    Some(key.to_montgomery().to_bytes())
}

pub fn decode_public(hex_key: &str) -> Option<[u8; 32]> {
    hex::decode(hex_key).ok()?.try_into().ok()
}

fn cipher(
    shared: &MontgomeryPoint,
    ephemeral: &[u8; 32],
    recipient: &[u8; 32],
) -> Option<XChaCha20Poly1305> {
    // Point de petit ordre : le secret partagé serait nul et prévisible.
    if shared.to_bytes() == [0u8; 32] {
        return None;
    }
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(ephemeral);
    salt[32..].copy_from_slice(recipient);
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), shared.as_bytes())
        .expand(INFO, key.as_mut())
        .ok()?;
    Some(XChaCha20Poly1305::new(key.as_ref().into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Identity;

    #[test]
    fn seul_le_destinataire_ouvre() {
        let bob = BoxKey::generate();
        let eve = BoxKey::generate();
        let sealed = seal(&bob.public(), b"bonjour").unwrap();
        assert_eq!(bob.open(&sealed).unwrap(), b"bonjour");
        assert!(eve.open(&sealed).is_none());
    }

    #[test]
    fn une_enveloppe_abimee_est_refusee() {
        let bob = BoxKey::generate();
        let mut sealed = seal(&bob.public(), b"bonjour").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(bob.open(&sealed).is_none());
        assert!(bob.open(&sealed[..10]).is_none());
    }

    #[test]
    fn deux_enveloppes_du_meme_texte_different() {
        let bob = BoxKey::generate();
        assert_ne!(
            seal(&bob.public(), b"x").unwrap(),
            seal(&bob.public(), b"x").unwrap()
        );
    }

    #[test]
    fn on_ecrit_a_une_identite_avec_sa_seule_cle_publique() {
        let alice = Identity::generate();
        let public = box_public_of_identity(&alice.public_key_hex()).unwrap();
        assert_eq!(public, alice.box_key().public());
        let sealed = seal(&public, b"secret").unwrap();
        assert_eq!(alice.box_key().open(&sealed).unwrap(), b"secret");
    }

    #[test]
    fn cle_de_petit_ordre_refusee() {
        assert!(seal(&[0u8; 32], b"x").is_none());
    }
}
