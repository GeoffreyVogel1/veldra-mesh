//! Essais de bout en bout : publication chez A, relevé et installation
//! chez B par le serveur public, mise à jour automatique, désinstallation.

use std::net::SocketAddrV4;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{json, Value};
use veldra_core::settings::Settings;
use veldra_core::Identity;

use super::Boutique;
use crate::peers::PeerList;

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10];

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn png(n: u8) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend([n; 100]);
    v
}

fn boutique(rt: &tokio::runtime::Runtime, peers: PeerList) -> Arc<Boutique> {
    Boutique::new(
        tempfile::tempdir().unwrap().keep(),
        Identity::generate(),
        peers,
        Arc::new(RwLock::new(Settings::default())),
        None,
        rt.handle().clone(),
    )
}

fn publish(b: &Arc<Boutique>, payload: Value) -> Result<veldra_core::boutique::Item, String> {
    b.publish(serde_json::from_value(payload).unwrap())
}

fn image(id: Option<&str>, bytes: &[u8]) -> Value {
    json!({
        "id": id, "form": "image", "name": "Aurore", "description": "Ciel du nord",
        "tags": ["ciel"], "mime": "image/png", "preview_b64": b64(JPEG),
        "package_b64": b64(bytes), "publisher_name": "alice",
    })
}

/// Serveur public de A, comme celui des pairs.
fn serve(a: Arc<Boutique>) -> SocketAddrV4 {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = match server.server_addr() {
        tiny_http::ListenAddr::IP(std::net::SocketAddr::V4(v4)) => v4,
        _ => unreachable!(),
    };
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            if let Some(r) = super::public::handle(&a, request, true) {
                let _ = r.respond(tiny_http::Response::empty(404));
            }
        }
    });
    addr
}

fn state(b: &Boutique) -> (String, Option<u64>) {
    let list = b.list(None, "");
    (
        list[0]["etat"].as_str().unwrap_or_default().to_owned(),
        list[0]["installed_version"].as_u64(),
    )
}

fn wait_for(b: &Boutique, etat: &str) {
    let start = Instant::now();
    while state(b).0 != etat {
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", state(b));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn publication_releve_installation_et_mise_a_jour() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let a = boutique(&rt, PeerList::default());
    let v1 = publish(&a, image(None, &png(1))).unwrap();
    let id = v1.body.id.clone();
    assert!(v1.verify());
    // L'auteur a son fond installé, servi avec son type.
    assert_eq!(a.file(&id).unwrap(), ("image/png".to_owned(), png(1)));

    let addr = serve(a.clone());
    let b = boutique(&rt, Arc::new(RwLock::new(vec![addr])));
    let client = reqwest::Client::new();
    rt.block_on(b.pull_peer(&client, addr));
    assert_eq!(state(&b).0, "absent");
    assert!(b
        .list(Some(veldra_core::boutique::Form::Video), "")
        .is_empty());
    assert_eq!(b.list(None, "NORD").len(), 1);
    assert!(b.list(None, "plage").is_empty());
    assert!(b.list(None, "")[0].get("preview_hex").is_none());
    assert!(b.file(&id).is_none());

    b.install(&id).unwrap();
    wait_for(&b, "installe");
    assert_eq!(b.file(&id).unwrap().1, png(1));
    assert_eq!(b.installed().len(), 1);

    // Personne d'autre ne peut publier sous cet identifiant.
    assert!(publish(&b, image(Some(&id), &png(9))).is_err());

    // Nouvelle version : relevée, puis installée toute seule (mode auto).
    let v2 = publish(&a, image(Some(&id), &png(2))).unwrap();
    assert_eq!(v2.body.version, 2);
    rt.block_on(b.pull_peer(&client, addr));
    assert_eq!(state(&b), ("maj".to_owned(), Some(1)));
    b.after_pull();
    wait_for(&b, "installe");
    assert_eq!(state(&b).1, Some(2));
    assert_eq!(b.file(&id).unwrap().1, png(2));
    // L'ancien paquet n'est plus gardé.
    assert!(!b.has_package(&v1.body.package_sha256));

    b.hide(&id, true).unwrap();
    assert_eq!(b.list(None, "")[0]["hidden"], true);
    b.uninstall(&id).unwrap();
    assert!(b.file(&id).is_none());
    assert!(b.installed().is_empty());
    assert!(!b.has_package(&v2.body.package_sha256));
    // Chez l'auteur, le paquet reste après la désinstallation.
    a.uninstall(&id).unwrap();
    assert!(a.file(&id).is_some());
}

#[test]
fn paquets_refuses_et_scene() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let a = boutique(&rt, PeerList::default());
    let mut svg = image(None, b"<svg onload=alert(1)/>");
    assert!(publish(&a, svg.clone()).is_err());
    svg["mime"] = json!("image/svg+xml");
    assert!(publish(&a, svg).is_err());
    let scene = br##"{"scene":"flux","colors":["#000000","#ffffff","#123456","#abcdef","#a0b1c2"],"speed":1}"##;
    let item = publish(
        &a,
        json!({
            "form": "scene", "name": "Flux", "mime": "application/json",
            "preview_b64": b64(JPEG), "package_b64": b64(scene),
        }),
    )
    .unwrap();
    assert_eq!(item.body.publisher_name, "Anonyme");
    let installed = a.installed();
    assert_eq!(
        installed[0]["scene_json"],
        String::from_utf8_lossy(scene).as_ref()
    );
    // Un logiciel sans moteur torrent ne peut pas être publié ici.
    let soft = json!({
        "form": "logiciel", "name": "Outil", "preview_b64": b64(JPEG),
        "path": std::env::temp_dir(), "platforms": ["linux"],
        "screenshots_b64": [b64(&png(3))],
    });
    assert!(publish(&a, soft).is_err());
    assert_eq!(
        a.list(Some(veldra_core::boutique::Form::Logiciel), "")
            .len(),
        0
    );
}

