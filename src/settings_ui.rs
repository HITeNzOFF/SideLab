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

thread_local! {static TAB:std::cell::Cell<i32>=const{std::cell::Cell::new(30)};}
fn visible(id: i32) -> bool {
    match id {
        10..=12 | 15 => TAB.get() == 31,
        13 | 14 => TAB.get() == 32,
        40..=45 | 50..=57 => TAB.get() == 30,
        _ => true,
    }
}
fn refresh(h: HWND) {
    unsafe {
        for id in (10..=15).chain(40..=45).chain(50..=57) {
            ShowWindow(
                GetDlgItem(h, id),
                if visible(id) { SW_SHOWNA } else { SW_HIDE },
            );
        }
        RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
fn paint(c: &mut view::Canvas) {
    use dashboard::{Style::*, Surface};
    use studio::*;
    c.rect(0, 0, 576, 530, PANEL);
    nav_icon(c, 17, 26, 22, INK, PANEL);
    c.text(60, 33, 480, 22, INK, Title, "Settings");
    c.rect(0, 118, 576, 1, LINE);
    c.rect(
        marker(35 + 170 * (TAB.get() - 30)),
        118,
        127,
        3,
        appearance::accent(),
    );
    c.rect(0, 456, 576, 1, LINE);
    match TAB.get() {
        30 => {
            c.text(26, 146, 290, 16, INK, Title, "Theme");
            c.text(310, 146, 549, 15, DIM, Right, appearance::theme());
            c.text(26, 358, 270, 16, INK, Title, "Logo color");
            let index = appearance::ACCENTS
                .iter()
                .position(|&a| a == appearance::accent())
                .unwrap_or_default();
            c.logo(437, 343, 28);
            c.text(468, 358, 550, 16, INK, Right, appearance::LOGOS[index]);
        }
        31 => c.text(
            26,
            152,
            550,
            16,
            DIM,
            Body,
            "Choose a setting or use the left and right arrow keys.",
        ),
        _ => {
            c.text(
                26,
                152,
                550,
                18,
                INK,
                Title,
                "Limits for new Windows commands",
            );
            c.text(
                26,
                335,
                550,
                16,
                DIM,
                Body,
                "Limits apply to new commands and their child processes.",
            );
            c.text(
                26,
                363,
                550,
                16,
                DIM,
                Body,
                "Running tasks keep their current limits.",
            );
        }
    }
}
fn tile(c: &mut view::Canvas, id: i32, w: i32, h: i32, tint: u32, pressed: bool) {
    use dashboard::{Style::*, Surface};
    use studio::*;
    let a = appearance::accent();
    c.rect(0, 0, w, h, PANEL);
    let i = (id % 10) as usize;
    if id >= 50 {
        let color = appearance::ACCENTS[i];
        c.rounded(0, 0, w, h, 7, if a == color { a } else { tint });
        c.rounded(2, 2, w - 4, h - 4, 6, PANEL);
        c.rounded(6, 6, w - 12, h - 12, 4, color);
        if pressed {
            glyph(c, 7, 11, 11, PANEL);
        }
        return;
    }
    let title = appearance::THEMES[i];
    let selected = appearance::theme() == title;
    c.rounded(0, 0, w, h, 7, if selected { a } else { LINE });
    c.rounded(1, 1, w - 2, h - 2, 6, if pressed { LINE } else { tint });
    let ink = if selected { a } else { DIM };
    let x = w / 2 - 48;
    c.rect(x, 9, 96, 39, 0x101215);
    match i {
        0 => {
            c.rect(x + 5, 14, 24, 29, LINE);
            for j in 0..3 {
                c.rect(x + 34, 16 + j * 10, 55 - j * 7, 3, ink);
            }
        }
        1 => {
            c.rect(x + 6, 15, 84, 3, ink);
            for j in 0..2 {
                c.rect(x + 6, 25 + j * 9, 45, 3, DIM);
                c.rect(x + 60, 25 + j * 9, 30, 3, DIM);
            }
        }
        2 => {
            c.rounded(x + 10, 15, 27, 27, 14, ink);
            c.rounded(x + 13, 18, 21, 21, 11, 0x101215);
            c.rect(x + 46, 22, 42, 3, ink);
            c.rect(x + 46, 31, 34, 3, DIM);
        }
        3 => {
            c.text(x + 7, 27, x + 56, 19, ink, Editorial, "Aa");
            c.rect(x + 44, 17, 1, 24, DIM);
            c.rect(x + 53, 21, 35, 3, ink);
            c.rect(x + 53, 30, 25, 3, DIM);
        }
        4 => {
            c.rect(x + 13, 17, 1, 24, ink);
            for j in 0..3 {
                c.rect(x + 11, 16 + j * 10, 5, 5, ink);
                c.rect(x + 25, 17 + j * 10, 55 - j * 5, 3, DIM);
            }
        }
        _ => {
            c.rect(x + 32, 21, 32, 4, ink);
            c.rect(x + 16, 31, 64, 2, DIM);
        }
    }
    c.text(0, 62, w, 15, INK, Center, title);
}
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
        let key = "mode";
        let list = &MODES;
        let i = list.iter().position(|&s| v[key] == s).unwrap();
        v[key] = json!(list[(i as i64 + delta).rem_euclid(list.len() as i64) as usize]);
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
                let id = item.CtlID as i32;
                if matches!(id,40..=45|50..=57) {
                    let mut c = view::Canvas(item.hDC);
                    SetBkMode(c.0, TRANSPARENT as _);
                    tile(
                        &mut c,
                        id,
                        item.rcItem.right,
                        item.rcItem.bottom,
                        studio::hot(
                            item.hwndItem,
                            if id >= 50 { studio::PANEL } else { 0x1d2026 },
                        ),
                        item.itemState & ODS_SELECTED != 0,
                    );
                    if item.itemState & ODS_FOCUS != 0 {
                        DrawFocusRect(c.0, &item.rcItem);
                    }
                } else {
                    studio::button(item, id == 1, id >= 30, TAB.get() == id, None);
                }
                1
            }
            WM_TIMER if studio::tick(h, w, None) => 0,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                view::buffered(
                    dc,
                    RECT {
                        right: 576,
                        bottom: 530,
                        ..Default::default()
                    },
                    paint,
                );
                EndPaint(h, &ps);
                0
            }
            WM_COMMAND => {
                let id = (w & 65535) as i32;
                let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Value;
                if ptr.is_null() {
                    return 0;
                }
                let v = &mut *ptr;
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
                    30..=32 => {
                        studio::slide(h, 35 + 170 * (TAB.get() - 30), 35 + 170 * (id - 30));
                        TAB.set(id);
                        refresh(h);
                    }
                    40..=45 | 50..=57 => {
                        if id < 50 {
                            v["theme"] = json!(appearance::THEMES[(id - 40) as usize]);
                        } else {
                            v["logo"] = json!(appearance::LOGOS[(id - 50) as usize]);
                        }
                        appearance::refresh(h, v);
                        refresh(h);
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
    appearance::apply(&v);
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
            hIcon: appearance::icon(32),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: brush,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let mut r = RECT {
            right: 576,
            bottom: 530,
            ..Default::default()
        };
        AdjustWindowRect(&mut r, style, 0);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("SideLab   /   Settings").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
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
        let mut controls = vec![
            (30, 18, 68, 158, 50),
            (31, 187, 68, 157, 50),
            (32, 358, 68, 180, 50),
        ];
        for i in 0..6 {
            controls.push((40 + i, 26 + (i % 3) * 178, 170 + (i / 3) * 83, 167, 76));
        }
        for i in 0..8 {
            controls.push((50 + i, 22 + i * 68, 384, 44, 44));
        }
        for (i, id) in [10, 11, 15, 12, 13, 14].into_iter().enumerate() {
            controls.push((id, 26, 186 + (i as i32 % 4) * 63, 524, 49));
        }
        controls.extend([(2, 318, 471, 107, 43), (1, 437, 471, 113, 43)]);
        for (id, x, y, width, height) in controls {
            let title = match id {
                30 => "Appearance".into(),
                31 => "Display & idle".into(),
                32 => "Performance".into(),
                40..=45 => appearance::THEMES[(id - 40) as usize].to_owned(),
                50..=57 => appearance::LOGOS[(id - 50) as usize].to_owned(),
                _ => label(&v, id),
            };
            let b = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide(&title).as_ptr(),
                WS_CHILD
                    | WS_TABSTOP
                    | BS_OWNERDRAW as u32
                    | if visible(id) { WS_VISIBLE } else { 0 },
                x,
                y,
                width,
                height,
                h,
                id as _,
                instance,
                null(),
            );
            if b.is_null() {
                return Err("Failed to create control".into());
            }
        }
        if test {
            v["cpuPercent"] = json!(0);
            v["memoryMiB"] = json!(0);
            v["closeMinutes"] = json!(5);
            let initial = v.clone();
            for id in 40..46 {
                SendMessageW(h, WM_COMMAND, id, 0);
                assert_eq!(v["theme"], appearance::THEMES[id - 40]);
            }
            for id in 50..58 {
                SendMessageW(h, WM_COMMAND, id, 0);
                assert_eq!(v["logo"], appearance::LOGOS[id - 50]);
            }
            for id in [31, 32, 30] {
                SendMessageW(h, WM_COMMAND, id, 0);
                assert_eq!(visible(50), id == 30);
                assert_eq!(visible(14), id == 32);
            }
            v = initial;
            appearance::apply(&v);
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
                studio::hover(h, &m);
                let id = GetDlgCtrlID(m.hwnd);
                if m.message == WM_KEYDOWN
                    && matches!(id,40..=45|50..=57)
                    && matches!(m.wParam, 37 | 39)
                {
                    let (base, len) = if id < 50 { (40, 6) } else { (50, 8) };
                    let next =
                        base + (id - base + if m.wParam == 37 { -1 } else { 1 }).rem_euclid(len);
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(h, next));
                    SendMessageW(h, WM_COMMAND, next as usize, 0);
                    continue;
                }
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
    }
    Ok(())
}
