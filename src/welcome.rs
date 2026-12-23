use crate::{
    dashboard::{Style::*, Surface},
    integrations as ai,
    tray::wide,
    view::Canvas,
    *,
};
use std::{
    os::windows::process::CommandExt,
    process::{Child, Command},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
    UI::{Controls::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

fn latest() -> Option<String> {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), 512) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    let exe = PathBuf::from(String::from_utf16(&buffer[..len]).ok()?).join("curl.exe");
    let out = Command::new(exe)
        .args([
            "-q",
            "--silent",
            "--fail",
            "--max-time",
            "8",
            "--max-filesize",
            "262144",
            "https://api.github.com/repos/HITeNzOFF/SideLab/releases/latest",
        ])
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let release: Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = release["tag_name"].as_str()?.trim_start_matches('v');
    version(tag)?;
    Some(tag.to_string())
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let nums = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(nums)
}
#[test]
fn update_tags() {
    assert!(version("0.10.0") > version("0.9.9"));
    assert_eq!(version("0.5.0-rc1"), None);
    assert_eq!(version("1.2.3.4"), None);
}
fn choose(h: HWND, kind: &str) -> Result<Option<PathBuf>> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let flag = if kind == "folder" {
            FOS_PICKFOLDERS
        } else {
            FOS_FILEMUSTEXIST
        };
        d.SetOptions(d.GetOptions()? | flag | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT)?;
        if kind == "app" {
            d.SetTitle(windows::core::w!("SideLab · Windows application (.exe)"))?;
        } else if kind == "json" {
            d.SetTitle(windows::core::w!(
                "SideLab · Select a shared window configuration (.json)"
            ))?;
        }
        if let Err(e) = d.Show(Some(windows::Win32::Foundation::HWND(h))) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(None);
            }
            return Err(e.into());
        }
        let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(Some(path?.into()))
    }
}
fn copy(h: HWND, text: &str) -> Result<()> {
    let data = wide(text);
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if mem.is_null() {
            return Err("Out of memory".into());
        }
        let p = GlobalLock(mem);
        if p.is_null() {
            GlobalFree(mem);
            return Err("Out of memory".into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
        GlobalUnlock(mem);
        if OpenClipboard(h) == 0 {
            GlobalFree(mem);
            return Err("Clipboard busy".into());
        }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
            return Err("Could not copy configuration".into());
        }
    }
    Ok(())
}
fn launch(args: &[&str]) -> Result<Child> {
    Ok(Command::new(env::current_exe()?)
        .args(args)
        .creation_flags(0x08000000)
        .spawn()?)
}
struct Home {
    page: i32,
    report: Value,
    history: Vec<Value>,
    file: PathBuf,
    mode: usize,
    client: usize,
    session: session::Session,
    projects: Vec<PathBuf>,
    saved: Vec<PathBuf>,
    index: usize,
    custom: bool,
    ru: bool,
    notice: String,
    demo: Option<Child>,
    queue: Option<(
        std::sync::mpsc::Sender<jobs::Control>,
        std::thread::JoinHandle<Option<bool>>,
    )>,
    paused: bool,
    closing: bool,
    preview: Option<Child>,
    update: Option<std::thread::JoinHandle<Option<String>>>,
    open_release: bool,
    detected: [bool; ai::NAMES.len()],
}
const MODES_RU: [&str; 5] = ["Авто", "Второй экран", "Окно", "Мини-окно", "Без окна"];

const WHITE: u32 = 0xe9ebf1;
const MUTED: u32 = 0xa7adbb;

