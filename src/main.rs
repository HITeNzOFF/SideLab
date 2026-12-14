mod formats;
mod mcp;
mod scan;
mod tray;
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
    let mut d = json!({"mode":"Auto","idleMinutes":5,"frameSeconds":1});
    if path.try_exists()? {
        for (k, v) in read(path)?.as_object().ok_or("Bad settings")? {
            let valid = match k.as_str() {
                "mode" => tray::MODES.contains(&v.as_str().unwrap_or_default()),
                "idleMinutes" => (1..=120).contains(&v.as_u64().unwrap_or(0)),
                "frameSeconds" => (1..=5).contains(&v.as_u64().unwrap_or(0)),
                _ => false,
            };
            if !valid {
                return Err("Invalid display setting".into());
            }
            d[k] = v.clone()
        }
    }
    Ok(d)
}
fn save(path: &Path, key: &str, v: Value) -> Result<()> {
    let mut d = settings(path)?;
    d[key] = v;
    let dir = path.parent().ok_or("No settings directory")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, &d)?;
    settings(tmp.path())?;
    tmp.persist(path)?;
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let file = env::current_exe()?
        .parent()
        .unwrap()
        .join("work/display.json");
    let usage = "Use start EXE [ARG...] | tray | mode [Auto|Compact|Window|Second|Headless] | log FILE | check DIRECTORY [PROFILE] | mcp CONFIG";
    match args.first().map(String::as_str) {
        Some("check") if (2..=3).contains(&args.len()) => {
            let r = scan::check(
                Path::new(&args[1]),
                args.get(2).map(String::as_str).unwrap_or("Auto"),
                4,
                &cache()?,
            )?;
            println!("{r}");
            if r["status"] != "ok" {
                std::process::exit(1)
            }
        }
        Some("log") if args.len() == 2 => println!("{}", scan::log(Path::new(&args[1]), 0)?),
        Some("start") if args.len() > 1 => println!("{}", window::start(&args[1..])?),
        Some("stream") if args.len() == 7 => {
            let seconds = args[5].parse::<u64>()?;
            let delay = args[6].parse::<u64>()?;
            if !(1..=300).contains(&seconds) || !(1..=5).contains(&delay) {
                return Err("Invalid preview duration".into());
            }
            let q = json!({"desktop":{"Desktop":args[1],"ProcessId":args[2].parse::<u32>()?,"Window":args[3].parse::<u64>()?,"started":args[4].parse::<u64>()?,"image":true},"action":"shot","seconds":seconds,"delay":delay});
            window::worker(&q)?;
        }
        Some("window-worker") => println!(
            "{}",
            window::worker(&serde_json::from_reader(std::io::stdin().lock())?)?
        ),
        Some("mcp") if args.len() == 2 => mcp::serve(read(Path::new(&args[1]))?)?,
        Some("mode") if args.len() <= 2 => {
            if let Some(mode) = args.get(1) {
                save(&file, "mode", json!(mode))?
            }
            println!("{}", settings(&file)?)
        }
        Some("tray") | None => tray::run(file)?,
        _ => return Err(usage.into()),
    }
    Ok(())
}
#[test]
fn settings_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("display.json");
    for mode in tray::MODES {
        save(&p, "mode", json!(mode)).unwrap();
        assert_eq!(settings(&p).unwrap()["mode"], mode);
    }
    assert!(save(&p, "frameSeconds", json!(0)).is_err());
    assert_eq!(settings(&p).unwrap()["frameSeconds"], 1)
}
