//! Fiches du catalogue : la description signée d'un contenu partagé.
//!
//! Une fiche est signée par la clé Ed25519 de son publieur. Toute fiche dont
//! la signature ne correspond pas est rejetée : elle n'est ni stockée, ni
//! affichée, ni retransmise. Les champs propres à chaque type (artiste d'un
//! album, saison d'une série…) vont dans `details`, avec des clés connues
//! listées par `Category::detail_keys`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::identity::Identity;

pub const FORMAT_VERSION: u32 = 1;
pub const MAX_TITLE: usize = 200;
pub const MAX_DESCRIPTION: usize = 4_000;
pub const MAX_IMAGE_BYTES: usize = 300 * 1024;
/// Plafonds des autres champs : une fiche reçue du réseau, même bien signée,
/// ne doit pas pouvoir remplir la mémoire ou le disque.
pub const MAX_TAGS: usize = 40;
pub const MAX_TAG: usize = 60;
pub const MAX_DETAILS: usize = 40;
pub const MAX_DETAIL_KEY: usize = 40;
pub const MAX_DETAIL_VALUE: usize = 1_000;
pub const MAX_EXTERNAL_IDS: usize = 12;
pub const MAX_EXTERNAL_KEY: usize = 32;
pub const MAX_EXTERNAL_VALUE: usize = 200;
pub const MAX_LICENCE: usize = 200;
pub const MAX_PUBLISHER_NAME: usize = 60;
pub const MAX_MAGNET: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Film,
    Serie,
    Musique,
    Livre,
    Document,
    Logiciel,
    Jeu,
    Image,
    Autre,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Film,
        Category::Serie,
        Category::Musique,
        Category::Livre,
        Category::Document,
        Category::Logiciel,
        Category::Jeu,
        Category::Image,
        Category::Autre,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Film => "film",
            Category::Serie => "serie",
            Category::Musique => "musique",
            Category::Livre => "livre",
            Category::Document => "document",
            Category::Logiciel => "logiciel",
            Category::Jeu => "jeu",
            Category::Image => "image",
            Category::Autre => "autre",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == value)
    }

    /// Champs propres à chaque catégorie, dans l'ordre d'affichage.
    pub fn detail_keys(self) -> &'static [&'static str] {
        match self {
            Category::Film => &[
                "titre_original",
                "langue_originale",
                "realisation",
                "duree",
                "genres",
                "source",
                "resolution",
                "codec",
                "hdr",
                "audio",
                "langues",
                "sous_titres",
                "debit",
                "fichiers",
                "torrent",
                "pairs",
            ],
            Category::Serie => &[
                "titre_original",
                "langue_originale",
                "saison",
                "episodes",
                "genres",
                "source",
                "resolution",
                "codec",
                "hdr",
                "audio",
                "langues",
                "sous_titres",
                "fichiers",
                "torrent",
                "pairs",
            ],
            Category::Musique => &[
                "artiste", "album", "pistes", "duree", "genres", "format", "debit", "torrent",
                "pairs",
            ],
            Category::Livre => &[
                "auteur", "editeur", "isbn", "pages", "format", "langues", "torrent", "pairs",
            ],
            Category::Document => &["auteur", "pages", "format", "langues", "torrent", "pairs"],
            Category::Logiciel => &[
                "version",
                "systemes",
                "licence_logiciel",
                "editeur",
                "torrent",
                "pairs",
            ],
            Category::Jeu => &[
                "studio",
                "plateformes",
                "genres",
                "version",
                "torrent",
                "pairs",
            ],
            Category::Image => &[
                "auteur",
                "nombre",
                "resolution",
                "format",
                "torrent",
                "pairs",
            ],
            Category::Autre => &["format", "fichiers", "torrent", "pairs"],
        }
    }
}

/// Contenu d'une fiche, avant signature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FicheBody {
    pub version: u32,
    pub category: Category,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub details: BTreeMap<String, String>,
    /// Identifiants externes optionnels (tmdb, imdb, musicbrainz, isbn).
    #[serde(default)]
    pub external_ids: BTreeMap<String, String>,
    pub size_bytes: u64,
    /// Lien magnet du contenu ; absent pour une fiche de démonstration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnet: Option<String>,
    /// Miniature WebP, encodée en base 16, livrée avec la fiche (jamais un
    /// lien Internet, qui révélerait l'IP du lecteur à un site tiers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_hex: Option<String>,
    /// Déclaration du publieur sur les droits (« domaine public », « CC BY »…).
    pub licence: String,
    pub publisher: String,
    pub publisher_name: String,
    pub published_at: u64,
}

/// Fiche complète : contenu + signature du publieur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fiche {
    #[serde(flatten)]
    pub body: FicheBody,
    pub signature: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum FicheError {
    #[error("Titre vide ou trop long.")]
    Title,
    #[error("Description trop longue.")]
    Description,
    #[error("Image trop lourde.")]
    Image,
    #[error("Lien magnet invalide.")]
    Magnet,
    #[error("Fiche trop volumineuse.")]
    TooLarge,
    #[error("Version de fiche non prise en charge.")]
    Version,
    #[error("Signature invalide.")]
    Signature,
}

