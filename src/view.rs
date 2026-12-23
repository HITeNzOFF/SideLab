use crate::{Result, dense, settings, tray, vm};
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
// The report stream keeps updating while the user reads a pinned history entry.
static HISTORY: Mutex<Option<(Vec<serde_json::Value>, usize)>> = Mutex::new(None);
static LOCAL: OnceLock<bool> = OnceLock::new();

// A manually opened dashboard stays pinned. Only task-launched monitors expire.
#[derive(Default)]
struct Idle {
    since: Option<std::time::Instant>,
    last: Option<f64>,
}
impl Idle {
    fn expired(
        &mut self,
        now: std::time::Instant,
        minutes: u64,
        report: &serde_json::Value,
        reading: bool,
    ) -> bool {
        let start = report["start"].as_f64();
        if self.last != start {
            self.since = None;
            self.last = start;
        }
        if reading
            || matches!(report["status"].as_str(), Some("running" | "paused"))
            || minutes == 0
        {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        now.duration_since(since) >= Duration::from_secs(minutes * 60)
    }
}
static IDLE: Mutex<Option<Idle>> = Mutex::new(None);
const REOPEN: u32 = WM_APP + 1;

#[test]
fn idle_deadline() {
    let mut timer = Idle::default();
    let mut report = serde_json::json!({"status":"ok","start":1});
    let now = std::time::Instant::now();
    let mut expired = |t, r: &serde_json::Value, reading| {
        timer.expired(now + Duration::from_secs(t), 1, r, reading)
    };
    assert!(!expired(0, &report, false));
    assert!(expired(60, &report, false));
    report["status"] = serde_json::json!("paused");
    assert!(!expired(120, &report, false));
    report["status"] = serde_json::json!("running");
    assert!(!expired(300, &report, false));
    report["status"] = serde_json::json!("ok");
    report["start"] = serde_json::json!(2);
    assert!(!expired(360, &report, false));
    assert!(!expired(420, &report, true));
    assert!(!expired(480, &report, false));
    assert!(expired(540, &report, false));
}

fn navigate(h: HWND, key: usize) {
    if LOCAL.get() != Some(&true) {
        return;
    }
    let mut entry = HISTORY.lock().unwrap();
    match key {
        72 | 27 if entry.is_some() => *entry = None,
        72 => {
            if let Some(dir) = CONFIG.get().and_then(|p| p.parent()) {
                if let Ok(mut rows) = crate::jobs::history(dir) {
                    rows.retain(serde_json::Value::is_object);
                    if rows.is_empty() {
                        rows.push(serde_json::json!({"task":"No earlier tasks","lines":[]}));
                    }
                    *entry = Some((rows, 0));
                }
            }
        }
        37 | 39 => {
            if let Some((rows, i)) = entry.as_mut() {
                if key == 37 {
                    *i = i.saturating_sub(1)
                } else {
                    *i = (*i + 1).min(rows.len() - 1)
                }
            }
        }
        _ => return,
    }
    unsafe {
        InvalidateRect(h, null(), 0);
    }
}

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
fn compact(mode: &str, manual_studio: bool) -> bool {
    mode == "Compact" || mode == "Auto" && !manual_studio
}

#[test]
fn studio_one_screen() {
    assert!(!compact("Auto", true));
    assert!(compact("Auto", false));
    assert!(compact("Compact", true));
    assert!(!compact("Window", false));
}

fn layout(h: HWND, force: bool) -> Result<()> {
    let config = settings(CONFIG.get().unwrap())?;
    crate::appearance::refresh(h, &config);
    let mode = config["mode"].as_str().unwrap();
    if let Some(timer) = IDLE.lock().unwrap().as_mut() {
        let reading = HISTORY.lock().unwrap().is_some();
        let image = IMAGE.lock().unwrap();
        if let Some(report) = image.as_ref().and_then(|f| f.report.as_ref())
            && timer.expired(
                std::time::Instant::now(),
                config["closeMinutes"].as_u64().unwrap(),
                report,
                reading,
            )
        {
            unsafe {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
            return Ok(());
        }
    }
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
            let compact = compact(
                mode,
                LOCAL.get() == Some(&true)
                    && crate::appearance::theme() == "Studio"
                    && IDLE.lock().unwrap().is_none(),
            );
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
            REOPEN => {
                let mut idle = IDLE.lock().unwrap();
                if w == 0 {
                    let was_automatic = idle.take().is_some();
                    drop(idle);
                    if was_automatic && crate::appearance::theme() == "Studio" {
                        let _ = layout(h, true);
                    }
                } else if let Some(timer) = idle.as_mut() {
                    *timer = Idle::default();
                }
                0
            }
            WM_TIMER if w == crate::studio::FX => {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                let u = dashboard::unit(r.right, r.bottom);
                if LOCAL.get() == Some(&true) && dense::enabled(r.right, r.bottom) {
                    r.top = 128 * r.bottom / 698;
                    r.bottom = 134 * r.bottom / 698 + 1;
                } else {
                    r.top = 12 * u + u / 2;
                    r.bottom = r.top + u;
                }
                crate::studio::tick(h, w, Some(r));
                0
            }
            WM_TIMER | WM_DISPLAYCHANGE => {
                let _ = layout(h, msg == WM_DISPLAYCHANGE);
                0
            }
            WM_RBUTTONUP => {
                let _ = tray::menu(h, true);
                let _ = layout(h, false);
                0
            }
            WM_LBUTTONUP if LOCAL.get() == Some(&true) => {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                let x = l as i16 as i32;
                let y = (l >> 16) as i16 as i32;
                let reading = HISTORY.lock().unwrap().is_some();
                if dense::enabled(r.right, r.bottom) {
                    let report = if reading {
                        HISTORY
                            .lock()
                            .unwrap()
                            .as_ref()
                            .map(|(rows, i)| rows[*i].clone())
                    } else {
                        IMAGE
                            .lock()
                            .unwrap()
                            .as_ref()
                            .and_then(|f| f.report.clone())
                    };
                    if let Some(s) = report
                        && let Some(id) =
                            dense::hit(x * 1200 / r.right, y * 698 / r.bottom, &s, reading)
                    {
                        if id == 72 || reading && matches!(id, 37 | 39) {
                            navigate(h, id)
                        } else {
                            dense::action(id, &s);
                            InvalidateRect(h, null(), 0);
                        }
                    }
                } else if let Some(key) = dashboard::navigation(r.right, r.bottom, x, y, reading) {
                    navigate(h, key);
                }
                0
            }
            WM_KEYDOWN if w == 36 && LOCAL.get() == Some(&true) => {
                if l & (1 << 30) == 0 && crate::appearance::theme() == "Studio" {
                    dense::action(25, &serde_json::Value::Null);
                }
                0
            }
            WM_KEYDOWN
                if matches!(w, 72 | 37 | 39 | 33 | 34)
                    || (w == 27 && HISTORY.lock().unwrap().is_some()) =>
            {
                if l & (1 << 30) == 0 {
                    if (matches!(w, 37 | 39) && HISTORY.lock().unwrap().is_none())
                        || matches!(w, 33 | 34)
                    {
                        let mut r = RECT::default();
                        GetClientRect(h, &mut r);
                        if LOCAL.get() == Some(&true) && dense::enabled(r.right, r.bottom) {
                            if let Some((rows, i)) = HISTORY.lock().unwrap().as_ref() {
                                dense::action(w, &rows[*i]);
                            } else if let Some(s) = IMAGE
                                .lock()
                                .unwrap()
                                .as_ref()
                                .and_then(|f| f.report.as_ref())
                            {
                                dense::action(w, s);
                            }
                            InvalidateRect(h, null(), 0);
                        }
                    } else {
                        navigate(h, w);
                    }
                }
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
                if crate::appearance::theme() == "Studio" && HISTORY.lock().unwrap().is_none() {
                    if let Some(report) = IMAGE
                        .lock()
                        .unwrap()
                        .as_ref()
                        .and_then(|f| f.report.as_ref())
                    {
                        crate::studio::progress(h, report);
                    }
                }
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
                            if let Some((rows, i)) = HISTORY.lock().unwrap().as_ref() {
                                let mut s = rows[*i].clone();
                                for key in
                                    ["system", "cpu", "memory", "ram", "recent", "local", "ru"]
                                {
                                    s[key] = report[key].clone();
                                }
                                s["archive"] =
                                    serde_json::json!(format!("{} / {}", i + 1, rows.len()));
                                draw(dc, r, &s);
                            } else {
                                draw(dc, r, report);
                            }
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
pub fn shared(path: &std::path::Path, seconds: u64) -> Result<Vec<String>> {
    if !(1..=300).contains(&seconds) {
        return Err("Expected 1–300 seconds".into());
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    crate::scan::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1024 * 1024 {
        return Err("Config too large".into());
    }
    let cfg: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    crate::mcp::validate(&cfg)?;
    let d = &cfg["desktop"];
    if d["image"] != true {
        return Err("Share one private window with --image first".into());
    }
    Ok(arguments(d, seconds))
}
pub fn launch_tray() -> Result<()> {
    if unsafe { FindWindowW(tray::class_name("Tray")?.as_ptr(), null()) }.is_null() {
        Command::new(std::env::current_exe()?)
            .arg("tray")
            .creation_flags(0x08000000)
            .spawn()?;
    }
    Ok(())
}
pub fn launch(args: &[String]) -> Result<()> {
    Command::new(std::env::current_exe()?)
        .arg("view")
        .args(args)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}
pub fn arguments(d: &serde_json::Value, seconds: u64) -> Vec<String> {
    vec![
        d["Desktop"].as_str().unwrap().into(),
        d["ProcessId"].to_string(),
        d["Window"].to_string(),
        d["started"].to_string(),
        seconds.to_string(),
    ]
}

pub fn run(file: PathBuf, args: &[String], test: bool, vm_dir: PathBuf) -> Result<()> {
    let cfg = settings(&file)?;
    crate::appearance::apply(&cfg);
    let automatic = args == ["dashboard", "--auto-close"];
    let args = if automatic { &args[..1] } else { args };
    if automatic {
        *IDLE.lock().unwrap() = Some(Idle::default());
    }
    let _ = LOCAL.set(args == ["dashboard"]);
    if cfg["mode"] == "Headless" && !test {
        return Ok(());
    }
    let identity = if args.len() == 5 { &args[..4] } else { args };
    let class = tray::class_name(&format!("Monitor.{}", identity.join(".")))?;
    if !test {
        unsafe {
            let prev = FindWindowW(class.as_ptr(), null());
            if !prev.is_null() {
                if args == ["dashboard"] {
                    PostMessageW(prev, REOPEN, automatic as usize, 0);
                }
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
    let cmd = if args == ["dashboard"] {
        None
    } else if args == ["dashboard-guest"] {
        let (lease, mut ssh) = vm::connect(&vm_dir)?;
        drop(lease);
        ssh.arg("cd ~/.local/lab && { ./sidelab-guest report-stream 2>/dev/null || while :; do if test -s current.json; then base64 -w0 current.json; fi; echo; sleep 1; done; }");
        Some(ssh)
    } else if args == ["guest"] {
        let (lease, mut ssh) = vm::connect(&vm_dir)?;
        drop(lease);
        ssh.arg(format!("export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; while :; do scrot --format png -o - | base64 -w0 || break; echo; sleep {delay}; done"));
        Some(ssh)
    } else if args.len() == 5 {
        let mut c = Command::new(std::env::current_exe()?);
        c.arg("stream").args(args).arg(delay.to_string());
        Some(c)
    } else {
        return Err("view guest | view DESKTOP PID HWND STARTED SECONDS".into());
    };
    let mut child = cmd
        .map(|mut c| {
            c.creation_flags(0x08000000)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()
        })
        .transpose()?;
    let result = (|| -> Result<()> {
        CONFIG.set(file.clone()).unwrap();
        tray::FILE.set(file.clone()).unwrap();
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

            let inst = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                hIcon: crate::appearance::icon(32),
                lpszClassName: class.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err("View registration".into());
            }
            // Keep the dashboard as the only task switcher entry during a private preview.
            let paired = args.len() == 5
                && !FindWindowW(tray::class_name("Monitor.dashboard")?.as_ptr(), null()).is_null();
            let h = CreateWindowExW(
                if paired { WS_EX_TOOLWINDOW } else { 0 },
                class.as_ptr(),
                tray::wide(if dashboard {
                    "SideLab — Monitor"
                } else {
                    "SideLab — Live View"
                })
                .as_ptr(),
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
            if let Some(process) = child.as_mut() {
                let mut reader = BufReader::new(process.stdout.take().unwrap());
                std::thread::spawn(move || {
                    while let Ok(f) = frame(&mut reader, dashboard) {
                        if tx.send(f).is_err() {
                            break;
                        }
                    }
                });
            } else {
                let dir = file.parent().unwrap().to_owned();
                std::thread::spawn(move || {
                    let mut monitor = dashboard::Monitor::default();
                    loop {
                        let mut report = monitor.sample(&dir);
                        report["local"] = serde_json::json!(true);
                        report["ru"] = serde_json::json!(
                            std::fs::read(dir.join("welcome-language")).is_ok_and(|b| b == b"ru")
                        );
                        if report["results"].is_array()
                            && matches!(report["status"].as_str(), Some("running" | "paused"))
                            && let Ok(v) = crate::read(&dir.join("queue-view.json"))
                            && v["start"] == report["start"]
                            && v["index"] == report["output"]
                        {
                            report["view"] = v;
                        }
                        if tx
                            .send(Frame {
                                report: Some(report),
                                i: Default::default(),
                                pixels: vec![],
                            })
                            .is_err()
                        {
                            break;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                });
            }
            let next = || -> Result<()> {
                let f = rx.recv_timeout(Duration::from_secs(12))?;
                *IMAGE.lock().unwrap() = Some(f);
                Ok(())
            };
            next()?;
            if test {
                next()?;
                if args == ["dashboard"] {
                    let mut r = RECT::default();
                    GetClientRect(h, &mut r);
                    let dc = GetDC(h);
                    let report = serde_json::json!({"task":"Interface test","status":"running","total":12,"output":8,"lines":[[1,"progress","Тест"]]});
                    for theme in crate::appearance::THEMES {
                        crate::appearance::apply(&serde_json::json!({"theme":theme}));
                        draw(dc, r, &report);
                    }
                    crate::appearance::apply(&cfg);
                    ReleaseDC(h, dc);
                }
                if args == ["dashboard"]
                    && crate::jobs::history(file.parent().unwrap()).is_ok_and(|r| !r.is_empty())
                {
                    SendMessageW(h, WM_KEYDOWN, 72, 0);
                    assert!(HISTORY.lock().unwrap().is_some());
                    SendMessageW(h, WM_KEYDOWN, 39, 0);
                    SendMessageW(h, WM_PAINT, 0, 0);
                    SendMessageW(h, WM_KEYDOWN, 27, 0);
                    assert!(HISTORY.lock().unwrap().is_none());
                }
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
    if let Some(mut child) = child {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
use crate::dashboard::{self, Style, Surface};
pub(crate) struct Canvas(pub HDC);
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
fn font(size: i32, style: Style) -> HFONT {
    unsafe {
        let name = if crate::appearance::fonts() {
            match style {
                Style::Time | Style::Number => "JetBrains Mono",
                Style::Title => "Onest SemiBold",
                Style::Editorial => "Georgia",
                _ => "Onest",
            }
        } else {
            match style {
                Style::Time | Style::Number => "Consolas",
                Style::Title => "Segoe UI Semibold",
                _ => "Segoe UI",
            }
        };
        CreateFontW(
            -size,
            0,
            0,
            0,
            if matches!(style, Style::Title) && !crate::appearance::fonts() {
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
        )
    }
}
impl Canvas {
    pub fn label_width(&self, size: i32, label: &[u16]) -> i32 {
        unsafe {
            let font = font(size, Style::Body);
            let old = SelectObject(self.0, font);
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(self.0, label.as_ptr(), label.len() as i32, &mut extent);
            SelectObject(self.0, old);
            DeleteObject(font);
            extent.cx
        }
    }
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
            let icon = crate::appearance::icon(size);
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
            let font = font(size, style);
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
                | if matches!(style, Style::Right | Style::Number) {
                    DT_RIGHT
                } else if matches!(style, Style::Center) {
                    DT_CENTER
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
    buffered(dc, r, |c| {
        if LOCAL.get() == Some(&true) && dense::enabled(r.right, r.bottom) {
            dense::draw(c, r.right, r.bottom, s)
        } else {
            dashboard::draw(c, r.right, r.bottom, s)
        }
    })
}
pub(crate) fn buffered(dc: HDC, r: RECT, paint: impl FnOnce(&mut Canvas)) {
    let (w, h) = (r.right, r.bottom);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let buf = CreateCompatibleDC(dc);
        if buf.is_null() {
            return;
        }
        let mut clip = RECT::default();
        if GetClipBox(dc, &mut clip) <= 1 {
            DeleteDC(buf);
            return;
        }
        let (w, h) = (clip.right - clip.left, clip.bottom - clip.top);
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        if !bitmap.is_null() {
            let old = SelectObject(buf, bitmap);
            SetBkMode(buf, TRANSPARENT as i32);
            SetViewportOrgEx(buf, -clip.left, -clip.top, null_mut());
            paint(&mut Canvas(buf));
            BitBlt(
                dc, clip.left, clip.top, w, h, buf, clip.left, clip.top, SRCCOPY,
            );
            SelectObject(buf, old);
            DeleteObject(bitmap);
        }
        DeleteDC(buf);
    }
}
