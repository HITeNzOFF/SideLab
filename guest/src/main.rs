mod access;
#[path = "../../src/dashboard.rs"]
mod dashboard;
mod desktop;
use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command, thread::sleep, time::Duration};
#[path = "../../src/formats.rs"]
mod formats;
#[path = "../../src/jobs.rs"]
mod jobs;
#[path = "../../src/scan.rs"]
mod scan;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn output(program: &str, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("timeout")
        .args(["8", program])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("Failed {program}").into());
    }
    Ok(out.stdout)
}
fn x(args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(output("xdotool", args)?)?
        .trim()
        .to_string())
}
fn wmctrl() -> Result<String> {
    let p = std::env::var("HOME")? + "/.local/lab/wine/usr/bin/wmctrl";
    Ok(if std::path::Path::new(&p).is_file() {
        p
    } else {
        "/usr/bin/wmctrl".into()
    })
}
fn windows() -> Result<Vec<Value>> {
    let wm = wmctrl()?;
    let mut items = vec![];
    for line in String::from_utf8_lossy(&output(&wm, &["-lpGx"])?).lines() {
        let p = line.split_whitespace().collect::<Vec<_>>();
        if p.len() < 9 {
            continue;
        }
        items.push(json!({"id":p[0],"pid":p[2].parse::<u32>()?,"app":p[7],"title":p[9..].join(" "),"size":[p[5],p[6]]}));
    }
    Ok(items)
}
fn window(a: &[String]) -> Result<()> {
    let op = a.first().ok_or("Action")?.as_str();
    if op == "list" {
        println!("{}", json!(windows()?));
        return Ok(());
    }
    let wid = u32::from_str_radix(a.get(1).ok_or("Window")?.trim_start_matches("0x"), 16)?;
    let id = wid.to_string();
    let pid = a.get(2).ok_or("PID")?.parse::<u32>()?;
    let target = || -> Result<Value> {
        windows()?
            .into_iter()
            .find(|w| {
                pid > 1
                    && w["pid"] == pid
                    && w["id"]
                        .as_str()
                        .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                        == Some(wid)
            })
            .ok_or("Window changed".into())
    };
    let w = target()?;
    let arg = |i: usize| a.get(i).map(String::as_str).ok_or("Argument");
    if op == "tree" {
        let v = access::tree(pid, w["title"].as_str().ok_or("Title")?)?;
        target()?;
        println!("{v}");
        return Ok(());
    }
    if op == "watch" {
        for _ in 0..arg(3)?.parse::<u8>()?.clamp(1, 60) {
            println!("{}", target()?);
            sleep(Duration::from_secs(1))
        }
        return Ok(());
    }
    if op == "close" {
        output(&wmctrl()?, &["-ic", &format!("0x{wid:x}")])?;
        return Ok(());
    }
    if !matches!(
        op,
        "focus" | "shot" | "click" | "drag" | "scroll" | "key" | "type"
    ) {
        return Err("Unknown action".into());
    }
    let focus = || -> Result<()> {
        target()?;
        if x(&["getactivewindow"])? != id {
            return Err("Focus changed".into());
        }
        Ok(())
    };
    x(&["windowactivate", "--sync", &id])?;
    focus()?;
    let point = |i| -> Result<()> {
        for j in 0..2 {
            if arg(i + j)?.parse::<u32>()? >= w["size"][j].as_str().ok_or("Size")?.parse::<u32>()? {
                return Err("Outside window".into());
            }
        }
        x(&["mousemove", "--window", &id, arg(i)?, arg(i + 1)?])?;
        if !x(&["getmouselocation", "--shell"])?
            .lines()
            .any(|s| s == format!("WINDOW={id}"))
        {
            return Err("Pointer target unconfirmed".into());
        }
        focus()
    };
    match op {
        "click" => {
            point(3)?;
            x(&["click", "1"])?;
        }
        "drag" => {
            point(3)?;
            x(&["mousedown", "1"])?;
            let result = point(5);
            x(&["mouseup", "1"])?;
            result?;
        }
        "scroll" => {
            let n = arg(5)?.parse::<i32>()?;
            if !(1..=20).contains(&n.unsigned_abs()) {
                return Err("Invalid count".into());
            }
            point(3)?;
            x(&[
                "click",
                "--repeat",
                &n.abs().to_string(),
                if n > 0 { "4" } else { "5" },
            ])?;
        }
        "key" => {
            x(&["key", "--", arg(3)?])?;
        }
        "type" => {
            x(&["type", "--delay", "1", "--", arg(3)?])?;
        }
        _ => {}
    }
    sleep(Duration::from_millis(150));
    focus()?;
    let png = output("scrot", &["-w", &id, "-o", "-"])?;
    focus()?;
    if !png.starts_with(b"\x89PNG") {
        return Err("Invalid frame".into());
    }
    println!("{}", base64::engine::general_purpose::STANDARD.encode(png));
    Ok(())
}
#[path = "../../src/transfer.rs"]
mod transfer;
fn app(root: &std::path::Path, dir: &std::path::Path, a: &[String]) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let name = a.get(1).ok_or("Name")?;
    if !regex::Regex::new("^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$")?.is_match(name) {
        return Err("Invalid app".into());
    }
    let runs = dir.join("runs");
    if a[0] == "status" || a[0] == "wait" {
        let job = runs.join(name);
        scan::local(&job)?;
        loop {
            if let Ok(code) = fs::read_to_string(job.join("exit")) {
                println!(
                    "{}",
                    json!({"state":"finished","exit":code.trim().parse::<i32>()?})
                );
                return Ok(());
            }
            let pid = fs::read_to_string(job.join("pid"))?.parse::<u32>()?;
            if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                return Err("No exit record".into());
            }
            if a[0] == "status" {
                println!("running");
                return Ok(());
            }
            sleep(Duration::from_secs(2))
        }
    }
    let rel = a.get(2).ok_or("Expected relative EXE")?;
    transfer::relative(rel)?;
    let exe = root.join(name).join(rel);
    scan::local(&exe)?;
    if !rel.to_lowercase().ends_with(".exe") {
        return Err("Expected EXE".into());
    }
    let mut file = scan::open(&exe)?;
    let mut hdr = [0; 64];
    file.read_exact(&mut hdr)?;
    file.seek(SeekFrom::Start(
        u32::from_le_bytes(hdr[60..].try_into()?) as u64
    ))?;
    let mut pe = [0; 6];
    file.read_exact(&mut pe)?;
    if &hdr[..2] != b"MZ" || &pe != b"PE\0\0\x64\x86" {
        return Err("Expected x64 EXE".into());
    }
    fs::create_dir_all(&runs)?;
    scan::local(&runs)?;
    let job = tempfile::Builder::new()
        .prefix(&format!("{name}-"))
        .tempdir_in(runs)?
        .keep();
    let log = fs::File::create_new(job.join("output.log"))?;
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c",r#"result=$1; shift; "$@"; code=$?; echo "$code" > "$result.tmp"; mv "$result.tmp" "$result""#,"lab"]).arg(job.join("exit")).arg(dir.parent().unwrap().join("bin/lab-wine")).arg(&exe).args(&a[3..]).current_dir(exe.parent().unwrap()).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let child = cmd.spawn()?;
    fs::write(job.join("pid"), child.id().to_string())?;
    println!(
        "{}",
        json!({"job":job.file_name().unwrap().to_string_lossy(),"pid":child.id()})
    );
    Ok(())
}
fn main() -> Result<()> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME")?);
    let dir = home.join(".local/lab");
    let apps = home.join(".local/share/codex-lab/win64/drive_c/Lab");
    if matches!(
        a.first().map(String::as_str),
        Some("desktop" | "watch" | "demo" | "check" | "reveal")
    ) {
        if let Ok(ids) = x(&["search", "--classname", "^labterm$"]) {
            for id in ids.split_whitespace() {
                x(&["windowunmap", id])?;
            }
        }
    }
    match a.first().map(String::as_str) {
        Some("reveal") => (),
        Some("import") => transfer::receive(&apps, &a[1..], std::io::stdin().lock())?,
        Some("run" | "status" | "wait") => app(&apps, &dir, &a)?,
        Some("desktop" | "desktop-check") => desktop::run(&dir, a[0] == "desktop-check")?,
        Some("probe") => println!(
            "SideLab {} {}",
            env!("CARGO_PKG_VERSION"),
            x(&["getdisplaygeometry"])?
        ),
        Some("demo") => std::process::exit(jobs::demo(
            &dir,
            a.get(1).map(|s| s.parse()).transpose()?.unwrap_or(120),
        )?),
        Some("demo-worker") => jobs::demo_worker(a.get(1).ok_or("Duration")?.parse()?)?,
        Some("watch") => std::process::exit(jobs::watch(&dir, &a[1..])?),
        Some("report-stream") => dashboard::stream(&dir)?,
        Some("history") => println!("{}", json!(jobs::history(&dir)?)),
        Some("report") => println!("{}", fs::read_to_string(dir.join("current.json"))?),
        Some("window") => window(&a[1..])?,
        Some("log") if a.len() == 2 => println!("{}", scan::log(a[1].as_ref(), 0)?),
        Some("check") if a.len() == 3 => {
            let r = jobs::check(&dir, a[1].as_ref(), &a[2], &dir.join("rust-cache"))?;
            println!("{r}");
            if r["status"] != "ok" {
                std::process::exit(1)
            }
        }
        Some("selftest") => {
            let tmp = tempfile::tempdir()?;
            fs::write(tmp.path().join("test.json"), b"{}")?;
            if scan::check(tmp.path(), "Files", 0, &tmp.path().join("target"))?["status"] != "ok" {
                return Err("Scan failed".into());
            }
            if jobs::watch(
                tmp.path(),
                &["test".into(), "/bin/echo".into(), "ok".into()],
            )? != 0
            {
                return Err("Job failed".into());
            }
            let mut input = b"[\"test.dat\",3]\nabc".to_vec();
            input.extend(Sha256::digest(b"abc"));
            input.extend(b"END");
            let spec = ["Example".into(), "1".into(), "3".into()];
            transfer::receive(tmp.path(), &spec, &input[..])?;
            if fs::read(tmp.path().join("Example/test.dat"))? != b"abc"
                || transfer::receive(tmp.path(), &spec, &input[..]).is_ok()
            {
                return Err("Import test".into());
            }
            let bytes = fs::read(std::env::current_exe()?)?;
            println!("PASS {:x}", Sha256::digest(bytes));
        }
        _ => {
            return Err(
                "Expected probe, window, check, log, watch, history, report or selftest".into(),
            );
        }
    }
    Ok(())
}
