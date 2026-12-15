use crate::*;
use std::io::Read;
fn data(p: &str) -> Result<Vec<u8>> {
    let mut b = vec![];
    scan::open(Path::new(p))?
        .take(8388609)
        .read_to_end(&mut b)?;
    if b.len() > 8388608 {
        return Err("File over 8 MiB".into());
    }
    Ok(b)
}
pub fn run(a: &[String]) -> Result<()> {
    let path = Path::new(a.get(1).ok_or("Expected config path")?);
    match a[0].as_str() {
        "compare" if a.len() == 3 => {
            formats::validate(Path::new("table.txt"), &data(&a[2])?, Some(&data(&a[1])?))?;
            println!("verified")
        }
        "init" if a.len() <= 4 => {
            let mut v = json!({"projects":{},"logs":{},"details":false});
            if let Some(p) = a.get(2) {
                let root = Path::new(p);
                scan::local(root)?;
                if !root.is_dir() {
                    return Err("Expected project directory".into());
                }
                v["projects"]["project"] = json!({"path":p,"profile":"Auto"})
            }
            if let Some(p) = a.get(3) {
                scan::open(Path::new(p))?;
                v["logs"]["log"] = json!({"path":p})
            }
            mcp::validate(&v)?;
            serde_json::to_writer_pretty(fs::File::create_new(path)?, &v)?;
        }
        "connect" if a.len() <= 3 => {
            let p = std::path::absolute(path)?;
            scan::local(&p)?;
            mcp::validate(&read(&p)?)?;
            let exe = env::current_exe()?;
            let server = json!({"command":exe,"args":["mcp",p]});
            let out = match a.get(2).map(String::as_str).unwrap_or("json") {
                "json" | "claude" => json!({"mcpServers":{"sidelab":server}}),
                "vscode" => json!({"servers":{"sidelab":server}}),
                "codex" => {
                    println!(
                        "[mcp_servers.sidelab]\ncommand = {}\nargs = {}",
                        server["command"], server["args"]
                    );
                    return Ok(());
                }
                _ => return Err("Expected json, claude, vscode or codex".into()),
            };
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        "share"
            if a.len() >= 3
                && a[3..]
                    .iter()
                    .all(|x| matches!(x.as_str(), "--actions" | "--image")) =>
        {
            let mut v = read(path)?;
            mcp::validate(&v)?;
            let w = a[2].parse::<u64>()?;
            let session: Value = serde_json::from_reader(std::io::stdin().lock())?;
            if !session["windows"]
                .as_array()
                .is_some_and(|xs| xs.iter().any(|x| x["Window"] == w))
            {
                return Err("Window not in session".into());
            }
            v["desktop"] = json!({"Desktop":session["Desktop"],"ProcessId":session["ProcessId"],"Window":w,"started":session["started"],"image":a[3..].iter().any(|x|x=="--image"),"actions":a[3..].iter().any(|x|x=="--actions")});
            mcp::validate(&v)?;
            window::worker(&json!({"desktop":v["desktop"],"action":"tree"}))?;
            let mut tmp = tempfile::NamedTempFile::new_in(
                std::path::absolute(path)?
                    .parent()
                    .ok_or("Config directory")?,
            )?;
            serde_json::to_writer_pretty(&mut tmp, &v)?;
            tmp.persist(path)?;
        }
        _ => return Err("Invalid setup arguments".into()),
    }
    Ok(())
}
