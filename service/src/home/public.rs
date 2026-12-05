//! Les demandes sur le serveur public de fiches : chaque service sert ses
//! demandes et celles qu'il a reçues (`GET /v1/demandes`), et relève celles
//! de chaque pair avec ses fiches (voir `peers`).

use std::net::SocketAddrV4;
use std::sync::{Arc, OnceLock};

use tiny_http::{Header, Request, Response};
use veldra_core::wish::Wish;

use super::Home;

const PATH: &str = "/v1/demandes";
/// Taille maximale d'une liste reçue (affiches comprises).
const MAX_BYTES: usize = 16 * 1024 * 1024;

static HOME: OnceLock<Arc<Home>> = OnceLock::new();

pub(super) fn set(home: Arc<Home>) {
    let _ = HOME.set(home);
}

/// Répond à `GET /v1/demandes` ; rend la requête si ce n'est pas elle.
pub fn handle(request: Request, enabled: bool) -> Option<Request> {
    if request.url() != PATH || !enabled {
        return Some(request);
    }
    let list = HOME.get().map(|h| h.wishes.public()).unwrap_or_default();
    let body = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    let json = Header::from_bytes("Content-Type", "application/json").expect("en-tête valide");
    let _ = request.respond(Response::from_string(body).with_header(json));
    None
}

/// Relève les demandes d'un pair (une version plus ancienne répond 404).
pub async fn pull(client: &reqwest::Client, peer: SocketAddrV4) {
    let Some(home) = HOME.get() else {
        return;
    };
    let Ok(mut resp) = client
        .get(format!("http://{peer}{PATH}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
    else {
        return;
    };
    let mut raw = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        raw.extend_from_slice(&chunk);
        if raw.len() > MAX_BYTES {
            return;
        }
    }
    if let Ok(list) = serde_json::from_slice::<Vec<Wish>>(&raw) {
        home.wishes.receive(list);
    }
}
