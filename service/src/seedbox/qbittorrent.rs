//! qBittorrent WebUI (API v2) : connexion par cookie `SID`.

use std::collections::HashMap;

use reqwest::header::{COOKIE, SET_COOKIE};
use reqwest::StatusCode;
use serde::Deserialize;

use super::{
    bad_login, net_error, ratio, session, set_session, Answer, Ask, Login, Status, Torrent,
};

#[derive(Deserialize, Default)]
struct MainData {
    #[serde(default)]
    torrents: HashMap<String, Item>,
    #[serde(default)]
    server_state: Server,
}

#[derive(Deserialize, Default)]
struct Server {
    #[serde(default)]
    dl_info_speed: u64,
    #[serde(default)]
    up_info_speed: u64,
    free_space_on_disk: Option<u64>,
    #[serde(default)]
    alltime_dl: u64,
    #[serde(default)]
    alltime_ul: u64,
}

#[derive(Deserialize, Default)]
struct Item {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: i64,
    #[serde(default)]
    progress: f64,
    #[serde(default)]
    dlspeed: u64,
    #[serde(default)]
    upspeed: u64,
    #[serde(default)]
    ratio: f64,
    #[serde(default)]
    state: String,
}

pub(super) async fn run(login: &Login<'_>, ask: Ask<'_>) -> Result<Answer, String> {
    for attempt in 0..2 {
        let cookie = match session() {
            Some(c) if attempt == 0 => c,
            _ => connect(login).await?,
        };
        let sent = match &ask {
            Ask::Status => login.client.get(login.url("api/v2/sync/maindata")?),
            Ask::Add(magnet) => login
                .client
                .post(login.url("api/v2/torrents/add")?)
                .form(&[("urls", *magnet)]),
        }
        .header(COOKIE, &cookie)
        .send()
        .await
        .map_err(net_error)?;
        if matches!(
            sent.status(),
            StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED
        ) {
            set_session(None);
            continue;
        }
        if !sent.status().is_success() {
            return Err(format!("La seedbox a répondu {}.", sent.status()));
        }
        return match ask {
            Ask::Add(_) => Ok(Answer::Added),
            Ask::Status => {
                let data: MainData = sent.json().await.map_err(net_error)?;
                Ok(Answer::Status(status(data)))
            }
        };
    }
    Err(bad_login())
}

async fn connect(login: &Login<'_>) -> Result<String, String> {
    let reply = login
        .client
        .post(login.url("api/v2/auth/login")?)
        .form(&[("username", login.user), ("password", login.password)])
        .send()
        .await
        .map_err(net_error)?;
    let cookie = reply
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|v| {
            v.split(';')
                .next()
                .filter(|c| c.trim_start().starts_with("SID="))
        })
        .map(|c| c.trim().to_owned());
    let text = reply.text().await.unwrap_or_default();
    match cookie {
        Some(c) if text.trim().starts_with("Ok") => {
            set_session(Some(c.clone()));
            Ok(c)
        }
        _ => Err(bad_login()),
    }
}

fn status(data: MainData) -> Status {
    let s = data.server_state;
    let mut torrents: Vec<Torrent> = data
        .torrents
        .into_iter()
        .map(|(hash, t)| Torrent {
            hash,
            name: t.name,
            size: t.size.max(0) as u64,
            progress: t.progress.clamp(0.0, 1.0),
            down_bps: t.dlspeed,
            up_bps: t.upspeed,
            ratio: t.ratio.max(0.0),
            state: state(&t.state),
        })
        .collect();
    torrents.sort_by_key(|a| a.name.to_lowercase());
    Status {
        down_bps: s.dl_info_speed,
        up_bps: s.up_info_speed,
        free_bytes: s.free_space_on_disk,
        uploaded: s.alltime_ul,
        downloaded: s.alltime_dl,
        ratio: ratio(s.alltime_ul, s.alltime_dl),
        torrents,
    }
}

fn state(raw: &str) -> &'static str {
    match raw {
        "error" | "missingFiles" => "erreur",
        "uploading" | "stalledUP" | "forcedUP" => "partage",
        "pausedUP" | "pausedDL" | "stoppedUP" | "stoppedDL" => "pause",
        "checkingUP" | "checkingDL" | "checkingResumeData" | "moving" => "verification",
        "queuedUP" | "queuedDL" | "allocating" => "attente",
        _ => "telechargement",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maindata_is_read() {
        let raw = r#"{"rid":1,"server_state":{"dl_info_speed":10,"up_info_speed":20,"free_space_on_disk":500,"alltime_dl":100,"alltime_ul":250},
            "torrents":{"abc":{"name":"Film","size":1000,"progress":0.5,"dlspeed":3,"upspeed":4,"ratio":1.2,"state":"stalledUP"}}}"#;
        let st = status(serde_json::from_str(raw).unwrap());
        assert_eq!(st.free_bytes, Some(500));
        assert_eq!(st.ratio, Some(2.5));
        assert_eq!(st.torrents[0].state, "partage");
        assert_eq!(st.torrents[0].hash, "abc");
    }
}
