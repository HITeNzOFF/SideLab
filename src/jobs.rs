use crate::{Result, Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn write(dir: &Path, s: &mut Value) -> Result<()> {
    s["end"] = json!(now());
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, &s)?;
    tmp.persist(dir.join("current.json"))?;
    Ok(())
}
pub fn history(dir: &Path) -> Result<Vec<Value>> {
    let mut files = vec![];
    if dir.join("history").exists() {
        for f in fs::read_dir(dir.join("history"))? {
            let p = f?.path();
            if p.extension().is_some_and(|s| s == "json")
                && p.file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
                && !p.is_symlink()
            {
                files.push(p)
            }
        }
    }
    files.sort();
    files.reverse();
    files.truncate(20);
    files
        .iter()
        .map(|p| Ok(serde_json::from_slice(&fs::read(p)?)?))
        .collect()
}
pub fn watch(dir: &Path, args: &[String]) -> Result<i32> {
    run(dir, args, false)
}
pub fn demo(dir: &Path, seconds: u64) -> Result<i32> {
    if seconds > 300 {
        return Err("Demo duration 0..300 seconds".into());
    }
    run(
        dir,
        &[
            "Runtime self-test".into(),
            std::env::current_exe()?.to_str().ok_or("Path")?.into(),
            "demo-worker".into(),
            seconds.to_string(),
        ],
        true,
    )
}
pub fn demo_worker(seconds: u64) -> Result<()> {
    use base64::Engine;
    use flate2::{
        Compression,
        read::{GzDecoder, ZlibDecoder},
        write::{GzEncoder, ZlibEncoder},
    };
    use sha2::{Digest, Sha256};
    use std::io::Write;
    if seconds > 300 {
        return Err("Duration".into());
    }
    let start = Instant::now();
    for i in 0..24 {
        let text = format!("Lab • {i}").repeat(256);
        let b = text.as_bytes();
        let mut decoded = vec![];
        let step = match i / 4 {
            0 => {
                let mut h = Sha256::new();
                for chunk in b.chunks(37) {
                    h.update(chunk)
                }
                assert_eq!(h.finalize(), Sha256::digest(b));
                "SHA-256 digest"
            }
            1 => {
                assert_eq!(String::from_utf8(b.to_vec())?, text);
                "UTF-8 encoding"
            }
            2 => {
                assert_eq!(
                    serde_json::from_slice::<String>(&serde_json::to_vec(&text)?)?,
                    text
                );
                "JSON serialization"
            }
            3 => {
                let mut e = GzEncoder::new(vec![], Compression::fast());
                e.write_all(b)?;
                GzDecoder::new(&e.finish()?[..]).read_to_end(&mut decoded)?;
                assert_eq!(b, decoded);
                "Gzip compression"
            }
            4 => {
                let codec = base64::engine::general_purpose::STANDARD;
                assert_eq!(codec.decode(codec.encode(b))?, b);
                "Base64 encoding"
            }
            _ => {
                let mut e = ZlibEncoder::new(vec![], Compression::fast());
                e.write_all(b)?;
                ZlibDecoder::new(&e.finish()?[..]).read_to_end(&mut decoded)?;
                assert_eq!(b, decoded);
                "Zlib compression"
            }
        };

        std::thread::sleep(
            std::time::Duration::from_millis(seconds * 1000 * (i + 1) / 24)
                .saturating_sub(start.elapsed()),
        );
        println!("{step}");
    }
    Ok(())
}
fn event(s: &mut Value, kind: &str, message: &str) {
    let rows = s["lines"].as_array_mut().unwrap();
    if rows.len() >= 10 {
        rows.remove(0);
    }
    rows.push(json!([now(), kind, message]));
}
fn run(dir: &Path, args: &[String], demo: bool) -> Result<i32> {
    let title = args.first().ok_or("Expected task")?;
    if title.len() > 160 || args.len() < 2 {
        return Err("Expected title and executable".into());
    }
    let _lock = lock(dir)?;
    let mut s = json!({"project":"SideLab","profile":std::env::consts::OS,"task":title,"status":"running","start":now(),"pid":std::process::id(),"lines":[],"output":0,"errors":0,"skip":0,"changes":[],"issues":[]});
    if demo {
        s["total"] = json!(24);
    }
    event(&mut s, "info", "Task started");
    write(dir, &mut s)?;
    let mut run = || -> Result<i32> {
        let (reader, writer) = std::io::pipe()?;
        let mut cmd = Command::new(&args[1]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .args(&args[2..])
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer)
            .spawn()?;
        drop(cmd);
        let mut last = Instant::now();
        let mut reader = BufReader::new(reader);
        let mut n = 0u64;
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if reader.by_ref().take(65536).read_until(b'\n', &mut buf)? == 0 {
                break;
            }
            n += 1;
            s["output"] = json!(n);
            if demo {
                // Four runs per codec. Keep one row per group.
                if (n - 1) % 4 != 0 {
                    s["lines"].as_array_mut().unwrap().pop();
                }
                let name = String::from_utf8_lossy(&buf);
                event(
                    &mut s,
                    if n % 4 == 0 { "ok" } else { "progress" },
                    &format!("{}    ·    {} / 4 checks", name.trim(), (n - 1) % 4 + 1),
                );
                write(dir, &mut s)?;
            } else if n == 1 || last.elapsed().as_secs() >= 1 {
                event(
                    &mut s,
                    "info",
                    &format!(
                        "Received {n} output {}",
                        if n == 1 { "line" } else { "lines" }
                    ),
                );
                write(dir, &mut s)?;
                last = Instant::now()
            }
        }
        Ok(child.wait()?.code().unwrap_or(1))
    };

    let result = run();
    let code = *result.as_ref().unwrap_or(&1);
    s["status"] = json!(if code == 0 { "ok" } else { "error" });
    s["errors"] = json!(u8::from(code != 0));
    s["exit"] = json!(code);
    if result.is_err() {
        event(&mut s, "error", "Could not run task");
    } else if code != 0 {
        event(&mut s, "error", &format!("Process exited with code {code}"));
    } else if demo {
        event(&mut s, "ok", "All 24 checks passed");
    } else {
        let n = s["output"].as_u64().unwrap_or(0);
        event(
            &mut s,
            "ok",
            &format!(
                "Process completed    ·    Exit code 0    ·    {n} output {}",
                if n == 1 { "line" } else { "lines" }
            ),
        );
    }
    write(dir, &mut s)?;
    archive(dir, &s)?;
    println!("lines={} exit={code}", s["output"]);
    result
}
#[test]
fn monitor() -> Result<()> {
    let dir = tempfile::tempdir()?;
    #[cfg(windows)]
    let args = ["test", "cmd.exe", "/d", "/c", "echo private & exit /b 7"];
    #[cfg(unix)]
    let args = ["test", "sh", "-c", "echo private;exit 7"];
    assert_eq!(watch(dir.path(), &args.map(String::from))?, 7);
    let h = history(dir.path())?;
    assert_eq!(h[0]["output"], 1);
    assert_eq!(h[0]["lines"][2][1], "error");
    assert!(h[0]["lines"][0][0].is_number());
    assert!(!h[0].to_string().contains("private"));
    Ok(())
}

