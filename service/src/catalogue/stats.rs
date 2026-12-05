//! Chiffres du catalogue pour l'onglet « Scan » : par catégorie, combien de
//! fiches ont une affiche, un résumé, et combien attendent encore d'être
//! cherchées par une source d'infos.

use serde::Serialize;

use super::{meta::TRIED_PREFIX, Catalogue};

#[derive(Debug, Serialize, PartialEq)]
pub struct CategoryStats {
    pub category: String,
    pub total: u64,
    pub with_image: u64,
    pub with_description: u64,
    /// Jamais cherchées par aucune source.
    pub waiting: u64,
}

impl Catalogue {
    /// Lit `fiche_search` pour le résumé : relire la fiche entière (image
    /// comprise) prenait plus d'une seconde sur un gros catalogue.
    pub fn scan_stats(&self) -> rusqlite::Result<Vec<CategoryStats>> {
        let mut stmt = self.db.prepare(
            "SELECT category, COUNT(*),
                    SUM(has_image),
                    SUM(EXISTS(SELECT 1 FROM fiche_search s WHERE s.id = fiches.id AND s.has_desc)),
                    SUM(source NOT IN (SELECT source FROM enrich_tried)
                        AND ?1 || source NOT IN (SELECT source FROM enrich_tried))
             FROM fiches GROUP BY category ORDER BY COUNT(*) DESC",
        )?;
        let rows = stmt.query_map([TRIED_PREFIX], |r| {
            Ok(CategoryStats {
                category: r.get(0)?,
                total: r.get::<_, i64>(1)? as u64,
                with_image: r.get::<_, Option<i64>>(2)?.unwrap_or(0) as u64,
                with_description: r.get::<_, Option<i64>>(3)?.unwrap_or(0) as u64,
                waiting: r.get::<_, Option<i64>>(4)?.unwrap_or(0) as u64,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compte_par_categorie() {
        let c = Catalogue::in_memory().unwrap();
        crate::testdata::seed(&c).unwrap();
        let stats = c.scan_stats().unwrap();
        assert!(!stats.is_empty());
        assert!(stats
            .iter()
            .all(|s| s.with_image <= s.total && s.waiting <= s.total));
    }
}
