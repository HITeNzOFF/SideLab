use crate::{Result, scan};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};

// Choose by file type and PE subsystem. Never retry a failed GUI launch on the input desktop.
pub fn plan(args: &[String]) -> Result<(&'static str, Vec<String>)> {
    let (target, extra) = args.split_first().ok_or("Expected target")?;
    if let Some(path) = target.strip_prefix("guest:") {
        if !path.starts_with('/')
            || path.starts_with("//")
            || path.len() < 2
            || path.chars().any(char::is_control)
        {
            return Err("Expected guest:/absolute/path".into());
        }
        let mut v = vec!["guest".into()];
        if extra.is_empty() && path.ends_with(".log") {
            v.extend(["log".into(), path.into()]);
        } else if extra.first().is_some_and(|x| x == "--check") {
            if extra.len() > 2
                || extra.get(1).is_some_and(|x| {
                    !matches!(x.as_str(), "Auto" | "Files" | "Skyrim" | "RimWorld")
                })
            {
                return Err("Expected profile".into());
            }
            v.extend([
                "check".into(),
                path.into(),
                extra.get(1).cloned().unwrap_or_else(|| "Auto".into()),
            ]);
        } else {
            v.extend(["watch".into(), "Guest task".into(), path.into()]);
            v.extend_from_slice(extra)
        }
        return Ok(("guest", v));
    }
    let p = Path::new(target);
    crate::check_path::disk(p)?;
    scan::local(p)?;
    if p.is_dir() {
        if !extra.is_empty() && extra.iter().all(|arg| Path::new(arg).is_absolute()) {
            if args.len() > 16 {
                return Err("At most 16 projects".into());
            }
            for path in args {
                crate::check_path::Root::resolve(Path::new(path), None)?;
            }
            let mut cmd = vec!["queue".into()];
            cmd.extend_from_slice(args);
            return Ok(("local", cmd));
        }
        if extra.len() > 1
            || extra
                .first()
                .is_some_and(|x| !matches!(x.as_str(), "Auto" | "Files" | "Skyrim" | "RimWorld"))
        {
            return Err("Expected profile".into());
        }
        let mut v = vec!["check".into()];
        v.extend_from_slice(args);
        v.push("--brief".into());
        return Ok(("local", v));
    }

    let ext = p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "log" | "out" | "txt") && extra.is_empty() {
        scan::open(p)?;
        return Ok(("local", vec!["log".into(), target.clone()]));
    }
    if ext != "exe" {
        return Err("Unsupported target".into());
    }
    // Windows and Git install hard-linked executables. Only inspect the PE header here.
    let mut f = crate::check_path::verified_file(p)?;
    let mut header = [0; 64];
    f.read_exact(&mut header)?;
    let offset = u32::from_le_bytes(header[60..].try_into()?);
    f.seek(SeekFrom::Start(offset.into()))?;
    let mut pe = [0; 94];
    f.read_exact(&mut pe)?;
    if &header[..2] != b"MZ"
        || &pe[..4] != b"PE\0\0"
        || pe[23] & 32 != 0
        || u16::from_le_bytes([pe[20], pe[21]]) < 70
        || !matches!(&pe[24..26], [11, 1] | [11, 2])
    {
        return Err("Invalid executable".into());
    }
    let (engine, mut v) = match u16::from_le_bytes([pe[92], pe[93]]) {
        2 => ("private", vec!["start".into()]),
        3 => ("local", vec!["watch".into(), "Console task".into()]),
        _ => return Err("Unknown subsystem".into()),
    };
    v.extend_from_slice(args);
    Ok((engine, v))
}
