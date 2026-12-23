use crate::*;
use std::os::windows::fs::OpenOptionsExt;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ};

fn load(path: &Path) -> Result<Value> {
    scan::local(path)?;
    let f = check_path::file(path)?;
    if f.metadata()?.len() > 4096 {
        return Err("Invalid session".into());
    }
    Ok(serde_json::from_reader(f)?)
}
fn save(path: &Path, d: &Value, temporary: bool) -> Result<fs::File> {
    let dir = path.parent().ok_or("Session directory")?;
    fs::create_dir_all(dir)?;
    scan::local(dir)?;
    let mut opts = fs::OpenOptions::new();
    if temporary {
        // Windows removes the grant even when Studio crashes. No edit or rename while shared.
        opts.custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .share_mode(FILE_SHARE_READ);
    }
    let mut f = opts.write(true).create_new(true).open(path)?;
    serde_json::to_writer(&mut f, d)?;
    Ok(f)
}
pub fn current(client: usize) -> Result<Value> {
    let path = env::current_exe()?
        .with_file_name("work")
        .join("window-grant.json");
    validated(&path, Some(client))
}
pub fn shared(file: &Path) -> bool {
    validated(&file.with_file_name("window-grant.json"), None).is_ok()
}
fn validated(path: &Path, expected: Option<usize>) -> Result<Value> {
    let d = load(path)?;
    if !d["client"].is_u64()
        || expected.is_some_and(|client| d["client"] != client)
        || d["grant"].as_str().is_none_or(str::is_empty)
    {
        return Err("Not shared".into());
    }
    let owner = u32::try_from(d["owner"].as_u64().ok_or("Missing owner")?)?;
    if d["ownerStart"] != window::created(owner)? {
        return Err("Studio closed".into());
    }
    let pid = u32::try_from(d["ProcessId"].as_u64().ok_or("Missing application")?)?;
    if d["started"] != window::created(pid)? {
        return Err("Application closed".into());
    }
    let cfg = json!({"desktop":d});
    mcp::validate(&cfg)?;
    if !window::present(&cfg["desktop"])? {
        return Err("Window closed".into());
    }
    Ok(cfg)
}
pub fn check(d: &Value) -> Result<()> {
    if d.get("grant").is_some() {
        let id = d["client"].as_u64().ok_or("Client")? as usize;
        if current(id)?["desktop"] != *d {
            return Err("Access revoked".into());
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct Session {
    pub client: usize,
    pub window: Value,
    pub title: String,
    pub grant: Option<fs::File>,
    pub starting: Option<std::thread::JoinHandle<std::result::Result<Value, String>>>,
}
impl Session {
    pub fn running(&self) -> bool {
        self.window["ProcessId"]
            .as_u64()
            .and_then(|p| window::created(p as u32).ok())
            .is_some_and(|t| self.window["started"] == t)
    }
    pub fn reset(&mut self) {
        self.grant = None;
        self.window["actions"] = json!(false);
        self.window["image"] = json!(false);
    }
    pub fn select(&mut self, w: &Value) {
        self.reset();
        self.window["Window"] = w["Window"].clone();
        self.title = w["Title"]
            .as_str()
            .unwrap_or("")
            .replace(char::is_control, " ");
    }
    pub fn request(&self, action: &str) -> Result<Value> {
        let mut d = self.window.clone();
        d["actions"] = json!(action == "close");
        mcp::run_worker(
            "window-worker",
            &json!({"action":action,"desktop":d,"title":self.title}),
            4,
        )
    }
    pub fn restore(file: &Path, client: usize) -> Result<Self> {
        let path = file.with_file_name("window-local.json");
        let mut s = Self {
            client,
            ..Default::default()
        };
        if !path.try_exists()? {
            return Ok(s);
        }
        let d = load(&path)?;
        s.window = json!({"Desktop":d["Desktop"],"ProcessId":d["ProcessId"],"Window":d["Window"],"started":d["started"],"actions":false,"image":false});
        mcp::validate(&json!({"desktop":s.window}))?;
        if !s.running() {
            fs::remove_file(path)?;
            s.window = Value::Null;
        } else if let Ok(rows) = s.request("list") {
            if let Some(w) = rows
                .as_array()
                .and_then(|ws| ws.iter().find(|w| w["Window"] == s.window["Window"]))
            {
                s.select(w)
            }
        }
        Ok(s)
    }
    pub fn remember(&mut self, file: &Path, mut d: Value) -> Result<()> {
        let windows = d
            .as_object_mut()
            .and_then(|o| o.remove("windows"))
            .ok_or("No windows")?;
        self.window = d;
        self.select(&windows[0]);
        save(
            &file.with_file_name("window-local.json"),
            &self.window,
            false,
        )?;
        Ok(())
    }
    pub fn verify_selected(&self) -> Result<()> {
        let rows = self.request("windows")?;
        if self.title.is_empty()
            || !rows.as_array().is_some_and(|ws| {
                ws.iter()
                    .any(|w| w["Window"] == self.window["Window"] && w["Title"] == self.title)
            })
        {
            return Err("Window changed. Select it again.".into());
        }
        Ok(())
    }
    pub fn share(&mut self, file: &Path) -> Result<()> {
        self.verify_selected()?;
        let mut d = self.window.clone();
        let owner = std::process::id();
        d["owner"] = json!(owner);
        d["ownerStart"] = json!(window::created(owner)?);
        d["client"] = json!(self.client);
        d["grant"] = json!(format!(
            "{:032x}",
            unsafe { windows::Win32::System::Com::CoCreateGuid()? }.to_u128()
        ));
        let f = save(&file.with_file_name("window-grant.json"), &d, true)?;
        check(&d)?;
        self.grant = Some(f);
        Ok(())
    }
}
#[test]
fn grant_lifetime() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let p = temp.path().join("grant.json");
    let d = json!({"client":1});
    let handle = save(&p, &d, true)?;
    assert_eq!(load(&p)?, d);
    assert!(fs::write(&p, "{}").is_err());
    assert!(save(&p, &d, true).is_err());
    drop(handle);
    assert!(!p.try_exists()?);
    Ok(())
}
