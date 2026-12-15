use crate::{Result, settings, tray, vm};
use base64::Engine;
use std::{
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::{Mutex, OnceLock},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
struct Frame {
    report: Option<serde_json::Value>,
    i: BITMAPINFO,
    pixels: Vec<u8>,
}
static IMAGE: Mutex<Option<Frame>> = Mutex::new(None);
static CONFIG: OnceLock<PathBuf> = OnceLock::new();
static MODE: Mutex<String> = Mutex::new(String::new());
fn decode(data: &[u8]) -> Result<Frame> {
    let mut decoder = png::Decoder::new(data);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    if reader.output_buffer_size() > 144_000_000 {
        return Err("Frame too large".into());
    }
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes)?;
    let stride = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err("Expected RGB".into()),
    };
    let pixels = bytes[..info.buffer_size()]
        .chunks_exact(stride)
        .flat_map(|p| [p[2], p[1], p[0], 0])
        .collect();
    Ok(Frame {
        report: None,
        i: BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: info.width as i32,
                biHeight: -(info.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        },
        pixels,
    })
}
unsafe extern "system" fn monitor(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> i32 {
    let mut m = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if GetMonitorInfoW(h, &mut m) != 0 {
            (*(l as *mut Vec<MONITORINFO>)).push(m)
        }
    }
    1
}
fn layout(h: HWND, force: bool) -> Result<()> {
    let config = settings(CONFIG.get().unwrap())?;
    let mode = config["mode"].as_str().unwrap();
    let mut prev = MODE.lock().unwrap();
    if !force && *prev == mode {
        return Ok(());
    }
    *prev = mode.into();
    drop(prev);
    unsafe {
        if mode == "Headless" {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return Ok(());
        }
        let mut monitors = Vec::<MONITORINFO>::new();
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(monitor),
            &mut monitors as *mut _ as isize,
        );
        let second = monitors
            .iter()
            .find(|m| m.dwFlags & 1 == 0)
            .filter(|_| matches!(mode, "Auto" | "Second"));
        let rect = if let Some(m) = second {
            m.rcMonitor
        } else {
            let area = monitors
                .iter()
                .find(|m| m.dwFlags & 1 != 0)
                .ok_or("No primary monitor")?
                .rcWork;
            let compact = matches!(mode, "Auto" | "Compact");
            let w = (if compact { 480 } else { 1080 })
                .min(area.right - area.left - 24)
                .min((area.bottom - area.top - 24) * 16 / 9);
            let height = w * 9 / 16;
            let x = if compact {
                area.right - w - 12
            } else {
                (area.left + area.right - w) / 2
            };
            let y = if compact {
                area.bottom - height - 12
            } else {
                (area.top + area.bottom - height) / 2
            };
            RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + height,
            }
        };
        let style = if second.is_some() {
            WS_POPUP
        } else {
            WS_OVERLAPPEDWINDOW
        };
        if IsZoomed(h) != 0 {
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        SetWindowLongW(
            h,
            GWL_STYLE,
            (style | (GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE)) as i32,
        );
        if SetWindowPos(
            h,
            null_mut(),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
        ) == 0
        {
            return Err("Layout failed".into());
        }
    }
    Ok(())
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER | WM_DISPLAYCHANGE => {
                let _ = layout(h, msg == WM_DISPLAYCHANGE);
                0
            }
            WM_RBUTTONUP => {
                let _ = tray::menu(h, true);
                let _ = layout(h, false);
                0
            }
            WM_KEYDOWN if w == 27 => {
                DestroyWindow(h);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_ERASEBKGND => 1,
            WM_APP => {
                InvalidateRect(h, null(), 0);
                0
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut paint);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                if let Ok(frame) = IMAGE.lock() {
                    if let Some(f) = frame.as_ref() {
                        if let Some(report) = &f.report {
                            draw(dc, r, report);
                            EndPaint(h, &paint);
                            return 0;
                        }
                        let brush = CreateSolidBrush(0x110f0e);
                        FillRect(dc, &r, brush);
                        DeleteObject(brush);
                        let (x, y) = (f.i.bmiHeader.biWidth, -f.i.bmiHeader.biHeight);
                        let scale = (r.right as f64 / x as f64).min(r.bottom as f64 / y as f64);
                        let (width, height) =
                            ((x as f64 * scale) as i32, (y as f64 * scale) as i32);
                        SetStretchBltMode(dc, HALFTONE);
                        StretchDIBits(
                            dc,
                            (r.right - width) / 2,
                            (r.bottom - height) / 2,
                            width,
                            height,
                            0,
                            0,
                            x,
                            y,
                            f.pixels.as_ptr().cast(),
                            &f.i,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                    }
                }
                EndPaint(h, &paint);
                0
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
fn frame(input: &mut impl BufRead, dashboard: bool) -> Result<Frame> {
    let mut line = Vec::new();
    input.take(64 * 1024 * 1024).read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        return Err("No complete frame".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(line)?;
    if dashboard {
        let report = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        return Ok(Frame {
            i: Default::default(),
            pixels: vec![],
            report: Some(report),
        });
    }
    decode(&bytes)
}
pub fn run(file: PathBuf, args: &[String], test: bool, vm_dir: PathBuf) -> Result<()> {
    let cfg = settings(&file)?;
    if cfg["mode"] == "Headless" && !test {
        return Ok(());
    }
    let class = tray::class_name(&format!("Monitor.{}", args.join(".")))?;
    if !test {
        unsafe {
            let prev = FindWindowW(class.as_ptr(), null());
            if !prev.is_null() {
                if IsIconic(prev) != 0 {
                    ShowWindowAsync(prev, SW_SHOWNOACTIVATE);
                }
                SetWindowPos(
                    prev,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                );
                return Ok(());
            }
        }
    }
    let delay = cfg["frameSeconds"].as_u64().unwrap();

    let dashboard = args == ["dashboard"] || args == ["dashboard-guest"];
    let mut cmd = if dashboard {
        if args == ["dashboard-guest"] {
            let (lease, mut ssh) = vm::connect(&vm_dir)?;
            drop(lease);
            ssh.arg("cd ~/.local/lab && { ./sidelab-guest report-stream 2>/dev/null || while :; do if test -s current.json; then base64 -w0 current.json; fi; echo; sleep 1; done; }");
            ssh
        } else {
            let mut c = Command::new(std::env::current_exe()?);
            c.arg("report-stream");
            c
        }
    } else if args == ["guest"] {
        let (lease, mut ssh) = vm::connect(&vm_dir)?;
        drop(lease);
        ssh.arg(format!("export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; while :; do scrot --format png -o - | base64 -w0 || break; echo; sleep {delay}; done"));
        ssh
    } else if args.len() == 5 {
        let mut c = Command::new(std::env::current_exe()?);
        c.arg("stream").args(args).arg(delay.to_string());
        c
    } else {
        return Err("view guest | view DESKTOP PID HWND STARTED SECONDS".into());
    };
    let mut child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let result = (|| -> Result<()> {
        CONFIG.set(file.clone()).unwrap();
        tray::FILE.set(file).unwrap();
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

            let inst = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                hIcon: LoadIconW(inst, 1 as _),
                lpszClassName: class.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err("View registration".into());
            }
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                tray::wide("SideLab — Monitor").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                480,
                270,
                null_mut(),
                null_mut(),
                inst,
                null(),
            );
            if h.is_null() {
                return Err("View creation".into());
            }
            let dark = 1i32;
            DwmSetWindowAttribute(h, 20, (&dark as *const i32).cast(), 4);
            layout(h, true)?;
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                while let Ok(f) = frame(&mut reader, dashboard) {
                    if tx.send(f).is_err() {
                        break;
                    }
                }
            });
            let next = || -> Result<()> {
                let f = rx.recv_timeout(Duration::from_secs(12))?;
                *IMAGE.lock().unwrap() = Some(f);
                Ok(())
            };
            next()?;
            if test {
                next()?;
                InvalidateRect(h, null(), 0);
                SendMessageW(h, WM_PAINT, 0, 0);
                DestroyWindow(h);
                println!("PASS native window and two frames");
                return Ok(());
            }
            ShowWindow(h, SW_SHOWNOACTIVATE);
            SetTimer(h, 1, 1000, None);
            let hwnd = h as usize;
            std::thread::spawn(move || {
                while let Ok(f) = rx.recv_timeout(Duration::from_secs(12)) {
                    *IMAGE.lock().unwrap() = Some(f);
                    PostMessageW(hwnd as HWND, WM_APP, 0, 0);
                }
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            });
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}
use crate::dashboard::{self, Style, Surface};
pub(crate) struct Canvas(pub HDC);
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
impl Surface for Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let brush = GetStockObject(DC_BRUSH);
            SetDCBrushColor(self.0, rgb(color));
            FillRect(
                self.0,
                &RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                brush,
            );
        }
    }
    fn logo(&mut self, x: i32, y: i32, size: i32) {
        unsafe {
            let icon = LoadImageW(
                GetModuleHandleW(null()),
                1 as _,
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            );
            DrawIconEx(self.0, x, y, icon, size, size, 0, null_mut(), DI_NORMAL);
        }
    }
    fn text(
        &mut self,
        x: i32,
        y: i32,
        right: i32,
        size: i32,
        color: u32,
        style: Style,
        text: &str,
    ) {
        if right <= x || text.is_empty() {
            return;
        }
        unsafe {
            let dc = self.0;
            let name = match style {
                Style::Time => "Consolas",
                Style::Title => "Segoe UI Semibold",
                _ => "Segoe UI",
            };
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                if matches!(style, Style::Title) {
                    600
                } else {
                    400
                },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                tray::wide(name).as_ptr(),
            );
            let old = SelectObject(dc, font);
            SetTextColor(dc, rgb(color));
            let mut area = RECT {
                left: x,
                top: y - size,
                right,
                bottom: y + size,
            };
            let mut chars = text.encode_utf16().take(512).collect::<Vec<_>>();
            let flags = DT_SINGLELINE
                | DT_END_ELLIPSIS
                | DT_NOPREFIX
                | DT_VCENTER
                | if matches!(style, Style::Right) {
                    DT_RIGHT
                } else {
                    0
                };
            DrawTextW(dc, chars.as_mut_ptr(), chars.len() as i32, &mut area, flags);
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }
}
fn draw(dc: HDC, r: RECT, s: &serde_json::Value) {
    let (w, h) = (r.right, r.bottom);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let buf = CreateCompatibleDC(dc);
        if buf.is_null() {
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        if !bitmap.is_null() {
            let old = SelectObject(buf, bitmap);
            SetBkMode(buf, TRANSPARENT as i32);
            dashboard::draw(&mut Canvas(buf), w, h, s);
            BitBlt(dc, 0, 0, w, h, buf, 0, 0, SRCCOPY);
            SelectObject(buf, old);
            DeleteObject(bitmap);
        }
        DeleteDC(buf);
    }
}
