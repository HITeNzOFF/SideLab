use crate::{check_path::Root, *};
use sha2::{Digest, Sha256};
use std::io::Write;

pub const NAMES: [&str; 7] = [
    "Codex",
    "Claude Desktop",
    "Cursor",
    "VS Code",
    "Claude Code",
    "Other MCP client",
    "Gemini CLI",
];

pub fn location(id: usize) -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("USERPROFILE")?);
    let roaming = PathBuf::from(env::var_os("APPDATA")?);
    Some(match id {
        0 => env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"))
            .join("config.toml"),
        1 => roaming.join(r"Claude\claude_desktop_config.json"),
        2 => home.join(r".cursor\mcp.json"),
        3 => roaming.join(r"Code\User\mcp.json"),
        6 => home.join(r".gemini\settings.json"),
        _ => return None,
    })
}
pub fn detected(id: usize) -> bool {
    if id == 4 {
        return env::var_os("PATH").is_some_and(|p| {
            env::split_paths(&p).any(|d| {
                ["claude.exe", "claude.cmd"]
                    .iter()
                    .any(|name| d.join(name).is_file())
            })
        });
    }
    location(id).is_some_and(|p| p.parent().is_some_and(Path::is_dir))
}
pub fn fragment(id: usize, exe: &Path, path: &Path) -> Result<String> {
    registration(id, exe, "sidelab", "mcp", path)
}
fn registration(id: usize, exe: &Path, name: &str, cmd: &str, path: &Path) -> Result<String> {
    let server = json!({"command":exe,"args":[cmd,path]});
    let key = if id == 3 { "servers" } else { "mcpServers" };
    Ok(match id {
        0 => format!(
            "[mcp_servers.{name}]\ncommand = {}\nargs = {}\n",
            server["command"], server["args"]
        ),
        4 => format!(
            "claude mcp add --scope user --transport stdio {name} -- '{}' {cmd} '{}'",
            exe.to_string_lossy().replace('\'', "''"),
            path.to_string_lossy().replace('\'', "''")
        ),
        _ => serde_json::to_string_pretty(&json!({(key):{(name):server}}))?,
    })
}
pub fn target(dir: &Path, projects: &[PathBuf]) -> Result<PathBuf> {
    if projects.is_empty() || projects.len() > 16 {
        return Err("Select 1–16 folders.".into());
    }
    let mut v = json!({"projects":{},"details":false});
    for (i, project) in projects.iter().enumerate() {
        let root = Root::resolve(project, None)?;
        v["projects"][alias(i)] = json!({"path":root.path,"profile":"Auto"});
    }
    mcp::validate(&v)?;
    fs::create_dir_all(dir)?;
    scan::local(dir)?;
    let bytes = serde_json::to_vec_pretty(&v)?;
    let path = definition(dir, &bytes);
    if path.try_exists()? {
        if load(&path)?.as_bytes() != bytes {
            return Err("Existing project definition has changed.".into());
        }
    } else {
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(&bytes)?;
        f.persist_noclobber(&path)?;
    }
    Ok(path)
}
pub fn alias(i: usize) -> String {
    if i == 0 {
        "project".into()
    } else {
        format!("project{}", i + 1)
    }
}
fn definition(dir: &Path, bytes: &[u8]) -> PathBuf {
    let hash = format!("{:x}", Sha256::digest(bytes));
    dir.join(format!("project-{}.json", &hash[..16]))
}
fn load(path: &Path) -> Result<String> {
    use std::io::Read;
    check_path::disk(path)?;
    scan::local(path)?;
    let mut s = String::new();
    check_path::file(path)?
        .take(8388609)
        .read_to_string(&mut s)?;
    if s.len() > 8388608 {
        return Err("Settings too large".into());
    }
    Ok(s)
}
fn key(id: usize) -> &'static str {
    if id == 3 { "servers" } else { "mcpServers" }
}
const CUSTOM: &str = "Custom or external SideLab entry. Manage it in the client.";
fn managed(id: usize, text: &str, exe: &Path) -> Result<Option<PathBuf>> {
    let Some(path) = entry(id, text, exe, "sidelab", "mcp")? else {
        return Ok(None);
    };
    let dir = exe.parent().ok_or(CUSTOM)?.join("work/projects");
    if path.parent() != Some(dir.as_path()) {
        return Err(CUSTOM.into());
    }
    Ok(Some(path))
}
fn entry(id: usize, text: &str, exe: &Path, name: &str, cmd: &str) -> Result<Option<PathBuf>> {
    let text = text.trim_start_matches('\u{feff}');
    let path = if id == 0 {
        let doc = toml_edit::Document::parse(text).map_err(|_| "Invalid TOML")?;
        let Some(item) = doc.get("mcp_servers").and_then(|v| v.get(name)) else {
            return Ok(None);
        };
        let table = item.as_table().ok_or(CUSTOM)?;
        let args = table.get("args").and_then(|v| v.as_array()).ok_or(CUSTOM)?;
        if table.len() != 2
            || table.get("command").and_then(|v| v.as_str()) != exe.to_str()
            || args.len() != 2
            || args.get(0).and_then(|v| v.as_str()) != Some(cmd)
        {
            return Err(CUSTOM.into());
        }
        PathBuf::from(args.get(1).and_then(|v| v.as_str()).ok_or(CUSTOM)?)
    } else {
        let cfg: Value = serde_json::from_str(text)
            .map_err(|_| "Expected plain JSON. Use Copy config for JSON with comments.")?;
        let Some(entry) = cfg[key(id)].get(name) else {
            return Ok(None);
        };
        let p = entry["args"][1].as_str().ok_or(CUSTOM)?;
        if *entry != json!({"command":exe,"args":[cmd,p]}) {
            return Err(CUSTOM.into());
        }
        PathBuf::from(p)
    };
    Ok(Some(path))
}
fn folders(path: &Path) -> Result<Vec<PathBuf>> {
    let text = load(path)?;
    if definition(path.parent().ok_or(CUSTOM)?, text.as_bytes()) != path {
        return Err(CUSTOM.into());
    }
    let v: Value = serde_json::from_str(&text)?;
    mcp::validate(&v)?;
    let n = v["projects"].as_object().ok_or(CUSTOM)?.len();
    if !(1..=16).contains(&n) || v["details"] != false || v.as_object().ok_or(CUSTOM)?.len() != 2 {
        return Err(CUSTOM.into());
    }
    (0..n)
        .map(|i| {
            Ok(PathBuf::from(
                v["projects"][alias(i)]["path"].as_str().ok_or(CUSTOM)?,
            ))
        })
        .collect()
}
pub fn configured(id: usize) -> Result<Vec<PathBuf>> {
    if let Some(path) = location(id) {
        if path.try_exists()? {
            if let Some(target) = managed(id, &load(&path)?, &env::current_exe()?)? {
                return folders(&target);
            }
        }
    }
    Ok(vec![])
}
fn edit(id: usize, text: &str, part: Option<&str>, name: &str) -> Result<String> {
    if id == 0 {
        let mut doc = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|_| "Invalid TOML")?;
        if let Some(fragment) = part {
            let new = fragment.parse::<toml_edit::DocumentMut>()?;
            if !doc.contains_key("mcp_servers") {
                return Ok(format!("{text}\n{fragment}"));
            }
            let table = doc["mcp_servers"].as_table_mut().ok_or(CUSTOM)?;
            if let Some(prev) = table.get_mut(name) {
                prev["args"] = new["mcp_servers"][name]["args"].clone();
            } else {
                table.insert(name, new["mcp_servers"][name].clone());
            }
        } else {
            doc["mcp_servers"]
                .as_table_mut()
                .ok_or(CUSTOM)?
                .remove(name);
        }
        let updated = doc.to_string();
        toml_edit::Document::parse(&updated)?;
        return Ok(updated);
    }
    let mut cfg: Value = serde_json::from_str(text)?;
    let root = cfg.as_object_mut().ok_or("Expected a JSON object.")?;
    let servers = root
        .entry(key(id))
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("Expected a server map.")?;
    if let Some(fragment) = part {
        servers.insert(
            name.into(),
            serde_json::from_str::<Value>(fragment)?[key(id)][name].clone(),
        );
    } else {
        servers.remove(name);
    }
    Ok(serde_json::to_string_pretty(&cfg)?)
}
pub fn install(id: usize, path: &Path, previous: &[PathBuf], target: Option<&Path>) -> Result<()> {
    update(id, path, previous, target, &env::current_exe()?)
}
fn update(
    id: usize,
    path: &Path,
    previous: &[PathBuf],
    target: Option<&Path>,
    exe: &Path,
) -> Result<()> {
    change(id, path, |original| {
        let current = managed(id, &original, exe)?;
        let old = current
            .as_deref()
            .map(folders)
            .transpose()?
            .unwrap_or_default();
        if old != previous || (old.is_empty() && target.is_none()) {
            return Err("Settings changed. Select the client again.".into());
        }
        let part = target.map(|p| fragment(id, exe, p)).transpose()?;
        let updated = edit(
            id,
            original.trim_start_matches('\u{feff}'),
            part.as_deref(),
            "sidelab",
        )?;
        if managed(id, &updated, exe)?.as_deref() != target {
            return Err("Could not verify settings".into());
        }
        if current.as_deref() == target {
            return Ok(None);
        }
        Ok(Some(updated))
    })
}
pub fn session_fragment(id: usize) -> Result<String> {
    registration(
        id,
        &env::current_exe()?,
        "sidelab_window",
        "session-mcp",
        Path::new(&id.to_string()),
    )
}
pub fn session_client(id: usize, path: &Path, exe: &Path, enable: bool) -> Result<()> {
    let name = "sidelab_window";
    let cmd = "session-mcp";
    let arg = PathBuf::from(id.to_string());
    change(id, path, |original| {
        let old = entry(id, original, exe, name, cmd)?;
        if old.as_ref().is_some_and(|p| p != &arg) {
            return Err(CUSTOM.into());
        }
        if old.is_some() == enable {
            return Ok(None);
        }
        let part = enable
            .then(|| registration(id, exe, name, cmd, &arg))
            .transpose()?;
        let updated = edit(
            id,
            original.trim_start_matches('\u{feff}'),
            part.as_deref(),
            name,
        )?;
        if entry(id, &updated, exe, name, cmd)? != enable.then_some(arg) {
            return Err("Could not verify settings".into());
        }
        Ok(Some(updated))
    })
}
fn change(
    id: usize,
    path: &Path,
    apply: impl FnOnce(&str) -> Result<Option<String>>,
) -> Result<()> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let dir = path.parent().ok_or("Invalid location")?;
    check_path::disk(path)?;
    scan::local(dir)?;
    let mut original = String::new();
    let mut guard = None;
    if path.try_exists()? {
        scan::local(path)?;
        let mut f = scan::single(
            fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
                .open(path)?,
        )?;
        if f.metadata()?.len() > 8388608 {
            return Err("Settings too large".into());
        }
        f.read_to_string(&mut original)?;
        guard = Some(f);
    } else if id != 0 {
        original = "{}".into();
    }
    let Some(updated) = apply(&original)? else {
        return Ok(());
    };
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(updated.as_bytes())?;
    f.as_file().sync_all()?;
    if guard.is_none() {
        f.persist_noclobber(path)?;
        return Ok(());
    }
    // The OS backs up the file actually displaced, including any last-moment rename.
    let bak = tempfile::Builder::new()
        .prefix("sidelab-")
        .suffix(".bak")
        .tempfile_in(dir)?;
    let backup = bak.path().to_owned();
    bak.close()?;
    let tmp = f.into_temp_path();
    if load(path)? != original {
        return Err("Settings changed. Retry.".into());
    }
    let wide = |p: &Path| tray::wide(&p.to_string_lossy());
    if unsafe {
        ReplaceFileW(
            wide(path).as_ptr(),
            wide(&tmp).as_ptr(),
            wide(&backup).as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    if load(&backup)? != original || load(path)? != updated {
        return Err(format!(
            "Concurrent edit detected. Review the file and backup: {}",
            backup.display()
        )
        .into());
    }
    Ok(())
}
#[test]
fn custom_settings_are_preserved() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let exe = dir.join("SideLab.exe");
    let store = dir.join("work/projects");
    let dirs = [dir.to_owned()];
    assert!(target(&store, &[]).is_err());
    assert!(target(&store, &vec![dir.to_owned(); 17]).is_err());
    let path = target(&store, &dirs)?;
    let file = dir.join("client.json");
    let original = fragment(1, &exe, &path)?;
    let mut custom: Value = serde_json::from_str(&original)?;
    custom["mcpServers"]["sidelab"]["enabled"] = json!(false);
    fs::write(&file, custom.to_string())?;
    assert!(update(1, &file, &dirs, None, &exe).is_err());
    assert_eq!(load(&file)?, custom.to_string());
    fs::write(&file, &original)?;
    fs::write(&path, "{}")?;
    assert!(update(1, &file, &dirs, None, &exe).is_err());
    assert_eq!(load(&file)?, original);
    assert!(target(&store, &dirs).is_err());
    assert_eq!(load(&path)?, "{}");
    Ok(())
}
#[test]
fn existing_servers_survive() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let exe = dir.join("Тест app.exe");
    let store = dir.join("work/projects");
    let one = vec![dir.to_owned()];
    let first = target(&store, &one)?;
    let two = vec![dir.to_owned(), store.clone()];
    let next = target(&store, &two)?;
    for id in [0, 1, 2, 3, 6] {
        let file = dir.join(format!("config{id}"));
        let previous = match id {
            0 => "# note\n[mcp_servers.previous]\ncommand='keep'",
            3 => r#"{"servers":{"previous":"keep"}}"#,
            _ => r#"{"mcpServers":{"previous":"keep"}}"#,
        };
        fs::write(&file, previous)?;
        update(id, &file, &[], Some(&first), &exe)?;
        let new = load(&file)?;
        assert!(new.contains("previous") && new.contains("sidelab"));
        assert!(update(id, &file, &[], Some(&next), &exe).is_err());
        assert!(update(id, &file, &one, None, &dir.join("other.exe")).is_err());
        assert_eq!(load(&file)?, new);
        let writer = fs::OpenOptions::new().write(true).open(&file)?;
        assert!(update(id, &file, &one, Some(&next), &exe).is_err());
        drop(writer);
        update(id, &file, &one, Some(&next), &exe)?;
        assert_eq!(folders(&managed(id, &load(&file)?, &exe)?.unwrap())?, two);
        session_client(id, &file, &exe, true)?;
        let shared = load(&file)?;
        assert!(shared.contains("session-mcp") && shared.contains("previous"));
        session_client(id, &file, &exe, true)?;
        assert!(session_client(id, &file, &dir.join("other.exe"), false).is_err());
        assert_eq!(shared, load(&file)?);
        session_client(id, &file, &exe, false)?;
        assert_eq!(managed(id, &load(&file)?, &exe)?, Some(next.clone()));
        update(id, &file, &two, None, &exe)?;
        let final_text = load(&file)?;
        assert!(final_text.contains("keep") && !final_text.contains("sidelab"));
        if id == 0 {
            assert!(final_text.contains("# note"));
        }
    }
    assert!(managed(1, "{broken", &exe).is_err());
    assert!(managed(0, "[broken", &exe).is_err());
    assert_eq!(
        fs::read_dir(dir)?
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
            .count(),
        5 * 5 // Five clients, three folder changes and two window registration changes each.
    );
    Ok(())
}
pub fn probe(path: &Path) -> Result<()> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let cfg = read(path)?;
    mcp::validate(&cfg)?;
    let mut child = Command::new(env::current_exe()?)
        .arg("mcp")
        .arg(path)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let request = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"SideLab\",\"version\":\"1\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"list_targets\",\"arguments\":{}}}\n"
    );
    let sent = child.stdin.take().unwrap().write_all(request.as_bytes());
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(3) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("MCP timeout".into());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    sent?;
    let result = child.wait_with_output()?;
    let data = std::str::from_utf8(&result.stdout)?;
    let mut replies = data.lines();
    let init: Value = serde_json::from_str(replies.next().ok_or("Missing MCP response")?)?;
    let list: Value = serde_json::from_str(replies.next().ok_or("Missing targets")?)?;
    let targets: Value = serde_json::from_str(
        list["result"]["content"][0]["text"]
            .as_str()
            .ok_or("MCP unavailable")?,
    )?;
    if !result.status.success()
        || init["result"]["serverInfo"]["version"] != env!("CARGO_PKG_VERSION")
        || targets["details"] != false
        || targets["projects"]
            .as_object()
            .ok_or("Missing projects")?
            .keys()
            .ne(cfg["projects"].as_object().ok_or("No projects")?.keys())
    {
        return Err("MCP target mismatch".into());
    }
    Ok(())
}
