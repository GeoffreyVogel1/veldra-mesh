//! Lettres au créateur (voir `veldra_core::creator_mail`) : ce PC les garde
//! toutes et les repasse aux autres Veldra, sans pouvoir les lire.
//!
//! Toutes les trois minutes, il demande à chaque pair la liste de ses
//! lettres et va chercher celles qui lui manquent. Le PC du créateur fait
//! exactement la même chose : rien ne le distingue des autres.

use std::net::SocketAddrV4;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Request, Response};
use veldra_core::creator_mail::{is_letter_id, Letter, TTL};

use crate::import::text::now;
use crate::peers::PeerList;

const FIRST_PASS_AFTER: Duration = Duration::from_secs(45);
const PASS_EVERY: Duration = Duration::from_secs(180);
/// Lettres gardées au plus, et poids total (les plus anciennes partent).
const MAX_LETTERS: i64 = 500;
const MAX_BYTES: i64 = 96 * 1024 * 1024;
/// Lettres demandées à un même pair par passage.
const FETCH_PER_PEER: usize = 10;

pub struct CreatorMail {
    db: Mutex<Connection>,
}

#[derive(Serialize, Deserialize)]
struct Ids {
    ids: Vec<String>,
}

impl CreatorMail {
    pub fn open(path: &Path) -> rusqlite::Result<Arc<Self>> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Arc<Self> {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(db: Connection) -> rusqlite::Result<Arc<Self>> {
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS letters (
                 id TEXT PRIMARY KEY,
                 at INTEGER NOT NULL,
                 json TEXT NOT NULL
             );",
        )?;
        Ok(Arc::new(Self { db: Mutex::new(db) }))
    }

    /// Garde une lettre valide pas encore connue. Vrai si elle est nouvelle.
    pub fn add(&self, letter: &Letter) -> bool {
        let now = now();
        if !letter.is_valid(now) {
            return false;
        }
        let Ok(json) = serde_json::to_string(letter) else {
            return false;
        };
        let Ok(db) = self.db.lock() else {
            return false;
        };
        let added = db
            .execute(
                "INSERT OR IGNORE INTO letters (id, at, json) VALUES (?1, ?2, ?3)",
                params![letter.id(), letter.at as i64, json],
            )
            .is_ok_and(|n| n == 1);
        if added {
            let _ = prune(&db, now);
        }
        added
    }

    pub fn ids(&self) -> Vec<String> {
        let Ok(db) = self.db.lock() else {
            return Vec::new();
        };
        let _ = prune(&db, now());
        let Ok(mut stmt) = db.prepare("SELECT id FROM letters ORDER BY at DESC") else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<Letter> {
        let db = self.db.lock().ok()?;
        let json: String = db
            .query_row("SELECT json FROM letters WHERE id = ?1", [id], |r| r.get(0))
            .optional()
            .ok()??;
        serde_json::from_str(&json).ok()
    }

    /// Toutes les lettres, des plus récentes aux plus anciennes.
    pub fn all(&self) -> Vec<Letter> {
        self.ids().iter().filter_map(|id| self.get(id)).collect()
    }
}

/// Retire les lettres trop vieilles, puis les plus anciennes au-delà des
/// limites de nombre et de poids.
fn prune(db: &Connection, now: u64) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM letters WHERE at < ?1",
        [now.saturating_sub(TTL) as i64],
    )?;
    db.execute(
        "DELETE FROM letters WHERE id IN (
             SELECT id FROM (
                 SELECT id, SUM(length(json)) OVER (ORDER BY at DESC) AS total,
                        ROW_NUMBER() OVER (ORDER BY at DESC) AS n
                 FROM letters)
             WHERE n > ?1 OR total > ?2)",
        params![MAX_LETTERS, MAX_BYTES],
    )?;
    Ok(())
}

/// Routes publiques `/v1/createur…` ; rend la requête si elle n'en est pas une.
pub fn handle(mail: &CreatorMail, request: Request) -> Option<Request> {
    let url = request.url().to_owned();
    let body = if url == "/v1/createur" {
        serde_json::to_string(&Ids { ids: mail.ids() }).ok()
    } else if let Some(id) = url.strip_prefix("/v1/createur/lettre?id=") {
        is_letter_id(id)
            .then(|| mail.get(id))
            .flatten()
            .and_then(|l| serde_json::to_string(&l).ok())
    } else {
        return Some(request);
    };
    let json = Header::from_bytes("Content-Type", "application/json").expect("en-tête valide");
    let response = match body {
        Some(b) => Response::from_string(b).with_header(json),
        None => Response::from_string("{}")
            .with_status_code(404)
            .with_header(json),
    };
    let _ = request.respond(response);
    None
}

pub fn start(rt: &tokio::runtime::Handle, mail: Arc<CreatorMail>, peers: PeerList) {
    let Ok(client) = crate::safe_http::peer_client(Duration::from_secs(30), Duration::from_secs(4))
    else {
        return;
    };
    rt.spawn(async move {
        tokio::time::sleep(FIRST_PASS_AFTER).await;
        loop {
            let list: Vec<SocketAddrV4> = peers.read().map(|p| p.clone()).unwrap_or_default();
            for peer in list.into_iter().take(50) {
                let _ = pull(&mail, &client, peer).await;
            }
            tokio::time::sleep(PASS_EVERY).await;
        }
    });
}

/// Va chercher chez un pair les lettres que ce PC n'a pas encore.
async fn pull(
    mail: &CreatorMail,
    client: &reqwest::Client,
    peer: SocketAddrV4,
) -> anyhow::Result<()> {
    let theirs: Ids = get(client, &format!("http://{peer}/v1/createur"), 64 * 1024).await?;
    let mine: std::collections::HashSet<String> = mail.ids().into_iter().collect();
    let missing = theirs
        .ids
        .into_iter()
        .filter(|id| is_letter_id(id) && !mine.contains(id))
        .take(FETCH_PER_PEER);
    for id in missing {
        let url = format!("http://{peer}/v1/createur/lettre?id={id}");
        if let Ok(letter) = get::<Letter>(client, &url, 4 * 1024 * 1024).await {
            if letter.id() == id {
                mail.add(&letter);
            }
        }
    }
    Ok(())
}

async fn get<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    max: usize,
) -> anyhow::Result<T> {
    let mut resp = client.get(url).send().await?.error_for_status()?;
    let mut raw = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        raw.extend_from_slice(&chunk);
        anyhow::ensure!(raw.len() <= max, "réponse trop lourde");
    }
    Ok(serde_json::from_slice(&raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lettre_invalide_refusee() {
        let mail = CreatorMail::in_memory();
        let letter = Letter {
            sealed: "00".repeat(100),
            at: now(),
            nonce: 0,
        };
        // Sans preuve de travail (presque sûrement), elle est refusée.
        if !letter.is_valid(now()) {
            assert!(!mail.add(&letter));
            assert!(mail.ids().is_empty());
        }
    }
}
