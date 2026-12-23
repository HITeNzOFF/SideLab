use crate::{Result, jobs};
use serde_json::{Value, json};
#[cfg(unix)]
use std::fs;
use std::path::Path;

#[cfg(windows)]
fn usage() -> Option<(u64, u64, u64, u64)> {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{SystemInformation::*, Threading::GetSystemTimes},
    };
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    unsafe {
        if GlobalMemoryStatusEx(&mut m) == 0
            || GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0
        {
            return None;
        }
    }
    let ticks = |v: FILETIME| (v.dwHighDateTime as u64) << 32 | v.dwLowDateTime as u64;
    Some((
        ticks(kernel) + ticks(user),
        ticks(idle),
        m.ullTotalPhys - m.ullAvailPhys,
        m.ullTotalPhys,
    ))
}
#[cfg(unix)]
fn usage() -> Option<(u64, u64, u64, u64)> {
    let stat = fs::read_to_string("/proc/stat").ok()?;
    let t = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .ok()?;
    let mem = fs::read_to_string("/proc/meminfo").ok()?;
    let bytes = |key: &str| {
        Some(
            mem.lines()
                .find(|l| l.starts_with(key))?
                .split_whitespace()
                .nth(1)?
                .parse::<u64>()
                .ok()?
                * 1024,
        )
    };
    let total = bytes("MemTotal:")?;
    Some((
        t.iter().sum(),
        t.get(3)? + t.get(4)?,
        total.saturating_sub(bytes("MemAvailable:")?),
        total,
    ))
}

