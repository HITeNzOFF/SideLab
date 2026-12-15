use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn link(path: &Path, target: &Path) {
    let result = Command::new("cmd.exe")
        .args(["/d", "/v:off", "/c", "mklink", "/J"])
        .arg(path)
        .arg(target)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn scoped_junction() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let exe = base.join("SideLab.exe");
    fs::copy(env!("CARGO_BIN_EXE_sidelab"), &exe).unwrap();
    let real = base.join("Данные проекта");
    let folder = real.join("Sample one");
    let empty = real.join("empty");
    let other = base.join("other");
    let alias = base.join("link");
    let end = base.join("end");
    let broken = base.join("broken");
    for d in [&folder, &empty, &other] {
        fs::create_dir_all(d).unwrap()
    }
    fs::write(folder.join("one.xml"), "<example/>").unwrap();
    fs::write(other.join("bad.xml"), "bad").unwrap();
    fs::write(empty.join("other.bin"), "data").unwrap();
    link(&alias, &real);
    link(&end, &folder);
    link(&broken, &base.join("missing"));
    link(&folder.join("cycle"), &real);
    link(&folder.join("outside"), &other);
    let via = alias.join("Sample one");
    for profile in ["Files", "Auto", "Skyrim", "RimWorld"] {
        let check = |p: &Path, pair: Option<(&Path, &Path)>, code: i32| {
            let mut c = Command::new(&exe);
            c.env("LOCALAPPDATA", base).arg("check").arg(p).arg(profile);
            if let Some((a, b)) = pair {
                c.arg("--junction").arg(a).arg(b);
            }
            let o = c.output().unwrap();
            assert_eq!(o.status.code(), Some(code), "{p:?} {o:?}");
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or_default()
        };
        let trust = Some((alias.as_path(), real.as_path()));
        for (path, bad) in [(&via, &alias), (&end, &end), (&broken.join("x"), &broken)] {
            let r = check(path, None, 1);
            assert_eq!(r["code"], "linked_path");
            assert_eq!(r["type"], "junction");
            assert_eq!(r["component"], bad.to_str().unwrap());
        }
        assert_eq!(check(&folder, None, 0)["done"], 1);
        let direct = check(&folder, None, 0);
        let short = Command::new(&exe)
            .env("LOCALAPPDATA", base)
            .arg("check")
            .arg(&via)
            .arg(profile)
            .arg("--junction")
            .arg(&alias)
            .arg(&real)
            .arg("--brief")
            .output()
            .unwrap();
        assert!(short.status.success());
        assert_eq!(
            serde_json::from_slice::<Value>(&short.stdout).unwrap(),
            serde_json::json!({"status":"ok","done":1,"cached":1})
        );
        assert_eq!(direct["cached"], 1);
        assert_eq!(direct["changes"], 0);
        assert_eq!(check(&via, trust, 0), direct);
        assert_eq!(check(&end, Some((&end, &folder)), 0), direct);
        let r = check(&alias.join("empty"), trust, 1);
        assert_eq!(r["unsupported"], 1);
        assert_eq!(r["status"], "empty");
        assert!(r["reason"].is_string());
        for bad in [
            via.join("cycle"),
            via.join("outside"),
            alias.join("../other"),
            other.clone(),
        ] {
            check(&bad, trust, 1);
        }
        check(&alias, Some((&alias, &other)), 1);
        check(
            &alias,
            Some((&alias, Path::new(r"\\example.invalid\test"))),
            1,
        );
    }
    let cfg = base.join("config.json");
    fs::write(
        &cfg,
        serde_json::json!({"projects":{"project":{"path":via}}}).to_string(),
    )
    .unwrap();
    let out = Command::new(&exe)
        .arg("mcp")
        .arg(cfg)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = out;
    use std::io::Write;
    out.stdin.take().unwrap().write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"check_project\",\"arguments\":{\"project\":\"project\"}}}\n").unwrap();
    let reply = String::from_utf8(out.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        reply.contains("isError") && !reply.contains("Sample one") && !reply.contains("component")
    );
    fs::remove_dir(&alias).unwrap();
    link(&alias, &other);
    assert!(
        !Command::new(&exe)
            .env("LOCALAPPDATA", base)
            .arg("check")
            .arg(&alias)
            .arg("--junction")
            .arg(&alias)
            .arg(&real)
            .output()
            .unwrap()
            .status
            .success()
    );
    for p in [
        alias,
        end,
        broken,
        folder.join("cycle"),
        folder.join("outside"),
    ] {
        fs::remove_dir(p).unwrap()
    }
}
