use crate::{
    tray::{MODES, wide},
    *,
};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};

fn label(v: &Value, id: i32) -> String {
    match id {
        10 => format!(
            "Display mode     ·     {}",
            tray::MODE_LABELS[MODES.iter().position(|&s| v["mode"] == s).unwrap()]
        ),
        11 => format!("Frame interval     ·     {} s", v["frameSeconds"]),
        12 => format!("Save VM after {} min of inactivity", v["idleMinutes"]),
        13 => format!(
            "CPU limit     ·     {}",
            if v["cpuPercent"] == 0 {
                "Off".into()
            } else {
                format!("{}%", v["cpuPercent"])
            }
        ),
        14 => format!(
            "Memory limit     ·     {}",
            if v["memoryMiB"] == 0 {
                "Off".into()
            } else {
                format!("{} MiB", v["memoryMiB"])
            }
        ),
        15 => {
            if v["closeMinutes"] == 0 {
                "Keep task monitor open".into()
            } else {
                format!("Close task monitor after {} min idle", v["closeMinutes"])
            }
        }
        1 => "Save".into(),
        _ => "Cancel".into(),
    }
}
fn change(v: &mut Value, id: i32, delta: i64) {
    if id == 10 {
        let i = MODES.iter().position(|&s| v["mode"] == s).unwrap();
        v["mode"] = json!(MODES[(i as i64 + delta).rem_euclid(5) as usize]);
    } else if id >= 13 {
        let (key, values): (&str, &[u64]) = match id {
            13 => ("cpuPercent", &[0, 10, 25, 50, 75]),
            14 => ("memoryMiB", &[0, 256, 512, 1024, 2048, 4096, 8192, 16384]),
            _ => ("closeMinutes", &[0, 1, 2, 5, 10, 15, 30, 60, 120]),
        };
        let n = v[key].as_u64().unwrap();
        let next = if delta > 0 {
            values.iter().find(|&&x| x > n).unwrap_or(&values[0])
        } else {
            values
                .iter()
                .rev()
                .find(|&&x| x < n)
                .unwrap_or(values.last().unwrap())
        };
        v[key] = json!(next);
    } else {
        let (k, max) = if id == 11 {
            ("frameSeconds", 5)
        } else {
            ("idleMinutes", 120)
        };
        v[k] = json!((v[k].as_i64().unwrap() - 1 + delta).rem_euclid(max) + 1)
    }
}
unsafe extern "system" fn callback(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DRAWITEM => {
                let item = &*(l as *const DRAWITEMSTRUCT);
                let dc = item.hDC;
                let focus = item.itemState & ODS_FOCUS != 0;
                let brush = CreateSolidBrush(if item.itemState & ODS_SELECTED != 0 {
                    0x55403a
                } else if item.CtlID == 1 {
                    0x493e27
                } else {
                    0x272421
                });
                FillRect(dc, &item.rcItem, brush);
                DeleteObject(brush);
                let mut text = [0u16; 160];
                let n = GetWindowTextW(item.hwndItem, text.as_mut_ptr(), 160);
                let old = SelectObject(dc, SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as _);
                SetBkMode(dc, TRANSPARENT as _);
                SetTextColor(dc, 0xf3eeeb);
                let mut r = item.rcItem;
                DrawTextW(
                    dc,
                    text.as_ptr(),
                    n,
                    &mut r,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER,
                );
                SelectObject(dc, old);
                if focus {
                    DrawFocusRect(dc, &r);
                }
                1
            }
            WM_CTLCOLORSTATIC => {
                SetTextColor(w as _, 0xc7bcb8);
                SetBkMode(w as _, TRANSPARENT as _);
                GetClassLongPtrW(h, GCLP_HBRBACKGROUND) as _
            }
            WM_COMMAND => {
                let id = (w & 65535) as i32;
                let v = &mut *(GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Value);
                match id {
                    1 => {
                        if persist(tray::FILE.get().unwrap(), v).is_err() {
                            MessageBoxW(
                                h,
                                wide("Could not save settings.").as_ptr(),
                                wide("SideLab").as_ptr(),
                                MB_ICONERROR,
                            );
                        } else {
                            DestroyWindow(h);
                        }
                    }
                    2 => {
                        DestroyWindow(h);
                    }
                    10..=15 => {
                        change(v, id, if w >> 16 == 1 { -1 } else { 1 });
                        let b = GetDlgItem(h, id);
                        SetWindowTextW(b, wide(&label(v, id)).as_ptr());
                        InvalidateRect(b, null(), 1);
                    }
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
pub fn run(file: PathBuf, test: bool) -> Result<()> {
    let mut v = settings(&file)?;
    tray::FILE.set(file).map_err(|_| "Settings already open")?;
    unsafe {
        let class = tray::class_name("Settings")?;
        if !test {
            let prev = FindWindowW(class.as_ptr(), null());
            if !prev.is_null() {
                ShowWindow(prev, SW_RESTORE);
                SetForegroundWindow(prev);
                return Ok(());
            }
        }
        let instance = GetModuleHandleW(null());
        let brush = CreateSolidBrush(0x181615);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(callback),
            hInstance: instance,
            hIcon: LoadIconW(instance, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: brush,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("SideLab   /   Settings").as_ptr(),
            WS_CAPTION | WS_SYSMENU,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            444,
            550,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        SetWindowLongPtrW(h, GWLP_USERDATA, (&mut v as *mut Value) as _);
        DwmSetWindowAttribute(h, 20, (&1i32 as *const i32).cast(), 4);
        let font = CreateFontW(
            -17,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        for (id, x, y, width) in [
            (0, 18, 18, 392),
            (10, 18, 56, 392),
            (11, 18, 112, 392),
            (12, 18, 168, 392),
            (15, 18, 224, 392),
            (3, 18, 286, 392),
            (13, 18, 318, 392),
            (14, 18, 374, 392),
            (2, 18, 444, 184),
            (1, 214, 444, 196),
        ] {
            let (class, title, style) = if matches!(id, 0 | 3) {
                (
                    "STATIC",
                    if id == 0 {
                        "Click or use ← and → to change a setting"
                    } else {
                        "Limits for new Windows commands"
                    }
                    .into(),
                    0,
                )
            } else {
                ("BUTTON", label(&v, id), WS_TABSTOP | BS_OWNERDRAW as u32)
            };
            let b = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(&title).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                if class == "STATIC" { 26 } else { 46 },
                h,
                id as _,
                instance,
                null(),
            );
            if b.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            SendMessageW(b, WM_SETFONT, font as _, 1);
        }
        if test {
            v["cpuPercent"] = json!(0);
            v["memoryMiB"] = json!(0);
            v["closeMinutes"] = json!(5);
            let before = v.clone();
            for id in 10..=15 {
                SendMessageW(h, WM_COMMAND, id, 0);
                assert_ne!(before, v);
                SendMessageW(h, WM_COMMAND, id + 65536, 0);
                assert_eq!(before, v)
            }
            DestroyWindow(h);
        } else {
            ShowWindow(h, SW_SHOW);
            let mut m = MSG::default();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                let id = GetDlgCtrlID(m.hwnd);
                if m.message == WM_KEYDOWN && (10..=15).contains(&id) && matches!(m.wParam, 37 | 39)
                {
                    SendMessageW(
                        h,
                        WM_COMMAND,
                        id as usize + if m.wParam == 37 { 65536 } else { 0 },
                        0,
                    );
                    continue;
                }
                if IsDialogMessageW(h, &m) == 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        DeleteObject(font);
    }
    Ok(())
}
