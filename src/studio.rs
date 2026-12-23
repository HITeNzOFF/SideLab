use crate::{
    Value,
    dashboard::{Style::*, Surface},
    view::Canvas,
};
use std::{cell::Cell, ptr::null, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED, WM_MOUSELEAVE},
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};
pub const PANEL: u32 = 0x16191e;
pub const LINE: u32 = 0x30353d;
pub const INK: u32 = 0xedf0f4;
pub const DIM: u32 = 0xa6afbd;
pub const FX: usize = 75;
#[derive(Clone, Copy)]
struct Slide {
    from: f64,
    to: f64,
    at: Instant,
}
impl Slide {
    fn value(self, now: Instant) -> f64 {
        let t = (now.duration_since(self.at).as_secs_f64() / 0.32).min(1.0);
        self.to + (self.from - self.to) * (1. - t).powi(3)
    }
}
thread_local! {
 static BAR:Cell<Option<(f64,Slide)>>=const{Cell::new(None)};
 static CURSOR:Cell<Option<Slide>>=const{Cell::new(None)};
 static HOT:Cell<Option<(HWND,Instant)>>=const{Cell::new(None)};
}
fn motion() -> bool {
    let mut enabled = 0i32;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) != 0
            && enabled != 0
    }
}
pub fn fraction(s: &Value) -> Option<f64> {
    let n = s["total"].as_u64()?;
    (n > 0).then(|| (s["output"].as_u64().unwrap_or_default() as f64 / n as f64).min(1.))
}
pub fn progress(h: HWND, s: &Value) {
    let Some(goal) = fraction(s) else {
        BAR.set(None);
        return;
    };
    let Some(key) = s["start"].as_f64() else {
        return;
    };
    let now = Instant::now();
    let old = BAR.get();
    if old.is_some_and(|(k, a)| k == key && goal == a.to) {
        return;
    }
    let from = old
        .filter(|(k, a)| *k == key && goal > a.to)
        .map_or(goal, |(_, a)| a.value(now));
    let moving =
        from < goal && motion() && unsafe { IsIconic(h) == 0 && SetTimer(h, FX, 25, None) != 0 };
    BAR.set(Some((
        key,
        Slide {
            from: if moving { from } else { goal },
            to: goal,
            at: now,
        },
    )));
}
pub fn shown(goal: f64) -> f64 {
    BAR.get()
        .filter(|(_, a)| a.to == goal)
        .map_or(goal, |(_, a)| a.value(Instant::now()))
}
pub fn slide(h: HWND, from: i32, to: i32) {
    let now = Instant::now();
    if from != to && motion() && unsafe { SetTimer(h, FX + 2, 20, None) != 0 } {
        CURSOR.set(Some(Slide {
            from: CURSOR.get().map_or(from as f64, |a| a.value(now)),
            to: to as f64,
            at: now,
        }));
    } else {
        CURSOR.set(None);
    }
}
pub fn marker(pos: i32) -> i32 {
    CURSOR
        .get()
        .filter(|a| a.to == pos as f64)
        .map_or(pos, |a| a.value(Instant::now()).round() as i32)
}
pub fn tick(h: HWND, id: usize, area: Option<RECT>) -> bool {
    unsafe {
        if id == FX + 2 {
            if CURSOR
                .get()
                .is_none_or(|a| a.at.elapsed().as_millis() >= 320)
            {
                KillTimer(h, id);
                CURSOR.set(None);
            }
            let r = if area.is_some() {
                RECT {
                    left: 4,
                    top: 82,
                    right: 11,
                    bottom: 430,
                }
            } else {
                RECT {
                    left: 0,
                    top: 118,
                    right: 576,
                    bottom: 122,
                }
            };
            InvalidateRect(h, &r, 0);
            return true;
        }
        if id == FX {
            if BAR
                .get()
                .is_none_or(|(_, a)| a.at.elapsed().as_millis() >= 320)
            {
                KillTimer(h, id);
            }
            if let Some(r) = area {
                InvalidateRect(h, &r, 0);
            }
            return true;
        }
        if id == FX + 1 {
            let hot = HOT.get();
            if hot.is_none_or(|(_, t)| t.elapsed().as_millis() >= 140) {
                KillTimer(h, id);
            }
            if let Some((b, _)) = hot {
                InvalidateRect(b, null(), 0);
            }
            return true;
        }
        false
    }
}
pub fn hover(h: HWND, m: &MSG) {
    unsafe {
        if m.message == WM_MOUSELEAVE && HOT.get().is_some_and(|(b, _)| b == m.hwnd) {
            HOT.set(None);
            InvalidateRect(m.hwnd, null(), 0);
        } else if m.message == WM_MOUSEMOVE
            && GetParent(m.hwnd) == h
            && HOT.get().is_none_or(|(b, _)| b != m.hwnd)
        {
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: m.hwnd,
                ..Default::default()
            };
            if TrackMouseEvent(&mut tracking) != 0 {
                let now = Instant::now();
                let start = if motion() && SetTimer(h, FX + 1, 25, None) != 0 {
                    now
                } else {
                    now - std::time::Duration::from_secs(1)
                };
                if let Some((prev, _)) = HOT.replace(Some((m.hwnd, start))) {
                    InvalidateRect(prev, null(), 0);
                }
                InvalidateRect(m.hwnd, null(), 0);
            }
        }
    }
}
pub fn hot(b: HWND, bg: u32) -> u32 {
    HOT.get().filter(|(w, _)| *w == b).map_or(bg, |(_, t)| {
        let delta = (t.elapsed().as_millis().min(140) * 14 / 140) as u32;
        let mut out = 0;
        for shift in [0, 8, 16] {
            out |= (((bg >> shift) & 255) + delta).min(255) << shift;
        }
        out
    })
}
pub fn button(
    item: &DRAWITEMSTRUCT,
    primary: bool,
    flat: bool,
    selected: bool,
    symbol: Option<i32>,
) {
    let d = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let (w, h) = (item.rcItem.right, item.rcItem.bottom);
    let (bg, fg) = if d {
        (0x1c1f24, 0x89919e)
    } else if primary {
        (
            if pressed {
                0x9ca5af
            } else {
                crate::appearance::accent()
            },
            0x101215,
        )
    } else if pressed {
        (0x373d48, INK)
    } else if selected {
        (0x292f38, INK)
    } else if flat {
        (PANEL, DIM)
    } else {
        (0x22262d, INK)
    };
    let mut t = [0u16; 520];
    unsafe {
        let n = GetWindowTextW(item.hwndItem, t.as_mut_ptr(), 520);
        let mut c = Canvas(item.hDC);
        SetBkMode(c.0, TRANSPARENT as _);
        c.rect(0, 0, w, h, PANEL);
        let bg = if d { bg } else { hot(item.hwndItem, bg) };
        c.rounded(0, 0, w, h, 6, bg);
        let y = h / 2 + i32::from(pressed);
        let (x, style) = match (symbol, symbol.and_then(action_mask)) {
            (_, Some(icon)) => {
                let offset = (w - c.label_width(16, &t[..n as usize]) - ACTION_SPACE) / 2;
                let left = offset.max(7);
                draw_icon(&mut c, icon, left, y - ACTION as i32 / 2, fg, bg);
                (left + ACTION_SPACE, Body)
            }
            (Some(k), None) => {
                nav_icon(&mut c, k, 13, h / 2 - 11, fg, bg);
                (45, Body)
            }
            (None, None) => (7, Center),
        };
        c.text(
            x,
            y,
            w - 7,
            16,
            fg,
            style,
            &String::from_utf16_lossy(&t[..n as usize]),
        );
        if item.itemState & ODS_FOCUS != 0 {
            DrawFocusRect(c.0, &item.rcItem);
        }
    }
}
// Phosphor Core 2.1.1, 22 px navigation and 18 px action masks from the original SVGs. See assets/Phosphor-MIT.txt.
const ACTION: usize = 18;
pub const ACTION_SPACE: i32 = ACTION as i32 + 8;
fn action_mask(id: i32) -> Option<&'static [u8; ACTION * ACTION]> {
    Some(match id {
        20 => include_bytes!("../assets/phosphor/folder-plus.a8"),
        15 => include_bytes!("../assets/phosphor/copy.a8"),
        22 => include_bytes!("../assets/phosphor/pulse.a8"),
        30 => include_bytes!("../assets/phosphor/play.a8"),
        32 => include_bytes!("../assets/phosphor/eye.a8"),
        39 => include_bytes!("../assets/phosphor/stethoscope.a8"),
        18 => include_bytes!("../assets/phosphor/arrows-clockwise.a8"),
        37 => include_bytes!("../assets/phosphor/shield-slash.a8"),
        _ => return None,
    })
}
const SIDE: usize = 22;
fn mask(id: i32) -> &'static [u8; SIDE * SIDE] {
    match id {
        25 => include_bytes!("../assets/phosphor/house.a8"),
        11 => include_bytes!("../assets/phosphor/pulse-duotone.a8"),
        26 => include_bytes!("../assets/phosphor/clock-counter-clockwise.a8"),
        27 => include_bytes!("../assets/phosphor/folder.a8"),
        28 => include_bytes!("../assets/phosphor/link-simple.a8"),
        29 => include_bytes!("../assets/phosphor/stack-simple-light.a8"),
        17 => include_bytes!("../assets/phosphor/gear-six.a8"),
        _ => unreachable!("unknown Studio navigation button"),
    }
}

