use crate::{check_path::Root, *};
use sha2::{Digest, Sha256};
use std::io::Write;

pub const NAMES: [&str; 6] = [
    "Codex",
    "Claude Desktop",
    "Cursor",
    "VS Code",
    "Claude Code",
    "Other MCP client",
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
    let server = json!({"command":exe,"args":["mcp",path]});
    let key = if id == 3 { "servers" } else { "mcpServers" };
    Ok(match id {
        0 => format!(
            "[mcp_servers.sidelab]\ncommand = {}\nargs = {}\n",
            server["command"], server["args"]
        ),
        4 => format!(
            "claude mcp add --scope user --transport stdio sidelab -- '{}' mcp '{}'",
            exe.to_string_lossy().replace('\'', "''"),
            path.to_string_lossy().replace('\'', "''")
        ),
        _ => serde_json::to_string_pretty(&json!({(key):{"sidelab":server}}))?,
    })
}
pub fn target(dir: &Path, project: &Path) -> Result<PathBuf> {
    let root = Root::resolve(project, None)?;
    let v = json!({"projects":{"project":{"path":root.path,"profile":"Auto"}},"details":false});
    mcp::validate(&v)?;
    fs::create_dir_all(dir)?;
    scan::local(dir)?;
    let bytes = serde_json::to_vec_pretty(&v)?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let path = dir.join(format!("project-{}.json", &hash[..16]));
    if path.try_exists()? {
        scan::open(&path)?;
        if fs::read(&path)? != bytes {
            return Err("Existing project definition has changed.".into());
        }
    } else {
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(&bytes)?;
        f.persist_noclobber(&path)?;
    }
    Ok(path)
}
fn merge(id: usize, old: &str, part: &str) -> Result<String> {
    let conflict = "SideLab is already configured. Existing settings were kept.";
    if id == 0 {
        let parse = |text: &str| {
            toml_edit::Document::parse(text.to_owned())
                .map_err(|_| "Invalid TOML. Settings were kept.")
        };
        if parse(old)?
            .get("mcp_servers")
            .and_then(|v| v.get("sidelab"))
            .is_some()
        {
            return Err(conflict.into());
        }
        let result = format!("{old}\n{part}");
        parse(&result)?;
        return Ok(result);
    }
    let key = if id == 3 { "servers" } else { "mcpServers" };
    let mut cfg: Value = serde_json::from_str(old)
        .map_err(|_| "Expected plain JSON. Use Copy config for JSON with comments.")?;
    let root = cfg.as_object_mut().ok_or("Expected a JSON object.")?;
    let servers = root
        .entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("Expected a server map.")?;
    if servers.contains_key("sidelab") {
        return Err(conflict.into());
    }
    servers.insert(
        "sidelab".into(),
        serde_json::from_str::<Value>(part)?[key]["sidelab"].clone(),
    );
    Ok(serde_json::to_string_pretty(&cfg)?)
}
pub fn install(id: usize, path: &Path, part: &str) -> Result<()> {
    let dir = path.parent().ok_or("Invalid location")?;
    check_path::disk(path)?;
    scan::local(dir)?;
    let exists = path.try_exists()?;
    let original = if exists {
        if scan::open(path)?.metadata()?.len() > 8 * 1024 * 1024 {
            return Err("Settings too large".into());
        }
        fs::read_to_string(path)?
    } else if id == 0 {
        String::new()
    } else {
        "{}".into()
    };
    let updated = merge(id, original.trim_start_matches('\u{feff}'), part)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(updated.as_bytes())?;
    if exists {
        let mut bak = tempfile::Builder::new()
            .prefix("sidelab-")
            .suffix(".bak")
            .tempfile_in(dir)?;
        bak.write_all(original.as_bytes())?;
        bak.keep()?;
        if fs::read_to_string(path)? != original {
            return Err("Settings changed. Retry.".into());
        }
        f.persist(path)?;
    } else {
        f.persist_noclobber(path)?;
    }
    Ok(())
}
#[test]
fn existing_servers_survive() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let target = target(dir, dir).unwrap();
    assert_eq!(read(&target).unwrap()["details"], false);
    for id in 0..4 {
        let f = dir.join(format!("config{id}"));
        let original = match id {
            0 => "# note\n[mcp_servers.previous]\ncommand='keep'",
            3 => r#"{"servers":{"previous":"keep"}}"#,
            _ => r#"{"mcpServers":{"previous":"keep"}}"#,
        };
        fs::write(&f, original).unwrap();
        let fragment = fragment(id, &dir.join("Тест app.exe"), &target).unwrap();
        install(id, &f, &fragment).unwrap();
        let new = fs::read_to_string(&f).unwrap();
        assert!(new.contains("previous") && new.contains("sidelab"));
        assert!(install(id, &f, &fragment).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), new);
    }
    assert!(merge(2, "{broken", "{}").is_err());
    assert!(merge(0, "[broken", "").is_err());
}
