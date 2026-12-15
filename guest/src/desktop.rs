use crate::{Result, jobs};
use fontdue::{Font, FontSettings};
use serde_json::Value;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection, protocol::xproto::*, rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};
struct Canvas {
    font: Font,
    pixels: Vec<u8>,
    w: usize,
    h: usize,
    scale: f32,
}
impl Canvas {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        let c = color.to_le_bytes();
        let p = |v: usize| (v as f32 * self.scale) as usize;
        for row in p(y)..p(y + h).min(self.h) {
            let a = (row * self.w + p(x).min(self.w)) * 4;
            let b = (row * self.w + p(x + w).min(self.w)) * 4;
            for pix in self.pixels[a..b].chunks_exact_mut(4) {
                pix.copy_from_slice(&c)
            }
        }
    }
    fn text(&mut self, x: usize, y: usize, end: usize, size: usize, color: u32, text: &str) {
        let c = color.to_le_bytes();
        let mut left = (x as f32 * self.scale) as i32;
        let baseline = (y as f32 * self.scale) as i32;
        for ch in text.chars().take(240) {
            let (m, alpha) = self.font.rasterize(ch, size as f32 * self.scale);
            if left + m.width as i32 > (end as f32 * self.scale) as i32 {
                break;
            }
            for (j, a) in alpha.iter().enumerate() {
                let px = left + m.xmin + (j % m.width) as i32;
                let py = baseline - m.ymin - m.height as i32 + (j / m.width) as i32;
                if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 {
                    continue;
                }
                let offset = (py as usize * self.w + px as usize) * 4;
                for k in 0..3 {
                    let d = &mut self.pixels[offset + k];
                    *d = ((c[k] as u32 * *a as u32 + *d as u32 * (255 - *a as u32)) / 255) as u8
                }
            }
            left += m.advance_width.round() as i32;
        }
    }
    fn draw(&mut self, s: &Value, history: &[Value]) {
        let ink = 0xe3e5e9;
        let muted = 0xa1a5ae;
        let accent = 0xb4bbf7;
        self.rect(0, 0, 1600, 900, 0x0e0f11);
        self.text(76, 67, 280, 29, ink, "SideLab");
        self.text(262, 65, 620, 19, muted, "Debian   /   X11");
        self.rect(76, 108, 1448, 712, 0x17181b);
        self.rect(76, 108, 1448, 130, 0x1c1d21);
        self.rect(76, 238, 1448, 1, 0x37383e);
        self.rect(1055, 239, 1, 581, 0x34353b);
        self.text(
            118,
            166,
            1230,
            32,
            ink,
            s["project"].as_str().unwrap_or("SideLab"),
        );
        self.text(
            118,
            206,
            1250,
            19,
            muted,
            s["task"].as_str().unwrap_or("Waiting for a task"),
        );
        let (label, col) = match s["status"].as_str() {
            Some("running") => ("Running", accent),
            Some("ok") => ("Completed", 0x91c9ac),
            Some("error") => ("Error", 0xf09d97),
            Some("empty") => ("Empty", muted),
            Some("skip") => ("Items skipped", muted),
            _ => ("Idle", muted),
        };
        self.text(1310, 182, 1500, 22, col, label);
        self.text(118, 297, 490, 22, ink, "Progress");
        self.text(
            740,
            297,
            1030,
            17,
            muted,
            &format!("Output lines   {}", s["output"].as_u64().unwrap_or(0)),
        );
        for (i, row) in s["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .take(10)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .enumerate()
        {
            self.text(
                118,
                355 + i * 43,
                235,
                16,
                muted,
                row[0].as_str().unwrap_or(""),
            );
            self.text(
                244,
                355 + i * 43,
                1020,
                18,
                if row[1] == "error" { 0xf09d97 } else { ink },
                row[2].as_str().unwrap_or(""),
            )
        }
        self.text(1094, 297, 1500, 22, ink, "Recent tasks");
        for (i, row) in history.iter().take(5).enumerate() {
            self.text(
                1094,
                353 + i * 37,
                1480,
                17,
                muted,
                row["task"].as_str().unwrap_or(""),
            )
        }
        self.rect(1094, 546, 386, 1, 0x34353b);
        self.text(1094, 600, 1480, 22, ink, "Guest resources");
        let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let kb = |key: &str| {
            mem.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let total = kb("MemTotal:");
        let used = total.saturating_sub(kb("MemAvailable:"));
        self.text(
            1094,
            658,
            1500,
            18,
            muted,
            &format!("Memory     {} / {} MiB", used / 1024, total / 1024),
        );
        self.rect(1094, 682, 380, 3, 0x34353b);
        self.rect(1094, 682, (380 * used / total.max(1)) as usize, 3, accent);
        let load = fs::read_to_string("/proc/loadavg").unwrap_or_default();
        self.text(
            1094,
            754,
            1490,
            18,
            muted,
            &format!(
                "1-minute load average     {}",
                load.split_whitespace().next().unwrap_or("—")
            ),
        );
    }
}
fn atom(c: &RustConnection, n: &[u8]) -> Result<u32> {
    Ok(c.intern_atom(false, n)?.reply()?.atom)
}
pub fn run(dir: &Path, test: bool) -> Result<()> {
    let (c, n) = x11rb::connect(None)?;
    let screen = &c.setup().roots[n];
    let (w, h) = (screen.width_in_pixels, screen.height_in_pixels);
    if screen.root_depth != 24 || w as u32 * h as u32 > 16000000 {
        return Err("Expected X11 24-bit screen".into());
    }
    let font = Font::from_bytes(
        fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")?,
        FontSettings::default(),
    )?;
    let mut canvas = Canvas {
        font,
        pixels: vec![0; w as usize * h as usize * 4],
        w: w as usize,
        h: h as usize,
        scale: (w as f32 / 1600.).min(h as f32 / 900.),
    };
    let win = c.generate_id()?;
    let gc = c.generate_id()?;
    c.create_window(
        screen.root_depth,
        win,
        screen.root,
        0,
        0,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &CreateWindowAux::new()
            .background_pixel(0x0e0f11)
            .event_mask(EventMask::EXPOSURE),
    )?
    .check()?;
    c.change_property32(
        PropMode::REPLACE,
        win,
        atom(&c, b"_NET_WM_WINDOW_TYPE")?,
        AtomEnum::ATOM,
        &[atom(&c, b"_NET_WM_WINDOW_TYPE_DESKTOP")?],
    )?;
    c.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"SideLab Desktop",
    )?;
    c.change_property32(
        PropMode::REPLACE,
        win,
        atom(&c, b"_NET_WM_PID")?,
        AtomEnum::CARDINAL,
        &[std::process::id()],
    )?;
    c.create_gc(gc, win, &CreateGCAux::new())?;
    if !test {
        c.map_window(win)?;
        c.configure_window(win, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW))?;
    }
    let mut last = None;
    let mut refresh = Instant::now();
    let mut exposed = true;
    loop {
        let path = dir.join("current.json");
        let stamp = path.metadata().and_then(|m| m.modified()).ok();
        if exposed || stamp != last || refresh.elapsed().as_secs() >= 5 {
            let s = fs::read(path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null);
            canvas.draw(&s, &jobs::history(dir).unwrap_or_default());
            let rows = (200000 / (4 * w as usize)).max(1);
            for (i, chunk) in canvas.pixels.chunks(rows * 4 * w as usize).enumerate() {
                let cookie = c.put_image(
                    ImageFormat::Z_PIXMAP,
                    win,
                    gc,
                    w,
                    (chunk.len() / 4 / w as usize) as u16,
                    0,
                    (i * rows) as i16,
                    0,
                    24,
                    chunk,
                )?;
                if test {
                    cookie.check()?
                }
            }
            c.flush()?;
            last = stamp;
            refresh = Instant::now();
            exposed = false;
            if test {
                println!("PASS X11 {w}x{h}");
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(500));
        while let Some(e) = c.poll_for_event()? {
            if matches!(e, x11rb::protocol::Event::Expose(_)) {
                exposed = true
            }
        }
    }
}