pub fn nav_icon(c: &mut Canvas, id: i32, x: i32, y: i32, fg: u32, bg: u32) {
    draw_icon(c, mask(id), x, y, fg, bg);
}
pub fn scaled_icon(c: &mut Canvas, id: i32, x: i32, y: i32, size: i32, fg: u32, bg: u32) {
    blit(c, mask(id), x, y, size, fg, bg)
}
fn draw_icon<const N: usize>(c: &mut Canvas, mask: &[u8; N], x: i32, y: i32, fg: u32, bg: u32) {
    blit(c, mask, x, y, N.isqrt() as i32, fg, bg)
}
fn blit<const N: usize>(
    c: &mut Canvas,
    mask: &[u8; N],
    x: i32,
    y: i32,
    size: i32,
    fg: u32,
    bg: u32,
) {
    let pixels = mask.map(|a| {
        let a = u32::from(a);
        let channel = |shift: u32| {
            let from = (bg >> shift) & 255;
            let to = (fg >> shift) & 255;
            ((from * (255 - a) + to * a + 127) / 255) << shift
        };
        channel(16) | channel(8) | channel(0)
    });
    let side = N.isqrt() as i32;
    assert_eq!(N, (side * side) as usize);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let old_mode = SetStretchBltMode(c.0, HALFTONE);
        SetBrushOrgEx(c.0, 0, 0, std::ptr::null_mut());
        StretchDIBits(
            c.0,
            x,
            y,
            size,
            size,
            0,
            0,
            side,
            side,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        SetStretchBltMode(c.0, old_mode);
    }
}

