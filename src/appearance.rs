use crate::Value;
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub const THEMES: [&str; 6] = ["Studio", "Signal", "Orbit", "Folio", "Trace", "Quiet"];
pub const LOGOS: [&str; 8] = [
    "Titanium", "Glacier", "Jade", "Volt", "Ember", "Copper", "Iris", "Signal",
];
pub const ACCENTS: [u32; 8] = [
    0xd7dfea, 0x80b5ff, 0x6dddba, 0xcbf468, 0xff9663, 0xe4b390, 0xeea2d8, 0xff8967,
];
thread_local! {
    static LOOK:Cell<(usize,usize)>=const {Cell::new((0,0))};
}
pub fn accent() -> u32 {
    ACCENTS[LOOK.get().1]
}
pub fn theme() -> &'static str {
    THEMES[LOOK.get().0]
}
pub fn apply(cfg: &Value) -> bool {
    let next = (
        THEMES.iter().position(|v| cfg["theme"] == *v).unwrap_or(0),
        LOGOS.iter().position(|v| cfg["logo"] == *v).unwrap_or(0),
    );
    LOOK.replace(next) != next
}
pub fn icon(size: i32) -> HICON {
    unsafe {
        LoadImageW(
            GetModuleHandleW(null()),
            (LOOK.get().1 + 1) as _,
            IMAGE_ICON,
            size,
            size,
            LR_SHARED | LR_DEFAULTSIZE,
        )
    }
}
pub fn refresh(h: HWND, cfg: &Value) -> bool {
    if !apply(cfg) {
        return false;
    }
    unsafe {
        for (kind, size) in [(ICON_SMALL, 16), (ICON_BIG, 32)] {
            SendMessageW(h, WM_SETICON, kind as usize, icon(size) as _);
        }
        InvalidateRect(h, null(), 0);
    }
    true
}
pub fn fonts() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        let fonts: [&[u8]; 3] = [
            include_bytes!("../assets/fonts/Onest-Regular.ttf"),
            include_bytes!("../assets/fonts/Onest-SemiBold.ttf"),
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
        ];
        fonts.iter().all(|bytes| unsafe {
            let mut n = 0;
            !AddFontMemResourceEx(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                null_mut(),
                &raw mut n,
            )
            .is_null()
                && n > 0
        })
    })
}
#[test]
fn palettes() {
    assert!(fonts());
    for name in LOGOS {
        apply(&crate::json!({"logo":name}));
        assert!(!icon(32).is_null());
    }
}
