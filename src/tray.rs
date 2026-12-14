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

pub static FILE: OnceLock<PathBuf> = OnceLock::new();
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn menu(hwnd: HWND, viewer: bool) -> Result<()> {
    let path = FILE.get().ok_or("Missing path")?;
    let cfg = settings(path)?;
    let names = ["Авто", "Второй экран", "Окно", "Компактный", "Без окна"];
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
            add("mode", json!(m), names[i]);
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        for n in 1..=5 {
            add("frameSeconds", json!(n), &format!("Кадр каждые {n} с"));
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        for n in [1, 5, 10, 30, 60, 120] {
            add("idleMinutes", json!(n), &format!("Сон ВМ через {n} мин"));
        }
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        AppendMenuW(popup, MF_STRING, 104, wide("Настройки…").as_ptr());
        if !viewer {
            AppendMenuW(popup, MF_STRING, 101, wide("Задачи Windows").as_ptr());
            AppendMenuW(popup, MF_STRING, 102, wide("Задачи Debian").as_ptr());
            AppendMenuW(popup, MF_STRING, 103, wide("Экран Debian").as_ptr());
            AppendMenuW(popup, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(
            popup,
            MF_STRING,
            100,
            wide(if viewer {
                "Закрыть просмотр"
            } else {
                "Закрыть SideLab в трее"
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
        } else if cmd == 104 {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(std::env::current_exe()?)
                .arg("settings")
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
                        wide("Не удалось обновить настройки").as_ptr(),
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
    settings(&file)?;
    FILE.set(file).map_err(|_| "Already running")?;
    unsafe {
        let class = wide("SideLab.Rust.Tray.v1");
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
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            ..Default::default()
        };
        let tip = wide("SideLab · Настройки");
        icon.szTip[..tip.len()].copy_from_slice(&tip);
        if Shell_NotifyIconW(NIM_ADD, &icon) == 0 {
            return Err("Tray unavailable".into());
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Shell_NotifyIconW(NIM_DELETE, &icon);
    }
    Ok(())
}
