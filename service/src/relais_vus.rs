//! Relais vus sur le réseau, pour la page Maillage.
//!
//! Un relais (voir `relais`) signale qu'il en est un par l'en-tête
//! `X-Veldra-Relais` de son serveur de fiches, avec un identifiant anonyme
//! tiré de sa clé de nœud : ni pseudo, ni adresse. Chaque Veldra retient
//! les relais dont il a reçu une page de fiches récemment.

use std::collections::HashMap;
use std::sync::Mutex;

use sha2::{Digest, Sha256};

pub const HEADER: &str = "X-Veldra-Relais";
/// Un relais pas joint depuis ce délai sort du Maillage (relevé toutes les 10 min).
const FRESH: u64 = 30 * 60;
const MAX: usize = 2000;

static SEEN: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

/// Identifiant anonyme d'un relais, tiré de sa clé de nœud.
pub fn own_id(node_hex: &str) -> String {
    let hash = Sha256::digest(format!("veldra-relais:{node_hex}").as_bytes());
    hex::encode(&hash[..8])
}

fn valid(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Note un relais qui vient de répondre.
pub fn seen(id: &str, now: u64) {
    let id = id.trim().to_ascii_lowercase();
    if !valid(&id) {
        return;
    }
    if let Ok(mut map) = SEEN.lock() {
        let map = map.get_or_insert_with(HashMap::new);
        map.retain(|_, at| now.saturating_sub(*at) < FRESH);
        if map.len() < MAX || map.contains_key(&id) {
            map.insert(id, now);
        }
    }
}

/// Relais joints depuis moins de 30 minutes.
pub fn list(now: u64) -> Vec<String> {
    let Ok(map) = SEEN.lock() else {
        return Vec::new();
    };
    let mut ids: Vec<String> = map
        .iter()
        .flatten()
        .filter(|(_, at)| now.saturating_sub(**at) < FRESH)
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relays_are_kept_then_forgotten() {
        let id = own_id("abcd");
        assert_eq!(id.len(), 16);
        seen(&id, 1_000);
        seen("pas-un-id", 1_000);
        assert!(list(1_100).contains(&id));
        assert!(!list(1_000 + FRESH + 1).contains(&id));
    }
}
