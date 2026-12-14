use regex::Regex;
use std::{collections::BTreeMap, path::Path, sync::LazyLock};
type Table = BTreeMap<String, Vec<String>>;
fn table(data: &[u8]) -> Result<Table, &'static str> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{[^}]*\}|<[^>]*>|%(?:\d+\$)?[.\d]*[sdifuxX]").unwrap());
    let text = if data.starts_with(&[255, 254]) || data.starts_with(&[254, 255]) {
        if data.len() % 2 != 0 {
            return Err("Invalid UTF-16");
        }
        let words = data[2..]
            .chunks_exact(2)
            .map(|p| {
                if data[0] == 255 {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect::<Vec<_>>();
        String::from_utf16(&words).map_err(|_| "Invalid UTF-16")?
    } else {
        String::from_utf8(data.to_vec()).map_err(|_| "Invalid UTF-8")?
    };
    let mut rows = Table::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with([';', '#']) || t.starts_with("//") {
            continue;
        }
        let (k, v) = line.split_once('\t').ok_or("Invalid translation")?;
        if k.trim().is_empty() || v.trim().is_empty() || line.contains(['\0', '\u{fffd}']) {
            return Err("Invalid row");
        }
        let mut tokens = TOKEN
            .find_iter(v)
            .map(|m| m.as_str().to_owned())
            .collect::<Vec<_>>();
        tokens.sort();
        if rows.insert(k.into(), tokens).is_some() {
            return Err("Duplicate key");
        }
    }
    if rows.is_empty() {
        return Err("Empty table");
    }
    Ok(rows)
}
pub fn validate(path: &Path, data: &[u8], reference: Option<&[u8]>) -> Result<(), &'static str> {
    let ext = path
        .extension()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    match ext.as_str() {
        "json" => {
            serde_json::from_slice::<serde_json::Value>(
                data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data),
            )
            .map_err(|_| "Invalid JSON")?;
        }
        "xml" => {
            roxmltree::Document::parse(
                std::str::from_utf8(data).map_err(|_| "Invalid XML encoding")?,
            )
            .map_err(|_| "Invalid XML or DTD")?;
        }
        "psc" => {
            static COMMENTS: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?s);/.*?/;").unwrap());
            static NAME: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?im)^\s*scriptname\s+([^\s;]+)").unwrap());
            let text = String::from_utf8_lossy(data);
            let stripped = COMMENTS.replace_all(text.trim_start_matches('\u{feff}'), "");
            let name = NAME.captures(&stripped).ok_or("Missing Scriptname")?;
            if name[1].rsplit(':').next().unwrap().to_lowercase()
                != path.file_stem().unwrap().to_string_lossy().to_lowercase()
            {
                return Err("Scriptname mismatch");
            }
        }
        "esp" | "esm" | "esl" => {
            if data.len() < 24 || !data.starts_with(b"TES4") {
                return Err("Invalid TES4 header");
            }
        }
        "txt" => {
            let dst = table(data)?;
            if let Some(src) = reference {
                for (k, v) in table(src)? {
                    if dst.get(&k) != Some(&v) {
                        return Err("Missing key or placeholder mismatch");
                    }
                }
            }
        }
        "dll" => {
            if data.len() < 64 || !data.starts_with(b"MZ") {
                return Err("Invalid DLL");
            }
            let i = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
            if i < 64
                || i + 24 > data.len()
                || &data[i..i + 4] != b"PE\0\0"
                || data[i + 23] & 32 == 0
            {
                return Err("Invalid PE header");
            }
        }
        "swf" => {
            if data.len() < 12 || data[3] == 0 {
                return Err("Invalid SWF");
            }
            let n = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
            if n < 13 {
                return Err("Invalid SWF length");
            }
            match &data[..3] {
                b"FWS" if n == data.len() => (),
                b"ZWS" => (),
                b"CWS" if n <= 32 * 1024 * 1024 => {
                    let mut out = Vec::with_capacity(n - 7);
                    let mut z = flate2::Decompress::new(true);
                    if z.decompress_vec(&data[8..], &mut out, flate2::FlushDecompress::Finish)
                        .ok()
                        != Some(flate2::Status::StreamEnd)
                        || out.len() != n - 8
                    {
                        return Err("Corrupt SWF");
                    }
                }
                _ => return Err("Invalid or oversized SWF"),
            }
        }
        _ => return Err("Unsupported file"),
    }
    Ok(())
}
#[test]
fn mod_formats() {
    for (p, d) in [
        ("About.xml", "<ModMetaData/>"),
        ("Example.psc", "Scriptname Example extends Quest"),
        ("a.esp", "TES400000000000000000000"),
        ("a.json", "{}"),
    ] {
        assert!(validate(Path::new(p), d.as_bytes(), None).is_ok());
        assert!(validate(Path::new(p), b"bad", None).is_err());
    }
    assert!(validate(Path::new("x.txt"), b"a\tHello %s", Some(b"a\tHi %d")).is_err());
    assert!(table(b"x\tone\nx\ttwo").is_err());
    assert!(validate(Path::new("a.xml"), b"<!DOCTYPE x><x/>", None).is_err());
}
#[test]
fn compressed_movie() {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(b"123456789012").unwrap();
    let mut bytes = b"CWS\x0f\x14\0\0\0".to_vec();
    bytes.extend(z.finish().unwrap());
    assert!(validate(Path::new("a.swf"), &bytes, None).is_ok());
    bytes.pop();
    assert!(validate(Path::new("a.swf"), &bytes, None).is_err());
    assert!(validate(Path::new("a.dll"), b"MZ", None).is_err());
}
