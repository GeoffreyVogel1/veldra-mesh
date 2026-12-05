//! D'où viennent les mises à jour (Réglages › Mises à jour) : des autres
//! Veldra (pair à pair, par défaut), des Releases GitHub, ou de nulle part.
//! Le choix est gardé dans `maj/source.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Pair,
    Github,
    Aucune,
}

impl Source {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "pair" => Some(Self::Pair),
            "github" => Some(Self::Github),
            "aucune" => Some(Self::Aucune),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pair => "pair",
            Self::Github => "github",
            Self::Aucune => "aucune",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    source: Source,
}

pub fn file(dir: &Path) -> PathBuf {
    dir.join("source.json")
}

/// Choix gardé ; pair à pair s'il n'y en a pas ou s'il est illisible.
pub fn load(file: &Path) -> Source {
    std::fs::read(file)
        .ok()
        .and_then(|raw| serde_json::from_slice::<Saved>(&raw).ok())
        .map(|s| s.source)
        .unwrap_or_default()
}

pub fn save(file: &Path, source: Source) -> std::io::Result<()> {
    let json = serde_json::to_vec(&Saved { source }).map_err(std::io::Error::other)?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_a_pair_par_defaut() {
        let dir = tempfile::tempdir().unwrap();
        let f = file(dir.path());
        assert_eq!(load(&f), Source::Pair);
        save(&f, Source::Github).unwrap();
        assert_eq!(load(&f), Source::Github);
        std::fs::write(&f, "{\"source\":\"autre\"}").unwrap();
        assert_eq!(load(&f), Source::Pair);
        assert_eq!(Source::parse("aucune"), Some(Source::Aucune));
        assert_eq!(Source::parse("x"), None);
    }
}
