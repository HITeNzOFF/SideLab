use crate::{Result, settings};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};
use wmi::WMIConnection;
#[derive(Deserialize)]
#[serde(rename = "Msvm_ComputerSystem")]
struct Vm {
    #[serde(rename = "__PATH")]
    path: String,
    #[serde(rename = "EnabledState")]
    state: u16,
    #[serde(rename = "ElementName")]
    name: String,
}
#[derive(Serialize)]
struct Request {
    #[serde(rename = "RequestedState")]
    state: u16,
}
#[derive(Deserialize)]
struct Response {
    #[serde(rename = "ReturnValue")]
    code: u32,
}
fn id(dir: &Path) -> Result<String> {
    let id = fs::read_to_string(dir.join("vm.id"))?.trim().to_owned();
    if !regex::Regex::new("(?i)^[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}$")?.is_match(&id) {
        return Err("Invalid VM ID".into());
    }
    Ok(id)
}
fn lookup(db: &WMIConnection, id: &str) -> Result<Vm> {
    let mut rows: Vec<Vm> = db.raw_query(format!(
        "SELECT * FROM Msvm_ComputerSystem WHERE Name='{id}'"
    ))?;
    if rows.len() != 1 || rows[0].name != "Codex-Lab" {
        return Err("Unexpected VM".into());
    }
    Ok(rows.pop().unwrap())
}
fn change(db: &WMIConnection, id: &str, start: bool) -> Result<u16> {
    let vm = lookup(db, id)?;
    let state = match (start, vm.state) {
        (true, 2) | (false, 3 | 6 | 32769) => return Ok(vm.state),
        (true, 3 | 6 | 32768 | 32769) => 2,
        (false, 2) => 6,
        _ => return Err(format!("Unexpected state {}", vm.state).into()),
    };
    let out: Response =
        db.exec_instance_method::<Vm, _>(vm.path, "RequestStateChange", Request { state })?;
    if !matches!(out.code, 0 | 4096) {
        return Err(format!("Hyper-V code {}", out.code).into());
    }
    for _ in 0..180 {
        sleep(Duration::from_millis(500));
        let s = lookup(db, id)?.state;
        if (start && s == 2) || (!start && matches!(s, 6 | 32769)) {
            return Ok(s);
        }
    }
    Err("VM transition timed out".into())
}
pub fn guard(dir: &Path, minutes: u64) -> Result<()> {
    if !(1..=120).contains(&minutes) {
        return Err("Invalid timeout".into());
    }
    let guid = id(dir)?;
    let _unique = OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(dir.join("lab.active.request"))?;
    if _unique.try_lock().is_err() {
        return Err("Guard active".into());
    }
    let lease = dir.join("lab.active");
    let request = dir.join("lab.active.request");
    let mut last = request.metadata()?.modified()?;
    let db = WMIConnection::with_namespace_path(r"ROOT\virtualization\v2")?;
    let previous = lookup(&db, &guid)?.state;
    println!("before={previous}");
    let state = change(&db, &guid, true)?;
    println!("running={state}");
    loop {
        sleep(Duration::from_secs(2));
        let now = request.metadata()?.modified()?;
        if now != last {
            last = now;
            change(&db, &guid, true)?;
        }
        if lease.metadata()?.modified()?.elapsed()? < Duration::from_secs(60 * minutes) {
            continue;
        }
        let Ok(lock) = OpenOptions::new().read(true).share_mode(0).open(&lease) else {
            continue;
        };
        if lock.metadata()?.modified()?.elapsed()? < Duration::from_secs(60 * minutes) {
            continue;
        }
        if previous != 2 {
            println!("saved={}", change(&db, &guid, false)?);
        }
        return Ok(());
    }
}
#[derive(Deserialize)]
struct Neighbor {
    #[serde(rename = "IPAddress")]
    ip: String,
}
fn address(dir: &Path) -> Result<std::net::Ipv4Addr> {
    let mac = fs::read_to_string(dir.join("vm.mac"))?.trim().to_owned();
    if !regex::Regex::new("(?i)^[a-f0-9]{2}(-[a-f0-9]{2}){5}$")?.is_match(&mac) {
        return Err("Invalid MAC".into());
    }
    let db = WMIConnection::with_namespace_path(r"ROOT\StandardCimv2")?;
    let rows:Vec<Neighbor>=db.raw_query(format!("SELECT IPAddress FROM MSFT_NetNeighbor WHERE LinkLayerAddress='{mac}' AND AddressFamily=2 AND State<>0"))?;
    if rows.len() != 1 {
        return Err("No unique VM address".into());
    }
    Ok(rows[0].ip.parse()?)
}
pub struct Lease(File);
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.0.set_modified(SystemTime::now());
    }
}
pub fn connect(dir: &Path) -> Result<(Lease, Command)> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    for n in ["labkey", "lab_host", "vm.id", "vm.mac"] {
        if !dir.join(n).is_file() {
            return Err(format!("Missing {n}").into());
        }
    }
    id(dir)?;
    let lease = Lease(
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(3)
            .open(dir.join("lab.active"))?,
    );
    lease.0.set_modified(SystemTime::now())?;
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lab.active.request"))?
        .set_modified(SystemTime::now())?;
    let minutes = settings(
        &std::env::current_exe()?
            .parent()
            .unwrap()
            .join("work/display.json"),
    )?["idleMinutes"]
        .as_u64()
        .unwrap();
    let start = Instant::now();
    let mut launched = false;
    let request = OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(dir.join("lab.active.request"))?;
    if request.try_lock().is_err() {
        launched = true;
    } else {
        request.unlock()?;
    }
    loop {
        if let Ok(ip) = address(dir) {
            let mut ssh = Command::new(
                std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows")?)
                    .join("System32/OpenSSH/ssh.exe"),
            );
            ssh.current_dir(dir)
                .creation_flags(0x08000000)
                .args([
                    "-F",
                    "NUL",
                    "-i",
                    "labkey",
                    "-o",
                    "IdentitiesOnly=yes",
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "ConnectTimeout=4",
                    "-o",
                    "HostKeyAlias=codex-lab",
                    "-o",
                    "UserKnownHostsFile=lab_host",
                    "-o",
                    "StrictHostKeyChecking=yes",
                    "-o",
                    "ServerAliveInterval=10",
                    "-o",
                    "ServerAliveCountMax=3",
                ])
                .arg(format!("lab@{ip}"));
            let mut probe = Command::new(ssh.get_program());
            probe
                .current_dir(dir)
                .creation_flags(0x08000000)
                .args(ssh.get_args())
                .arg("true");
            if probe
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
                .success()
            {
                return Ok((lease, ssh));
            }
        }
        if !launched {
            fn wide(s: &str) -> Vec<u16> {
                s.encode_utf16().chain([0]).collect()
            }
            let exe = std::env::current_exe()?;
            let rc = unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    wide("runas").as_ptr(),
                    wide(exe.to_str().ok_or("Invalid path")?).as_ptr(),
                    wide(&format!("vm-guard {minutes}")).as_ptr(),
                    std::ptr::null(),
                    0,
                )
            };
            if rc as isize <= 32 {
                return Err("UAC cancelled or unavailable".into());
            }
            launched = true;
        }
        if start.elapsed().as_secs() > 90 {
            return Err("VM or pinned SSH unavailable".into());
        }
        sleep(Duration::from_secs(2));
    }
}
pub fn guest(dir: &Path, args: &[String]) -> Result<()> {
    let (_lease, mut ssh) = connect(dir)?;
    let cmd = args
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ");
    let status=ssh.arg(format!("export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; flock -o -w 30 ~/.codex-input.lock ~/.local/lab/sidelab-guest {cmd}")).status()?;
    if !status.success() {
        return Err(format!("Guest exited {status}").into());
    }
    Ok(())
}
