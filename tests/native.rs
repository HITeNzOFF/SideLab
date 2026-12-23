use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    process::{Command, Stdio},
};
const EXE: &str = env!("CARGO_BIN_EXE_sidelab");
fn cli(a: &[&str], input: &str, ok: bool) -> String {
    let mut c = Command::new(EXE)
        .args(a)
        .env("SIDELAB_TEST", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(
        o.status.success(),
        ok,
        "{a:?} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout).unwrap()
}
fn live_access(dir: &std::path::Path, desktop: &Value) {
    use std::io::{BufRead, BufReader};
    let exe = dir.join("SideLab.exe");
    fs::copy(EXE, &exe).unwrap();
    let work = dir.join("work");
    fs::create_dir(&work).unwrap();
    let path = work.join("window-grant.json");
    let mut child = Command::new(exe)
        .args(["session-mcp", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut input = child.stdin.take().unwrap();
    let send = |i: &mut std::process::ChildStdin, method: &str, params: Value| {
        writeln!(
            i,
            "{}",
            json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
        )
        .unwrap();
    };
    let mut receive = || {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    };
    let list = |i: &mut std::process::ChildStdin| send(i, "tools/list", json!({}));
    send(&mut input, "initialize", json!({}));
    assert!(receive()["serverInfo"].is_object());
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    let mut d = desktop.clone();
    d["owner"] = desktop["ProcessId"].clone();
    d["ownerStart"] = desktop["started"].clone();
    d["client"] = json!(1);
    d["grant"] = json!("first");
    fs::write(&path, d.to_string()).unwrap();
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    d["client"] = json!(0);
    d["ownerStart"] = json!(1);
    fs::write(&path, d.to_string()).unwrap();
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    d["ownerStart"] = desktop["started"].clone();
    d["Window"] = json!(1);
    fs::write(&path, d.to_string()).unwrap();
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    d["Window"] = desktop["Window"].clone();
    d["started"] = json!(1);
    fs::write(&path, d.to_string()).unwrap();
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    d["started"] = desktop["started"].clone();
    fs::write(&path, d.to_string()).unwrap();
    list(&mut input);
    let allowed = receive();
    let tools = allowed["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    assert!(
        tools
            .iter()
            .all(|t| t["name"].as_str().unwrap().starts_with("window_"))
    );
    for name in ["window_image", "list_targets", "window_controls"] {
        send(
            &mut input,
            "tools/call",
            json!({"name":name,"arguments":{}}),
        );
        assert_eq!(receive()["isError"] == true, name != "window_controls");
    }
    send(
        &mut input,
        "tools/call",
        json!({"name":"window_wait","arguments":{"name":"never appears","seconds":8}}),
    );
    std::thread::sleep(std::time::Duration::from_millis(300));
    fs::remove_file(&path).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(receive()["isError"], true);
    assert!(start.elapsed().as_secs() < 4);
    send(
        &mut input,
        "tools/call",
        json!({"name":"window_controls","arguments":{}}),
    );
    assert_eq!(receive()["isError"], true);
    list(&mut input);
    assert_eq!(receive()["tools"], json!([]));
    drop(input);
    assert!(child.wait().unwrap().success());
}
#[test]
fn manual_mcp_requires_reconnect_after_change() {
    use std::io::{BufRead, BufReader};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("manual.json");
    for remove in [false, true] {
        fs::write(&path, "{}").unwrap();
        let mut server = Command::new(EXE)
            .arg("mcp")
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = server.stdin.take().unwrap();
        let mut output = BufReader::new(server.stdout.take().unwrap());
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":0,"method":"initialize"})
        )
        .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        assert!(line.contains("serverInfo"));
        if remove {
            fs::remove_file(&path).unwrap()
        } else {
            fs::write(&path, r#"{"details":true}"#).unwrap()
        }
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})
        )
        .unwrap();
        drop(input);
        assert_eq!(output.read_line(&mut line).unwrap(), 0);
        assert!(!server.wait().unwrap().success());
    }
}
#[test]
fn config_and_mcp() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap();
    let cfg = format!("{dir}\\test.json");
    cli(&["init", &cfg, dir], "", true);
    cli(&["init", &cfg], "", false);
    for kind in ["claude", "codex", "vscode", "gemini"] {
        assert!(cli(&["connect", &cfg, kind], "", true).contains("mcp"))
    }
    let input=[json!({"method":"initialize"}),json!({"method":"tools/list"}),json!({"method":"tools/call","params":{"name":"check_project","arguments":{"project":"project"}}}),json!({"method":"tools/call","params":{"name":"check_project","arguments":{"project":"unknown"}}})].into_iter().map(|mut v|{v["jsonrpc"]=json!("2.0");v["id"]=json!(1);v.to_string()+"\n"}).collect::<String>();
    let output = cli(&["mcp", &cfg], &input, true);
    assert!(!output.contains("test.json"));
    let r: Vec<Value> = output
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(r[1]["result"]["tools"].as_array().unwrap().len(), 3);
    assert!(
        r[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ok")
    );
    assert_eq!(r[3]["result"]["isError"], true);
    fs::write(&cfg, r#"{"projects":{"../":{}}}"#).unwrap();
    cli(&["mcp", &cfg], "", false);
    fs::write(&cfg, "a\tHi %s").unwrap();
    cli(&["compare", &cfg, &cfg], "", true);
    let bad = format!("{dir}\\bad.txt");
    fs::write(&bad, "a\tHi %d").unwrap();
    cli(&["compare", &cfg, &bad], "", false);
}
#[test]
fn ui() {
    assert_eq!(
        cli(&["--version"], "", true).trim(),
        concat!("SideLab ", env!("CARGO_PKG_VERSION"))
    );
    assert!(cli(&["--help"], "", true).contains("doctor"));
    let report: Value = serde_json::from_str(&cli(&["doctor"], "", true)).unwrap();
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    cli(&["settings-check"], "", true);
    cli(&["welcome-check"], "", true);
    cli(&["view-check", "dashboard"], "", true);
}
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COMMAND => {
                SetWindowTextW(GetDlgItem(h, 2), windows_sys::w!("Passed"));
                0
            }
            WM_TIMER | WM_CLOSE => {
                DestroyWindow(h);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
#[test]
#[ignore = "spawned on private desktop by isolated_window"]
fn fixture() {
    assert_eq!(env::var("SIDELAB_TEST").unwrap(), "1");
    unsafe {
        let class = windows_sys::w!("LabFixture");
        let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let h = CreateWindowExW(
            0,
            class,
            windows_sys::w!("Lab Test"),
            WS_OVERLAPPEDWINDOW,
            20,
            20,
            360,
            240,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!h.is_null());
        for (id, class, text) in [
            (1, windows_sys::w!("BUTTON"), windows_sys::w!("Run test")),
            (2, windows_sys::w!("STATIC"), windows_sys::w!("Ready")),
        ] {
            CreateWindowExW(
                0,
                class,
                text,
                WS_CHILD | WS_VISIBLE,
                20,
                id * 50,
                200,
                40,
                h,
                id as _,
                instance,
                null(),
            );
        }
        CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            windows_sys::w!("Profiles:"),
            WS_CHILD | WS_VISIBLE,
            235,
            145,
            85,
            24,
            h,
            4 as _,
            instance,
            null(),
        );
        let list = CreateWindowExW(
            0,
            windows_sys::w!("LISTBOX"),
            windows_sys::w!("Profiles"),
            WS_CHILD | WS_VISIBLE | WS_BORDER | LBS_NOTIFY as u32,
            20,
            145,
            200,
            53,
            h,
            3 as _,
            instance,
            null(),
        );
        assert!(!list.is_null());
        for v in [windows_sys::w!("Debug"), windows_sys::w!("Release")] {
            SendMessageW(list, LB_ADDSTRING, 0, v as _);
        }
        SetTimer(h, 1, 30000, None);
        ShowWindow(h, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    }
}
#[test]
fn isolated_window() {
    let path = env::current_exe().unwrap();
    let session = cli(
        &[
            "start",
            path.to_str().unwrap(),
            "--ignored",
            "--exact",
            "fixture",
        ],
        "",
        true,
    );
    let mut d: Value = serde_json::from_str(&session).unwrap();
    d["Window"] = d["windows"][0]["Window"].clone();
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("session.json");
    let cfg = cfg.to_str().unwrap();
    cli(&["init", cfg], "", true);
    cli(&["share", cfg, &d["Window"].to_string()], &session, true);
    cli(
        &["window", cfg],
        r#"{"action":"shot","desktop":{"image":true}}"#,
        false,
    );
    cli(&["window", cfg], r#"{"action":"windows"}"#, true);
    let saved: Value = serde_json::from_slice(&fs::read(cfg).unwrap()).unwrap();
    assert_eq!(saved["desktop"]["actions"], false);
    live_access(tmp.path(), &saved["desktop"]);
    cli(&["live-check", cfg, "3"], "", false);
    d["actions"] = json!(true);
    d["image"] = json!(true);
    let worker = |mut q: Value, ok| {
        q["desktop"] = d.clone();
        let out = cli(&["window-worker"], &q.to_string(), ok);
        if ok {
            serde_json::from_str::<Value>(&out).unwrap()
        } else {
            Value::Null
        }
    };
    assert_eq!(
        worker(json!({"action":"windows"}), true)[0]["ProcessId"],
        d["ProcessId"]
    );
    let t = worker(json!({"action":"tree"}), true);
    let list = t["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Select"] == true)
        .unwrap_or_else(|| panic!("{t}"));
    assert_ne!(list["Name"], "", "{t}");
    let id = &t["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["Name"] == "Run test")
        .unwrap()["Control"];
    let step = json!({"action":"invoke","control":id,"name":"Run test","expect":"Passed"});
    let rpc = |name: &str, args: Value| {
        format!(
            "{}\n",
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":args}})
        )
    };
    let init = format!(
        "{}\n",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize"})
    );
    let run = |calls: String| {
        let out = cli(&["mcp", cfg], &(init.clone() + &calls), true);
        out.lines()
            .skip(1)
            .map(|s| serde_json::from_str::<Value>(s).unwrap()["result"].clone())
            .collect::<Vec<_>>()
    };
    let request = rpc("window_controls", json!({"brief":true,"bytes":1024}));
    let read = run(request.clone()
        + &rpc("window_wait", json!({"name":"Ready","seconds":2}))
        + &rpc("window_batch", json!({"steps":[step]}))
        + &rpc("window_image", json!({})));
    let body = |v: &Value| {
        serde_json::from_str::<Value>(v["content"][0]["text"].as_str().unwrap())
            .unwrap_or_else(|_| panic!("{v}"))
    };

    let pick =
        json!({"action":"select","control":list["Control"],"name":list["Name"],"value":"Release"});
    let readonly = run(rpc("window_action", pick.clone())
        + &rpc(
            "window_wait",
            json!({"name":"Run test","expect":"enabled","seconds":1}),
        )
        + &rpc(
            "window_wait",
            json!({"name":"Ready","expect":"gone","seconds":1}),
        ));
    assert_eq!(readonly[0]["isError"], true);
    assert_eq!(body(&readonly[1])["found"], true);
    assert_eq!(body(&readonly[2])["found"], false);
    let rev = body(&read[0])["rev"].clone();
    assert_eq!(body(&read[1])["found"], true);
    assert_eq!(read[2]["isError"], true);
    assert_eq!(read[3]["isError"], true);
    cli(
        &[
            "share",
            cfg,
            &d["Window"].to_string(),
            "--actions",
            "--image",
        ],
        &session,
        true,
    );
    cli(&["live-check", cfg, "301"], "", false);
    assert!(cli(&["live-check", cfg, "8"], "", true).contains("two frames"));
    let next = rpc("window_controls", json!({"since":rev,"bytes":1024}));
    let replies = run(request
        + &next
        + &rpc("window_image", json!({"crop":[0,0,20,20]}))
        + &rpc(
            "window_batch",
            json!({"steps":[{"action":"wait","name":"Ready"}]}),
        ));
    assert_eq!(
        body(&replies[1])["unchanged"],
        true,
        "{} {} {}",
        rev,
        body(&replies[0]),
        body(&replies[1])
    );
    assert_eq!(replies[2]["content"][0]["type"], "image");
    assert_eq!(body(&replies[3])["verified"], 1);
    println!(
        "Control bytes: full {}, brief {}, unchanged {}",
        t.to_string().len(),
        body(&replies[0]).to_string().len(),
        body(&replies[1]).to_string().len()
    );
    worker(json!({"action":"batch","steps":[step,{}]}), false);
    let changed = run(rpc("window_controls", json!({"brief":true,"bytes":1024}))
        + &rpc(
            "window_batch",
            json!({"steps":[step,{"action":"wait","name":"Passed"}]}),
        )
        + &next);
    assert_eq!(body(&changed[1])["verified"], 2);
    assert!(body(&changed[2]).to_string().contains("Passed"));
    assert_eq!(
        worker(json!({"action":"wait","name":"Ready","seconds":1}), true)["found"],
        false
    );
    let picks = run(rpc("window_action", pick.clone())
        + &rpc(
            "window_batch",
            json!({"steps":[pick,{"action":"wait","name":"Ready","expect":"gone"}]}),
        ));
    assert_eq!(picks[0]["isError"], Value::Null, "{picks:?}");
    assert_eq!(body(&picks[0])["Verified"], true);
    assert_eq!(body(&picks[1])["verified"], 2);
    let selected = run(rpc(
        "window_controls",
        json!({"filter":"Release","brief":true}),
    ));
    assert_eq!(body(&selected[0])["controls"][0]["Selected"], true);
    worker(
        json!({"action":"wait","name":"Passed","expect":"invalid"}),
        false,
    );
    worker(
        json!({"action":"select","control":list["Control"],"name":list["Name"],"value":"Missing"}),
        false,
    );
    worker(json!({"action":"batch","steps":[step]}), false);
    assert_eq!(
        worker(json!({"action":"shot"}), true)["content"][0]["type"],
        "image"
    );
    worker(json!({"action":"shot","crop":[0,0,20,20]}), true);
    worker(json!({"action":"shot","crop":[0,0,9999,20]}), false);
    worker(json!({"action":"close","title":"Wrong"}), false);
    worker(json!({"action":"close","title":"Lab Test"}), true);
}
#[test]
fn routing() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    fs::write(p.join("data.json"), "{}").unwrap();
    let log = p.join("test.log");
    fs::write(&log, "1 warning").unwrap();
    // Cargo hard-links build outputs. Test the portable install layout.
    let local = p.join("SideLab.exe");
    let gui = p.join("SideLabUI.exe");
    fs::copy(EXE, &local).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_SideLabUI"), &gui).unwrap();
    let linked = p.join("linked.exe");
    fs::hard_link(&gui, &linked).unwrap();
    fs::hard_link(&log, p.join("duplicate.log")).unwrap();
    cli(&["plan", log.to_str().unwrap()], "", false);
    fs::remove_file(p.join("duplicate.log")).unwrap();
    for (path, engine, op) in [
        (linked.to_str().unwrap(), "private", "start"),
        (p.to_str().unwrap(), "local", "check"),
        (log.to_str().unwrap(), "local", "log"),
        (local.to_str().unwrap(), "local", "watch"),
        (gui.to_str().unwrap(), "private", "start"),
        ("guest:/bin/echo", "guest", "guest"),
    ] {
        let result: Value = serde_json::from_str(&cli(&["plan", path], "", true)).unwrap();
        assert_eq!(result, json!({"engine":engine,"command":op}));
    }
    cli(&["auto", "guest:relative"], "", false);
    cli(
        &["auto", "guest:/bin/echo", "--check", "unknown"],
        "",
        false,
    );
    cli(&["auto", p.join("data.json").to_str().unwrap()], "", false);
    assert!(cli(&["auto", log.to_str().unwrap()], "", true).contains("warningLines=1"));
    let result = Command::new(&local)
        .args(["auto", local.to_str().unwrap(), "mode"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("exit=0"));
}
#[test]
fn mcp_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap();
    let cfg = format!("{dir}\\targets.json");
    let bad = format!("{dir}\\bad.bin");
    fs::write(&bad, "").unwrap();
    cli(&["init", &cfg, dir, &bad], "", false);
    assert!(!std::path::Path::new(&cfg).exists());
    for project in [
        json!({"path":"relative"}),
        json!({"path":dir,"profile":"Other"}),
    ] {
        fs::write(&cfg, json!({"projects":{"main":project}}).to_string()).unwrap();
        cli(&["connect", &cfg, "codex"], "", false);
    }
    let log = format!("{dir}\\build.OUT");
    fs::write(&log, "warning: private\nerror: private\n").unwrap();
    fs::write(&cfg, json!({"logs":{"build":{"path":log}}}).to_string()).unwrap();
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"summarize_log","arguments":{"log":"build"}}});
    let init = json!({"jsonrpc":"2.0","id":0,"method":"initialize"});
    let out = cli(&["mcp", &cfg], &format!("{init}\n{req}\n"), true);
    assert!(
        out.contains("lines=2 errorLines=1 warningLines=1") && !out.contains("private"),
        "{out}"
    );
}
#[test]
fn folder_queue() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let exe = dir.join("SideLab.exe");
    fs::copy(EXE, &exe).unwrap();
    let a = dir.join("Папка 1");
    let b = dir.join("folder2");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(a.join("test.json"), "{").unwrap();
    fs::write(b.join("test.xml"), "<example/>").unwrap();
    let args = [a.to_str().unwrap(), b.to_str().unwrap()];
    assert!(cli(&["plan", "--live", args[0], args[1]], "", true).contains("queue"));
    assert!(!dir.join("work").exists());
    let run = |cmd: &str| Command::new(&exe).arg(cmd).args(args).output().unwrap();
    let mode = Command::new(&exe)
        .args(["mode", "Headless"])
        .output()
        .unwrap();
    assert!(mode.status.success());
    assert!(
        Command::new(&exe)
            .args(["auto", "--live", args[1]])
            .output()
            .unwrap()
            .status
            .success()
    );
    let out = run("auto");
    assert_eq!(out.status.code(), Some(1));
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows[0]["errors"], 1);
    assert_eq!(rows[1]["status"], "ok");
    fs::write(a.join("test.json"), "{}").unwrap();
    assert!(run("queue").status.success());
    let history = Command::new(&exe)
        .args(["history", "--brief"])
        .output()
        .unwrap();
    let reports: Value = serde_json::from_slice(&history.stdout).unwrap();
    assert_eq!(reports[0]["status"], "ok");
    assert_eq!(reports[1]["errors"], 1);
    assert!(reports[0].get("lines").is_none());
    let cfg = dir.join("cfg.json");
    fs::write(
        &cfg,
        json!({"projects":{"one":{"path":a},"two":{"path":b}},"details":true}).to_string(),
    )
    .unwrap();
    let mut req = vec![
        json!({"method":"initialize"}),
        json!({"method":"tools/list"}),
    ];
    for aliases in [
        json!(["one", "two"]),
        json!(["one", "bad"]),
        json!(["two", "two"]),
    ] {
        req.push(json!({"method":"tools/call","params":{"name":"check_projects","arguments":{"projects":aliases}}}));
    }
    req.push(json!({"method":"tools/call","params":{"name":"check_project","arguments":{"project":"one","brief":true}}}));
    let input = req
        .iter_mut()
        .enumerate()
        .map(|(i, v)| {
            v["id"] = json!(i);
            v["jsonrpc"] = json!("2.0");
            format!("{v}\n")
        })
        .collect::<String>();
    let output = cli(&["mcp", cfg.to_str().unwrap()], &input, true);
    let response: Vec<_> = output
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap()["result"].clone())
        .collect();
    assert!(response[1].to_string().contains("check_projects"));
    assert!(response[2].to_string().contains("two"));
    assert!(response[2].to_string().contains("one"));
    assert_eq!(response[3]["isError"], true);
    assert_eq!(response[4]["isError"], true);
    assert!(response[5].to_string().contains("ok"));
    assert!(!output.contains("test.json") && !output.contains("issues"));
}