#[derive(Default)]
pub struct Monitor {
    prev: Option<(u64, u64)>,
    cpu: Vec<u64>,
    ram: Vec<u64>,
    last: Option<f64>,
    recent: Vec<Value>,
}
impl Monitor {
    pub fn sample(&mut self, dir: &Path) -> Value {
        let mut s = jobs::current(dir).unwrap_or_else(|_| json!({}));
        let start = s["start"].as_f64().unwrap_or_default();
        if self.last != Some(start) {
            self.recent = jobs::history(dir)
                .unwrap_or_default()
                .into_iter()
                .filter(|r| r["start"] != s["start"])
                .take(4)
                .map(|r| json!({"task":r["task"],"start":r["start"],"status":r["status"]}))
                .collect();
            self.last = Some(start);
        }
        s["recent"] = json!(self.recent);
        s["system"] = json!(if cfg!(windows) { "Windows" } else { "Debian" });
        if let Some((ticks, idle, used, total)) = usage() {
            if let Some((prev, old)) = self.prev.replace((ticks, idle)) {
                let dt = ticks.saturating_sub(prev);
                if dt > 0 {
                    self.cpu
                        .push(dt.saturating_sub(idle.saturating_sub(old)) * 100 / dt);
                    self.ram.push(used * 100 / total.max(1));
                    if self.cpu.len() > 60 {
                        self.cpu.remove(0);
                        self.ram.remove(0);
                    }
                }
            }
            s["memory"] = json!([used, total]);
            s["cpu"] = json!(self.cpu);
            s["ram"] = json!(self.ram);
        }
        s
    }
}
pub fn stream(dir: &Path) -> Result<()> {
    use base64::Engine;
    use std::io::Write;
    let mut monitor = Monitor::default();
    loop {
        let data = monitor.sample(dir);
        writeln!(
            std::io::stdout().lock(),
            "{}",
            base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&data)?)
        )?;
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
#[cfg(windows)]
fn date(seconds: f64) -> [u16; 6] {
    use windows_sys::Win32::{Foundation::*, System::Time::*};
    let ticks = ((seconds + 11644473600.) * 1e7) as u64;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut t = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut t);
    }
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
}
#[cfg(unix)]
fn date(seconds: f64) -> [u16; 6] {
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(seconds as _), &mut t);
        [
            (t.tm_year + 1900) as u16,
            (t.tm_mon + 1) as u16,
            t.tm_mday as u16,
            t.tm_hour as u16,
            t.tm_min as u16,
            t.tm_sec as u16,
        ]
    }
}
pub(crate) fn clock(stamp: &Value) -> String {
    if let Some(v) = stamp.as_f64() {
        let [_, _, _, h, m, s] = date(v);
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        stamp.as_str().unwrap_or_default().to_string()
    }
}
pub(crate) fn duration(seconds: f64) -> String {
    let t = seconds.max(0.) as u64;
    if t < 3600 {
        format!("{:02}:{:02}", t / 60, t % 60)
    } else {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}
#[test]
fn monitor_data() {
    let dir = tempfile::tempdir().unwrap();
    let mut monitor = Monitor::default();
    assert!(monitor.sample(dir.path())["memory"][1].as_u64().unwrap() > 0);
    assert_eq!(duration(3723.), "1:02:03");
    assert_eq!(duration(-1.), "00:00");
    assert_eq!(clock(&json!(jobs::now())).len(), 8);
    assert_eq!(clock(&json!("12:00")), "12:00");
    #[cfg(windows)]
    {
        assert_eq!(navigation(1920, 1080, 200, 220, false), Some(72));
        assert_eq!(navigation(1920, 1080, 75, 220, true), Some(37));
        assert_eq!(navigation(1920, 1080, 360, 220, true), Some(39));
        assert_eq!(navigation(480, 240, 165, 22, false), Some(72));
        assert_eq!(navigation(480, 240, 165, 88, false), None);
    }
}
const BG: u32 = 0x101114;
const SURFACE: u32 = 0x181a1e;
const HEADER: u32 = 0x1e2026;
const RULE: u32 = 0x34373f;
const WHITE: u32 = 0xe9ebf1;
const MUTED: u32 = 0xa7adbb;
#[path = "layouts.rs"]
mod layouts;
#[cfg(windows)]
use crate::appearance::{accent, theme};
#[cfg(windows)]
pub(crate) use layouts::unit;
#[cfg(unix)]
fn theme() -> &'static str {
    "Studio"
}
#[cfg(unix)]
fn accent() -> u32 {
    0xd7dfea
}
const MINT: u32 = 0x96ddc5;
const RED: u32 = 0xffaaa6;
pub(crate) fn state(s: &Value) -> (&'static str, u32, u32) {
    match s["status"].as_str() {
        Some("ok") => ("Completed", MINT, 0x20332f),
        Some("running") => ("Running", accent(), 0x2a2d41),
        Some("error") => ("Failed", RED, 0x3c2729),
        Some("skip") => ("Skipped", 0xf4cb91, 0x382f25),
        Some("empty") => ("Empty", MUTED, RULE),
        Some("paused") => ("Paused", 0xf4cb91, 0x382f25),
        Some("stopped") if s["code"] == "interrupted" => ("Interrupted", 0xf4cb91, 0x382f25),
        Some("stopped") => ("Stopped", MUTED, RULE),
        _ => ("Idle", MUTED, RULE),
    }
}
#[derive(Copy, Clone)]
pub enum Style {
    Body,
    Title,
    Time,
    #[cfg(windows)]
    Number,
    Right,
    Center,
    Editorial,
}
use Style::*;
pub trait Surface {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32);
    fn logo(&mut self, x: i32, y: i32, size: i32);
    fn rounded(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32) {
        let r = r.min(w / 2).min(h / 2).max(0);
        self.rect(x, y + r, w, h - 2 * r, color);
        for i in 0..r {
            let d = (r - i) as f32 - 0.5;
            let inset = r - ((r * r) as f32 - d * d).sqrt().round() as i32;
            self.rect(x + inset, y + i, w - 2 * inset, 1, color);
            self.rect(x + inset, y + h - 1 - i, w - 2 * inset, 1, color);
        }
    }
    fn text(
        &mut self,
        x: i32,
        center: i32,
        right: i32,
        size: i32,
        color: u32,
        style: Style,
        text: &str,
    );
}
#[cfg(windows)]
pub fn navigation(w: i32, h: i32, x: i32, y: i32, reading: bool) -> Option<usize> {
    if layouts::full(w, h) {
        return layouts::hit(w, h, x, y, reading);
    }
    if w < 335 || h < 176 {
        return None;
    }
    let u = (h / 50).min(w / 80).clamp(15, 26);
    let compact = h < 460 || w < 680;
    let top = if compact { 3 * u } else { (h / 8).min(7 * u) };
    let start = if compact {
        u
    } else {
        (w / 21).min(h / 10).min(6 * u)
    } + 9 * u;
    if !(0..top).contains(&y) {
        return None;
    }
    match (x - start) / u {
        0..=4 if x >= start => Some(72),
        5 if reading => Some(37),
        10..=11 if reading => Some(39),
        _ => None,
    }
}

