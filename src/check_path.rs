use crate::{Result, Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Debug)]
pub struct Blocked(pub Value);
impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("linked_path")
    }
}
impl std::error::Error for Blocked {}
fn blocked(p: &Path, kind: &str) -> Box<dyn std::error::Error> {
    Box::new(Blocked(
        json!({"status":"error","code":"linked_path","type":kind,"component":p,"hint":"Use the verified physical path."}),
    ))
}
pub fn disk(p: &Path) -> Result<()> {
    let mut parts = p.components();
    if !matches!(parts.next(),Some(Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)))
        || parts.next() != Some(Component::RootDir)
        || p.parent().is_none()
        || parts.any(|x| {
            !matches!(x, Component::Normal(_))
                || x.as_os_str()
                    .to_str()
                    .is_none_or(|s| s.contains(':') || s.ends_with(['.', ' ']))
        })
    {
        return Err("Expected absolute local path".into());
    }
    let drive = crate::tray::wide(&format!("{}\\", &p.to_str().ok_or("Path")?[..2]));
    if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6) {
        return Err("Local drive required".into());
    }
    Ok(())
}
fn tag(f: &File) -> Result<u32> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    if unsafe {
        GetFileInformationByHandleEx(
            f.as_raw_handle(),
            FileAttributeTagInfo,
            (&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            size_of_val(&info) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(info.ReparseTag)
}
fn verify(f: &File, p: &Path) -> Result<()> {
    let mut buf = [0u16; 1024];
    let n = unsafe {
        GetFinalPathNameByHandleW(f.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0)
    } as usize;
    if n == 0 || n >= buf.len() {
        return Err("Cannot verify local path".into());
    }
    let actual = String::from_utf16(&buf[..n])?;
    let expected = p.to_str().ok_or("Path")?.replace('/', "\\");
    if !actual
        .strip_prefix(r"\\?\")
        .is_some_and(|s| s.eq_ignore_ascii_case(expected.trim_end_matches('\\')))
    {
        return Err("Path changed".into());
    }
    Ok(())
}
// Keep each ancestor open without delete/write sharing while using its children.
pub struct Root {
    pub path: PathBuf,
    _pins: Vec<File>,
}
impl Root {
    pub fn resolve(p: &Path, pair: Option<(&Path, &Path)>) -> Result<Self> {
        disk(p)?;
        let mut pins = vec![];
        let mut physical: PathBuf = p.components().collect();
        if let Some((alias, target)) = pair {
            disk(alias)?;
            disk(target)?;
            let tail = p.strip_prefix(alias).map_err(|_| "Outside junction")?;
            let link = pin(alias, true, &mut pins)?;
            let dest = fs::read_link(alias)?;
            let raw = dest.to_str().ok_or("Target")?;
            let dest = Path::new(raw.strip_prefix(r"\\?\").unwrap_or(raw));
            if dest != target {
                return Err(blocked(alias, "junction"));
            }
            pins.push(link);
            physical = target.components().chain(tail.components()).collect();
        }
        let last = pin(&physical, false, &mut pins)?;
        pins.push(last);
        Ok(Self {
            path: physical,
            _pins: pins,
        })
    }
}
fn pin(p: &Path, alias: bool, pins: &mut Vec<File>) -> Result<File> {
    let mut dirs = p.ancestors().collect::<Vec<_>>();
    dirs.pop();
    for dir in dirs.into_iter().rev() {
        let f = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dir)?;
        let t = tag(&f)?;
        if dir == p && alias && t == 0xa0000003 {
            return Ok(f);
        }
        if t != 0 {
            return Err(blocked(
                dir,
                match t {
                    0xa0000003 => "junction",
                    0xa000000c => "symlink",
                    _ => "reparse",
                },
            ));
        }
        if !f.metadata()?.is_dir() {
            return Err("Expected directory".into());
        }
        verify(&f, dir)?;
        if dir == p {
            if alias {
                return Err("Expected junction".into());
            }
            return Ok(f);
        }
        pins.push(f);
    }
    Err("Missing directory".into())
}
pub fn file(p: &Path) -> Result<File> {
    crate::scan::single(verified_file(p)?)
}
pub fn verified_file(p: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(p)?;
    if tag(&f)? != 0 {
        return Err(blocked(p, "reparse"));
    }
    verify(&f, p)?;
    Ok(f)
}
