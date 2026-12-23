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
    store_report(dir, s)
}
fn store_report(dir: &Path, s: &Value) -> Result<()> {
    publish_json(&dir.join("current.json"), s)
}
fn publish_json(path: &Path, s: &Value) -> Result<()> {
    let dir = path.parent().ok_or("Missing report directory")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, s)?;
    // Windows readers can briefly deny replacement. Keep the last complete report visible.
    #[cfg(windows)]
    for delay in [5, 10, 20, 40, 80, 160] {
        match tmp.persist(path) {
            Ok(_) => return Ok(()),
            Err(e) if matches!(e.error.raw_os_error(), Some(5 | 32 | 33)) => {
                tmp = e.file;
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            Err(e) => return Err(e.into()),
        }
    }
    tmp.persist(path)?;
    Ok(())
}
#[cfg(all(test, windows))]
#[test]
fn temporary_report_reader() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("current.json");
    store_report(dir.path(), &json!({"output":1}))?;
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)?;
    let held = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(45));
        drop(reader);
    });
    store_report(dir.path(), &json!({"output":2}))?;
    held.join().unwrap();
    assert_eq!(report_file(&path)?["output"], 2);
    Ok(())
}
fn active(s: &Value) -> bool {
    matches!(s["status"].as_str(), Some("running" | "paused"))
}

fn report_file(path: &Path) -> Result<Value> {
    let bytes = fs::read(path)?;
    let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    if !v.is_object() {
        return Err("Invalid task report".into());
    }
    Ok(v)
}

pub fn current(dir: &Path) -> Result<Value> {
    let path = dir.join("current.json");
    let s = report_file(&path)?;
    // Every running task owns watch.lock, even when it produces no output.
    if active(&s) && lock(dir).is_ok() {
        return report_file(&path);
    }
    Ok(s)
}