#[test]
fn studio_masks() {
    let mut seen = Vec::new();
    let nav = [25, 11, 26, 27, 28, 29, 17].map(|id| mask(id).as_slice());
    let actions = [20, 15, 22, 30, 32, 39, 18, 37].map(|id| action_mask(id).unwrap().as_slice());
    for m in nav.into_iter().chain(actions) {
        assert!(
            m.contains(&0)
                && m.iter().any(|&a| a > 180)
                && m.iter().any(|&a| (1..255).contains(&a))
        );
        assert!(!seen.contains(&m));
        seen.push(m);
    }
}

pub fn glyph(c: &mut Canvas, id: i32, x: i32, y: i32, color: u32) {
    let strokes: &[&[i32]] = match id {
        7 => &[&[3, 11, 8, 16, 19, 5]],
        _ => &[&[6, 3, 19, 11, 6, 19, 6, 3]],
    };
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, color.swap_bytes() >> 8);
        let old = SelectObject(c.0, pen);
        for s in strokes {
            MoveToEx(c.0, x + s[0], y + s[1], std::ptr::null_mut());
            for p in s[2..].chunks_exact(2) {
                LineTo(c.0, x + p[0], y + p[1]);
            }
        }
        SelectObject(c.0, old);
        DeleteObject(pen);
    }
}
#[test]
fn bounded_motion() {
    let at = Instant::now();
    let a = Slide {
        from: 0.25,
        to: 0.75,
        at,
    };
    assert_eq!(a.value(at), 0.25);
    assert!((0.25..0.75).contains(&a.value(at + std::time::Duration::from_millis(130))));
    assert_eq!(a.value(at + std::time::Duration::from_millis(320)), 0.75);
    assert_eq!(fraction(&crate::json!({"total":0})), None);
    assert_eq!(fraction(&crate::json!({"total":24,"output":25})), Some(1.));
}
