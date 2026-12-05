//! Routes `/v1/seedbox` de l'API locale.
//!
//! - `GET /v1/seedbox` : réglage enregistré (sans mot de passe).
//! - `PUT /v1/seedbox` : enregistre `{kind, url, username, password?}` puis teste.
//! - `DELETE /v1/seedbox` : oublie la seedbox et son mot de passe.
//! - `GET /v1/seedbox/etat` : torrents, débits, ratio, place libre.
//! - `POST /v1/seedbox/envoyer` : `{magnet}` ajouté sur la seedbox.

use serde::Deserialize;
use serde_json::json;
use tiny_http::{Method, Request};

use super::{Answer, Ask, Config, Kind};
use crate::api::{body, Reply};

#[derive(Deserialize)]
struct Save {
    kind: Kind,
    url: String,
    #[serde(default)]
    username: String,
    /// Absent ou vide : on garde le mot de passe déjà enregistré.
    #[serde(default)]
    password: Option<String>,
}

#[derive(Deserialize)]
struct Send {
    magnet: String,
}

pub fn route(rt: &tokio::runtime::Handle, request: &mut Request, path: &[&str]) -> Reply {
    let bad = |e: String| (400, e);
    match (request.method().clone(), path) {
        (Method::Get, [""]) => Ok(config_json()),
        (Method::Put, [""]) => {
            let save: Save = body(request)?;
            let config = Config {
                kind: save.kind,
                url: super::clean_url(&save.url).map_err(bad)?,
                username: save.username.trim().chars().take(200).collect(),
            };
            let password = save.password.filter(|p| !p.is_empty());
            if password.as_ref().is_some_and(|p| p.len() > 1024) {
                return Err((400, "Mot de passe trop long.".into()));
            }
            super::save(&config, password.as_deref()).map_err(bad)?;
            Ok(config_json())
        }
        (Method::Delete, [""]) => {
            super::forget().map_err(bad)?;
            Ok(json!({ "configured": false }))
        }
        (Method::Get, ["etat"]) => match super::run(rt, Ask::Status).map_err(|e| (502, e))? {
            Answer::Status(st) => serde_json::to_value(st).map_err(|e| (500, e.to_string())),
            Answer::Added => Ok(json!({})),
        },
        (Method::Post, ["envoyer"]) => {
            let send: Send = body(request)?;
            super::check_magnet(send.magnet.trim()).map_err(bad)?;
            super::run(rt, Ask::Add(send.magnet.trim())).map_err(|e| (502, e))?;
            Ok(json!({ "sent": true }))
        }
        _ => Err((404, "Route inconnue.".into())),
    }
}

fn config_json() -> serde_json::Value {
    match super::load() {
        Some(c) => json!({
            "configured": true,
            "kind": c.kind,
            "url": c.url,
            "username": c.username,
            "has_password": super::has_password(),
        }),
        None => json!({ "configured": false }),
    }
}
