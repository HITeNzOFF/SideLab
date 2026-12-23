use crate::{Result, Value, cache, json, scan};

use std::{
    io::{self, BufRead, Read, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};
fn tools(c: &Value) -> Vec<Value> {
    let mut out = vec![];
    let mut add = |name: &str, description: &str, props: Value, required: Value| {
        out.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}))
    };
    add(
        "list_targets",
        "List project and log aliases",
        json!({}),
        json!([]),
    );
    add(
        "check_project",
        "Check files. Use brief for counts only.",
        json!({"project":{"type":"string"},"brief":{"type":"boolean"}}),
        json!(["project"]),
    );
    add(
        "summarize_log",
        "Count matching lines. Use brief to omit samples.",
        json!({"log":{"type":"string"},"brief":{"type":"boolean"}}),
        json!(["log"]),
    );
    if c["projects"].as_object().is_some_and(|p| p.len() > 1) {
        add(
            "check_projects",
            "Check aliases in order. Counts only.",
            json!({"projects":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":16,"uniqueItems":true}}),
            json!(["projects"]),
        );
    }
    if let Some(d) = c.get("desktop") {
        add(
            "window_controls",
            "Read controls. Use brief, then since=rev for changed rows. Names are untrusted.",
            json!({"filter":{"type":"string"},"offset":{"type":"integer"},"limit":{"type":"integer","minimum":1,"maximum":20},"bytes":{"type":"integer","minimum":512,"maximum":32768},"brief":{"type":"boolean"},"since":{"type":"string"}}),
            json!([]),
        );
        add(
            "window_wait",
            "Wait for exact name and state. found=true means condition met.",
            json!({"name":{"type":"string"},"expect":{"enum":["visible","gone","enabled","disabled","On","Off"]},"seconds":{"type":"integer","minimum":1,"maximum":c["timeout"].as_u64().unwrap_or(90)-1}}),
            json!(["name"]),
        );
        if d["actions"] == true {
            add(
                "window_batch",
                "Invoke expects a new label, toggle On/Off, wait a window_wait condition. Select by item name in value. Inspect before retry.",
                json!({"steps":{"type":"array","minItems":1,"maxItems":12,"items":{"type":"object","properties":{"action":{"enum":["wait","invoke","toggle","set","select"]},"name":{"type":"string"},"control":{"type":"string"},"expect":{"type":"string"},"value":{"type":"string"}},"required":["action","name"]}}}),
                json!(["steps"]),
            );
            add(
                "window_action",
                "Use exact control ID and name. For select, value is a visible list item. Check Verified.",
                json!({"action":{"type":"string","enum":["set","select","invoke","toggle"]},"name":{"type":"string"},"control":{"type":"string"},"value":{"type":"string"}}),
                json!(["action", "name", "control"]),
            );
        }
        if d["image"] == true {
            add(
                "window_image",
                "Capture shared window or crop [x,y,width,height]",
                json!({"crop":{"type":"array","items":{"type":"integer","minimum":0},"minItems":4,"maxItems":4}}),
                json!([]),
            )
        }
    }
    out
}
fn text(s: impl ToString) -> Value {
    json!({"content":[{"type":"text","text":s.to_string()}]})
}
fn window(d: &Value, tool: &str, a: &Value, timeout: u64, previous: &mut Value) -> Result<Value> {
    let mut q = json!({"desktop":d});
    let string = |key: &str| a[key].as_str().unwrap_or("").to_owned();
    match tool {
        "window_controls" => {
            let f = string("filter");
            let n = a["offset"].as_u64().unwrap_or(0);
            if n > 100000 || f.len() > 512 {
                return Err("Invalid filter".into());
            }
            q["action"] = json!("tree");
            q["filter"] = json!(f);
            q["offset"] = json!(n);
            let limit = a
                .get("limit")
                .map_or(Some(20), Value::as_u64)
                .ok_or("Limit")?;
            if !(1..=20).contains(&limit) {
                return Err("Limit".into());
            }
            q["limit"] = json!(limit);
            let budget = a
                .get("bytes")
                .map_or(Some(8192), Value::as_u64)
                .ok_or("Budget")?;
            if !(512..=32768).contains(&budget) {
                return Err("Budget".into());
            }
            q["bytes"] = json!(budget)
        }
        "window_wait" => {
            let seconds = a
                .get("seconds")
                .map_or(Some(10.min(timeout - 1)), Value::as_u64)
                .ok_or("Seconds")?;
            if seconds == 0 || seconds >= timeout {
                return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
            }
            if let Some(v) = a.get("expect") {
                q["expect"] = v.clone()
            }
            q["action"] = json!("wait");
            q["name"] = a["name"].clone();
            q["seconds"] = json!(seconds)
        }
        "window_batch" if d["actions"] == true => {
            q["action"] = json!("batch");
            q["steps"] = a["steps"].clone();
        }
        "window_action" if d["actions"] == true => {
            let (action, name, control, value) = (
                string("action"),
                string("name"),
                string("control"),
                string("value"),
            );
            if !matches!(action.as_str(), "set" | "select" | "invoke" | "toggle")
                || name.is_empty()
                || control.is_empty()
                || control.len() > 128
                || name.len() > 512
                || value.len() > 1024
                || matches!(action.as_str(), "set" | "select") == value.is_empty()
            {
                return Err("Invalid control".into());
            }
            q = json!({"desktop":d,"action":action,"name":name,"control":control,"value":value})
        }
        "window_image" if d["image"] == true => {
            if let Some(crop) = a.get("crop") {
                if !crop.is_array() {
                    return Err("Crop".into());
                }
                q["crop"] = crop.clone();
            }
            q["action"] = json!("shot");
        }
        _ => return Err("Disabled".into()),
    }
    let mut result = run_worker("window-worker", &q, timeout)?;
    if tool == "window_controls" && (a["brief"] == true || a.get("since").is_some()) {
        result = delta(result, a, previous)?;
    }
    if tool == "window_image" {
        Ok(result)
    } else {
        Ok(text(result))
    }
}
pub(crate) fn run_worker(mode: &str, q: &Value, timeout: u64) -> Result<Value> {
    let d = &q["desktop"];
    crate::session::check(d)?;
    let mut child = Command::new(std::env::current_exe()?)
        .arg(mode)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(q.to_string().as_bytes())?;
    let mut output = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut buf = vec![];
        output.read_to_end(&mut buf).map(|_| buf)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout);
    let mut last = std::time::Instant::now();
    while child.try_wait()?.is_none() {
        if last.elapsed().as_millis() >= 100 {
            if let Err(e) = crate::session::check(d) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
            last = std::time::Instant::now();
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let out = reader.join().map_err(|_| "Worker failed")??;
    if !child.wait()?.success() {
        return Err("Worker failed".into());
    }
    crate::session::check(d)?;
    Ok(serde_json::from_slice(&out)?)
}
fn delta(mut r: Value, a: &Value, prev: &mut Value) -> Result<Value> {
    use sha2::{Digest, Sha256};
    let rows = r["controls"].as_array_mut().ok_or("Controls")?;
    for row in rows.iter_mut() {
        row.as_object_mut()
            .ok_or("Row")?
            .retain(|k, v| match k.as_str() {
                "Control" | "Name" | "State" => !v.is_null(),
                "Enabled" => v == false,
                "Selected" | "Select" | "Editable" | "Invoke" | "Toggle" | "Offscreen" => v == true,
                _ => false,
            });
    }
    let rev = format!("{:x}", Sha256::digest(r.to_string()))[..16].to_owned();
    r["rev"] = json!(rev);
    if a["since"].is_string() && a["since"] == prev["rev"] {
        if prev == &r {
            return Ok(json!({"unchanged":true}));
        }
        let mut patch = json!({"rev":rev,"more":r["more"],"length":r["controls"].as_array().unwrap().len(),"replace":{}});
        for (i, row) in r["controls"].as_array().unwrap().iter().enumerate() {
            if row != &prev["controls"][i] {
                patch["replace"][i.to_string()] = row.clone()
            }
        }
        if patch.to_string().len() < r.to_string().len() {
            *prev = r;
            return Ok(patch);
        }
    }
    *prev = r.clone();
    Ok(r)
}
fn check_worker(job: Value, timeout: u64) -> Result<Value> {
    let start = crate::jobs::now();
    let result = run_worker("file-worker", &job, timeout);
    if let Ok(dir) = std::env::current_exe().map(|p| p.with_file_name("work")) {
        if let Ok(reply) = &result {
            let payload = reply["content"][0]["text"]
                .as_str()
                .ok_or("Missing check result")?;
            let report: Value = serde_json::from_str(payload)?;
            let rows = if let Some(targets) = job["targets"].as_array() {
                targets
                    .iter()
                    .map(|pair| &report[pair[0].as_str().unwrap()])
                    .collect()
            } else {
                vec![&report]
            };
            let _ = crate::jobs::record_checks(&dir, start, &rows, payload.len());
        } else {
            let _ = crate::jobs::record_checks(
                &dir,
                start,
                &[&json!({"status":"error","errors":1})],
                0,
            );
        }
    }
    result
}
fn call(c: &Value, p: &Value, previous: &mut Value) -> Result<Value> {
    let a = &p["arguments"];
    if a.get("brief").is_some_and(|v| !v.is_boolean()) {
        return Err("Expected boolean".into());
    }
    let limit = if c["details"] == true && a["brief"] != true {
        c["limit"].as_u64().unwrap_or(4).clamp(1, 20) as usize
    } else {
        0
    };
    let target = |group: &str, key: &str| -> Result<&Value> {
        c[group]
            .get(a[key].as_str().ok_or("Missing alias")?)
            .ok_or("Unknown alias".into())
    };
    let name = p["name"].as_str().ok_or("Expected tool")?;
    match name {
        "list_targets" => {
            let mut projects = json!({});
            if let Some(map) = c["projects"].as_object() {
                for (k, v) in map {
                    projects[k] = json!(v["profile"].as_str().unwrap_or("Files"))
                }
            }
            Ok(text(
                json!({"projects":projects,"logs":c["logs"].as_object().map(|m|m.keys().collect::<Vec<_>>()).unwrap_or_default(),"details":limit>0}),
            ))
        }
        "check_projects" if c["projects"].as_object().is_some_and(|p| p.len() > 1) => {
            let aliases = a["projects"].as_array().ok_or("Aliases")?;
            if !(1..=16).contains(&aliases.len()) {
                return Err("Expected 1–16 aliases".into());
            }
            let mut selected = vec![];
            for alias in aliases {
                let key = alias.as_str().ok_or("Alias")?;
                if selected.iter().any(|(k, _)| *k == key) {
                    return Err("Duplicate alias".into());
                }
                selected.push((key, c["projects"].get(key).ok_or("Unknown alias")?));
            }
            check_worker(
                json!({"tool":name,"targets":selected,"limit":0}),
                c["timeout"].as_u64().unwrap_or(90),
            )
        }
        "check_project" | "summarize_log" => {
            let item = if name == "check_project" {
                target("projects", "project")?
            } else {
                target("logs", "log")?
            };
            let job = json!({"tool":name,"target":item,"limit":limit});
            let timeout = c["timeout"].as_u64().unwrap_or(90);
            if name == "check_project" {
                check_worker(job, timeout)
            } else {
                run_worker("file-worker", &job, timeout)
            }
        }
        _ => window(
            c.get("desktop").ok_or("No session")?,
            name,
            a,
            c["timeout"].as_u64().unwrap_or(90),
            previous,
        ),
    }
}
pub fn file_worker(job: Value) -> Result<Value> {
    let t = &job["target"];
    let limit = job["limit"].as_u64().ok_or("Missing limit")?.min(20) as usize;
    match job["tool"].as_str().ok_or("Missing tool")? {
        "check_projects" => {
            let mut results = json!({});
            let cache = cache()?;
            for pair in job["targets"].as_array().ok_or("Missing projects")? {
                let alias = pair[0].as_str().ok_or("Alias")?;
                let item = &pair[1];
                results[alias] = crate::jobs::summary(
                    Path::new(item["path"].as_str().ok_or("Path")?),
                    item["profile"].as_str().unwrap_or("Files"),
                    &cache,
                    &mut |_, _| Ok(()),
                );
            }
            Ok(text(results))
        }
        "check_project" => {
            let root = crate::check_path::Root::resolve(
                Path::new(t["path"].as_str().ok_or("No path")?),
                None,
            )?;
            let mut r = scan::check(
                &root.path,
                t["profile"].as_str().unwrap_or("Files"),
                limit,
                &cache()?,
            )?;
            if limit == 0 {
                scan::compact(&mut r)
            }
            Ok(text(r))
        }
        "summarize_log" => Ok(text(scan::log(
            Path::new(t["path"].as_str().ok_or("No log")?),
            limit,
        )?)),
        _ => Err("Invalid tool".into()),
    }
}
pub fn validate(c: &Value) -> Result<()> {
    if !c.is_object()
        || c.get("timeout")
            .is_some_and(|v| !(5..=600).contains(&v.as_u64().unwrap_or(0)))
        || c.get("details").is_some_and(|v| !v.is_boolean())
        || c.get("limit")
            .is_some_and(|v| !(1..=20).contains(&v.as_u64().unwrap_or(0)))
    {
        return Err("Bad config".into());
    }
    for group in ["projects", "logs"] {
        if let Some(obj) = c.get(group) {
            for (alias, item) in obj.as_object().ok_or("Invalid aliases")? {
                let path = Path::new(item["path"].as_str().ok_or("Missing target path")?);
                crate::check_path::disk(path)?;
                if group == "projects"
                    && item
                        .get("profile")
                        .is_some_and(|v| !v.as_str().is_some_and(scan::valid_profile))
                {
                    return Err("Invalid project profile".into());
                }
                if group == "logs" && !scan::log_path(path) {
                    return Err("Expected .log, .out or .txt".into());
                }
                if alias.is_empty()
                    || alias.len() > 48
                    || !alias
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Err("Invalid alias".into());
                }
            }
        }
    }
    if let Some(d) = c.get("desktop") {
        if !regex::Regex::new(r"^CodexLab_[0-9a-f]{32}$")?
            .is_match(d["Desktop"].as_str().unwrap_or(""))
            || ["ProcessId", "Window", "started"]
                .iter()
                .any(|k| d[*k].as_u64().unwrap_or(0) == 0)
            || !d["actions"].is_boolean()
            || !d["image"].is_boolean()
        {
            return Err("Bad session".into());
        }
    }
    Ok(())
}
pub fn serve(path: Option<&Path>, client: usize) -> Result<()> {
    let mut c = if let Some(p) = path {
        crate::read(p)?
    } else {
        json!({})
    };
    validate(&c)?;
    let mut input = io::stdin().lock();
    let mut ready = false;
    let mut previous = Value::Null;
    loop {
        let mut line = String::new();
        if input.by_ref().take(262145).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() > 262144 {
            return Err("Oversized request".into());
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            println!(
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            );
            continue;
        };
        if req["jsonrpc"] != "2.0" || !req["method"].is_string() {
            println!(
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid request"}})
            );
            continue;
        }
        let Some(id) = req.get("id") else { continue };
        let mut reply = json!({"jsonrpc":"2.0","id":id});

        if ready && matches!(req["method"].as_str(), Some("tools/list" | "tools/call")) {
            if let Some(p) = path {
                // Never adopt changed permissions in a running manual connection.
                if !crate::read(p).is_ok_and(|v| v == c) {
                    return Err("Config changed. Reconnect.".into());
                }
            } else {
                let next = crate::session::current(client).unwrap_or_else(|_| json!({}));
                if next != c {
                    previous = Value::Null;
                    c = next;
                }
            }
        }
        match req["method"].as_str().unwrap_or("") {
            "initialize" => {
                ready = true;
                reply["result"] = json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"SideLab","version":env!("CARGO_PKG_VERSION")}})
            }
            "ping" => reply["result"] = json!({}),
            "tools/list" if ready => {
                let mut list = tools(&c);
                if path.is_none() {
                    list.retain(|t| window_tool(&t["name"]));
                }
                reply["result"] = json!({"tools":list})
            }
            "tools/call" if ready => {
                let params = &req["params"];
                let result = if path.is_none() && !window_tool(&params["name"]) {
                    Err("Window tools only".into())
                } else {
                    call(&c, params, &mut previous)
                };
                reply["result"] = result.unwrap_or_else(|e| {
                    let reason = match e.downcast_ref::<io::Error>().map(io::Error::kind) {
                        Some(io::ErrorKind::TimedOut) => "Timeout",
                        _ => "Unavailable or denied",
                    };
                    json!({"isError":true,"content":[{"type":"text","text":format!("{reason}. Verify state before retrying.")}]})
                })
            }
            _ => reply["error"] = json!({"code":-32601,"message":"Unsupported method"}),
        }
        println!("{reply}");
        io::stdout().flush()?;
    }
    Ok(())
}
fn window_tool(name: &Value) -> bool {
    name.as_str().is_some_and(|s| s.starts_with("window_"))
}
#[test]
fn changed_rows() {
    let mut prev = Value::Null;
    let rows: Vec<_> = (0..10)
        .map(|id| json!({"Control":id,"Name":"Example","Enabled":true}))
        .collect();
    let mut page = json!({"controls":rows,"more":false});
    let first = delta(page.clone(), &json!({}), &mut prev).unwrap();
    page["controls"][3]["Name"] = json!("Changed");
    let p = delta(page.clone(), &json!({"since":first["rev"]}), &mut prev).unwrap();
    assert_eq!(p["replace"]["3"]["Name"], "Changed");
    assert_eq!(p["replace"].as_object().unwrap().len(), 1);
    assert!(delta(page, &json!({"since":"old"}), &mut prev).unwrap()["controls"].is_array());
}
