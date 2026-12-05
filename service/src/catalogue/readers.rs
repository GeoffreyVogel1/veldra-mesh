//! Connexions de lecture de l'interface : la recherche, les fiches, les
//! images et les compteurs passent par elles, jamais derrière l'import ou
//! les sources d'infos qui tiennent la connexion d'écriture.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::Catalogue;

/// Demandes de l'interface servies en même temps.
const COUNT: usize = 3;

#[derive(Clone)]
pub struct Readers {
    pool: Arc<Vec<Mutex<Catalogue>>>,
    next: Arc<AtomicUsize>,
}

impl Readers {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let pool = (0..COUNT)
            .map(|_| Catalogue::open_reader(path).map(Mutex::new))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Self {
            pool: Arc::new(pool),
            next: Arc::default(),
        })
    }

    /// Une connexion libre, ou à défaut la suivante dans l'ordre.
    pub fn get(&self) -> MutexGuard<'_, Catalogue> {
        for m in self.pool.iter() {
            if let Ok(guard) = m.try_lock() {
                return guard;
            }
        }
        let i = self.next.fetch_add(1, Ordering::Relaxed) % self.pool.len();
        self.pool[i].lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_pendant_une_ecriture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.sqlite3");
        let writer = Catalogue::open(&path).unwrap();
        let readers = Readers::open(&path).unwrap();
        writer.db.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let found = readers.get().search(&Default::default()).unwrap();
        assert_eq!(found.total, 0);
        writer.db.execute_batch("COMMIT;").unwrap();
    }
}