fn lock(dir: &Path) -> Result<fs::File> {
    fs::create_dir_all(dir.join("history"))?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("watch.lock"))?;
    lock.try_lock().map_err(|_| "Another task is active")?;
    Ok(lock)
}
fn archive(dir: &Path, s: &Value) -> Result<()> {
    let history = dir.join("history");
    let mut archive = tempfile::NamedTempFile::new_in(&history)?;
    serde_json::to_writer(&mut archive, &s)?;
    archive.persist_noclobber(history.join(format!("{}.json", (now() * 1e6) as u64)))?;
    let mut old = fs::read_dir(&history)?
        .filter_map(|f| f.ok())
        .map(|f| f.path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "json")
                && p.file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
        })
        .collect::<Vec<_>>();
    old.sort();
    for path in old.iter().rev().skip(20) {
        fs::remove_file(path)?
    }
    Ok(())
}
pub fn check(
    dir: &Path,
    root: &Path,
    profile: &str,
    cache: &Path,
    #[cfg(windows)] pair: Option<(&Path, &Path)>,
) -> Result<Value> {
    let _lock = lock(dir)?;
    let mut s = json!({"project":"SideLab","task":format!("Check · {profile}"),"status":"running","start":now(),"lines":[],"output":0});
    event(&mut s, "info", "Project scan started");
    write(dir, &mut s)?;
    #[cfg(windows)]
    let result = crate::check_path::Root::resolve(root, pair)
        .and_then(|d| crate::scan::check(&d.path, profile, 4, cache));
    #[cfg(unix)]
    let result = crate::scan::check(root, profile, 4, cache);
    if let Ok(r) = &result {
        s["status"] = r["status"].clone();
        s["task"] = json!(format!(
            "Check · {}",
            r["profile"].as_str().unwrap_or(profile)
        ));
        s["output"] = r["done"].clone();
        s["errors"] = r["errors"].clone();
        s["unsupported"] = r["unsupported"].clone();
        if r["status"] == "empty" {
            event(&mut s, "info", "No supported files");
        } else {
            event(
                &mut s,
                "info",
                &format!(
                    "Files checked    {}    ·    Cached    {}",
                    r["done"], r["cached"]
                ),
            );
            event(
                &mut s,
                "info",
                &format!(
                    "Changes    {}    ·    Unsupported    {}",
                    r["changes"], r["unsupported"]
                ),
            );
        }
        let status = if r["status"] == "ok" {
            "ok"
        } else if r["status"] == "error" {
            "error"
        } else {
            "info"
        };
        event(
            &mut s,
            status,
            &format!("Errors    {}    ·    Skipped    {}", r["errors"], r["skip"]),
        );
    } else {
        s["status"] = json!("error");
        event(&mut s, "error", "Project scan failed");
        #[cfg(windows)]
        if let Some(b) = result
            .as_ref()
            .err()
            .and_then(|e| e.downcast_ref::<crate::check_path::Blocked>())
        {
            s["code"] = b.0["code"].clone();
            event(
                &mut s,
                "error",
                "Linked path. Verify the physical directory.",
            );
        }
    }
    write(dir, &mut s)?;
    archive(dir, &s)?;
    result
}
