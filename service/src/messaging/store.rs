//! Boîtes aux lettres et courrier en attente, dans `messages.sqlite3`.
//!
//! La boîte d'un utilisateur ne contient que des enveloppes scellées pour lui :
//! le service ne sait pas les lire. Le courrier en attente garde ce qui n'a pas
//! encore pu partir (destinataire éteint ou injoignable) jusqu'à expiration.

use std::path::Path;

use rusqlite::{params, Connection};
use serde::Serialize;

/// Au-delà, les plus anciens messages d'une boîte sont effacés.
const MAX_PER_BOX: i64 = 20_000;
const PAGE: i64 = 500;
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

pub struct Store {
    db: Connection,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Sealed {
    pub row: i64,
    pub sealed: String,
}

/// Une lettre en attente de départ.
#[derive(Debug, PartialEq, Eq)]
pub struct Pending {
    pub id: i64,
    pub to_user: Option<String>,
    pub to_node: Option<String>,
    pub letter: String,
    pub tries: u32,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let store = Self {
            db: Connection::open(path)?,
        };
        store.db.execute_batch("PRAGMA journal_mode = WAL;")?;
        store.init()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        let store = Self {
            db: Connection::open_in_memory()?,
        };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> rusqlite::Result<()> {
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS boite (
                row INTEGER PRIMARY KEY,
                owner TEXT NOT NULL,
                sealed BLOB NOT NULL,
                hash TEXT NOT NULL UNIQUE
            );
            CREATE INDEX IF NOT EXISTS boite_owner ON boite (owner, row);
            CREATE TABLE IF NOT EXISTS envoi (
                id INTEGER PRIMARY KEY,
                to_user TEXT,
                to_node TEXT,
                letter TEXT NOT NULL,
                expires INTEGER NOT NULL,
                next_try INTEGER NOT NULL DEFAULT 0,
                tries INTEGER NOT NULL DEFAULT 0
            );",
        )
    }

    /// Range une enveloppe ; une enveloppe déjà reçue n'est pas doublée.
    pub fn deposit(&self, owner: &str, sealed: &[u8]) -> rusqlite::Result<bool> {
        let hash = sha1_smol::Sha1::from(sealed).digest().to_string();
        let added = self.db.execute(
            "INSERT OR IGNORE INTO boite (owner, sealed, hash) VALUES (?1, ?2, ?3)",
            params![owner, sealed, hash],
        )? > 0;
        if added {
            self.db.execute(
                "DELETE FROM boite WHERE owner = ?1 AND row <= (
                    SELECT row FROM boite WHERE owner = ?1 ORDER BY row DESC LIMIT 1 OFFSET ?2)",
                params![owner, MAX_PER_BOX],
            )?;
        }
        Ok(added)
    }

    pub fn mailbox(&self, owner: &str, after: i64) -> rusqlite::Result<Vec<Sealed>> {
        let mut stmt = self.db.prepare(
            "SELECT row, sealed FROM boite WHERE owner = ?1 AND row > ?2 ORDER BY row LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![owner, after, PAGE], |r| {
            Ok(Sealed {
                row: r.get(0)?,
                sealed: hex::encode(r.get::<_, Vec<u8>>(1)?),
            })
        })?;
        // Pièces jointes : une page reste sous 8 Mo, la suite vient après.
        let mut total = 0usize;
        let mut page = Vec::new();
        for row in rows {
            let row = row?;
            total += row.sealed.len();
            if total > MAX_PAGE_BYTES && !page.is_empty() {
                break;
            }
            page.push(row);
        }
        Ok(page)
    }

    pub fn enqueue(
        &self,
        to_user: Option<&str>,
        to_node: Option<&str>,
        letter: &str,
        expires: u64,
    ) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO envoi (to_user, to_node, letter, expires) VALUES (?1, ?2, ?3, ?4)",
            params![to_user, to_node, letter, expires as i64],
        )?;
        Ok(())
    }

    /// Lettres à tenter maintenant ; les expirées sont abandonnées.
    pub fn due(&self, now: u64) -> rusqlite::Result<Vec<Pending>> {
        self.db
            .execute("DELETE FROM envoi WHERE expires <= ?1", [now as i64])?;
        let mut stmt = self.db.prepare(
            "SELECT id, to_user, to_node, letter, tries FROM envoi WHERE next_try <= ?1 ORDER BY id LIMIT 200",
        )?;
        let rows = stmt.query_map([now as i64], pending)?;
        rows.collect()
    }

    /// Tout le courrier en attente (pour un service qui vient le chercher).
    pub fn all_pending(&self, now: u64) -> rusqlite::Result<Vec<Pending>> {
        let mut stmt = self.db.prepare(
            "SELECT id, to_user, to_node, letter, tries FROM envoi WHERE expires > ?1 ORDER BY id LIMIT 1000",
        )?;
        let rows = stmt.query_map([now as i64], pending)?;
        rows.collect()
    }

    pub fn delivered(&self, id: i64) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM envoi WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Échec : on réessaie de plus en plus tard, une heure au plus.
    pub fn retry_later(&self, id: i64, tries: u32, now: u64) -> rusqlite::Result<()> {
        let wait = (30u64 << tries.min(7)).min(3600);
        self.db.execute(
            "UPDATE envoi SET tries = tries + 1, next_try = ?2 WHERE id = ?1",
            params![id, (now + wait) as i64],
        )?;
        Ok(())
    }

    /// Lettre récupérée par son destinataire : elle part sous une heure, le
    /// temps qu'il la confirme en la reprenant si la première fois s'est perdue.
    pub fn picked_up(&self, id: i64, now: u64) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE envoi SET expires = MIN(expires, ?2) WHERE id = ?1",
            params![id, (now + 3600) as i64],
        )?;
        Ok(())
    }
}

fn pending(r: &rusqlite::Row<'_>) -> rusqlite::Result<Pending> {
    Ok(Pending {
        id: r.get(0)?,
        to_user: r.get(1)?,
        to_node: r.get(2)?,
        letter: r.get(3)?,
        tries: r.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boite_sans_doublon() {
        let s = Store::in_memory().unwrap();
        assert!(s.deposit("alice", b"abc").unwrap());
        assert!(!s.deposit("alice", b"abc").unwrap());
        s.deposit("bob", b"xyz").unwrap();
        let a = s.mailbox("alice", 0).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].sealed, hex::encode(b"abc"));
        assert!(s.mailbox("alice", a[0].row).unwrap().is_empty());
    }

    #[test]
    fn attente_expiration_et_relance() {
        let s = Store::in_memory().unwrap();
        s.enqueue(Some("bob"), None, "{}", 100).unwrap();
        s.enqueue(None, Some("node"), "{}", 10).unwrap();
        let due = s.due(50).unwrap();
        assert_eq!(due.len(), 1);
        s.retry_later(due[0].id, 0, 50).unwrap();
        assert!(s.due(60).unwrap().is_empty());
        assert_eq!(s.due(81).unwrap().len(), 1);
        s.delivered(due[0].id).unwrap();
        assert!(s.all_pending(0).unwrap().is_empty());
    }
}