impl Home {
    fn tr<'a>(&self, en: &'a str, ru: &'a str) -> &'a str {
        if self.ru { ru } else { en }
    }
    fn select_client(&mut self, id: usize) {
        self.client = id;
        self.detected = std::array::from_fn(ai::detected);
        let saved = ai::configured(id);
        self.custom = saved.is_err();
        self.saved = saved.unwrap_or_default();
        self.projects = self.saved.clone();
        self.index = 0;
        self.notice.clear();
    }
    fn confirm(&self, h: HWND, remove: bool) -> Result<bool> {
        let path = ai::location(self.client).ok_or("No settings folder")?;
        let title = if remove {
            self.tr(
                "Remove SideLab from this client?",
                "Отключить SideLab в этом клиенте?",
            )
        } else if self.saved.is_empty() {
            self.tr(
                "Allow checks for these folders?",
                "Разрешить проверки этих папок?",
            )
        } else {
            self.tr(
                "Replace the entire shared folder list?",
                "Заменить весь список доступных папок?",
            )
        };
        let list = if remove { &self.saved } else { &self.projects };
        let entries = list
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}  —  {}", ai::alias(i), p.display()))
            .collect::<Vec<_>>()
            .join("\n");
        let msg = format!(
            "{title}\n\n{entries}\n\n{}\n\n{}",
            path.display(),
            self.tr(
                "Existing settings are backed up. Reload the client to apply.",
                "Сохраним резервную копию настроек. Перезапустите клиент."
            )
        );
        Ok(unsafe {
            MessageBoxW(
                h,
                wide(&msg).as_ptr(),
                wide(ai::NAMES[self.client]).as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            )
        } == IDYES)
    }
    fn choose_folder(&mut self, h: HWND, add: bool) -> Result<()> {
        if let Some(path) = choose(h, "folder")? {
            check_path::Root::resolve(&path, None)?;
            if let Some(i) = self.projects.iter().position(|p| p == &path) {
                self.index = i;
            } else if add || self.projects.is_empty() {
                self.index = self.projects.len();
                self.projects.push(path);
            } else {
                self.projects[self.index] = path;
            }
        }
        Ok(())
    }
    fn folders_menu(&mut self, h: HWND) -> Result<()> {
        if self.projects.is_empty() {
            return self.choose_folder(h, true);
        }
        unsafe {
            let menu = CreatePopupMenu();
            let mut r = RECT::default();
            GetWindowRect(GetDlgItem(h, 14), &mut r);
            for (i, p) in self.projects.iter().enumerate() {
                let name = format!("{}    {}", ai::alias(i), p.display()).replace('&', "&&");
                AppendMenuW(
                    menu,
                    if self.index == i {
                        MF_CHECKED
                    } else {
                        MF_STRING
                    },
                    i + 1,
                    wide(&name).as_ptr(),
                );
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                100,
                wide(self.tr("Replace selected folder…", "Заменить выбранную папку…")).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                101,
                wide(self.tr("Remove selected folder", "Убрать выбранную папку")).as_ptr(),
            );
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                r.left,
                r.bottom,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            match choice {
                1..=16 => self.index = choice as usize - 1,
                100 => self.choose_folder(h, false)?,
                101 => {
                    self.projects.remove(self.index);
                    self.index = 0;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn label(&self, id: i32) -> String {
        match id {
            10 => format!(
                "{}     ▾",
                if self.ru {
                    MODES_RU[self.mode]
                } else {
                    tray::MODE_LABELS[self.mode]
                }
            ),
            11 => self.tr("Monitor", "Монитор").into(),
            25 => self.tr("Home", "Главная").into(),
            26 => self.tr("History", "История").into(),
            27 => self.tr("Folders", "Папки").into(),
            29 if self.session.grant.is_some() => self.tr("Sharing", "Доступ").into(),
            29 => self.tr("Sessions", "Сеансы").into(),
            30 if self.session.starting.is_some() => self.tr("Starting…", "Запуск…").into(),
            30 if self.session.window.is_object() => self.tr("App running", "Запущено").into(),
            30 => self.tr("Launch app…", "Запустить…").into(),
            31 if self.session.title.is_empty() => {
                self.tr("Select window   ▾", "Выбрать окно   ▾").into()
            }
            31 => format!("{}   ▾", self.session.title),
            32 => self.tr("Preview", "Просмотр").into(),
            33 => self.tr("Close window", "Закрыть окно").into(),
            34 => format!("{}   ▾", ai::NAMES[self.session.client]),
            35 | 36 => {
                let (name, key) = if id == 35 {
                    (self.tr("Actions", "Действия"), "actions")
                } else {
                    (self.tr("Images", "Снимки"), "image")
                };
                format!(
                    "{name}  ·  {}",
                    if self.session.window[key] == true {
                        self.tr("On", "Вкл")
                    } else {
                        self.tr("Off", "Выкл")
                    }
                )
            }
            37 if self.session.grant.is_some() => {
                self.tr("Revoke access", "Отозвать доступ").into()
            }
            37 => self.tr("Share window", "Дать доступ").into(),
            38 => self.tr("Disconnect", "Отключить").into(),
            28 => self.tr("Connect", "Подключение").into(),
            12 if self.queue.is_some() => self.tr("Cancel", "Отмена").into(),
            12 => if self.demo.is_some() || self.active() {
                self.tr("Running…", "В работе…")
            } else {
                self.tr("Run demo", "Демо")
            }
            .into(),
            24 => if self.preview.is_some() {
                self.tr("Viewing…", "Открыто")
            } else {
                self.tr("Live view…", "Просмотр…")
            }
            .into(),
            23 => if self.queue.is_some() {
                if self.paused {
                    self.tr("Resume", "Продолжить")
                } else {
                    self.tr("Pause", "Пауза")
                }
            } else {
                self.tr("Check folders", "Проверить")
            }
            .into(),
            13 => format!("{}     ▾", ai::NAMES[self.client]),
            14 => self
                .projects
                .get(self.index)
                .map(|p| format!("▾  {}  ·  {}", ai::alias(self.index), p.display()))
                .unwrap_or_else(|| {
                    self.tr("Choose a project folder…", "Выбрать папку проекта…")
                        .into()
                }),
            15 => if self.client == 4 {
                self.tr("Copy command", "Копировать команду")
            } else if self.client == 0 {
                self.tr("Copy config", "Копировать TOML")
            } else {
                self.tr("Copy config", "Копировать JSON")
            }
            .into(),
            16 => if self.saved.is_empty() {
                self.tr("Connect…", "Подключить…")
            } else {
                self.tr("Save folders…", "Сохранить…")
            }
            .into(),
            20 => self.tr("Add folder", "Добавить папку").into(),
            21 => self.tr("Disconnect…", "Отключить…").into(),
            22 => self.tr("Test MCP", "Тест MCP").into(),
            17 => self.tr("Settings", "Настройки").into(),
            18 => if self.open_release {
                self.tr("Latest release ↗", "Открыть релиз ↗")
            } else if self.update.is_some() {
                self.tr("Checking…", "Проверка…")
            } else {
                self.tr("Check updates", "Обновления")
            }
            .into(),
            39 => self.tr("Diagnostics", "Диагностика").into(),
            19 => self.tr("Русский", "English").into(),
            _ => String::new(),
        }
    }
    fn active(&self) -> bool {
        matches!(self.report["status"].as_str(), Some("running" | "paused"))
    }
    fn enabled(&self, id: i32) -> bool {
        match id {
            30 => {
                self.session.window.is_null()
                    && self.session.starting.is_none()
                    && !self.file.with_file_name("window-local.json").exists()
            }
            33 => self.session.grant.is_none() && !self.session.title.is_empty(),
            31 | 35 | 36 => self.session.window.is_object() && self.session.grant.is_none(),
            34 => self.session.grant.is_none(),
            32 => self.session.window.is_object() && self.preview.is_none() && self.mode != 4,
            37 => {
                self.session.window.is_object()
                    && (self.session.grant.is_some() || !self.session.title.is_empty())
            }
            38 => {
                self.session.grant.is_none()
                    && ai::location(self.session.client).is_some_and(|p| p.is_file())
            }
            11 => self.mode != 4,
            12 => self.queue.is_some() || (self.mode != 4 && self.demo.is_none() && !self.active()),
            13 | 14 | 20 if self.queue.is_some() => false,
            18 => self.update.is_none(),
            15 | 22 => !self.projects.is_empty(),
            24 => self.mode != 4 && self.preview.is_none(),
            23 => {
                self.queue.is_some()
                    || self.demo.is_none() && !self.active() && !self.projects.is_empty()
            }
            20 => self.projects.len() < 16,
            21 => !self.saved.is_empty(),
            16 => {
                !self.projects.is_empty()
                    && self.projects != self.saved
                    && !self.custom
                    && ai::location(self.client).is_some()
                    && self.detected[self.client]
            }
            _ => true,
        }
    }
    fn refresh(&self, h: HWND) {
        unsafe {
            for id in 10..=39 {
                let b = GetDlgItem(h, id);
                ShowWindow(b, if self.visible(id) { SW_SHOWNA } else { SW_HIDE });
                SetWindowTextW(b, wide(&self.label(id)).as_ptr());
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(
                    b,
                    self.enabled(id) as i32,
                );
                InvalidateRect(b, null(), 0);
            }
            InvalidateRect(h, null(), 0);
        }
    }
    fn poll(&mut self, h: HWND) {
        let dir = self.file.parent().unwrap();
        let Ok(next) = jobs::current(dir) else { return };
        if next != self.report {
            let previous = self.active();
            self.report = next;
            if previous != self.active() {
                self.refresh(h);
            }
            studio::progress(h, &self.report);
            if self.page == 26 && !self.active() {
                self.history = jobs::history(dir).unwrap_or_default();
            }
            unsafe {
                InvalidateRect(h, null(), 0);
            }
        }
    }
    fn marker(page: i32) -> i32 {
        if page == 25 {
            96
        } else {
            194 + (page - 26) * 49
        }
    }
    fn visible(&self, id: i32) -> bool {
        match id {
            30..=38 => self.page == 29,
            10 => self.page == 25,
            24 => self.page == 25 && self.queue.is_none(),
            12 => self.page == 25 || self.page == 27 && self.queue.is_some(),
            23 => self.page == 27 || self.page == 25 && self.queue.is_some(),
            13 | 14 | 20 => matches!(self.page, 27 | 28),
            15 | 16 | 21 | 22 => self.page == 28,
            _ => true,
        }
    }
    fn paint(&self, c: &mut Canvas) {
        use studio::{LINE, PANEL};
        c.rect(0, 0, 800, 534, PANEL);
        c.logo(23, 16, 31);
        c.rounded(
            6,
            studio::marker(Self::marker(self.page)),
            3,
            27,
            1,
            appearance::accent(),
        );
        c.text(64, 32, 175, 22, WHITE, Title, "SideLab");
        c.text(185, 32, 340, 14, MUTED, Time, env!("CARGO_PKG_VERSION"));
        c.rect(0, 63, 800, 1, LINE);
        c.rect(187, 64, 1, 470, LINE);
        c.rect(188, 469, 612, 1, LINE);
        c.text(217, 501, 775, 15, appearance::accent(), Body, &self.notice);
        let s = &self.report;
        let a = appearance::accent();
        match self.page {
            25 => {
                let (state, color, _) = dashboard::state(s);
                if let Some(task) = s["task"].as_str() {
                    c.text(218, 113, 648, 27, WHITE, Title, task);
                    c.text(649, 113, 772, 16, color, Right, state);
                    let now = if s["status"] == "running" {
                        jobs::now()
                    } else {
                        s["end"].as_f64().unwrap_or_default()
                    };
                    let elapsed = dashboard::duration(now - s["start"].as_f64().unwrap_or(now));
                    let n = s["output"].as_u64().unwrap_or(0);
                    let count = if let Some(p) = studio::fraction(s) {
                        c.rect(218, 179, 554, 6, LINE);
                        c.rect(218, 179, (554. * studio::shown(p)).round() as i32, 6, color);
                        format!("{} / {}   ·   {:.0}%", n, s["total"], 100. * p)
                    } else {
                        c.rect(218, 181, 554, 1, LINE);
                        format!(
                            "{}   {}",
                            n,
                            if s["pid"].is_number() {
                                self.tr("output lines", "строк вывода")
                            } else {
                                self.tr("files", "файлов")
                            }
                        )
                    };
                    c.text(218, 153, 640, 15, MUTED, Time, &count);
                    c.text(650, 153, 772, 15, MUTED, Right, &elapsed);
                    if let Some(lines) = s["lines"].as_array() {
                        for (i, row) in lines.iter().skip(lines.len().saturating_sub(3)).enumerate()
                        {
                            let y = 220 + 52 * i as i32;
                            match row[1].as_str() {
                                Some("ok") => studio::glyph(c, 7, 218, y - 11, 0x92cbaf),
                                Some("progress") => studio::glyph(c, 6, 218, y - 11, a),
                                Some("error") => c.text(222, y, 240, 20, 0xffaaa6, Title, "!"),
                                _ => c.rounded(225, y - 3, 6, 6, 3, MUTED),
                            }
                            c.text(252, y, 676, 16, WHITE, Body, row[2].as_str().unwrap_or(""));
                            c.text(677, y, 772, 15, MUTED, Right, &dashboard::clock(&row[0]));
                            c.rect(218, y + 26, 554, 1, LINE);
                        }
                    }
                } else {
                    for i in [2, 1, 0] {
                        let x = 235 + i * 11;
                        let y = 175 - i * 11;
                        let ink = if i == 0 { a } else { 0x495465 };
                        c.rect(x, y, 115, 80, ink);
                        c.rect(x + 2, y + 2, 111, 76, PANEL);
                        c.rect(x, y + 15, 115, 2, ink);
                        c.rect(x + 10, y + 8, 7, 2, ink);
                    }
                    c.text(270, 222, 349, 25, a, Time, ">_");
                    c.text(
                        401,
                        187,
                        775,
                        29,
                        WHITE,
                        Title,
                        self.tr("No tasks yet", "Задач пока нет"),
                    );
                    c.text(
                        401,
                        228,
                        775,
                        16,
                        MUTED,
                        Body,
                        self.tr(
                            "Try 24 local checks in 15 seconds.",
                            "24 локальные проверки за 15 секунд.",
                        ),
                    );
                    c.text(
                        401,
                        255,
                        775,
                        16,
                        MUTED,
                        Body,
                        self.tr(
                            "Or choose a project in Folders.",
                            "Или выберите проект в разделе «Папки».",
                        ),
                    );
                }
                if self.mode == 4 {
                    c.text(
                        218,
                        377,
                        771,
                        15,
                        MUTED,
                        Body,
                        self.tr(
                            "Select a display mode to preview a task.",
                            "Для просмотра выберите режим экрана.",
                        ),
                    );
                }
            }
            26 => {
                c.text(
                    218,
                    114,
                    771,
                    27,
                    WHITE,
                    Title,
                    self.tr("Recent tasks", "Недавние задачи"),
                );
                if self.history.is_empty() {
                    c.text(
                        218,
                        185,
                        771,
                        17,
                        MUTED,
                        Body,
                        self.tr(
                            "Completed tasks will appear here.",
                            "Завершённые задачи появятся здесь.",
                        ),
                    );
                }
                for (i, r) in self.history.iter().take(6).enumerate() {
                    let y = 170 + i as i32 * 49;
                    let (label, color, _) = dashboard::state(r);
                    c.text(218, y, 305, 14, MUTED, Time, &dashboard::clock(&r["start"]));
                    c.text(
                        312,
                        y,
                        650,
                        16,
                        WHITE,
                        Body,
                        r["task"].as_str().unwrap_or(""),
                    );
                    c.text(650, y, 772, 15, color, Right, label);
                    c.rect(218, y + 23, 554, 1, LINE);
                }
            }
            29 => {
                let s = &self.session;
                c.text(
                    218,
                    109,
                    593,
                    27,
                    WHITE,
                    Title,
                    self.tr("Private desktop", "Отдельный стол"),
                );
                c.text(
                    218,
                    152,
                    772,
                    15,
                    MUTED,
                    Body,
                    &if s.window.is_object() {
                        format!(
                            "PID {}   /   {} #{}",
                            s.window["ProcessId"],
                            self.tr("Window", "Окно"),
                            s.window["Window"]
                        )
                    } else {
                        self.tr(
                            "Choose a trusted Windows app. It runs under your account.",
                            "Выберите доверенную программу. Она запустится от вашего имени.",
                        )
                        .into()
                    },
                );
                c.rect(218, 244, 554, 1, LINE);
                c.text(
                    218,
                    277,
                    770,
                    20,
                    WHITE,
                    Title,
                    self.tr("Window access", "Доступ к окну"),
                );
                c.text(
                    218,
                    314,
                    772,
                    15,
                    if s.grant.is_some() { a } else { MUTED },
                    Body,
                    if s.grant.is_some() {
                        self.tr(
                            "Sharing controls until you revoke access or close Studio.",
                            "Доступ открыт до отзыва или закрытия Studio.",
                        )
                    } else {
                        self.tr(
                            "Private. Sharing allows reading controls in the selected window.",
                            "Доступ закрыт. При подключении разрешено чтение элементов окна.",
                        )
                    },
                );
            }
            _ => {
                let connect = self.page == 28;
                c.text(218, 114, 770, 27, WHITE, Title, &self.label(self.page));
                c.text(
                    218,
                    157,
                    770,
                    16,
                    MUTED,
                    Body,
                    if connect {
                        self.tr(
                            "Share project summaries with an assistant via MCP.",
                            "Предоставьте ИИ доступ к сводкам проектов через MCP.",
                        )
                    } else {
                        self.tr(
                            "Check up to 16 folders locally. Sharing requires confirmation.",
                            "Проверка до 16 папок. Для передачи сводок нужно подтверждение.",
                        )
                    },
                );
                c.text(
                    435,
                    213,
                    770,
                    15,
                    MUTED,
                    Body,
                    self.tr("Folder list for this client", "Список папок клиента"),
                );
                let status = if self.client == 5 {
                    self.tr("Standard MCP JSON", "Стандартный JSON для MCP")
                } else if self.client == 4 {
                    self.tr(
                        "Paste the command into PowerShell",
                        "Вставьте команду в PowerShell",
                    )
                } else if self.custom {
                    self.tr(
                        "Custom config · read only",
                        "Своя конфигурация · только чтение",
                    )
                } else if !self.saved.is_empty() && self.projects.is_empty() {
                    self.tr(
                        "Use Disconnect to remove all folders",
                        "Чтобы убрать все папки, нажмите «Отключить»",
                    )
                } else if !self.saved.is_empty() && self.projects != self.saved {
                    self.tr("Unsaved changes", "Изменения не сохранены")
                } else if !self.saved.is_empty() {
                    self.tr(
                        "Configured · reload client after edits",
                        "Настроено · после правок нужен перезапуск",
                    )
                } else if self.detected[self.client] {
                    self.tr("Settings folder found", "Папка настроек найдена")
                } else {
                    self.tr(
                        "Open the client first, or copy config",
                        "Откройте клиент или скопируйте настройки",
                    )
                };

                c.text(
                    218,
                    337,
                    775,
                    15,
                    MUTED,
                    Body,
                    if connect {
                        status
                    } else {
                        self.tr(
                            "The folder menu lets you replace or remove a project.",
                            "В меню папки можно заменить или убрать проект.",
                        )
                    },
                );
            }
        }
    }
    fn session_action(&mut self, h: HWND, id: i32) -> Result<()> {
        let ask = |msg: &str| unsafe {
            MessageBoxW(
                h,
                wide(msg).as_ptr(),
                wide("SideLab").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
        };
        let s = &self.session;
        let client = s.client;
        match id {
            30 => {
                let Some(path) = choose(h, "app")? else {
                    return Ok(());
                };
                let (_, cmd) = route::plan(&[path.to_str().ok_or("Path")?.to_owned()])?;
                if cmd[0] != "start" {
                    return Err(self
                        .tr(
                            "Choose a Windows GUI executable.",
                            "Нужна программа Windows с графическим интерфейсом.",
                        )
                        .into());
                }
                let question = self.tr(
                    "Launch on a private desktop?",
                    "Запустить на отдельном рабочем столе?",
                );
                let warning = self.tr(
                    "Only run trusted software. This uses your account. Single-instance apps can redirect to your desktop.",
                    "Запускайте только доверенные программы. Они работают от вашего имени и могут переключиться на уже открытое окно."
                );
                if !ask(&format!("{question}\n\n{}\n\n{warning}", path.display())) {
                    return Ok(());
                }
                let exe = env::current_exe()?;
                self.session.starting = Some(std::thread::spawn(move || {
                    let out = Command::new(exe)
                        .args(cmd)
                        .creation_flags(0x08000000)
                        .output()
                        .map_err(|e| e.to_string())?;
                    if !out.status.success() {
                        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
                    }
                    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
                }));
            }
            31 => {
                let list = s.request("list")?;
                let rows = list
                    .as_array()
                    .filter(|v| !v.is_empty())
                    .ok_or("No visible windows")?;
                unsafe {
                    let mut r = RECT::default();
                    GetWindowRect(GetDlgItem(h, id), &mut r);
                    let menu = CreatePopupMenu();
                    for (i, w) in rows.iter().enumerate() {
                        let label = format!(
                            "#{}    {}",
                            w["Window"],
                            w["Title"]
                                .as_str()
                                .unwrap_or("")
                                .replace('&', "&&")
                                .replace(char::is_control, " ")
                        );
                        AppendMenuW(
                            menu,
                            if s.window["Window"] == w["Window"] {
                                MF_CHECKED
                            } else {
                                MF_STRING
                            },
                            i + 1,
                            wide(&label).as_ptr(),
                        );
                    }
                    let pick = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_NONOTIFY,
                        r.left,
                        r.bottom,
                        0,
                        h,
                        null(),
                    );
                    DestroyMenu(menu);
                    if pick > 0 {
                        self.session.select(&rows[pick as usize - 1]);
                    }
                }
            }
            32 => {
                s.request("windows")?;
                self.preview = Some(
                    Command::new(env::current_exe()?)
                        .arg("view")
                        .args(view::arguments(&s.window, 120))
                        .creation_flags(0x08000000)
                        .spawn()?,
                );
                self.notice = self
                    .tr(
                        "Local preview · up to 2 min",
                        "Локальный просмотр до 2 минут",
                    )
                    .into();
            }
            33 => {
                if ask(&format!(
                    "{}\n\n{}  #{}",
                    self.tr(
                        "Request a normal close? Unsaved work may need attention.",
                        "Попросить окно закрыться? Проверьте несохранённые данные."
                    ),
                    s.title,
                    s.window["Window"]
                )) {
                    self.session.reset();
                    self.session.request("close")?;
                    self.notice = self
                        .tr(
                            "Close requested. Check for dialogs in the window list.",
                            "Запрос отправлен. Проверьте диалоги в списке окон.",
                        )
                        .into()
                }
            }
            35 | 36 => {
                let k = if id == 35 { "actions" } else { "image" };
                self.session.window[k] = json!(s.window[k] != true);
            }
            37 if s.grant.is_some() => {
                self.session.reset();
                self.notice = self
                    .tr(
                        "Access revoked. The app is still running.",
                        "Доступ отозван. Программа продолжает работать.",
                    )
                    .into();
            }
            37 | 38 => {
                let enable = id == 37;
                let location = ai::location(client);
                let direct = ai::detected(client) && location.is_some();
                let mut msg = if enable {
                    let question = self.tr("Share one window?", "Открыть доступ к окну?");
                    let read = self.tr("Read controls · On", "Чтение элементов · Вкл");
                    let scope = self.tr(
                        "All connections using this local registration have access until you revoke it or close Studio.",
                        "Доступ действует до отзыва или закрытия Studio для всех подключений через эту локальную запись."
                    );
                    format!(
                        "{} · {question}\n{}  #{}\n\n{read}\n{}\n{}\n\n{scope}",
                        ai::NAMES[client],
                        s.title,
                        s.window["Window"],
                        self.label(35),
                        self.label(36)
                    )
                } else {
                    format!(
                        "{} · {}\n",
                        ai::NAMES[client],
                        self.tr("Remove sidelab_window?", "Удалить sidelab_window?")
                    )
                };
                if direct {
                    msg.push_str(&format!(
                        "\n\n{}\n{}",
                        self.tr(
                            "Update MCP settings with backup",
                            "Изменить настройки MCP с резервной копией"
                        ),
                        location.as_ref().unwrap().display()
                    ));
                } else {
                    msg.push_str(self.tr(
                        "\n\nCopy setup to clipboard?",
                        "\n\nСкопировать настройки в буфер?",
                    ));
                }
                if !ask(&msg) {
                    return Ok(());
                }
                if enable {
                    self.session.verify_selected()?;
                }
                if direct {
                    ai::session_client(client, &location.unwrap(), &env::current_exe()?, enable)?;
                    self.notice = self
                        .tr(
                            "Reload the client to refresh its tools.",
                            "Обновите список инструментов в клиенте.",
                        )
                        .into();
                } else {
                    copy(h, &ai::session_fragment(client)?)?;
                    self.notice = self
                        .tr(
                            "Setup copied. Add it to your client.",
                            "Настройки скопированы. Добавьте их в клиент.",
                        )
                        .into();
                }
                if enable {
                    self.session.share(&self.file)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn action(&mut self, h: HWND, id: i32, back: bool) -> Result<()> {
        if !self.enabled(id) {
            return Ok(());
        }
        self.notice.clear();
        match id {
            30..=38 => self.session_action(h, id)?,
            25..=29 => {
                studio::slide(h, Self::marker(self.page), Self::marker(id));
                self.page = id;
                if id == 26 {
                    self.history = jobs::history(self.file.parent().unwrap())?;
                }
            }
            10 => {
                let mode = (self.mode + if back { 4 } else { 1 }) % 5;
                save(&self.file, "mode", json!(tray::MODES[mode]))?;
                self.mode = mode;
            }
            24 => {
                if let Some(path) = choose(h, "json")? {
                    let args = view::shared(&path, 120)?;
                    self.preview = Some(
                        Command::new(env::current_exe()?)
                            .arg("view")
                            .args(args)
                            .creation_flags(0x08000000)
                            .spawn()?,
                    );
                    self.notice = self
                        .tr("Read-only preview · up to 2 min", "Просмотр до 2 минут")
                        .into();
                }
            }
            12 | 23 if self.queue.is_some() => {
                let cmd = if id == 12 {
                    jobs::Control::Stop
                } else if self.paused {
                    jobs::Control::Resume
                } else {
                    jobs::Control::Pause
                };
                if self.queue.as_ref().unwrap().0.send(cmd).is_ok() {
                    self.paused = id == 23 && !self.paused;
                    self.notice = if id == 12 {
                        self.tr("Cancelling…", "Остановка…")
                    } else if self.paused {
                        self.tr("Pause requested", "Запрошена пауза")
                    } else {
                        self.tr("Resuming…", "Продолжение…")
                    }
                    .into();
                }
            }
            11 | 12 | 23 => {
                if self.mode != 4 {
                    launch(if id == 11 {
                        &["view", "dashboard"]
                    } else {
                        &["view", "dashboard", "--auto-close"]
                    })?;
                }
                if id == 23 {
                    let paths = self
                        .projects
                        .iter()
                        .map(|p| p.to_str().map(String::from))
                        .collect::<Option<Vec<_>>>()
                        .ok_or("Path")?;
                    let dir = self.file.parent().unwrap().to_owned();
                    let cache = cache()?;
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.queue = Some((
                        tx,
                        std::thread::spawn(move || {
                            match jobs::queue(&dir, &paths, &cache, Some(rx)) {
                                Ok(Value::Null) => None,
                                Ok(rows) => Some(
                                    rows.as_array().unwrap().iter().all(|r| r["status"] == "ok"),
                                ),
                                Err(_) => Some(false),
                            }
                        }),
                    ));
                    self.notice = self
                        .tr("Local checks in progress", "Идёт локальная проверка")
                        .into();
                }
                if id == 12 {
                    self.demo = Some(launch(&["demo", "15"])?);
                    self.notice = self
                        .tr(
                            "24 local checks  ·  15 seconds",
                            "24 проверки  ·  15 секунд",
                        )
                        .into();
                }
            }
            13 => self.select_client(
                (self.client + if back { ai::NAMES.len() - 1 } else { 1 }) % ai::NAMES.len(),
            ),
            14 => self.folders_menu(h)?,
            20 => self.choose_folder(h, true)?,
            15 | 16 | 21 | 22 => {
                let remove = id == 21;
                if (id == 16 || remove) && !self.confirm(h, remove)? {
                    return Ok(());
                }
                let target = if remove {
                    None
                } else {
                    Some(ai::target(
                        &self.file.with_file_name("projects"),
                        &self.projects,
                    )?)
                };
                if id == 15 {
                    copy(
                        h,
                        &ai::fragment(self.client, &env::current_exe()?, target.as_ref().unwrap())?,
                    )?;
                    self.notice = self.tr("Copied to clipboard", "Скопировано в буфер").into();
                } else if id == 22 {
                    ai::probe(target.as_ref().unwrap())?;
                    self.notice = self
                        .tr("Local MCP test passed", "Локальный MCP работает")
                        .into();
                } else {
                    ai::install(
                        self.client,
                        &ai::location(self.client).ok_or("No client")?,
                        &self.saved,
                        target.as_deref(),
                    )?;
                    self.select_client(self.client);
                    self.notice = self
                        .tr(
                            "Saved. Reload your client.",
                            "Готово. Перезапустите клиент.",
                        )
                        .into();
                }
            }
            17 => {
                launch(&["settings"])?;
            }
            18 if !self.open_release => {
                self.update = Some(std::thread::spawn(latest));
            }
            18 => unsafe {
                if ShellExecuteW(
                    h,
                    null(),
                    wide("https://github.com/HITeNzOFF/SideLab/releases/latest").as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                ) as usize
                    <= 32
                {
                    return Err("Browser unavailable".into());
                }
            },
            39 => {
                let report = serde_json::to_string_pretty(&diagnostics(&self.file))?;
                let msg = format!(
                    "{report}\n\n{}",
                    self.tr(
                        "Copy this report to the clipboard?",
                        "Скопировать отчёт в буфер обмена?"
                    )
                );
                if unsafe {
                    MessageBoxW(
                        h,
                        wide(&msg).as_ptr(),
                        wide(&self.label(39)).as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION,
                    )
                } == IDYES
                {
                    copy(h, &report)?;
                    self.notice = self.tr("Report copied", "Отчёт скопирован").into();
                }
            }
            19 => {
                fs::create_dir_all(self.file.parent().unwrap())?;
                let lang = self.file.with_file_name("welcome-language");
                let mut tmp = tempfile::NamedTempFile::new_in(lang.parent().unwrap())?;
                std::io::Write::write_all(&mut tmp, if self.ru { b"en" } else { b"ru" })?;
                tmp.persist(lang)?;
                self.ru = !self.ru;
            }
            _ => {}
        }
        Ok(())
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Home;
        match msg {
            WM_DRAWITEM => {
                let item = &*(l as *const DRAWITEMSTRUCT);
                let id = item.CtlID as i32;
                let active = !ptr.is_null() && (*ptr).page == id;
                let nav = matches!(id, 11 | 17 | 25..=29);
                studio::button(
                    item,
                    matches!(id, 12 | 16 | 37)
                        || id == 30 && !ptr.is_null() && (*ptr).session.window.is_null()
                        || id == 23 && !ptr.is_null() && (*ptr).queue.is_none(),
                    nav || matches!(id, 18 | 19 | 39),
                    active,
                    match id {
                        37 if !ptr.is_null() && (*ptr).session.grant.is_some() => Some(id),
                        18 if !ptr.is_null() && !(*ptr).open_release => Some(id),
                        30 if !ptr.is_null()
                            && (*ptr).session.window.is_null()
                            && (*ptr).session.starting.is_none() =>
                        {
                            Some(id)
                        }
                        15 | 20 | 22 | 32 | 39 => Some(id),
                        _ => nav.then_some(id),
                    },
                );
                1
            }
            QUEUE_CONTROL if !ptr.is_null() => {
                let home = &mut *ptr;
                if home.queue.is_some()
                    && !home.closing
                    && matches!(w, 12 | 23 | 24)
                    && (w == 12 || home.paused == (w == 24))
                    && let Ok(s) = jobs::current(home.file.parent().unwrap())
                    && s["interactive"] == true
                    && s["start"].as_f64().map(f64::to_bits) == Some(l as u64)
                    && matches!(s["status"].as_str(), Some("running" | "paused"))
                {
                    let _ = home.action(h, if w == 12 { 12 } else { 23 }, false);
                    home.refresh(h);
                }
                0
            }
            WM_COMMAND if !ptr.is_null() => {
                let id = (w & 65535) as i32;
                if id == 2 {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                    return 0;
                }
                if !(10..=39).contains(&id) || !(*ptr).visible(id) || !(*ptr).enabled(id) {
                    return 0;
                }
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                let res = if matches!(id, 10 | 13 | 34) && l != 0 && w >> 16 == 0 {
                    let home = &mut *ptr;
                    let choices: &[&str] = if matches!(id, 13 | 34) {
                        &ai::NAMES
                    } else if home.ru {
                        &MODES_RU
                    } else {
                        &tray::MODE_LABELS
                    };
                    let mut r = RECT::default();
                    GetWindowRect(GetDlgItem(h, id), &mut r);
                    let menu = CreatePopupMenu();
                    let selected = match id {
                        13 => home.client,
                        34 => home.session.client,
                        _ => home.mode,
                    };
                    for (i, name) in choices.iter().enumerate() {
                        AppendMenuW(
                            menu,
                            if i == selected { MF_CHECKED } else { MF_STRING },
                            i + 1,
                            wide(name).as_ptr(),
                        );
                    }
                    let choice = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_NONOTIFY,
                        r.left,
                        r.bottom,
                        0,
                        h,
                        null(),
                    );
                    DestroyMenu(menu);
                    if choice <= 0 {
                        Ok(())
                    } else if id == 34 {
                        home.session.client = choice as usize - 1;
                        home.notice.clear();
                        Ok(())
                    } else if id == 13 {
                        home.select_client(choice as usize - 1);
                        Ok(())
                    } else {
                        let mode = choice as usize - 1;
                        save(&home.file, "mode", json!(tray::MODES[mode])).map(|_| home.mode = mode)
                    }
                } else {
                    (*ptr).action(h, id, w >> 16 == 1)
                };
                SetWindowLongPtrW(h, GWLP_USERDATA, ptr as _);
                if let Err(e) = res {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("SideLab").as_ptr(),
                        MB_ICONERROR,
                    );
                }
                (*ptr).refresh(h);
                0
            }
            WM_TIMER
                if studio::tick(
                    h,
                    w,
                    Some(RECT {
                        left: 218,
                        top: 179,
                        right: 772,
                        bottom: 185,
                    }),
                ) =>
            {
                0
            }
            WM_TIMER if !ptr.is_null() => {
                let home = &mut *ptr;
                home.poll(h);
                if home.page == 25 && home.report["status"] == "running" {
                    InvalidateRect(
                        h,
                        &RECT {
                            left: 650,
                            top: 134,
                            right: 772,
                            bottom: 171,
                        },
                        0,
                    );
                }
                let mut changed = false;
                if home
                    .session
                    .starting
                    .as_ref()
                    .is_some_and(|j| j.is_finished())
                {
                    let result = home
                        .session
                        .starting
                        .take()
                        .unwrap()
                        .join()
                        .unwrap_or_else(|_| Err("Launch failed".into()));
                    home.notice = match result {
                        Ok(d) => match home.session.remember(&home.file, d) {
                            Ok(()) => home
                                .tr(
                                    "Private. Check the window before sharing.",
                                    "Проверьте окно перед подключением.",
                                )
                                .into(),
                            Err(e) => e.to_string(),
                        },
                        Err(e) => e,
                    };
                    changed = true;
                } else if home.session.window.is_object() && !home.session.running() {
                    home.session.reset();
                    home.session.window = Value::Null;
                    home.session.title.clear();
                    home.notice =
                        match fs::remove_file(home.file.with_file_name("window-local.json")) {
                            Ok(()) => home.tr("Session ended", "Сеанс завершён").into(),
                            Err(e) => e.to_string(),
                        };
                    changed = true;
                } else if home.session.grant.is_some() {
                    if !window::present(&home.session.window).unwrap_or(false) {
                        home.session.reset();
                        home.session.title.clear();
                        home.notice = home
                            .tr(
                                "Access revoked. Select a visible window.",
                                "Доступ отозван. Выберите видимое окно.",
                            )
                            .into();
                        changed = true;
                    }
                }
                if home
                    .update
                    .as_ref()
                    .is_some_and(|handle| handle.is_finished())
                {
                    let result = home.update.take().and_then(|t| t.join().ok()).flatten();
                    home.notice = match result {
                        Some(v)
                            if version(&v)
                                > version(env!("CARGO_PKG_VERSION").split('-').next().unwrap()) =>
                        {
                            home.open_release = true;
                            format!("{}  {v}", home.tr("Update available", "Есть обновление"))
                        }
                        Some(_) => home.tr("Up to date", "Обновлений нет").into(),
                        None => {
                            home.open_release = true;
                            home.tr("Check failed. See releases.", "Проверьте релизы вручную.")
                                .into()
                        }
                    };
                    changed = true;
                }
                if let Some(preview) = &mut home.preview {
                    if let Ok(Some(exit)) = preview.try_wait() {
                        home.preview = None;
                        home.notice = if exit.success() {
                            home.tr("Preview closed", "Просмотр завершён")
                        } else {
                            home.tr("Window unavailable", "Окно недоступно")
                        }
                        .into();
                        changed = true;
                    }
                }
                if home
                    .queue
                    .as_ref()
                    .is_some_and(|(_, job)| job.is_finished())
                {
                    let (_, job) = home.queue.take().unwrap();
                    home.paused = false;
                    home.notice = match job.join().unwrap_or(Some(false)) {
                        Some(true) => home.tr("All folders passed", "Все папки проверены"),
                        Some(false) => {
                            home.tr("Check folders or active jobs", "Проверьте папки и задачи")
                        }
                        None => home.tr("Queue cancelled", "Очередь отменена"),
                    }
                    .into();
                    if home.closing {
                        DestroyWindow(h);
                        return 0;
                    }
                    changed = true;
                }
                if let Some(task) = &mut home.demo {
                    if let Ok(Some(exit)) = task.try_wait() {
                        home.demo = None;
                        home.notice = if exit.success() {
                            home.tr("All 24 checks passed", "Все 24 проверки пройдены")
                        } else {
                            home.tr(
                                "Demo failed. Check active jobs.",
                                "Проверьте активные задачи.",
                            )
                        }
                        .into();
                        changed = true;
                    }
                }
                if let Ok(cfg) = settings(&home.file) {
                    changed |= crate::appearance::refresh(h, &cfg);
                    if let Some(index) = tray::MODES.iter().position(|m| cfg["mode"] == *m) {
                        if index != home.mode {
                            home.mode = index;
                            changed = true;
                        }
                    }
                }
                if changed {
                    (*ptr).refresh(h);
                }
                0
            }
            WM_PAINT if !ptr.is_null() => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                view::buffered(
                    dc,
                    RECT {
                        right: 800,
                        bottom: 534,
                        ..Default::default()
                    },
                    |c| (*ptr).paint(c),
                );
                EndPaint(h, &ps);
                0
            }
            WM_CLOSE if !ptr.is_null() && (*ptr).session.starting.is_some() => 0,
            WM_CLOSE if !ptr.is_null() && (*ptr).queue.is_some() => {
                (*ptr).session.grant = None;
                let home = &mut *ptr;
                home.closing = true;
                let _ = home.queue.as_ref().unwrap().0.send(jobs::Control::Stop);
                ShowWindow(h, SW_HIDE);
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
pub const QUEUE_CONTROL: u32 = WM_APP + 23;
pub fn run(file: PathBuf, test: bool, page: usize) -> Result<()> {
    let cfg = settings(&file)?;
    crate::appearance::apply(&cfg);
    let detected = std::array::from_fn(ai::detected);
    let client = detected.iter().position(|x| *x).unwrap_or(0);
    let restored = if test {
        Ok(session::Session::default())
    } else {
        session::Session::restore(&file, client)
    };
    let restore_failed = restored.is_err();
    let mut home = Box::new(Home {
        session: restored.unwrap_or_else(|_| session::Session {
            client,
            ..Default::default()
        }),
        page: 25,
        report: Value::Null,
        history: vec![],
        mode: tray::MODES
            .iter()
            .position(|m| cfg["mode"] == *m)
            .unwrap_or(0),
        client,
        projects: vec![],
        saved: vec![],
        index: 0,
        custom: false,
        ru: fs::read(file.with_file_name("welcome-language")).is_ok_and(|v| v == b"ru"),
        notice: String::new(),
        file,
        detected,
        demo: None,
        queue: None,
        paused: false,
        closing: false,
        preview: None,
        update: None,
        open_release: false,
    });
    if !test {
        home.select_client(home.client);
        if restore_failed {
            home.notice = home
                .tr(
                    "Cannot restore session. Check work/window-local.json.",
                    "Не удалось восстановить сеанс. Проверьте work/window-local.json.",
                )
                .into();
        }
    }
    unsafe {
        use windows::Win32::System::Com::*;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let class = tray::class_name("Home")?;
        if !test {
            let prev = FindWindowW(class.as_ptr(), null());
            if !prev.is_null() {
                PostMessageW(prev, WM_COMMAND, page, 0);
                ShowWindow(prev, SW_RESTORE);
                SetForegroundWindow(prev);
                return Ok(());
            }
            if env::var_os("SIDELAB_TEST").is_none() {
                crate::view::launch_tray()?;
            }
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hIcon: crate::appearance::icon(32),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(0x141110),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            right: 800,
            bottom: 534,
            ..Default::default()
        };
        AdjustWindowRect(&mut r, style, 0);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("SideLab").as_ptr(),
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
        SetWindowLongPtrW(h, GWLP_USERDATA, (&raw mut *home) as _);
        DwmSetWindowAttribute(h, 20, (&1i32 as *const i32).cast(), 4);
        for (id, x, y, width, height) in [
            (25, 13, 87, 161, 45),
            (11, 13, 136, 161, 45),
            (26, 13, 185, 161, 45),
            (27, 13, 234, 161, 45),
            (28, 13, 283, 161, 45),
            (29, 13, 332, 161, 45),
            (17, 13, 381, 161, 45),
            (30, 610, 87, 162, 44),
            (31, 218, 180, 258, 44),
            (32, 486, 180, 132, 44),
            (33, 628, 180, 144, 44),
            (34, 218, 342, 200, 44),
            (35, 428, 342, 167, 44),
            (36, 605, 342, 167, 44),
            (37, 593, 402, 179, 44),
            (38, 218, 402, 148, 44),
            (18, 9, 478, 170, 42),
            (39, 515, 12, 148, 39),
            (19, 669, 12, 108, 39),
            (10, 218, 402, 177, 44),
            (24, 404, 402, 146, 44),
            (12, 630, 402, 142, 44),
            (13, 218, 191, 202, 44),
            (14, 218, 256, 374, 44),
            (20, 602, 256, 170, 44),
            (23, 466, 402, 154, 44),
            (15, 201, 388, 206, 44),
            (22, 413, 388, 118, 44),
            (21, 537, 388, 115, 44),
            (16, 658, 388, 123, 44),
        ] {
            let b = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide(&home.label(id)).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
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
        if !test {
            if page != 25 {
                home.action(h, page as i32, false)?;
            }
            home.poll(h);
        }
        home.refresh(h);
        if test {
            home.report = json!({"status":"running"});
            assert!(!home.enabled(12));
            home.report = Value::Null;
            for page in [26, 27, 28, 29, 25] {
                SendMessageW(h, WM_COMMAND, page, 0);
                assert_eq!(home.page, page as i32);
                assert_eq!(home.visible(37), page == 29);
                assert!(!home.enabled(37));
                assert_eq!(home.visible(16), page == 28);
                assert_eq!(home.visible(14), matches!(page, 27 | 28));
            }
            for id in 10..=39 {
                assert!(!GetDlgItem(h, id).is_null());
            }
            let dc = GetDC(h);
            let language = home.ru;
            let client = home.client;
            let mut labels = Vec::new();
            for ru in [false, true] {
                home.ru = ru;
                for id in [15, 18, 20, 22, 30, 32, 39] {
                    let mut r = RECT::default();
                    GetClientRect(GetDlgItem(h, id), &mut r);
                    for i in 0..if id == 15 { 5 } else { 1 } {
                        home.client = i;
                        let label = home.label(id);
                        let width =
                            Canvas(dc).label_width(16, &label.encode_utf16().collect::<Vec<_>>());
                        let needed = width + studio::ACTION_SPACE + 14;
                        if needed > r.right {
                            labels.push((label, needed, r.right));
                        }
                    }
                }
            }
            ReleaseDC(h, dc);
            home.ru = language;
            home.client = client;
            assert!(labels.is_empty(), "Clipped buttons: {labels:?}");
            assert!(!home.enabled(16));
            // Exercise client switching without reading personal settings.
            home.client = 4;
            SendMessageW(h, WM_COMMAND, 13, 0);
            assert_eq!(home.client, 4);
            SendMessageW(h, WM_COMMAND, 28, 0);
            let original = home.client;
            SendMessageW(h, WM_COMMAND, 13, 0);
            assert_ne!(original, home.client);
            SendMessageW(h, WM_COMMAND, 13 + 65536, 0);
            assert_eq!(original, home.client);
            let tmp = tempfile::tempdir()?;
            let dirs = [tmp.path().join("first"), tmp.path().join("second")];
            for dir in &dirs {
                fs::create_dir(dir)?;
            }
            ai::probe(&ai::target(&tmp.path().join("projects"), &dirs)?)?;
            // Exercise the viewer's controls without touching a real queue or showing the window.
            home.file = tmp.path().join("display.json");
            let lock = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(tmp.path().join("watch.lock"))?;
            lock.try_lock()?;
            let start = jobs::now();
            let id = start.to_bits() as isize;
            fs::write(
                tmp.path().join("current.json"),
                json!({"start":start,"status":"running","interactive":true,"lines":[]}).to_string(),
            )?;
            let (tx, rx) = std::sync::mpsc::channel();
            home.queue = Some((tx, std::thread::spawn(|| None)));
            SendMessageW(h, QUEUE_CONTROL, 12, id - 1);
            assert!(rx.try_recv().is_err());
            for (button, expected) in [
                (23, jobs::Control::Pause),
                (24, jobs::Control::Resume),
                (12, jobs::Control::Stop),
            ] {
                SendMessageW(h, QUEUE_CONTROL, button, id);
                assert_eq!(
                    std::mem::discriminant(&rx.try_recv()?),
                    std::mem::discriminant(&expected)
                );
            }
            home.queue.take().unwrap().1.join().unwrap();
            DestroyWindow(h);
        } else {
            ShowWindow(h, SW_SHOW);
            SetTimer(h, 1, 1000, None);
            let mut m = MSG::default();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                studio::hover(h, &m);
                let id = GetDlgCtrlID(m.hwnd);
                if m.message == WM_KEYDOWN && matches!(id, 10 | 13) && matches!(m.wParam, 37 | 39) {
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
        CoUninitialize();
    }
    Ok(())
}
