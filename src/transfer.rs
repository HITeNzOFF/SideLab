use crate::Result;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
};
pub fn relative(name: &str) -> Result<()> {
    if name.is_empty()||name.len()>2048||name.split('/').any(|p|p.is_empty()||p.starts_with('.')||p.ends_with(['.',' ']))||name.contains(['\\',':'])||name.chars().any(char::is_control)||regex::Regex::new(r"(?i)secret|credential|password|token|private.key|appsettings|\.(pem|key|pfx|ess|skse)$")?.is_match(name){return Err("Invalid or sensitive path".into())}
    Ok(())
}
#[cfg(windows)]
pub fn send(dir: &Path, a: &[String]) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    use std::process::Stdio;
    if !(3..=5002).contains(&a.len())
        || !regex::Regex::new("^[A-Za-z0-9][A-Za-z0-9_-]{0,47}$")?.is_match(&a[0])
    {
        return Err("Expected app, root, selected files".into());
    }
    let root = Path::new(&a[1]);
    crate::scan::local(root)?;
    let mut files = vec![];
    let mut total = 0u64;
    for f in &a[2..] {
        let name = f.replace('\\', "/");
        relative(&name)?;
        let path = root.join(&name);
        for parent in path.ancestors().take_while(|p| *p != root) {
            if parent.symlink_metadata()?.file_attributes() & 1030 != 0 {
                return Err("Hidden or linked path".into());
            }
        }
        let file = crate::scan::open(&path)?;
        let size = file.metadata()?.len();
        total = total.checked_add(size).ok_or("Size overflow")?;
        files.push((name, path, size));
    }
    let (_lease, mut ssh) = crate::vm::connect(dir)?;
    let mut child = ssh
        .arg(format!(
            "flock -o -w 30 ~/.codex-input.lock ~/.local/lab/sidelab-guest import {} {} {total}",
            a[0],
            files.len()
        ))
        .stdin(Stdio::piped())
        .spawn()?;
    let transfer = (|| -> Result<()> {
        let mut out = child.stdin.take().unwrap();
        for (name, path, size) in files {
            let mut input = crate::scan::open(&path)?.take(size);
            writeln!(out, "{}", serde_json::json!([name, size]))?;
            let mut hash = Sha256::new();
            let mut buf = vec![0; 196608];
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
                out.write_all(&buf[..n])?
            }
            if input.limit() != 0 {
                return Err("File truncated".into());
            }
            out.write_all(&hash.finalize())?;
        }
        out.write_all(b"END")?;
        Ok(())
    })();
    let status = child.wait()?;
    transfer?;
    if !status.success() {
        return Err("Import failed".into());
    }
    Ok(())
}
#[cfg(unix)]
pub fn receive(root: &Path, a: &[String], mut input: impl std::io::BufRead) -> Result<()> {
    if a.len() != 3 || !regex::Regex::new("^[A-Za-z0-9][A-Za-z0-9_-]{0,47}$")?.is_match(&a[0]) {
        return Err("Invalid app".into());
    }
    let count = a[1].parse::<usize>()?;
    let mut remaining = a[2].parse::<u64>()?;
    std::fs::create_dir_all(root)?;
    crate::scan::local(root)?;
    let dest = root.join(&a[0]);
    if dest.try_exists()? || !(1..=5000).contains(&count) {
        return Err("Invalid import".into());
    }
    use std::os::unix::ffi::OsStrExt;
    let mut stat = std::mem::MaybeUninit::uninit();
    let path = std::ffi::CString::new(root.as_os_str().as_bytes())?;
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return Err("Disk space unavailable".into());
    }
    let stat = unsafe { stat.assume_init() };
    if stat.f_bavail.saturating_mul(stat.f_frsize) < remaining.saturating_add(512 * 1024 * 1024) {
        return Err("Insufficient space".into());
    }
    let stage = tempfile::tempdir_in(root)?;
    for _ in 0..count {
        use std::io::BufRead;
        let mut line = String::new();
        input.by_ref().take(16384).read_line(&mut line)?;
        let (name, size): (String, u64) = serde_json::from_str(&line)?;
        relative(&name)?;
        remaining = remaining.checked_sub(size).ok_or("Size mismatch")?;
        let path = stage.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut file = std::fs::File::create_new(path)?;
        let mut hash = Sha256::new();
        let mut chunk = vec![0; 196608];
        let mut stream = input.by_ref().take(size);
        loop {
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            hash.update(&chunk[..n]);
            file.write_all(&chunk[..n])?
        }
        let mut check = [0; 32];
        input.read_exact(&mut check)?;
        if hash.finalize()[..] != check {
            return Err("Checksum mismatch".into());
        }
    }
    let mut end = [0; 3];
    input.read_exact(&mut end)?;
    if &end != b"END" || remaining != 0 {
        return Err("Incomplete transfer".into());
    }
    let old = std::ffi::CString::new(stage.path().as_os_str().as_bytes())?;
    let new = std::ffi::CString::new(dest.as_os_str().as_bytes())?;
    if unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            old.as_ptr(),
            libc::AT_FDCWD,
            new.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } != 0
    {
        return Err("Destination unavailable".into());
    }
    println!("verified={count}");
    Ok(())
}
#[test]
fn paths() {
    for name in [
        "../file",
        "X:/a",
        "folder/.env",
        "password.json",
        "s.ess",
        "bad\\file",
    ] {
        assert!(relative(name).is_err())
    }
    assert!(relative("lib/Test.dll").is_ok())
}