pub fn history(dir: &Path) -> Result<Vec<Value>> {
    let _ = current(dir);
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
    Ok(files
        .iter()
        .filter_map(|p| report_file(p).ok())
        .take(20)
        .collect())
}
#[cfg(windows)]
pub fn brief(mut report: Value) -> Value {
    if let Some(obj) = report.as_object_mut() {
        obj.retain(|k, v| match k.as_str() {
            "task" | "status" | "exit" | "code" | "output" | "outputBytes" | "summaryBytes"
            | "total" | "limits" => true,
            "errors" | "skip" | "unsupported" | "changed" => v != 0,
            _ => false,
        });
    }
    report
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
    #[cfg(windows)]
    let limits = crate::settings(&dir.join("display.json"))?;
    let mut s = json!({"project":"SideLab","profile":std::env::consts::OS,"task":title,"status":"running","start":now(),"pid":std::process::id(),"lines":[],"output":0,"errors":0,"skip":0,"changes":[],"issues":[]});
    if demo {
        s["total"] = json!(24);
    }
    event(&mut s, "info", "Task started");
    #[cfg(windows)]
    if let Some(label) = crate::limits::label(&limits) {
        s["limits"] = json!(label);
        event(&mut s, "info", &label);
    }
    write(dir, &mut s)?;
    let mut run = || -> Result<i32> {
        let (reader, writer) = std::io::pipe()?;
        let mut cmd = Command::new(&args[1]);
        cmd.args(&args[2..])
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        #[cfg(windows)]
        let mut child = crate::limits::spawn(&mut cmd, &limits)?;
        #[cfg(unix)]
        let mut child = cmd.spawn()?;
        drop(cmd);
        let mut last = Instant::now();
        let mut reader = BufReader::new(reader);
        let mut n = 0u64;
        let mut buf = Vec::new();
        let mut bytes = 0u64;
        let mut continuation = false;
        loop {
            buf.clear();
            if reader.by_ref().take(65536).read_until(b'\n', &mut buf)? == 0 {
                break;
            }
            bytes += buf.len() as u64;
            if !continuation {
                n += 1;
            }
            continuation = !buf.ends_with(b"\n");
            if demo {
                s["output"] = json!(n);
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
            } else if bytes == buf.len() as u64 || last.elapsed().as_secs() >= 1 {
                s["output"] = json!(n);
                s["outputBytes"] = json!(bytes);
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
        s["output"] = json!(n);
        if !demo {
            s["outputBytes"] = json!(bytes);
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
    let reply = format!("lines={} exit={code}\n", s["output"]);
    if !demo {
        let bytes = s["outputBytes"].as_u64().unwrap_or(0);
        s["summaryBytes"] = json!(reply.len());
        event(
            &mut s,
            "info",
            &format!("Output    {bytes} B    →    Reply    {} B", reply.len()),
        );
    }
    write(dir, &mut s)?;
    archive(dir, &s)?;
    print!("{reply}");
    result
}
#[test]
fn recover_only_abandoned_tasks() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    for state in ["running", "paused"] {
        let held = lock(dir)?;
        let mut s =
            json!({"status":state,"lines":[],"start":1797369283.0510585,"output":7,"results":[]});
        fs::write(dir.join("queue-view.json"), "{}")?;
        write(dir, &mut s)?;
        assert_eq!(current(dir)?, s);
        assert!(dir.join("queue-view.json").exists());
        drop(held);
        let stopped = current(dir)?;
        assert!(!dir.join("queue-view.json").exists());
        assert_eq!(stopped["status"], "stopped");
        assert_eq!(stopped["code"], "interrupted");
        assert_eq!(stopped["end"], s["end"]);
        assert_eq!(stopped["output"], 7);
        assert!(stopped.get("exit").is_none());
        assert_eq!(stopped, current(dir)?);
    }
    fs::write(dir.join("current.json"), b"\xef\xbb\xbf{\"status\":\"ok\"}")?;
    assert_eq!(current(dir)?["status"], "ok");
    fs::write(dir.join("history/999999999999999999.json"), "{")?;
    assert_eq!(history(dir)?.len(), 2);
    Ok(())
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
    assert!(h[0]["outputBytes"].as_u64().unwrap() >= 8);
    assert_eq!(h[0]["summaryBytes"], "lines=1 exit=7\n".len());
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
    // Only the queue holding this lock can own a live file, even after a crash.
    let _ = fs::remove_file(dir.join("queue-view.json"));
    // Re-read under the same lock as the next writer. Never replay a command.
    let path = dir.join("current.json");
    if let Ok(mut s) = report_file(&path)
        && active(&s)
        && s["lines"].is_array()
        && s["start"].is_number()
    {
        s["status"] = json!("stopped");
        s["code"] = json!("interrupted");
        let last = s["end"].as_f64().unwrap_or_else(now);
        s["end"] = json!(last);
        event(
            &mut s,
            "info",
            "Monitoring interrupted. Check the result before retrying.",
        );
        store_report(dir, &s)?;
        archive(dir, &s)?;
    }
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
// A busy dashboard must never block a client request. Store counts only.
#[cfg(windows)]
pub fn record_checks(dir: &Path, start: f64, rows: &[&Value], bytes: usize) -> Result<()> {
    let _lock = lock(dir)?;
    let mut s =
        json!({"task":"MCP · Project checks","start":start,"lines":[],"summaryBytes":bytes});
    let mut failed = 0;
    for key in ["done", "errors", "skip", "changes", "unsupported"] {
        let n = rows.iter().filter_map(|r| r[key].as_u64()).sum::<u64>();
        s[match key {
            "done" => "output",
            "changes" => "changed",
            _ => key,
        }] = json!(n);
    }
    for (i, r) in rows.iter().enumerate() {
        let ok = r["status"] == "ok";
        if !ok {
            failed += 1;
        }
        event(
            &mut s,
            if ok { "ok" } else { "error" },
            &format!(
                "Project {}    ·    {}    ·    {} files",
                i + 1,
                r["status"].as_str().unwrap_or("error"),
                r["done"].as_u64().unwrap_or(0)
            ),
        );
    }
    s["status"] = json!(if rows.len() == 1 {
        rows[0]["status"].as_str().unwrap_or("error")
    } else if failed > 0 {
        "error"
    } else {
        "ok"
    });
    event(
        &mut s,
        "info",
        &format!(
            "{}    ·    Needs attention    {failed}    ·    Reply    {bytes} B",
            if rows.len() == 1 {
                "1 project".into()
            } else {
                format!("{} projects", rows.len())
            }
        ),
    );
    write(dir, &mut s)?;
    archive(dir, &s)
}
#[cfg(windows)]
pub fn summary(
    path: &Path,
    profile: &str,
    cache: &Path,
    tick: &mut impl FnMut(usize, Option<&Path>) -> Result<()>,
) -> Value {
    let result = crate::check_path::Root::resolve(path, None)
        .and_then(|d| crate::scan::controlled(&d.path, profile, 0, cache, tick));
    let mut r = result.unwrap_or_else(|e| {
        let code = if e.is::<crate::check_path::Blocked>() {
            "linked_path"
        } else {
            "unavailable"
        };
        json!({"status":"error","code":code})
    });
    crate::scan::compact(&mut r);
    r
}
#[cfg(all(test, windows))]
#[test]
fn controlled_queue() -> Result<()> {
    use std::sync::mpsc::channel;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("example");
    let cache = tmp.path().join("cache");
    let work = tmp.path().join("work");
    fs::create_dir(&root)?;
    let paths = [root.to_str().unwrap().to_string()];
    fs::write(root.join("test.json"), "{}")?;
    let (tx, rx) = channel();
    tx.send(Control::Pause)?;
    tx.send(Control::Stop)?;
    assert!(queue(&work, &paths, &cache, Some(rx))?.is_null());
    assert_eq!(history(&work)?[0]["status"], "stopped");
    assert!(!cache.exists());
    assert!(!work.join("queue-view.json").exists());
    let cancelled = current(&work)?;
    assert_eq!(cancelled["times"][0].as_array().unwrap().len(), 2);
    assert!(!cancelled.to_string().contains("example"));
    let (tx, rx) = channel();
    tx.send(Control::Pause)?;
    tx.send(Control::Resume)?;
    assert_eq!(queue(&work, &paths, &cache, Some(rx))?[0]["status"], "ok");
    fs::write(root.join("test.json"), "{")?;
    let (tx, rx) = channel();
    tx.send(Control::Stop)?;
    assert!(queue(&work, &paths, &cache, Some(rx))?.is_null());
    let after = queue(&work, &paths, &cache, None)?;
    assert_eq!(after[0]["changes"], 1);
    let latest = current(&work)?;
    assert_eq!(latest["times"][0].as_array().unwrap().len(), 2);
    assert_eq!(latest["interactive"], false);
    assert_eq!(latest["partial"], 0);
    assert!(latest["times"][0][1].as_f64() >= latest["times"][0][0].as_f64());
    assert!(!work.join("queue-view.json").exists());
    assert!(brief(latest).get("times").is_none());
    assert_eq!(after[0]["errors"], 1);
    let data = json!({"status":"error","errors":1,"issues":["private.json"]});
    record_checks(&work, now(), &[&data], 22)?;
    let h = history(&work)?;
    assert_eq!(h[0]["summaryBytes"], 22);
    assert!(!h[0].to_string().contains("private"));
    let _hold = lock(&work)?;
    assert!(record_checks(&work, now(), &[&data], 22).is_err());
    Ok(())
}
#[cfg(windows)]
pub enum Control {
    Pause,
    Resume,
    Stop,
}
#[cfg(windows)]
pub fn queue(
    dir: &Path,
    paths: &[String],
    cache: &Path,
    control: Option<std::sync::mpsc::Receiver<Control>>,
) -> Result<Value> {
    if !(1..=16).contains(&paths.len()) {
        return Err("Expected 1–16 project directories".into());
    }
    let _lock = lock(dir)?;
    let mut s = json!({"task":"Project queue","status":"running","start":now(),"lines":[],"output":0,"total":paths.len(),"results":[],"errors":0});
    // The local viewer alone gets display names. Reports, history and MCP keep aliases.
    let mut live = json!({"start":s["start"], "names":paths.iter().map(|p| Path::new(p).file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>()});
    let view = dir.join("queue-view.json");
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0);
        }
    }
    let _cleanup = Cleanup(&view);
    let visible = crate::settings(&dir.join("display.json"))
        .is_ok_and(|cfg| cfg["mode"] != "Headless" && cfg["theme"] == "Studio");
    let publish = |data: &Value| -> Result<()> {
        if !visible {
            return Ok(());
        }
        publish_json(&view, data)
    };
    s["interactive"] = json!(control.is_some());
    s["times"] = json!([]);
    event(&mut s, "info", "Checking projects in order");
    write(dir, &mut s)?;
    let mut failed = 0;
    for (i, path) in paths.iter().enumerate() {
        let alias = crate::integrations::alias(i);
        let mut stopped = false;
        let started = now();
        s["times"].as_array_mut().unwrap().push(json!([started]));
        s["partial"] = json!(0);
        live["file"] = json!(null);
        live["index"] = json!(i);
        let _ = publish(&live);
        write(dir, &mut s)?;
        let mut last = Instant::now();
        let mut tick = |done: usize, file: Option<&Path>| -> Result<()> {
            let update = last.elapsed().as_millis() >= 500;
            if update {
                last = Instant::now();
                s["partial"] = json!(done);
                live["file"] = json!(file.and_then(Path::file_name).map(|p| p.to_string_lossy()));
                let _ = publish(&live);
                write(dir, &mut s)?;
            }
            if let Some(rx) = &control {
                use std::sync::mpsc::TryRecvError;
                let mut cmd = match rx.try_recv() {
                    Ok(v) => v,
                    Err(TryRecvError::Empty) => return Ok(()),
                    Err(TryRecvError::Disconnected) => Control::Stop,
                };
                if matches!(cmd, Control::Pause) {
                    s["partial"] = json!(done);
                    s["status"] = json!("paused");
                    write(dir, &mut s)?;
                    cmd = rx.recv().unwrap_or(Control::Stop);
                    s["status"] = json!("running");
                    write(dir, &mut s)?;
                }
                if matches!(cmd, Control::Stop) {
                    s["partial"] = json!(done);
                    stopped = true;
                    return Err("Queue stopped".into());
                }
            }
            Ok(())
        };
        let r = summary(Path::new(path), "Auto", cache, &mut tick);
        s["times"][i].as_array_mut().unwrap().push(json!(now()));
        if stopped {
            s["status"] = json!("stopped");
            event(&mut s, "info", "Queue cancelled");
            write(dir, &mut s)?;
            archive(dir, &s)?;
            return Ok(Value::Null);
        }
        let ok = r["status"] == "ok";
        if !ok {
            failed += 1;
        }
        let status = r["code"]
            .as_str()
            .or_else(|| r["status"].as_str())
            .unwrap_or("error");
        event(
            &mut s,
            if ok { "ok" } else { "error" },
            &format!(
                "{alias}    ·    {status}    ·    {} files",
                r["done"].as_u64().unwrap_or(0)
            ),
        );
        s["partial"] = json!(0);
        s["results"].as_array_mut().unwrap().push(r);
        s["output"] = json!(i + 1);
        s["errors"] = json!(failed);
        write(dir, &mut s)?;
    }
    s["status"] = json!(if failed == 0 { "ok" } else { "error" });
    event(
        &mut s,
        if failed == 0 { "ok" } else { "error" },
        &format!(
            "Checked    {}    ·    Needs attention    {failed}",
            paths.len()
        ),
    );
    write(dir, &mut s)?;
    archive(dir, &s)?;
    Ok(s["results"].take())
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
        s["skip"] = r["skip"].clone();
        s["changed"] = r["changes"].clone();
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
