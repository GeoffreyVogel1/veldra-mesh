//! Envoi sur la télé : relais vers le service (recherche des télés du
//! réseau local, envoi d'une vidéo, commandes de lecture).

use std::time::Duration;

use serde_json::{json, Value};

use crate::commands::CommandResult;
use crate::proxy::{service, service_timeout};

/// La recherche écoute les réponses des télés pendant quelques secondes.
const SEARCH_TIMEOUT: Duration = Duration::from_secs(20);
/// Allumer une télé en veille puis attendre son lecteur.
const SEND_TIMEOUT: Duration = Duration::from_secs(90);

fn check_hash(id: &str) -> CommandResult<()> {
    (id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(())
        .ok_or_else(|| "Téléchargement introuvable.".to_owned())
}

#[tauri::command]
pub async fn tv_list() -> CommandResult<Value> {
    service("GET", "/v1/tele".into(), None).await
}

#[tauri::command]
pub async fn tv_search() -> CommandResult<Value> {
    service_timeout("POST", "/v1/tele/chercher".into(), None, SEARCH_TIMEOUT).await
}

#[tauri::command]
pub async fn tv_send(
    tv: String,
    torrent: String,
    index: usize,
    compat: Option<String>,
) -> CommandResult<Value> {
    check_hash(&torrent)?;
    let body = json!({ "tv": tv, "torrent": torrent, "index": index, "compat": compat });
    service_timeout("POST", "/v1/tele/envoyer".into(), Some(body), SEND_TIMEOUT).await
}

#[tauri::command]
pub async fn tv_control(tv: String, action: String) -> CommandResult<Value> {
    if !["lecture", "pause", "stop"].contains(&action.as_str()) {
        return Err("Commande inconnue.".into());
    }
    let body = json!({ "tv": tv, "action": action });
    service("POST", "/v1/tele/commande".into(), Some(body)).await
}
