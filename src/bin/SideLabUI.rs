#![windows_subsystem = "windows"]
use std::{env, os::windows::process::CommandExt, process::Command};
fn start() -> std::io::Result<()> {
    let action = match env::args().nth(1).as_deref() {
        Some("settings") => "settings",
        Some("tray") => "tray",
        Some("welcome") => "welcome",
        _ => "studio",
    };
    let exe = env::current_exe()?.with_file_name("SideLab.exe");
    if !exe.is_file() {
        return Err(std::io::Error::other(
            "Extract the entire SideLab folder before opening SideLabUI.exe.",
        ));
    }
    Command::new(exe)
        .arg(action)
        .creation_flags(0x08000000)
        .spawn()?;
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                format!("{e}\0").encode_utf16().collect::<Vec<_>>().as_ptr(),
                windows_sys::w!("SideLab"),
                MB_ICONERROR,
            );
        }
    }
}