#[test]
fn dashboard_demo() {
    // Use a clean installation so this test never replaces a real task report.
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("SideLab.exe");
    fs::copy(EXE, &exe).unwrap();
    let output = Command::new(exe).args(["demo", "0"]).output().unwrap();
    assert!(output.status.success());
    let data: Value =
        serde_json::from_slice(&fs::read(tmp.path().join("work/current.json")).unwrap()).unwrap();
    assert_eq!(data["total"], 24);
    assert_eq!(data["output"], 24);
    let rows = data["lines"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    assert!(
        rows[1..7]
            .iter()
            .all(|r| r[1] == "ok" && r[2].as_str().unwrap().ends_with("4 / 4 checks"))
    );
    assert_eq!(rows[7][1], "ok");
}

#[test]
fn interrupted_monitor() {
    use std::time::{Duration, Instant};
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("SideLab.exe");
    fs::copy(EXE, &exe).unwrap();
    let read = |action| {
        let out = Command::new(&exe)
            .args([action, "--brief"])
            .output()
            .unwrap();
        out.status
            .success()
            .then(|| serde_json::from_slice::<Value>(&out.stdout).unwrap())
    };
    // Only the monitor lives in the temporary installation. The worker exits on its own.
    let mut monitor = Command::new(&exe)
        .args(["watch", "interrupt", EXE, "demo-worker", "6"])
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(v) = read("report")
            && v["status"] == "running"
            && v["output"].as_u64().unwrap() > 0
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    }
    monitor.kill().unwrap();
    monitor.wait().unwrap();
    let last = read("report").unwrap();
    assert_eq!(last["status"], "stopped");
    assert_eq!(last["code"], "interrupted");
    assert!(last["output"].as_u64().unwrap() > 0 && last.get("exit").is_none());
    assert_eq!(read("history").unwrap(), json!([last]));
    assert!(
        Command::new(exe)
            .args(["demo", "0"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn command_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("SideLab.exe");
    fs::copy(EXE, &exe).unwrap();
    let run = |args: &[&str], code| {
        let o = Command::new(&exe).args(args).output().unwrap();
        assert_eq!(
            o.status.code(),
            Some(code),
            "{args:?} {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap()
    };
    let default = run(&["limits"], 0);
    let saved = run(&["limits", "25", "512"], 0);
    run(&["limits", "101", "512"], 1);
    run(&["limits", "25", "127"], 1);
    assert_eq!(run(&["limits"], 0), saved);
    run(
        &[
            "watch",
            "probe",
            "cmd.exe",
            "/d",
            "/c",
            "echo sample_private & exit /b 7",
        ],
        7,
    );
    let report = run(&["report"], 0);
    assert!(!report.contains("sample_private"));
    let v: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(v["exit"], 7);
    assert!(v["limits"].as_str().unwrap().contains("25%"));
    assert_eq!(run(&["limits", "0", "0"], 0), default);
}
