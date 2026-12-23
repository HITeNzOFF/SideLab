use crate::{Result, json, save, settings};
use std::{
    path::PathBuf,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const MODES: [&str; 5] = ["Auto", "Second", "Window", "Compact", "Headless"];

pub const MODE_LABELS: [&str; 5] = ["Auto", "Second display", "Window", "Compact", "Headless"];
pub static FILE: OnceLock<PathBuf> = OnceLock::new();
pub fn class_name(role: &str) -> Result<Vec<u16>> {
    use sha2::{Digest, Sha256};
    let path = std::env::current_exe()?.canonicalize()?;
    let key = Sha256::digest(path.as_os_str().as_encoded_bytes());
    Ok(wide(&format!("SideLab.{role}.{key:x}")))
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn menu(hwnd: HWND, viewer: bool) -> Result<()> {
    let path = FILE.get().ok_or("Missing path")?;
    let cfg = settings(path)?;

    let mut choices = Vec::new();
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut add = |k: &'static str, v: serde_json::Value, title: &str| {
            choices.push((k, v.clone()));
            AppendMenuW(
                popup,
                if cfg[k] == v { MF_CHECKED } else { MF_STRING },
                choices.len(),
                wide(title).as_ptr(),
            );
        };
        for (i, m) in MODES.iter().enumerate() {
            add("mode", json!(m), MODE_LABELS[i]);
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        for n in 1..=5 {
            add("frameSeconds", json!(n), &format!("Frame interval · {n} s"));
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        for n in [1, 5, 10, 30, 60, 120] {
            add(
                "idleMinutes",
                json!(n),
                &format!("Save VM after {n} min of inactivity"),
            );
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        AppendMenuW(
            popup,
            MF_STRING,
            105,
            wide(if viewer { "Home…" } else { "Open SideLab…" }).as_ptr(),
        );
        AppendMenuW(popup, MF_STRING, 104, wide("Settings…").as_ptr());
        if !viewer {
            AppendMenuW(popup, MF_STRING, 101, wide("Windows tasks").as_ptr());
            AppendMenuW(popup, MF_STRING, 102, wide("Debian tasks").as_ptr());
            AppendMenuW(popup, MF_STRING, 103, wide("Debian desktop").as_ptr());
            AppendMenuW(popup, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(
            popup,
            MF_STRING,
            100,
            wide(if viewer {
                "Close viewer"
            } else {
                "Exit SideLab tray"
            })
            .as_ptr(),
        );
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(popup);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        if cmd == 100 {
            DestroyWindow(hwnd);
        } else if cmd == 104 || cmd == 105 {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(std::env::current_exe()?)
                .arg(if cmd == 104 {
                    "settings"
                } else if viewer {
                    "welcome"
                } else {
                    "studio"
                })
                .creation_flags(0x08000000)
                .spawn()?;
        } else if !viewer && (101..=103).contains(&cmd) {
            use std::os::windows::process::CommandExt;
            let source = ["dashboard", "dashboard-guest", "guest"][(cmd - 101) as usize];
            std::process::Command::new(std::env::current_exe()?)
                .args(["view", source])
                .creation_flags(0x08000000)
                .spawn()?;
        } else if cmd > 0 {
            if let Some((key, val)) = choices.get(cmd as usize - 1) {
                save(path, key, val.clone())?
            }
        }
    }
    Ok(())
}
unsafe extern "system" fn callback(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_APP if matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
                if menu(hwnd, false).is_err() {
                    MessageBoxW(
                        hwnd,
                        wide("Could not update settings.").as_ptr(),
                        wide("SideLab").as_ptr(),
                        MB_ICONERROR,
                    );
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
pub fn run(file: PathBuf) -> Result<()> {
    crate::appearance::apply(&settings(&file)?);
    FILE.set(file).map_err(|_| "Already running")?;
    unsafe {
        let class = class_name("Tray")?;
        if !FindWindowW(class.as_ptr(), null()).is_null() {
            return Ok(());
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(callback),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: WM_APP,
            hIcon: crate::appearance::icon(32),
            ..Default::default()
        };
        let tip = wide("SideLab · Settings");
        icon.szTip[..tip.len()].copy_from_slice(&tip);
        if Shell_NotifyIconW(NIM_ADD, &icon) == 0 {
            return Err("Tray unavailable".into());
        }
        SetTimer(hwnd, 1, 3000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER
                && let Ok(cfg) = settings(FILE.get().unwrap())
                && crate::appearance::apply(&cfg)
            {
                icon.hIcon = crate::appearance::icon(32);
                Shell_NotifyIconW(NIM_MODIFY, &icon);
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Shell_NotifyIconW(NIM_DELETE, &icon);
    }
    Ok(())
}
