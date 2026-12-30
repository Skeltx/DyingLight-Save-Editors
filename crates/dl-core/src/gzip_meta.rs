//! Custom save labels embedded in the gzip header (FEXTRA subfield).
//!
//! All three supported games store saves as gzip streams. A label is written
//! as a private FEXTRA subfield with ID `DL`; the compressed payload and its
//! CRC/trailer stay byte-for-byte untouched. Standard gzip readers skip
//! unknown FEXTRA subfields.

use crate::SaveLabel;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::Path;

const SUBFIELD_ID: [u8; 2] = *b"DL";
const MAX_EMBED_BYTES: usize = 8192;
const MAX_HEADER_PREFIX: usize = 128 * 1024;

#[derive(Serialize, Deserialize)]
struct EmbeddedLabel {
    #[serde(default)]
    v: u8,
    #[serde(default)]
    n: String,
    #[serde(default)]
    t: Vec<String>,
    #[serde(default)]
    a: String,
    #[serde(default)]
    aid: String,
}

fn is_gzip(bytes: &[u8]) -> bool {
    bytes.len() >= 18 && bytes[0] == 0x1f && bytes[1] == 0x8b && bytes[2] == 0x08
}

/// Read a label embedded into a save's gzip header. Returns `None` if there is
/// no such subfield or it cannot be parsed.
pub fn read_meta(bytes: &[u8]) -> Option<SaveLabel> {
    if bytes.len() < 12 || !is_gzip(bytes) {
        return None;
    }
    let flags = bytes[3];
    if flags & 0x04 == 0 {
        return None;
    }
    let xlen = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;
    let start = 12usize;
    let end = start.checked_add(xlen)?;
    if bytes.len() < end {
        return None;
    }
    let extra = &bytes[start..end];
    let mut p = 0usize;
    while p + 4 <= extra.len() {
        let id = [extra[p], extra[p + 1]];
        let len = u16::from_le_bytes([extra[p + 2], extra[p + 3]]) as usize;
        p += 4;
        if p.checked_add(len)? > extra.len() {
            return None;
        }
        if id == SUBFIELD_ID {
            let parsed: EmbeddedLabel = serde_json::from_slice(&extra[p..p + len]).ok()?;
            if parsed.v != 0 && parsed.v != 1 {
                return None;
            }
            let label = SaveLabel {
                name: parsed.n,
                tags: parsed.t,
                author: parsed.a,
                author_id: parsed.aid,
            }
            .normalized();
            return if label.is_empty() { None } else { Some(label) };
        }
        p += len;
    }
    None
}

/// Read only the beginning of a save file and parse its embedded label.
pub fn read_meta_file(path: &Path) -> Option<SaveLabel> {
    let mut f = fs::File::open(path).ok()?;
    let mut buf = vec![0u8; MAX_HEADER_PREFIX];
    let mut len = 0usize;
    loop {
        match f.read(&mut buf[len..]) {
            Ok(0) => break,
            Ok(n) => {
                len += n;
                if len == buf.len() {
                    break;
                }
            }
            Err(_) => return None,
        }
    }
    buf.truncate(len);
    read_meta(&buf)
}

fn skip_cstring(bytes: &[u8], mut off: usize) -> Option<usize> {
    while off < bytes.len() {
        if bytes[off] == 0 {
            return Some(off + 1);
        }
        off += 1;
    }
    None
}

