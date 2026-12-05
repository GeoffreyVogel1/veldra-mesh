//! Lecture et écriture bencode minimales, pour réécrire un .torrent
//! (retirer le tracker et le mode privé).

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<Value>),
    Dict(BTreeMap<Vec<u8>, Value>),
}

/// Profondeur maximale acceptée (un .torrent en a 4 ou 5).
const MAX_DEPTH: usize = 32;

pub fn decode(data: &[u8]) -> anyhow::Result<Value> {
    let mut pos = 0;
    let value = parse(data, &mut pos, 0)?;
    anyhow::ensure!(pos == data.len(), "données en trop après le .torrent");
    Ok(value)
}

fn parse(data: &[u8], pos: &mut usize, depth: usize) -> anyhow::Result<Value> {
    anyhow::ensure!(depth < MAX_DEPTH, ".torrent trop imbriqué");
    let bad = || anyhow::anyhow!(".torrent illisible");
    match *data.get(*pos).ok_or_else(bad)? {
        b'i' => {
            let end = find(data, *pos, b'e').ok_or_else(bad)?;
            let n = std::str::from_utf8(&data[*pos + 1..end])?.parse()?;
            *pos = end + 1;
            Ok(Value::Int(n))
        }
        b'l' => {
            *pos += 1;
            let mut list = Vec::new();
            while *data.get(*pos).ok_or_else(bad)? != b'e' {
                list.push(parse(data, pos, depth + 1)?);
            }
            *pos += 1;
            Ok(Value::List(list))
        }
        b'd' => {
            *pos += 1;
            let mut dict = BTreeMap::new();
            while *data.get(*pos).ok_or_else(bad)? != b'e' {
                let Value::Bytes(key) = parse(data, pos, depth + 1)? else {
                    return Err(bad());
                };
                dict.insert(key, parse(data, pos, depth + 1)?);
            }
            *pos += 1;
            Ok(Value::Dict(dict))
        }
        b'0'..=b'9' => {
            let colon = find(data, *pos, b':').ok_or_else(bad)?;
            let len: usize = std::str::from_utf8(&data[*pos..colon])?.parse()?;
            let start = colon + 1;
            let end = start
                .checked_add(len)
                .filter(|e| *e <= data.len())
                .ok_or_else(bad)?;
            *pos = end;
            Ok(Value::Bytes(data[start..end].to_vec()))
        }
        _ => Err(bad()),
    }
}

fn find(data: &[u8], from: usize, byte: u8) -> Option<usize> {
    data[from..]
        .iter()
        .position(|b| *b == byte)
        .map(|i| from + i)
}

pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(value, &mut out);
    out
}

fn write(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Int(n) => out.extend_from_slice(format!("i{n}e").as_bytes()),
        Value::Bytes(b) => {
            out.extend_from_slice(format!("{}:", b.len()).as_bytes());
            out.extend_from_slice(b);
        }
        Value::List(list) => {
            out.push(b'l');
            list.iter().for_each(|v| write(v, out));
            out.push(b'e');
        }
        Value::Dict(dict) => {
            out.push(b'd');
            for (k, v) in dict {
                write(&Value::Bytes(k.clone()), out);
                write(v, out);
            }
            out.push(b'e');
        }
    }
}

/// Copie publique d'un .torrent : sans tracker (l'adresse contient souvent
/// une clé personnelle) ni drapeau « privé ». Les empreintes des morceaux
/// restent les mêmes ; seule l'empreinte du torrent change si le drapeau
/// était présent.
pub fn make_public(torrent: &[u8]) -> anyhow::Result<Vec<u8>> {
    let Value::Dict(mut root) = decode(torrent)? else {
        anyhow::bail!(".torrent illisible");
    };
    for key in ["announce", "announce-list", "url-list", "httpseeds"] {
        root.remove(key.as_bytes());
    }
    // Le tracker privé ajoute parfois sa marque dans « info » ; elle ne
    // sert qu'à lui, on la retire aussi.
    match root.get_mut(b"info".as_slice()) {
        Some(Value::Dict(info)) => {
            info.remove(b"private".as_slice());
            info.remove(b"source".as_slice());
        }
        _ => anyhow::bail!(".torrent sans partie « info »"),
    }
    Ok(encode(&Value::Dict(root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let raw =
            b"d8:announce14:http://t/a/key4:infod6:lengthi7e4:name1:x7:privatei1e6:source3:TRKee";
        assert_eq!(encode(&decode(raw).unwrap()), raw);
        let public = make_public(raw).unwrap();
        assert_eq!(public, b"d4:infod6:lengthi7e4:name1:xee");
        assert!(decode(b"d3:abc").is_err());
        assert!(decode(b"5:ab").is_err());
    }
}