impl FicheBody {
    pub fn validate(&self) -> Result<(), FicheError> {
        if self.version != FORMAT_VERSION {
            return Err(FicheError::Version);
        }
        let title = self.title.trim();
        if title.is_empty() || title.chars().count() > MAX_TITLE {
            return Err(FicheError::Title);
        }
        if self.description.chars().count() > MAX_DESCRIPTION {
            return Err(FicheError::Description);
        }
        if self
            .image_hex
            .as_ref()
            .is_some_and(|h| h.len() / 2 > MAX_IMAGE_BYTES)
        {
            return Err(FicheError::Image);
        }
        if self
            .magnet
            .as_ref()
            .is_some_and(|m| !m.starts_with("magnet:?xt=urn:btih:") || m.len() > MAX_MAGNET)
        {
            return Err(FicheError::Magnet);
        }
        if !self.fields_bounded() {
            return Err(FicheError::TooLarge);
        }
        Ok(())
    }

    fn fields_bounded(&self) -> bool {
        let len = |s: &str| s.chars().count();
        let map_ok = |m: &BTreeMap<String, String>, n: usize, k: usize, v: usize| {
            m.len() <= n
                && m.iter()
                    .all(|(key, value)| len(key) <= k && len(value) <= v)
        };
        self.tags.len() <= MAX_TAGS
            && self.tags.iter().all(|t| len(t) <= MAX_TAG)
            && map_ok(&self.details, MAX_DETAILS, MAX_DETAIL_KEY, MAX_DETAIL_VALUE)
            && map_ok(
                &self.external_ids,
                MAX_EXTERNAL_IDS,
                MAX_EXTERNAL_KEY,
                MAX_EXTERNAL_VALUE,
            )
            && len(&self.licence) <= MAX_LICENCE
            && len(&self.publisher_name) <= MAX_PUBLISHER_NAME
            && self.publisher.len() == 64
    }

    /// Octets signés : le JSON du contenu, dont l'ordre des champs est fixé
    /// par la structure et celui des tables par `BTreeMap`.
    fn signed_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("une fiche se sérialise toujours")
    }

    pub fn sign(self, identity: &Identity) -> Result<Fiche, FicheError> {
        self.validate()?;
        let signature = hex::encode(identity.sign(&self.signed_bytes()).to_bytes());
        Ok(Fiche {
            body: self,
            signature,
        })
    }
}

impl Fiche {
    /// Vérifie la forme et la signature. À appeler sur toute fiche reçue.
    pub fn verify(&self) -> Result<(), FicheError> {
        self.body.validate()?;
        crate::identity::verify_hex(
            &self.body.publisher,
            &self.body.signed_bytes(),
            &self.signature,
        )
        .then_some(())
        .ok_or(FicheError::Signature)
    }

    /// Identifiant stable : les 16 premiers octets de la signature en hexadécimal.
    pub fn id(&self) -> String {
        self.signature.chars().take(32).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: &Identity) -> FicheBody {
        FicheBody {
            version: FORMAT_VERSION,
            category: Category::Film,
            title: "Nosferatu".into(),
            year: Some(1922),
            description: "Film muet.".into(),
            tags: vec!["horreur".into()],
            details: BTreeMap::from([("duree".into(), "94 min".into())]),
            external_ids: BTreeMap::new(),
            size_bytes: 1_000,
            magnet: None,
            image_hex: None,
            licence: "Domaine public".into(),
            publisher: id.public_key_hex(),
            publisher_name: "alice".into(),
            published_at: 0,
        }
    }

    #[test]
    fn une_fiche_demesuree_est_refusee() {
        let id = Identity::generate();
        let mut many_tags = body(&id);
        many_tags.tags = vec!["x".into(); MAX_TAGS + 1];
        assert_eq!(many_tags.sign(&id), Err(FicheError::TooLarge));
        let mut long_detail = body(&id);
        long_detail
            .details
            .insert("format".into(), "a".repeat(MAX_DETAIL_VALUE + 1));
        assert_eq!(long_detail.sign(&id), Err(FicheError::TooLarge));
        let mut long_licence = body(&id);
        long_licence.licence = "a".repeat(MAX_LICENCE + 1);
        assert_eq!(long_licence.sign(&id), Err(FicheError::TooLarge));
        let mut long_magnet = body(&id);
        long_magnet.magnet = Some(format!("magnet:?xt=urn:btih:{}", "a".repeat(MAX_MAGNET)));
        assert_eq!(long_magnet.sign(&id), Err(FicheError::Magnet));
    }

    #[test]
    fn une_fiche_signee_se_verifie() {
        let id = Identity::generate();
        let fiche = body(&id).sign(&id).unwrap();
        assert_eq!(fiche.verify(), Ok(()));
        let json = serde_json::to_string(&fiche).unwrap();
        let back: Fiche = serde_json::from_str(&json).unwrap();
        assert_eq!(back.verify(), Ok(()));
    }

    #[test]
    fn une_fiche_modifiee_est_rejetee() {
        let id = Identity::generate();
        let mut fiche = body(&id).sign(&id).unwrap();
        fiche.body.title = "Autre titre".into();
        assert_eq!(fiche.verify(), Err(FicheError::Signature));
    }

    #[test]
    fn une_fiche_signee_par_un_autre_est_rejetee() {
        let alice = Identity::generate();
        let pirate = Identity::generate();
        let fiche = body(&alice).sign(&pirate).unwrap();
        assert_eq!(fiche.verify(), Err(FicheError::Signature));
    }

    #[test]
    fn refuse_les_fiches_invalides() {
        let id = Identity::generate();
        let mut b = body(&id);
        b.title = " ".into();
        assert_eq!(b.clone().sign(&id).err(), Some(FicheError::Title));
        let mut b = body(&id);
        b.magnet = Some("http://exemple".into());
        assert_eq!(b.sign(&id).err(), Some(FicheError::Magnet));
    }

    #[test]
    fn categories_aller_retour() {
        for c in Category::ALL {
            assert_eq!(Category::parse(c.as_str()), Some(c));
        }
    }
}
