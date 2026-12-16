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
                    bottom: 336,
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
        c.rounded(0, 0, w, h, 6, if d { bg } else { hot(item.hwndItem, bg) });
        let (x, style) = if let Some(k) = symbol {
            glyph(&mut c, k, 13, h / 2 - 11, fg);
            (45, Body)
        } else {
            (7, Center)
        };
        c.text(
            x,
            h / 2 + i32::from(pressed),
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
pub fn glyph(c: &mut Canvas, id: i32, x: i32, y: i32, color: u32) {
    let strokes: &[&[i32]] = match id {
        25 => &[&[
            2, 10, 11, 2, 20, 10, 20, 20, 14, 20, 14, 13, 8, 13, 8, 20, 2, 20, 2, 10,
        ]],
        11 => &[
            &[2, 3, 20, 3, 20, 16, 2, 16, 2, 3],
            &[7, 20, 15, 20],
            &[11, 16, 11, 20],
            &[5, 10, 8, 10, 10, 7, 13, 12, 15, 9, 18, 9],
        ],
        26 => &[
            &[2, 4, 2, 9, 7, 9],
            &[
                2, 9, 5, 4, 10, 2, 15, 3, 19, 6, 20, 12, 18, 17, 13, 20, 7, 19, 3, 16,
            ],
            &[11, 6, 11, 11, 15, 13],
        ],
        27 => &[
            &[2, 4, 9, 4, 12, 7, 20, 7, 20, 19, 2, 19, 2, 4],
            &[2, 10, 20, 10],
        ],
        28 => &[
            &[8, 7, 12, 3, 16, 2, 20, 5, 20, 9, 15, 14],
            &[14, 15, 10, 19, 6, 20, 2, 17, 2, 13, 7, 8],
            &[7, 15, 15, 7],
        ],
        17 => &[
            &[2, 6, 6, 6],
            &[6, 3, 10, 3, 10, 9, 6, 9, 6, 3],
            &[10, 6, 20, 6],
            &[2, 16, 12, 16],
            &[12, 13, 16, 13, 16, 19, 12, 19, 12, 13],
            &[16, 16, 20, 16],
        ],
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
