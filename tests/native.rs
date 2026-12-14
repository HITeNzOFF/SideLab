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
#[test]
fn config_and_mcp() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap();
    let cfg = format!("{dir}\\test.json");
    cli(&["init", &cfg, dir], "", true);
    cli(&["init", &cfg], "", false);
    for kind in ["claude", "codex", "vscode"] {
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
    cli(&["settings-check"], "", true);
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
    let saved: Value = serde_json::from_slice(&fs::read(cfg).unwrap()).unwrap();
    assert_eq!(saved["desktop"]["actions"], false);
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
    let t = worker(json!({"action":"tree"}), true);
    let id = &t["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["Name"] == "Run test")
        .unwrap()["Control"];
    let step = json!({"action":"invoke","control":id,"name":"Run test","expect":"Passed"});
    worker(json!({"action":"batch","steps":[step,{}]}), false);
    assert_eq!(
        worker(
            json!({"action":"batch","steps":[step,{"action":"wait","name":"Passed"}]}),
            true
        )["verified"],
        2
    );
    assert_eq!(
        worker(json!({"action":"shot"}), true)["content"][0]["type"],
        "image"
    );
    worker(json!({"action":"shot","crop":[0,0,20,20]}), true);
    worker(json!({"action":"shot","crop":[0,0,9999,20]}), false);
    worker(json!({"action":"close","title":"Wrong"}), false);
    worker(json!({"action":"close","title":"Lab Test"}), true);
}
