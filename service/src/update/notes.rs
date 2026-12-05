//! « Nouveautés » d'une version, écrites par le créateur avant de la
//! publier. Le brouillon est lié au numéro de la version : après une
//! nouvelle installation, il repart du titre du dernier commit.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use veldra_core::release::{self, MAX_NOTES};

#[derive(Serialize, Deserialize)]
struct Draft {
    build: u64,
    notes: String,
}

fn file() -> PathBuf {
    veldra_core::paths::data_dir()
        .join("maj")
        .join("nouveautes.json")
}

/// Le texte à publier pour la version en cours.
pub fn current() -> String {
    let build = release::current_build();
    std::fs::read(file())
        .ok()
        .and_then(|raw| serde_json::from_slice::<Draft>(&raw).ok())
        .filter(|d| d.build == build && !d.notes.trim().is_empty())
        .map_or_else(|| clip(release::NOTES), |d| d.notes)
}

/// Garde le brouillon (coupé à la taille permise) et le rend tel que gardé.
pub fn save(notes: &str) -> Result<String, String> {
    let notes = clip(notes.trim());
    let draft = Draft {
        build: release::current_build(),
        notes: notes.clone(),
    };
    let path = file();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_vec(&draft).map_err(|e| e.to_string())?;
    std::fs::write(&path, raw).map_err(|e| e.to_string())?;
    Ok(notes)
}

/// Au plus `MAX_NOTES` octets, sans couper un caractère.
fn clip(text: &str) -> String {
    let mut end = text.len().min(MAX_NOTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupe_sans_casser_un_accent() {
        let long = "é".repeat(MAX_NOTES);
        let cut = clip(&long);
        assert!(cut.len() <= MAX_NOTES);
        assert!(cut.chars().all(|c| c == 'é'));
    }
}
