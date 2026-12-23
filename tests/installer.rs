#![cfg(windows)]
use std::{
    env, fs,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::Command,
};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

#[test]
#[ignore = "requires NSIS 3 and release binaries"]
fn installer_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("Тест SideLab");
    let setup = root.join("SideLab-Test.exe");
    let compiler = env::var_os("MAKENSIS").unwrap_or_else(|| "makensis.exe".into());
    let build = Command::new(compiler)
        .args(["/V2", "/INPUTCHARSET", "UTF8"])
        .arg(format!(
            "/DSETUP_TEST={}",
            root.file_name().unwrap().to_str().unwrap()
        ))
        .arg(format!("/DSETUP_OUT={}", root.display()))
        .arg("installer.nsi")
        .status()
        .unwrap();
    assert!(build.success());
    let install = || Command::new(&setup).arg("/S").status().unwrap();
    // NSIS normally detaches. Run a copy synchronously to observe the real exit code.
    let uninstall = || {
        let copy = root.join("remove.exe");
        fs::copy(dir.join("Uninstall.exe"), &copy).unwrap();
        Command::new(copy)
            .arg("/S")
            .raw_arg(format!("_?={}", dir.display()))
            .status()
            .unwrap()
    };
    let cli = dir.join("SideLab.exe");
    let ui = dir.join("SideLabUI.exe");
    let link = dir.join("SideLab.lnk");
    let lang = dir.join("work/welcome-language");
    let settings = dir.join("work/display.json");
    assert!(install().success());
    assert!(link.is_file());
    // The local README must work without fetching artwork from GitHub.
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    for asset in fs::read_dir("assets/readme").unwrap() {
        let name = asset.unwrap().file_name();
        let path = format!("assets/readme/{}", name.to_str().unwrap());
        assert!(
            readme.contains(&path) && dir.join(&path).is_file(),
            "{path}"
        );
    }
    let chosen = match fs::read(&lang).unwrap().as_slice() {
        b"en" => b"ru",
        b"ru" => b"en",
        _ => panic!("Unknown language"),
    };
    fs::write(&lang, chosen).unwrap();
    assert!(
        Command::new(&cli)
            .args(["limits", "25", "512"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let saved = fs::read(&settings).unwrap();

    // Make even a partial upgrade detectable when installing the same build.
    fs::write(&cli, "previous").unwrap();
    for path in [&ui, &cli, &dir.join("Uninstall.exe")] {
        let _lock = fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .unwrap();
        assert!(!install().success());
        assert!(!uninstall().success());
        assert_eq!(fs::read(&cli).unwrap(), b"previous");
        assert!(link.is_file() && ui.is_file());
    }
    assert!(install().success());
    for (path, built) in [
        (&cli, env!("CARGO_BIN_EXE_sidelab")),
        (&ui, env!("CARGO_BIN_EXE_SideLabUI")),
    ] {
        assert!(
            fs::read(path).unwrap() == fs::read(built).unwrap(),
            "{}",
            path.display()
        );
    }
    let report = Command::new(cli).arg("doctor").output().unwrap();
    assert!(report.status.success());
    let v: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["cpuPercent"], 25);
    assert!(uninstall().success());
    assert_eq!(fs::read(&settings).unwrap(), saved);
    assert_eq!(fs::read(&lang).unwrap(), chosen);
    let remaining = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect::<Vec<_>>();
    assert_eq!(remaining, [std::ffi::OsString::from("work")]);
}