pub fn draw(c: &mut impl Surface, w: i32, h: i32, s: &Value) {
    if layouts::full(w, h) {
        return layouts::draw(c, w, h, s);
    }
    c.rect(0, 0, w, h, BG);
    if w < 210 || h < 110 {
        return;
    }
    let now = jobs::now();
    let [year, month, day, hour, min, _] = date(now);
    let stamp = format!("{day:02}.{month:02}.{year}     {hour:02}:{min:02}");
    let (label, color, tint) = state(s);
    let running = s["status"] == "running";
    let start = s["start"].as_f64().unwrap_or(now);
    let end = if running {
        now
    } else {
        s["end"].as_f64().unwrap_or(start)
    };
    let time = duration(end - start);
    let count = s["output"].as_u64().unwrap_or(0);
    let total = s["total"].as_u64().unwrap_or(0);
    let check = s.get("pid").is_none();
    let queue = s["results"].is_array();
    let unit = if queue { "projects" } else { "checks" };
    let metric = if total > 0 {
        format!(
            "{count} / {total} {unit}    ·    {}%",
            count.saturating_mul(100) / total
        )
    } else if check {
        format!(
            "{count} files    ·    {} errors",
            s["errors"].as_u64().unwrap_or(0)
        )
    } else {
        format!("{count} output lines")
    };
    let task = s["task"].as_str().unwrap_or("Waiting for a task");
    if h < 176 || w < 335 {
        c.logo(12, 10, 24);
        c.text(43, 22, w / 2, 16, WHITE, Title, "SideLab");
        c.text(w / 2, 22, w - 12, 14, color, Right, label);
        c.text(12, 58, w - 12, 17, WHITE, Title, task);
        c.text(12, 88, w - 12, 14, MUTED, Body, &metric);
        return;
    }
    let host = s["system"].as_str().unwrap_or("Debian");
    let kind = if queue {
        "Project checks"
    } else if total > 0 {
        "Diagnostics"
    } else if s["task"].is_null() {
        "Task monitor"
    } else if check {
        "Project checks"
    } else {
        "Command"
    };
    let u = (h / 50).min(w / 80).clamp(15, 26);
    let compact = h < 460 || w < 680;
    let wide = w >= 64 * u && h >= 32 * u;
    let m = if compact {
        u
    } else {
        (w / 21).min(h / 10).min(6 * u)
    };
    let p = if compact { u } else { (w / 38).min(5 * u / 2) };
    let right = w - m;
    let x = m + p;
    let edge = right - p;
    let top = if compact { 3 * u } else { (h / 8).min(7 * u) };
    let bottom = if compact {
        h - u
    } else {
        h - (h / 11).min(5 * u)
    };
    let head = if compact {
        5 * u
    } else {
        (h / 7).clamp(5 * u, 8 * u)
    };
    let mid = top + head;
    let split = if wide {
        right - (w - 2 * m) * 33 / 100
    } else {
        right
    };
    let logend = split - p;
    let logo = if compact { u + 4 } else { 2 * u };
    c.logo(m, (top - logo) / 2, logo);
    c.text(
        m + logo + u / 2,
        top / 2,
        right,
        u + u / 3,
        WHITE,
        Title,
        "SideLab",
    );
    if s["local"] == true || s["archive"].is_string() {
        let start = m + 9 * u;
        if let Some(page) = s["archive"].as_str() {
            c.text(start, top / 2, start + 5 * u, u, accent(), Title, "‹  Live");
            c.text(
                start + 5 * u,
                top / 2,
                start + 7 * u,
                u + 3,
                WHITE,
                Title,
                "‹",
            );
            c.text(
                start + 6 * u,
                top / 2,
                start + 10 * u,
                u - 1,
                MUTED,
                Body,
                page,
            );
            c.text(
                start + 10 * u,
                top / 2,
                start + 12 * u,
                u + 3,
                WHITE,
                Title,
                "›",
            );
        } else {
            c.text(start, top / 2, start + 5 * u, u, accent(), Title, "History");
        }
        if right > start + 24 * u {
            c.text(right - 12 * u, top / 2, right, u, MUTED, Right, &stamp);
        } else if w < 32 * u && !s["archive"].is_string() {
            c.text(start + 5 * u, top / 2, right, u - 2, color, Right, label);
        }
    } else if w >= 32 * u {
        c.rect(m + 9 * u, top / 2 - u / 2, 1, u, RULE);
        c.text(m + 10 * u, top / 2, right - 12 * u, u, MUTED, Body, host);
        c.text(right - 12 * u, top / 2, right, u, MUTED, Right, &stamp);
    } else {
        c.text(w / 2, top / 2, right, u, color, Right, label);
    }
    let radius = u / 2;
    c.rounded(m, top, w - 2 * m, bottom - top, radius, RULE);
    c.rounded(
        m + 1,
        top + 1,
        w - 2 * m - 2,
        bottom - top - 2,
        radius - 1,
        SURFACE,
    );
    c.rounded(m + 1, top + 1, w - 2 * m - 2, head - 1, radius - 1, HEADER);
    c.rect(m + 1, mid - radius, w - 2 * m - 2, radius, HEADER);
    c.rect(m + 1, mid, w - 2 * m - 2, 1, RULE);
    let center = top + head / 2;
    let mut title_end = edge;
    if w >= 32 * u {
        let bx = edge - 9 * u;
        c.rounded(bx, center - 5 * u / 4, 9 * u, 5 * u / 2, u / 2, tint);
        c.rounded(bx + u, center - u / 4, u / 2, u / 2, u / 4, color);
        c.text(bx + 2 * u, center, edge, u, color, Title, label);
        title_end = bx - u;
        if w >= 45 * u && s["start"].is_number() {
            c.text(
                bx - 11 * u,
                center - u / 2,
                bx - 2 * u,
                7 * u / 5,
                WHITE,
                Right,
                &time,
            );
            c.text(
                bx - 11 * u,
                center + u,
                bx - 2 * u,
                u - 1,
                MUTED,
                Right,
                if running { "Elapsed" } else { "Duration" },
            );
            title_end = bx - 12 * u;
        }
    }
    c.text(
        x,
        center - head / 6,
        title_end,
        if compact {
            u + 3
        } else {
            (w / 47).clamp(u + 5, 2 * u)
        },
        WHITE,
        Title,
        task,
    );
    let desc = if s["archive"].is_string() {
        let [year, month, day, ..] = date(start);
        format!(
            "History    /    {day:02}.{month:02}.{year}    {}",
            clock(&s["start"])
        )
    } else if s["task"].is_null() {
        host.to_owned()
    } else if compact {
        format!("{time}    ·    {metric}")
    } else {
        format!("{host}    /    {kind}")
    };
    c.text(x, center + head / 5, title_end, u, MUTED, Body, &desc);
    let track = w - 2 * m - 2;
    let line = (u / 6).max(2);
    if s["status"] == "ok" || total > 0 {
        let len = if total > 0 {
            (track as f64 * (count as f64 / total as f64).min(1.)) as i32
        } else {
            track
        };
        c.rect(m + 1, mid - line / 2, len, line, color);
    } else if running {
        let offset = ((now - start).max(0.) as i32 % 16 - 8).abs();
        c.rect(
            m + 1 + offset * track / 10,
            mid - line / 2,
            track / 5,
            line,
            color,
        );
    }
    let heading = mid + (h / 18).min(3 * u);
    let mut first = mid + u * 3 / 2;
    if !compact {
        c.text(x, heading, logend, u + u / 4, WHITE, Title, "Task log");
        if s["task"].is_string() {
            let detail = if wide && logend - x > 36 * u {
                format!("{metric}      ·      Started {}", clock(&s["start"]))
            } else {
                metric
            };
            c.text(x + 6 * u, heading, logend, u - 1, MUTED, Right, &detail);
        }
        first = heading + (h / 16).clamp(2 * u, 3 * u);
    }
    let step = if compact {
        u * 17 / 10
    } else {
        (h / 21).clamp(2 * u, 3 * u)
    };
    let capacity = ((bottom - first - u).max(0) / step + 1) as usize;
    let rows = s["lines"].as_array().map(Vec::as_slice).unwrap_or_default();
    if rows.is_empty() && first + u < bottom {
        let msg = if running {
            "Waiting for output…"
        } else if s["status"] == "error" {
            "The task could not finish."
        } else {
            "Activity will appear here when a task starts."
        };
        c.text(x, first, logend, u, MUTED, Body, msg);
    }
    for (i, row) in rows[rows.len().saturating_sub(capacity)..]
        .iter()
        .enumerate()
    {
        let y = first + i as i32 * step;
        if y + u > bottom {
            break;
        }
        let (mark, fg) = match row[1].as_str() {
            Some("ok") => ("✓", MINT),
            Some("error") => ("×", RED),
            Some("progress") => ("›", accent()),
            _ => ("·", MUTED),
        };
        let mut a = x;
        if logend - x > 22 * u {
            c.text(x, y, x + 6 * u, u - 1, MUTED, Time, &clock(&row[0]));
            a += 6 * u;
        }
        c.text(a, y, a + u * 3 / 2, u + 3, fg, Title, mark);
        let message = row[2].as_str().unwrap_or("");
        let mut stop = logend;
        let mut body = message;
        if total > 0 && !queue && logend - a > 17 * u {
            if let Some((name, checks)) = message.split_once("    ·    ") {
                stop -= 7 * u;
                body = name;
                c.text(
                    stop,
                    y,
                    logend,
                    u - 1,
                    if fg == accent() { accent() } else { MUTED },
                    Right,
                    checks,
                );
            }
        }
        c.text(
            a + u * 2,
            y,
            stop,
            u,
            if fg == RED { RED } else { WHITE },
            Body,
            body,
        );
    }
    if wide {
        c.rect(split, mid + line, 1, bottom - mid - line, RULE);
        let a = split + p;
        let width = edge - a;
        let sep = mid + (bottom - mid) / 2;
        c.text(a, heading, edge, u + u / 4, WHITE, Title, "Recent tasks");
        let recent = s["recent"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if recent.is_empty() {
            c.text(a, first, edge, u, MUTED, Body, "No earlier tasks");
        }
        for (i, item) in recent.iter().take(4).enumerate() {
            let y = first + i as i32 * ((sep - first) / 4).min(step);
            if item["status"] == "error" {
                c.text(a, y, a + u, u + 3, RED, Title, "×");
            } else {
                c.rounded(a, y - u / 4, u / 2, u / 2, u / 4, state(item).1);
            }
            let when = clock(&item["start"]);
            c.text(
                a + u,
                y,
                a + 5 * u,
                u - 1,
                MUTED,
                Time,
                when.get(..5).unwrap_or(""),
            );
            c.text(
                a + 5 * u,
                y,
                edge,
                u,
                WHITE,
                Body,
                item["task"].as_str().unwrap_or(""),
            );
        }
        c.rect(a, sep, width, 1, RULE);
        let unit = (bottom - sep) / 7;
        c.text(
            a,
            sep + unit,
            edge,
            u + u / 4,
            WHITE,
            Title,
            if host == "Windows" {
                "System resources"
            } else {
                "Guest resources"
            },
        );
        let cpu = s["cpu"]
            .as_array()
            .and_then(|v| v.last())
            .and_then(Value::as_u64)
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "—".into());
        let gib = |i: usize| s["memory"][i].as_f64().unwrap_or(0.) / 1073741824.;
        let mem = if gib(1) > 0. {
            format!("{:.1} / {:.1} GiB", gib(0), gib(1))
        } else {
            "—".into()
        };
        for (n, title, key, value, col) in [
            (0, "CPU", "cpu", cpu, accent()),
            (1, "Memory", "ram", mem, MINT),
        ] {
            let y = sep + unit * (5 + 4 * n) / 2;
            c.text(a, y, edge, u, MUTED, Body, title);
            c.text(a + 4 * u, y, edge, u - 1, WHITE, Right, &value);
            let base = y + unit * 13 / 10;
            c.rect(a, base, width, 1, RULE);
            if let Some(samples) = s[key].as_array() {
                for (j, v) in samples.iter().rev().take(60).enumerate() {
                    let height = (v.as_u64().unwrap_or(0).min(100) as i32 * unit * 3 / 400).max(2);
                    let left = edge - width * (j as i32 + 1) / 60;
                    c.rect(left, base - height, (width / 60 / 2).max(1), height, col);
                }
            }
        }
    }
    if !compact {
        let y = (h + bottom) / 2;
        c.text(
            m,
            y,
            w / 2,
            u - 1,
            MUTED,
            Body,
            if s["archive"].is_string() {
                "←  →    Browse history      ·      Esc    Return to live"
            } else if s["local"] == true {
                "H    History      ·      Right-click for settings"
            } else if cfg!(windows) {
                "Right-click for settings"
            } else {
                "SideLab   /   X11"
            },
        );
        c.text(
            w / 2,
            y,
            right,
            u - 1,
            MUTED,
            Right,
            if wide && s["archive"].is_string() {
                "Live system resources    /    60 s"
            } else if wide {
                "Resource history    /    60 s"
            } else {
                if cfg!(windows) { "Esc to close" } else { "" }
            },
        );
    }
}
