use crate::{Result, formats};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
};
const MAX: u64 = 8 * 1024 * 1024;
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
#[cfg(windows)]
pub fn local(p: &Path) -> Result<()> {
    if !p.is_absolute()
        || p.parent().is_none()
        || !matches!(p.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)))
        || p.to_string_lossy()[2..].contains(':')
    {
        return Err("Expected local path".into());
    }
    for a in p.ancestors() {
        if a.symlink_metadata()?.file_attributes() & 1024 != 0 {
            return Err("Linked path".into());
        }
    }
    Ok(())
}
#[cfg(unix)]
pub fn local(p: &Path) -> Result<()> {
    if !p.is_absolute() || p.parent().is_none() || p.canonicalize()? != p {
        return Err("Invalid root".into());
    }
    Ok(())
}
#[cfg(unix)]
pub fn open(p: &Path) -> Result<File> {
    use std::os::unix::fs::MetadataExt;
    local(p)?;
    let f = File::open(p)?;
    if !f.metadata()?.is_file() || f.metadata()?.nlink() != 1 {
        return Err("Linked file".into());
    }
    Ok(f)
}
#[cfg(windows)]
pub fn open(p: &Path) -> Result<File> {
    local(p)?;
    single(File::open(p)?)
}
#[cfg(windows)]
pub fn single(f: File) -> Result<File> {
    if !f.metadata()?.is_file() {
        return Err("Expected file".into());
    }
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return Err("Linked file".into());
    }
    Ok(f)
}
pub fn log_path(p: &Path) -> bool {
    matches!(ext(p).as_str(), "txt" | "out" | "log")
}
pub fn log(p: &Path, limit: usize) -> Result<String> {
    if !log_path(p) {
        return Err("Expected text log".into());
    }
    summarize(BufReader::new(open(p)?), limit)
}
pub fn summarize(mut r: impl BufRead, limit: usize) -> Result<String> {
    let zero = Regex::new(
        r"(?i)\b(0|no) (errors?|warnings?|failures?)\b|\b(errors?|warnings?|failed|ошибок|предупреждений)\s*[:=]\s*0\b",
    )?;
    let err = Regex::new(r"(?i)\b(errors?|fatal|fail(ed|ures?)?|exception|ошиб\w*|сбой)\b")?;
    let warn = Regex::new(r"(?i)\b(warn(ings?)?|предупрежд\w*)\b")?;
    let (mut n, mut e, mut w) = (0, 0, 0);
    let mut samples = Vec::new();

    let mut line = String::new();
    loop {
        line.clear();
        if r.by_ref().take(MAX + 1).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() as u64 > MAX {
            return Err("Long line".into());
        }
        let t = line.trim_start_matches('\u{feff}').trim();
        if t.is_empty() {
            continue;
        }
        n += 1;
        let s = zero.replace_all(t, "");
        if err.is_match(&s) {
            e += 1
        } else if warn.is_match(&s) {
            w += 1
        } else {
            continue;
        }
        if samples.len() < limit {
            samples.push(t.chars().take(200).collect::<String>())
        }
    }
    let mut summary = format!("lines={n} errorLines={e} warningLines={w}");
    for sample in samples {
        summary.push('\n');
        summary.push_str(&sample)
    }
    Ok(summary)
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
#[cfg(windows)]
use crate::check_path::file as checked_file;
#[cfg(unix)]
use open as checked_file;
#[cfg(windows)]
pub fn compact(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.retain(|k, x| match k.as_str() {
            "files" | "issues" | "profile" | "baseline" => false,
            "cached" | "errors" | "skip" | "changes" | "unsupported" => x != 0,
            _ => true,
        })
    }
}
fn files(
    root: &Path,
    profile: &str,
    unsupported: &mut usize,
    tick: &mut impl FnMut(usize, Option<&Path>) -> Result<()>,
) -> Result<BTreeMap<String, PathBuf>> {
    let mut stack = vec![root.to_owned()];
    let mut files = BTreeMap::new();
    let secret = Regex::new("(?i)secret|credential|password|token|private.key|appsettings")?;
    while let Some(dir) = stack.pop() {
        #[cfg(windows)]
        let _pin = crate::check_path::Root::resolve(&dir, None)?;
        for item in fs::read_dir(dir)? {
            tick(0, None)?;
            let item = item?;
            let p = item.path();
            let m = p.symlink_metadata()?;
            #[cfg(unix)]
            if m.is_symlink()
                || item.file_name().to_string_lossy().starts_with('.')
                || !(m.is_file() || m.is_dir())
            {
                continue;
            }
            #[cfg(windows)]
            if m.file_attributes() & 1030 != 0 {
                continue;
            }
            let name = item.file_name().to_string_lossy().to_lowercase();
            if secret.is_match(&name) {
                continue;
            }
            if m.is_dir() {
                if !matches!(
                    name.as_str(),
                    "node_modules"
                        | "bin"
                        | "obj"
                        | "venv"
                        | "dist"
                        | "build"
                        | "vendor"
                        | "target"
                        | "__pycache__"
                ) {
                    stack.push(p)
                }
                continue;
            }

            let key = p
                .strip_prefix(root)?
                .to_str()
                .ok_or("Invalid path")?
                .replace('\\', "/");
            let allowed = match ext(&p).as_str() {
                "json" | "xml" => true,
                "esp" | "esm" | "esl" | "psc" | "swf" | "dll" => {
                    matches!(profile, "Auto" | "Skyrim")
                }
                "txt" => {
                    matches!(profile, "Auto" | "Skyrim")
                        && p.parent()
                            .and_then(Path::file_name)
                            .is_some_and(|s| s.eq_ignore_ascii_case("translations"))
                }
                _ => false,
            };
            if !allowed {
                *unsupported += 1;
            } else {
                files.insert(key, p);
                if files.len() > 15000 {
                    return Err("Too many files".into());
                }
            }
        }
    }
    Ok(files)
}
pub fn valid_profile(profile: &str) -> bool {
    matches!(profile, "Files" | "Skyrim" | "RimWorld" | "Auto")
}
pub fn check(root: &Path, profile: &str, limit: usize, cache: &Path) -> Result<Value> {
    controlled(root, profile, limit, cache, &mut |_, _| Ok(()))
}
pub fn controlled(
    root: &Path,
    profile: &str,
    limit: usize,
    cache: &Path,
    tick: &mut impl FnMut(usize, Option<&Path>) -> Result<()>,
) -> Result<Value> {
    local(root)?;
    if !valid_profile(profile) {
        return Err("Invalid profile".into());
    }
    let mut unsupported = 0;
    let files = files(root, profile, &mut unsupported, tick)?;
    let profile = if profile != "Auto" {
        profile
    } else if files.values().any(|p| {
        matches!(
            ext(p).as_str(),
            "txt" | "swf" | "psc" | "esp" | "esm" | "esl"
        )
    }) {
        "Skyrim"
    } else if files
        .keys()
        .any(|s| s.eq_ignore_ascii_case("About/About.xml"))
    {
        "RimWorld"
    } else {
        "Files"
    };
    let id = Sha256::digest(format!("{}:{profile}", root.display()).as_bytes());
    fs::create_dir_all(cache)?;
    let index = cache.join(format!("{id:x}.json"));
    let prev: BTreeMap<String, (String, bool)> = if index.exists() {
        serde_json::from_reader(File::open(&index)?)?
    } else {
        BTreeMap::new()
    };
    let baseline = !index.exists();
    let mut current = BTreeMap::new();
    let mut changes = vec![];
    let mut issues = vec![];
    let (mut cached, mut skip) = (0, 0);
    #[cfg(windows)]
    let mut parent: Option<crate::check_path::Root> = None;
    for (name, p) in &files {
        tick(current.len(), Some(p))?;
        #[cfg(windows)]
        {
            let dir = p.parent().ok_or("Missing parent")?;
            if parent.as_ref().is_none_or(|d| d.path != dir) {
                parent = Some(crate::check_path::Root::resolve(dir, None)?);
            }
        }
        let mut f = checked_file(p)?;
        let size = f.metadata()?.len();
        let cap = match ext(p).as_str() {
            "dll" => 4096,
            "esp" | "esl" | "esm" => 24,
            _ => MAX + 1,
        };
        let mut data = Vec::new();
        (&mut f).take(cap).read_to_end(&mut data)?;
        let mut hash = Sha256::new();
        hash.update(&data);
        if cap < MAX || size > MAX {
            io::copy(&mut f, &mut hash)?;
        }
        let mut reference = None;
        let russian = name.to_ascii_lowercase().ends_with("_russian.txt");
        if russian {
            let en = format!("{}_english.txt", &name[..name.len() - 12]);
            if let Some((_, src)) = files
                .iter()
                .find(|(k, src)| k.eq_ignore_ascii_case(&en) && src.parent() == p.parent())
            {
                let mut bytes = Vec::new();
                checked_file(src)?.take(MAX + 1).read_to_end(&mut bytes)?;
                if bytes.len() as u64 <= MAX {
                    hash.update(size.to_le_bytes());
                    hash.update(&bytes);
                    reference = Some(bytes)
                }
            }
        }
        let digest = format!("{:x}", hash.finalize());
        let old = prev.get(name);
        if !baseline && old.is_none_or(|(d, _)| d != &digest) {
            changes.push(json!([if old.is_some() { "~" } else { "+" }, name]))
        }
        let ok = if data.len() as u64 > MAX {
            skip += 1;
            false
        } else if old.is_some_and(|(d, ok)| *ok && *d == digest) {
            cached += 1;
            true
        } else if let Err(e) = formats::validate(p, &data, reference.as_deref()) {
            issues.push(json!([name, e]));
            false
        } else if russian && reference.is_none() {
            skip += 1;
            false
        } else {
            true
        };
        current.insert(name.clone(), (digest, ok));
    }
    for key in prev.keys() {
        if !current.contains_key(key) {
            changes.push(json!(["-", key]))
        }
    }
    let mut tmp = tempfile::NamedTempFile::new_in(cache)?;
    serde_json::to_writer(&mut tmp, &current)?;
    tick(current.len(), None)?;
    tmp.persist(index)?;
    let status = if files.is_empty() {
        "empty"
    } else if !issues.is_empty() {
        "error"
    } else if skip > 0 {
        "skip"
    } else {
        "ok"
    };
    let mut report = json!({"status":status,"done":files.len(),"cached":cached,"errors":issues.len(),"skip":skip,"baseline":baseline,"changes":changes.len(),"profile":profile});
    report["unsupported"] = json!(unsupported);
    if files.is_empty() {
        report["reason"] = json!("No supported files")
    }
    if limit > 0 {
        changes.truncate(limit);
        issues.truncate(limit);
        report["files"] = json!(changes);
        report["issues"] = json!(issues)
    }
    Ok(report)
}
#[test]
fn profiles_and_cache() -> Result<()> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("Проба");
    let cache = base.path().join("cache");
    fs::create_dir_all(root.join("About"))?;
    fs::write(root.join("About/About.xml"), "<ModMetaData/>")?;
    fs::write(root.join("password.json"), "broken")?;
    assert_eq!(check(&root, "Auto", 0, &cache)?["profile"], "RimWorld");
    fs::create_dir(root.join("Translations"))?;
    let en = root.join("Translations/Example_english.txt");
    fs::write(&en, "Key\tHello %s")?;
    fs::write(
        root.join("Translations/Example_russian.txt"),
        "Key\tПривет %s",
    )?;
    let first = check(&root, "Auto", 0, &cache)?;
    assert_eq!(first["profile"], "Skyrim");
    assert_eq!(first["status"], "ok");
    assert_eq!(check(&root, "Auto", 0, &cache)?["cached"], 3);
    fs::write(&en, "Key\tHello %d")?;
    let changed = check(&root, "Auto", 0, &cache)?;
    assert_eq!(changed["errors"], 1);
    assert_eq!(changed["cached"], 1);
    assert!(changed.get("issues").is_none());
    fs::remove_file(en)?;
    assert_eq!(check(&root, "Auto", 0, &cache)?["skip"], 1);
    let log_file = root.join("test.log");
    fs::write(&log_file, "0 errors\nошибка\nwarning\n")?;
    assert_eq!(log(&log_file, 0)?, "lines=3 errorLines=1 warningLines=1");
    assert!(local(Path::new("C:\\")).is_err());
    Ok(())
}
