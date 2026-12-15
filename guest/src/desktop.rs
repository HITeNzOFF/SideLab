use crate::{
    Result,
    dashboard::{self, Style, Surface},
};
use fontdue::{Font, FontSettings};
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
    bold: Font,
    pixels: Vec<u8>,
    w: usize,
    h: usize,
}
impl Surface for Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let c = color.to_le_bytes();
        let left = x.clamp(0, self.w as i32) as usize;
        let end = (x + w).clamp(0, self.w as i32) as usize;
        if end <= left {
            return;
        }
        for row in y.max(0) as usize..(y + h).clamp(0, self.h as i32) as usize {
            for pix in
                self.pixels[(row * self.w + left) * 4..(row * self.w + end) * 4].chunks_exact_mut(4)
            {
                pix.copy_from_slice(&c)
            }
        }
    }
    fn logo(&mut self, x: i32, y: i32, size: i32) {
        // Shift, in the same 100-unit square as the Windows icon.
        for i in 0..size {
            for flip in [false, true] {
                let t = 100. * (i as f32 + 0.5) / size as f32;
                let v = if flip { 100. - t } else { t };
                if !(8.0..62.).contains(&v) {
                    continue;
                }
                let a = 8. + (62. - v) * 0.625;
                let b = if v < 32. {
                    91. - (v - 8.) * 0.625
                } else {
                    36. + (62. - v) * 0.625
                };
                let (l, r) = if flip { (100. - b, 100. - a) } else { (a, b) };
                let palette = [0xf2f4f7, 0x98a5b6, 0xb6bfcc, 0x647388];
                self.rect(
                    x + (l * size as f32 / 100.).round() as i32,
                    y + i,
                    ((r - l) * size as f32 / 100.).round() as i32,
                    1,
                    palette[usize::from(flip) + 2 * usize::from(v >= 38.)],
                );
            }
        }
    }
    fn text(&mut self, x: i32, y: i32, end: i32, size: i32, color: u32, style: Style, text: &str) {
        let font = if matches!(style, Style::Title) {
            &self.bold
        } else {
            &self.font
        };
        let size = size as f32 * 0.91;
        let c = color.to_le_bytes();
        let mut left = x;
        let baseline = y + (size * 0.36) as i32;
        if matches!(style, Style::Right) {
            let width = text
                .chars()
                .take(240)
                .map(|ch| font.metrics(ch, size).advance_width.round() as i32)
                .sum::<i32>();
            left = x.max(end - width);
        }
        for ch in text.chars().take(240) {
            let (m, alpha) = font.rasterize(ch, size);
            if left + m.width as i32 > end {
                break;
            }
            for (j, a) in alpha.iter().enumerate() {
                let px = left + m.xmin + (j % m.width) as i32;
                let py = baseline - m.ymin - m.height as i32 + (j / m.width) as i32;
                if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 {
                    continue;
                }
                let offset = (py as usize * self.w + px as usize) * 4;
                for (d, src) in self.pixels[offset..offset + 3].iter_mut().zip(c) {
                    *d = ((src as u32 * *a as u32 + *d as u32 * (255 - *a as u32)) / 255) as u8
                }
            }
            left += m.advance_width.round() as i32;
        }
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
    let mut monitor = dashboard::Monitor::default();
    let mut canvas = Canvas {
        bold: Font::from_bytes(
            fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")
                .or_else(|_| fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"))?,
            FontSettings::default(),
        )?,
        font,
        pixels: vec![0; w as usize * h as usize * 4],
        w: w as usize,
        h: h as usize,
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
        if exposed || stamp != last || refresh.elapsed().as_secs() >= 1 {
            dashboard::draw(&mut canvas, w as i32, h as i32, &monitor.sample(dir));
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
