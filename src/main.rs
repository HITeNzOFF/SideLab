mod appearance;
mod check_path;
mod dashboard;
mod dense;
mod formats;
mod integrations;
mod jobs;
mod limits;
mod mcp;
mod route;
mod scan;
mod session;
mod settings_ui;
mod setup;
mod studio;
mod transfer;
mod tray;
mod view;
mod vm;
mod welcome;
mod window;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn cache() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing LOCALAPPDATA")?)
            .join("SideLab/cache-v1"),
    )
}
fn read(path: &Path) -> Result<Value> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
    )?)
}
fn settings(path: &Path) -> Result<Value> {
    let mut d = json!({"mode":"Auto","theme":"Studio","logo":"Titanium","idleMinutes":5,"frameSeconds":1,"cpuPercent":0,"memoryMiB":0,"closeMinutes":5});
    if path.try_exists()? {
        for (k, v) in read(path)?.as_object().ok_or("Bad settings")? {
            let valid = match k.as_str() {
                "theme" => appearance::THEMES.contains(&v.as_str().unwrap_or_default()),
                "logo" => appearance::LOGOS.contains(&v.as_str().unwrap_or_default()),
                "mode" => tray::MODES.contains(&v.as_str().unwrap_or_default()),
                "idleMinutes" => (1..=120).contains(&v.as_u64().unwrap_or(0)),
                "cpuPercent" | "memoryMiB" => v.is_u64(),
                "closeMinutes" => v.as_u64().is_some_and(|n| n <= 120),
                "frameSeconds" => (1..=5).contains(&v.as_u64().unwrap_or(0)),
                _ => false,
            };
            if !valid {
                return Err("Invalid display setting".into());
            }
            d[k] = v.clone()
        }
    }
    if !limits::valid(
        d["cpuPercent"].as_u64().unwrap(),
        d["memoryMiB"].as_u64().unwrap(),
    ) {
        return Err("CPU must be 0–100 percent, memory 128–1048576 MiB or 0 for no limit".into());
    }
    Ok(d)
}
fn save(path: &Path, key: &str, v: Value) -> Result<()> {
    let mut d = settings(path)?;
    d[key] = v;
    persist(path, &d)
}
fn persist(path: &Path, d: &Value) -> Result<()> {
    let dir = path.parent().ok_or("No settings directory")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, &d)?;
    settings(tmp.path())?;
    tmp.persist(path)?;
    Ok(())
}
fn diagnostics(file: &Path) -> Value {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};
    let cfg = settings(file).unwrap_or_default();
    json!({
        "version":env!("CARGO_PKG_VERSION"),"arch":env::consts::ARCH,
        "displays":unsafe{GetSystemMetrics(SM_CMONITORS)},
        "mode":cfg["mode"],"cpuPercent":cfg["cpuPercent"],"memoryMiB":cfg["memoryMiB"],
        "settings":if cfg.is_null(){"invalid"}else if file.exists(){"saved"}else{"default"},
        "windowShared":session::shared(file),
        "vmRootOverride":file.with_file_name("vm-root.txt").is_file()
    })
}
#[test]
fn diagnostics_omit_private_data() -> Result<()> {
    let t = tempfile::tempdir()?;
    let file = t.path().join("private-name.json");
    fs::write(&file, r#"{"mode":"secret-value"}"#)?;
    fs::write(t.path().join("window-grant.json"), "{}")?;
    let report = diagnostics(&file);
    assert_eq!(report["windowShared"], false);
    assert_eq!(report["settings"], "invalid");
    assert!(!report.to_string().contains("secret-value"));
    assert!(!report.to_string().contains("private-name"));
    Ok(())
}
fn start_in_monitor(cfg: &Value) -> bool {
    cfg["theme"] == "Studio" && !matches!(cfg["mode"].as_str(), Some("Compact" | "Headless"))
}
fn main() -> Result<()> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let mut live = false;
    if matches!(args.first().map(String::as_str), Some("plan" | "auto")) {
        live = args.get(1).is_some_and(|s| s == "--live");
        let (engine, cmd) = route::plan(&args[1 + usize::from(live)..])?;
        if live && !matches!(cmd[0].as_str(), "start" | "watch" | "check" | "queue") {
            return Err("Live view requires a local project or executable".into());
        }
        if args[0] == "plan" {
            println!("{}", json!({"engine":engine,"command":cmd[0]}));
            return Ok(());
        }
        args = cmd;
    }
    let file = env::current_exe()?
        .parent()
        .unwrap()
        .join("work/display.json");
    let live = live && settings(&file)?["mode"] != "Headless";
    if live && args[0] != "start" {
        view::launch(&["dashboard".into(), "--auto-close".into()])?;
    }
    let vm_dir = || -> Result<PathBuf> {
        let pointer = file.with_file_name("vm-root.txt");
        if !pointer.try_exists()? {
            return Ok(file.parent().unwrap().to_owned());
        }
        let dir = PathBuf::from(fs::read_to_string(pointer)?.trim());
        scan::local(&dir)?;
        if dir.file_name().is_none_or(|n| n != "work") {
            return Err("Expected VM work directory".into());
        }
        Ok(dir)
    };
    let usage = "Use studio | welcome [folders|connect|sessions] | doctor | plan TARGET [ARGS] | auto [--live] TARGET [ARGS] | queue DIR [DIR...] | demo [SECONDS] | limits [CPU_PERCENT MEMORY_MIB] | watch LABEL EXE [ARG...] | history [--brief] | report [--brief] | live CONFIG [SECONDS] | view dashboard [--auto-close] | view guest | guest probe | host PID | start EXE [ARG...] | tray | mode [Auto|Compact|Window|Second|Headless] | log FILE | check DIRECTORY [PROFILE] [--junction LINK TARGET] [--brief] | settings | appearance [THEME LOGO] | compare ORIGINAL TRANSLATION | init CONFIG [PROJECT [LOG]] | window CONFIG | share CONFIG HWND [--image] [--actions] | connect CONFIG [codex|claude|claude-code|cursor|vscode|gemini] | mcp CONFIG";
    match args.first().map(String::as_str) {
        Some("--version" | "-V") if args.len() == 1 => {
            println!("SideLab {}", env!("CARGO_PKG_VERSION"))
        }
        Some("--help" | "-h") if args.len() == 1 => println!("{usage}"),
        Some("live" | "live-check") if (2..=3).contains(&args.len()) => {
            let view_args = view::shared(
                Path::new(&args[1]),
                args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(120),
            )?;
            view::run(file, &view_args, args[0] == "live-check", PathBuf::new())?
        }
        Some("view" | "view-check") => {
            let vm = if matches!(
                args.get(1).map(String::as_str),
                Some("guest" | "dashboard-guest")
            ) {
                vm_dir()?
            } else {
                PathBuf::new()
            };
            view::run(file, &args[1..], args[0] == "view-check", vm)?
        }
        Some("import") => transfer::send(&vm_dir()?, &args[1..])?,
        Some("report-stream") => dashboard::stream(file.parent().unwrap())?,
        Some("host") => println!("{}", window::host(&args[1..])?),
        Some("queue") => {
            let rows = jobs::queue(file.parent().unwrap(), &args[1..], &cache()?, None)?;
            println!("{rows}");
            if rows.as_array().unwrap().iter().any(|r| r["status"] != "ok") {
                std::process::exit(1)
            }
        }
        Some("demo") => std::process::exit(jobs::demo(
            file.parent().unwrap(),
            args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(120),
        )?),
        Some("demo-worker") => jobs::demo_worker(args.get(1).ok_or("Duration")?.parse()?)?,
        Some("watch") => std::process::exit(jobs::watch(file.parent().unwrap(), &args[1..])?),
        Some("history" | "report") if args.len() == 1 || args[1..] == ["--brief"] => {
            let format = |s| if args.len() == 2 { jobs::brief(s) } else { s };
            if args[0] == "history" {
                println!(
                    "{}",
                    json!(
                        jobs::history(file.parent().unwrap())?
                            .into_iter()
                            .map(format)
                            .collect::<Vec<_>>()
                    )
                );
            } else {
                println!("{}", format(jobs::current(file.parent().unwrap())?));
            }
        }
        Some("vm-guard") if args.len() == 2 => vm::guard(&vm_dir()?, args[1].parse()?)?,
        Some("guest") if args.len() > 1 => vm::guest(&vm_dir()?, &args[1..])?,
        Some("check") if args.len() >= 2 => {
            let mut opts = &args[2..];
            let profile = if opts.first().is_some_and(|s| !s.starts_with("--")) {
                let s = &opts[0];
                opts = &opts[1..];
                s.as_str()
            } else {
                "Auto"
            };
            let brief = opts.last().is_some_and(|s| s == "--brief");
            if brief {
                opts = &opts[..opts.len() - 1]
            }
            let pair = match opts {
                [] => None,
                [flag, a, b] if flag == "--junction" => Some((Path::new(a), Path::new(b))),
                _ => return Err(usage.into()),
            };
            let mut r = match jobs::check(
                file.parent().unwrap(),
                Path::new(&args[1]),
                profile,
                &cache()?,
                pair,
            ) {
                Ok(report) => report,
                Err(e) => {
                    if let Some(b) = e.downcast_ref::<check_path::Blocked>() {
                        b.0.clone()
                    } else {
                        return Err(e);
                    }
                }
            };
            if brief {
                scan::compact(&mut r)
            }
            println!("{r}");
            if r["status"] != "ok" {
                std::process::exit(1)
            }
        }
        Some("log") if (2..=4).contains(&args.len()) => {
            if args.len() > 2 {
                use windows::Win32::System::Threading::*;
                let seconds = args
                    .get(3)
                    .map(|s| s.parse::<u32>())
                    .transpose()?
                    .unwrap_or(300);
                if !(1..=86400).contains(&seconds) {
                    return Err("Timeout".into());
                }
                unsafe {
                    let h = OpenProcess(PROCESS_SYNCHRONIZE, false, args[2].parse()?)?;
                    let state = WaitForSingleObject(h, seconds * 1000);
                    windows::Win32::Foundation::CloseHandle(h)?;
                    if state != windows::Win32::Foundation::WAIT_OBJECT_0 {
                        return Err("Process wait failed or timed out".into());
                    }
                }
            }
            println!(
                "{}",
                if args[1] == "-" {
                    scan::summarize(std::io::stdin().lock(), 0)?
                } else {
                    scan::log(Path::new(&args[1]), 0)?
                }
            )
        }
        Some("start") if args.len() > 1 => {
            let mut session = window::start(&args[1..])?;
            if live {
                session["preview"] = json!(if session["windows"]
                    .as_array()
                    .is_some_and(|ws| ws.len() == 1)
                {
                    let mut d = session.clone();
                    d["Window"] = session["windows"][0]["Window"].clone();
                    if view::launch(&view::arguments(&d, 120)).is_ok() {
                        "requested"
                    } else {
                        "unavailable"
                    }
                } else {
                    "select_window"
                });
            }
            println!("{session}");
        }
        Some("stream") if args.len() == 7 => {
            let seconds = args[5].parse::<u64>()?;
            let delay = args[6].parse::<u64>()?;
            if !(1..=300).contains(&seconds) || !(1..=5).contains(&delay) {
                return Err("Invalid preview duration".into());
            }
            let q = json!({"desktop":{"Desktop":args[1],"ProcessId":args[2].parse::<u32>()?,"Window":args[3].parse::<u64>()?,"started":args[4].parse::<u64>()?,"image":true},"action":"shot","seconds":seconds,"delay":delay});
            window::worker(&q)?;
        }
        Some("window") if args.len() == 2 => {
            let c = read(Path::new(&args[1]))?;
            mcp::validate(&c)?;
            let mut q: Value = serde_json::from_reader(std::io::stdin().lock())?;
            if !q.is_object() {
                return Err("Expected request".into());
            }
            q["desktop"] = c.get("desktop").ok_or("Share a window first")?.clone();
            println!("{}", window::worker(&q)?)
        }
        Some("file-worker") => println!(
            "{}",
            mcp::file_worker(serde_json::from_reader(std::io::stdin().lock())?)?
        ),
        Some("window-worker") => println!(
            "{}",
            window::worker(&serde_json::from_reader(std::io::stdin().lock())?)?
        ),
        Some("init" | "compare" | "connect" | "share") => setup::run(&args)?,
        Some("mcp") if args.len() == 2 => mcp::serve(Some(Path::new(&args[1])), 0)?,
        Some("session-mcp") if args.len() == 2 => mcp::serve(None, args[1].parse()?)?,
        Some("appearance") if matches!(args.len(), 1 | 3) => {
            let mut cfg = settings(&file)?;
            if args.len() == 3 {
                cfg["theme"] = json!(args[1]);
                cfg["logo"] = json!(args[2]);
                persist(&file, &cfg)?;
            }
            println!("{}", json!({"theme":cfg["theme"],"logo":cfg["logo"]}));
        }
        Some("limits") if matches!(args.len(), 1 | 3) => {
            let mut cfg = settings(&file)?;
            if args.len() == 3 {
                cfg["cpuPercent"] = json!(args[1].parse::<u64>()?);
                cfg["memoryMiB"] = json!(args[2].parse::<u64>()?);
                persist(&file, &cfg)?;
            }
            println!(
                "{}",
                json!({"cpuPercent":cfg["cpuPercent"],"memoryMiB":cfg["memoryMiB"]})
            );
        }
        Some("mode") if args.len() <= 2 => {
            if let Some(mode) = args.get(1) {
                save(&file, "mode", json!(mode))?
            }
            println!("{}", settings(&file)?)
        }
        Some("settings" | "settings-check") => settings_ui::run(file, args[0] == "settings-check")?,
        Some("tray") => tray::run(file)?,
        Some("doctor") if args.len() == 1 => println!("{}", diagnostics(&file)),
        Some("welcome-check") => welcome::run(file, true, 25)?,
        Some("studio") | None => {
            let cfg = settings(&file)?;
            if start_in_monitor(&cfg) {
                if env::var_os("SIDELAB_TEST").is_none() {
                    view::launch_tray()?;
                }
                view::run(file, &["dashboard".into()], false, PathBuf::new())?;
            } else {
                welcome::run(file, false, 25)?;
            }
        }
        Some("welcome") => welcome::run(
            file,
            false,
            match args.get(1).map(String::as_str) {
                Some("folders") => 27,
                Some("connect") => 28,
                Some("sessions") => 29,
                _ => 25,
            },
        )?,
        _ => return Err(usage.into()),
    }
    Ok(())
}
#[test]
fn settings_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("display.json");
    assert!(start_in_monitor(&settings(&p).unwrap()));
    assert!(!start_in_monitor(
        &json!({"theme":"Studio","mode":"Headless"})
    ));
    assert!(!start_in_monitor(&json!({"theme":"Orbit","mode":"Auto"})));
    fs::write(&p, r#"{"mode":"Compact","idleMinutes":17}"#).unwrap();
    let mut cfg = settings(&p).unwrap();
    assert!(!start_in_monitor(&cfg));
    assert_eq!(cfg["theme"], "Studio");
    assert_eq!(cfg["logo"], "Titanium");
    for theme in appearance::THEMES {
        for logo in appearance::LOGOS {
            cfg["theme"] = json!(theme);
            cfg["logo"] = json!(logo);
            persist(&p, &cfg).unwrap();
            assert_eq!(settings(&p).unwrap(), cfg);
        }
    }
    for key in ["theme", "logo"] {
        assert!(save(&p, key, json!("unknown")).is_err());
        assert_eq!(settings(&p).unwrap(), cfg);
    }
    for mode in tray::MODES {
        save(&p, "mode", json!(mode)).unwrap();
        assert_eq!(settings(&p).unwrap()["mode"], mode);
    }
    assert!(save(&p, "frameSeconds", json!(0)).is_err());
    assert_eq!(settings(&p).unwrap()["frameSeconds"], 1)
}
