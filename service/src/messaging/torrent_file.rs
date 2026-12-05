//! Aperçu d'un .torrent reçu en pièce jointe : nom, taille, nombre de
//! fichiers et lien magnet, pour l'afficher et le télécharger d'un clic.
//! Le moteur part du lien magnet (torrent public, comme partout dans Veldra).

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::{json, Value};
use veldra_core::attachment::MAX_TORRENT;

use crate::import::{magnet, total_length};

pub fn describe(data: &str) -> Result<Value, &'static str> {
    const UNREADABLE: &str = "Ce fichier .torrent est illisible.";
    let raw = B64.decode(data).map_err(|_| UNREADABLE)?;
    if raw.len() > MAX_TORRENT {
        return Err("Fichier .torrent trop lourd.");
    }
    let meta = librqbit::torrent_from_bytes(&raw).map_err(|_| UNREADABLE)?;
    let hash = meta.info_hash.as_string();
    let name = meta
        .info
        .data
        .name
        .as_ref()
        .map(|n| String::from_utf8_lossy(n.as_ref()).into_owned())
        .unwrap_or_else(|| hash.clone());
    let trackers: Vec<String> = meta
        .iter_announce()
        .filter_map(|t| std::str::from_utf8(t.as_ref()).ok().map(str::to_owned))
        .take(20)
        .collect();
    let files = meta.info.data.files.as_ref().map_or(1, Vec::len);
    Ok(json!({
        "hash": hash,
        "name": name,
        "size": total_length(&meta.info.data),
        "files": files,
        "magnet": magnet(&hash, &name, &trackers, None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_un_torrent() {
        // Torrent minimal : un fichier « a.txt » de 3 octets.
        let raw = b"d8:announce20:udp://exemple.org:804:infod6:lengthi3e4:name5:a.txt12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee";
        let v = describe(&B64.encode(raw)).unwrap();
        assert_eq!(v["name"], "a.txt");
        assert_eq!(v["size"], 3);
        assert!(v["magnet"]
            .as_str()
            .unwrap()
            .starts_with("magnet:?xt=urn:btih:"));
        assert!(describe(&B64.encode(b"pas un torrent")).is_err());
    }
}
