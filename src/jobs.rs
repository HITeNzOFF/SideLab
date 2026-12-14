use crate::{Result, Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
fn now() -> f64 {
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
    let title = args.first().ok_or("Expected task")?;
    if title.len() > 160 || args.len() < 2 {
        return Err("Expected title and executable".into());
    }
    fs::create_dir_all(dir.join("history"))?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("watch.lock"))?;
    lock.try_lock().map_err(|_| "Another task is active")?;
    let mut s = json!({"project":"SideLab","profile":std::env::consts::OS,"task":title,"status":"running","start":now(),"pid":std::process::id(),"lines":[],"output":0,"errors":0,"skip":0,"changes":[],"issues":[]});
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
            if n == 1 || last.elapsed().as_secs() >= 1 {
                s["lines"] = json!([["", "progress", format!("Lines received: {n}")]]);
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
    s["lines"] = json!([["", "info", format!("Exit code: {code}")]]);
    write(dir, &mut s)?;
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
    assert!(!h[0].to_string().contains("private"));
    Ok(())
}