fn plugin_zip(version: &str, permissions: &str) -> Vec<u8> {
    let manifest = format!(
        r#"{{"format":1,"name":"Compteur","version":"{version}","permissions":[{permissions}]}}"#
    );
    veldra_core::boutique::zip::write(
        &[
            ("manifest.json", manifest.as_bytes()),
            (
                "index.html",
                b"<!doctype html><script src=\"js/app.js\"></script>",
            ),
            ("js/app.js", version.as_bytes()),
        ],
        true,
    )
}

fn plugin(id: Option<&str>, zip: &[u8]) -> Value {
    json!({
        "id": id, "form": "plugin", "name": "Compteur", "mime": "application/zip",
        "preview_b64": b64(JPEG), "package_b64": b64(zip),
    })
}

fn plugin_state(b: &Boutique) -> (String, Option<u64>) {
    let list = b.list(Some(veldra_core::boutique::Form::Plugin), "");
    (
        list[0]["etat"].as_str().unwrap_or_default().to_owned(),
        list[0]["installed_version"].as_u64(),
    )
}

fn wait_plugin(b: &Boutique, etat: &str) {
    let start = Instant::now();
    while plugin_state(b).0 != etat {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            plugin_state(b)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn plugins_publies_installes_et_servis() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let a = boutique(&rt, PeerList::default());
    let v1 = publish(&a, plugin(None, &plugin_zip("1.0.0", r#""storage""#))).unwrap();
    let id = v1.body.id.clone();
    assert_eq!(v1.body.software_version, "1.0.0");
    assert_eq!(v1.body.permissions, vec!["storage".to_owned()]);
    // Un plugin n'est ni un fond ni un logiciel.
    assert!(a.list(None, "").is_empty());
    assert!(a.installed().is_empty());
    assert_eq!(a.plugins().len(), 1);
    // Un fond ne devient pas un plugin.
    assert!(publish(&a, image(Some(&id), &png(1))).is_err());
    // Une archive sans manifeste est refusée.
    let bare = veldra_core::boutique::zip::write(&[("index.html", b"x")], false);
    assert!(publish(&a, plugin(None, &bare)).is_err());

    let addr = serve(a.clone());
    let b = boutique(&rt, Arc::new(RwLock::new(vec![addr])));
    let client = reqwest::Client::new();
    rt.block_on(b.pull_peer(&client, addr));
    assert_eq!(plugin_state(&b).0, "absent");
    assert!(b.plugin_file(&id, "index.html").is_none());
    b.install(&id).unwrap();
    wait_plugin(&b, "installe");
    let list = b.plugins();
    assert_eq!(list[0]["name"], "Compteur");
    assert_eq!(list[0]["test"], false);
    let (mime, js) = b.plugin_file(&id, "js/app.js").unwrap();
    assert!(mime.starts_with("text/javascript"));
    assert_eq!(js, b"1.0.0");
    assert!(b.plugin_file(&id, "../articles.json").is_none());
    assert!(b.plugin_file(&id, "manifest.json").is_some());

    // Même permissions : mise à jour automatique.
    publish(&a, plugin(Some(&id), &plugin_zip("1.1.0", r#""storage""#))).unwrap();
    rt.block_on(b.pull_peer(&client, addr));
    b.after_pull();
    wait_plugin(&b, "installe");
    assert_eq!(b.plugin_file(&id, "js/app.js").unwrap().1, b"1.1.0");
    // Une permission de plus : la mise à jour attend l'utilisateur.
    publish(
        &a,
        plugin(Some(&id), &plugin_zip("2.0.0", r#""storage","internet""#)),
    )
    .unwrap();
    rt.block_on(b.pull_peer(&client, addr));
    b.after_pull();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(plugin_state(&b), ("maj".to_owned(), Some(2)));
    assert_eq!(b.plugin_file(&id, "js/app.js").unwrap().1, b"1.1.0");
    b.install(&id).unwrap();
    wait_plugin(&b, "installe");
    assert_eq!(
        b.plugins()[0]["permissions"],
        json!(["storage", "internet"])
    );

    b.uninstall(&id).unwrap();
    assert!(b.plugins().is_empty());
    assert!(b.plugin_file(&id, "index.html").is_none());
}

#[test]
fn plugin_a_l_essai() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let a = boutique(&rt, PeerList::default());
    assert!(a.load_test(b"pas un zip").is_err());
    let view = a.load_test(&plugin_zip("0.1.0", "")).unwrap();
    assert_eq!(view["test"], true);
    let id = super::plugins::TEST_ID;
    assert_eq!(a.plugins().len(), 1);
    assert_eq!(a.plugin_file(id, "js/app.js").unwrap().1, b"0.1.0");
    // Rien n'est publié.
    assert!(a
        .list(Some(veldra_core::boutique::Form::Plugin), "")
        .is_empty());
    a.remove_test();
    assert!(a.plugins().is_empty());
}