/// Return a copy of `bytes` whose gzip header carries `label` in a private
/// FEXTRA subfield. An empty label removes a previously embedded subfield.
/// The compressed payload and trailer are preserved exactly.
pub fn write_meta(bytes: &[u8], label: &SaveLabel) -> Result<Vec<u8>, String> {
    if !is_gzip(bytes) {
        return Err("Файл не является gzip-сейвом — метку нельзя вшить в заголовок.".into());
    }
    let flags = bytes[3];
    if flags & 0xE0 != 0 {
        return Err("Неподдерживаемые флаги gzip-заголовка сейва.".into());
    }
    if flags & 0x02 != 0 {
        return Err("Gzip-заголовок содержит FHCRC — вшивание метки не поддерживается.".into());
    }

    let label = label.normalized();
    let payload = if label.is_empty() {
        Vec::new()
    } else {
        let embedded = EmbeddedLabel {
            v: 1,
            n: label.name.clone(),
            t: label.tags.clone(),
            a: label.author.clone(),
            aid: label.author_id.clone(),
        };
        let data = serde_json::to_vec(&embedded).map_err(|e| format!("Не удалось сериализовать метку: {e}"))?;
        if data.len() > MAX_EMBED_BYTES {
            return Err("Метка слишком большая для вшивания в заголовок сейва.".into());
        }
        data
    };

    let mut off = 10usize;
    let mut old_extra: &[u8] = &[];
    if flags & 0x04 != 0 {
        if bytes.len() < 12 {
            return Err("Повреждён gzip-заголовок сейва.".into());
        }
        let xlen = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;
        let end = 12usize.checked_add(xlen).ok_or_else(|| "Повреждён gzip-заголовок сейва.".to_string())?;
        if bytes.len() < end {
            return Err("Повреждён gzip-заголовок сейва.".into());
        }
        old_extra = &bytes[12..end];
        off = end;
    }
    if flags & 0x08 != 0 {
        off = skip_cstring(bytes, off).ok_or_else(|| "Повреждён gzip-заголовок сейва.".to_string())?;
    }
    if flags & 0x10 != 0 {
        off = skip_cstring(bytes, off).ok_or_else(|| "Повреждён gzip-заголовок сейва.".to_string())?;
    }
    if off > bytes.len() {
        return Err("Повреждён gzip-заголовок сейва.".into());
    }

    // Keep all foreign FEXTRA subfields, replace ours.
    let mut kept: Vec<u8> = Vec::with_capacity(old_extra.len());
    let mut p = 0usize;
    while p + 4 <= old_extra.len() {
        let id = [old_extra[p], old_extra[p + 1]];
        let len = u16::from_le_bytes([old_extra[p + 2], old_extra[p + 3]]) as usize;
        let end = match p.checked_add(4).and_then(|v| v.checked_add(len)) {
            Some(e) if e <= old_extra.len() => e,
            _ => return Err("Повреждён gzip-заголовок сейва (FEXTRA).".into()),
        };
        if id != SUBFIELD_ID {
            kept.extend_from_slice(&old_extra[p..end]);
        }
        p = end;
    }

    let mut new_extra = kept;
    if !payload.is_empty() {
        if payload.len() > u16::MAX as usize - 4 {
            return Err("Метка слишком большая для gzip-заголовка.".into());
        }
        new_extra.extend_from_slice(&SUBFIELD_ID);
        new_extra.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        new_extra.extend_from_slice(&payload);
    }
    if new_extra.len() > u16::MAX as usize {
        return Err("Слишком большой блок FEXTRA в gzip-заголовке.".into());
    }

    let new_flags = if new_extra.is_empty() { flags & !0x04 } else { flags | 0x04 };
    let mut out = Vec::with_capacity(bytes.len() + new_extra.len() + 4);
    out.extend_from_slice(&bytes[0..3]);
    out.push(new_flags);
    out.extend_from_slice(&bytes[4..10]);
    if !new_extra.is_empty() {
        out.extend_from_slice(&(new_extra.len() as u16).to_le_bytes());
        out.extend_from_slice(&new_extra);
    }
    out.extend_from_slice(&bytes[off..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SaveLabel;

    fn fake_save(flags: u8, rest_after_header: &[u8]) -> Vec<u8> {
        let mut v = vec![0x1f, 0x8b, 0x08, flags, 0, 0, 0, 0, 0, 11];
        v.extend_from_slice(rest_after_header);
        v
    }

    #[test]
    fn embed_and_read_roundtrip() {
        let original = fake_save(0, b"payload-bytes-1234567890");
        let label = SaveLabel {
            name: "  Мой сейв  ".into(),
            tags: vec!["основной".into(), "тест".into(), "ОСНОВНОЙ".into()],
            author: " Skeltx ".into(),
            author_id: "steam:76561199490998992".into(),
        };
        let with_meta = write_meta(&original, &label).unwrap();
        assert_eq!(&with_meta[10..], &{
            let mut expected = Vec::new();
            let payload = serde_json::to_vec(&EmbeddedLabel {
                v: 1,
                n: "Мой сейв".into(),
                t: vec!["основной".into(), "тест".into()],
                a: "Skeltx".into(),
                aid: "steam:76561199490998992".into(),
            })
            .unwrap();
            let xlen = 4 + payload.len();
            expected.extend_from_slice(&(xlen as u16).to_le_bytes());
            expected.extend_from_slice(b"DL");
            expected.extend_from_slice(&(payload.len() as u16).to_le_bytes());
            expected.extend_from_slice(&payload);
            expected.extend_from_slice(b"payload-bytes-1234567890");
            expected
        });
        let parsed = read_meta(&with_meta).unwrap();
        assert_eq!(parsed.name, "Мой сейв");
        assert_eq!(parsed.tags, vec!["основной", "тест"]);
        assert_eq!(parsed.author, "Skeltx");
        assert_eq!(parsed.author_id, "steam:76561199490998992");
        // Labels embedded by older versions (without author fields) still read.
        let old = br#"{"v":1,"n":"Old","t":["tag"]}"#;
        let mut extra = Vec::new();
        extra.extend_from_slice(b"DL");
        extra.extend_from_slice(&(old.len() as u16).to_le_bytes());
        extra.extend_from_slice(old);
        let mut raw = vec![0x1f, 0x8b, 0x08, 0x04, 0, 0, 0, 0, 0, 11];
        raw.extend_from_slice(&(extra.len() as u16).to_le_bytes());
        raw.extend_from_slice(&extra);
        raw.extend_from_slice(b"12345678");
        let parsed_old = read_meta(&raw).unwrap();
        assert_eq!(parsed_old.name, "Old");
        assert!(parsed_old.author.is_empty() && parsed_old.author_id.is_empty());
    }

    #[test]
    fn remove_clears_flags_and_keeps_other_fields() {
        // Foreign FEXTRA subfield + our subfield + FNAME + payload.
        let mut foreign = Vec::new();
        foreign.extend_from_slice(b"XX");
        foreign.extend_from_slice(&2u16.to_le_bytes());
        foreign.extend_from_slice(b"ab");
        let mut base = vec![0x1f, 0x8b, 0x08, 0x04, 0, 0, 0, 0, 0, 11];
        base.extend_from_slice(&(foreign.len() as u16).to_le_bytes());
        base.extend_from_slice(&foreign);
        base.extend_from_slice(b"tail-bytes-0123456789");
        let with_meta = write_meta(&base, &SaveLabel { name: "x".into(), ..Default::default() }).unwrap();
        let cleared = write_meta(&with_meta, &SaveLabel::default()).unwrap();
        assert_eq!(cleared, base);
        assert!(read_meta(&cleared).is_none());
    }

    #[test]
    fn rejects_non_gzip() {
        assert!(write_meta(b"not a save", &SaveLabel { name: "x".into(), ..Default::default() }).is_err());
        assert!(read_meta(b"not a save").is_none());
    }
}
