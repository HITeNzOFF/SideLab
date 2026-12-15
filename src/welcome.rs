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
fn choose(h: HWND, folder: bool) -> Result<Option<PathBuf>> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let flag = if folder {
            FOS_PICKFOLDERS
        } else {
            FOS_FILEMUSTEXIST
        };
        d.SetOptions(d.GetOptions()? | flag | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT)?;
        if !folder {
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
    file: PathBuf,
    mode: usize,
    client: usize,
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
const BG: u32 = 0x101114;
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
        if let Some(path) = choose(h, true)? {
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
            11 => self.tr("Open monitor", "Монитор").into(),
            12 if self.queue.is_some() => self.tr("Cancel", "Отмена").into(),
            12 => if self.demo.is_some() {
                self.tr("Running…", "Идёт демо")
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
            } else {
                self.tr("Copy config", "Копировать настройки")
            }
            .into(),
            16 => if self.saved.is_empty() {
                self.tr("Connect…", "Подключить…")
            } else {
                self.tr("Save folders…", "Сохранить…")
            }
            .into(),
            20 => self.tr("+ Add folder", "+ Папка").into(),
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
            19 => self.tr("Русский", "English").into(),
            _ => String::new(),
        }
    }
    fn enabled(&self, id: i32) -> bool {
        match id {
            11 => self.mode != 4,
            12 => self.queue.is_some() || (self.mode != 4 && self.demo.is_none()),
            13 | 14 | 20 if self.queue.is_some() => false,
            18 => self.update.is_none(),
            15 | 22 => !self.projects.is_empty(),
            24 => self.mode != 4 && self.preview.is_none(),
            23 => self.demo.is_none() && !self.projects.is_empty(),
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
            for id in 10..=24 {
                let b = GetDlgItem(h, id);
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
    fn paint(&self, c: &mut Canvas) {
        c.rect(0, 0, 624, 548, BG);
        c.logo(30, 22, 36);
        c.text(76, 40, 265, 24, WHITE, Title, "SideLab");
        c.text(180, 41, 390, 14, MUTED, Body, env!("CARGO_PKG_VERSION"));
        c.rect(32, 79, 560, 1, 0x303239);
        c.text(
            32,
            110,
            590,
            21,
            WHITE,
            Title,
            self.tr("Task monitor", "Монитор задач"),
        );
        let hint = match self.mode {
            0 => self.tr(
                "Uses a second display if available, otherwise a compact window.",
                "Второй экран или мини-окно, если монитор один.",
            ),
            1 => self.tr(
                "Fills a second display. Falls back to a normal window.",
                "Весь второй экран или обычное окно на основном.",
            ),
            2 => self.tr(
                "Opens a resizable window on the main display.",
                "Окно на основном экране с изменяемым размером.",
            ),
            3 => self.tr(
                "A small monitor in the bottom right corner.",
                "Мини-окно в правом нижнем углу.",
            ),
            _ => self.tr(
                "No monitor. Choose another mode to preview a task.",
                "Окно скрыто. Для демо выберите другой режим.",
            ),
        };
        c.text(32, 140, 592, 16, MUTED, Body, hint);
        c.rect(32, 234, 560, 1, 0x303239);
        c.text(
            32,
            264,
            390,
            21,
            WHITE,
            Title,
            self.tr("Connect an assistant", "Подключение ИИ"),
        );
        c.text(
            395,
            265,
            592,
            15,
            MUTED,
            Right,
            self.tr("Optional", "По желанию"),
        );
        c.text(
            32,
            295,
            592,
            16,
            MUTED,
            Body,
            self.tr(
                "Check folders locally. Connect to share summaries with an assistant.",
                "Проверьте папки локально или подключите ИИ для доступа к итогам.",
            ),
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
            249,
            340,
            592,
            15,
            if self.detected[self.client] {
                0x96ddc5
            } else {
                MUTED
            },
            Body,
            status,
        );
        c.rect(32, 485, 560, 1, 0x303239);
        c.text(
            32,
            516,
            314,
            14,
            crate::appearance::accent(),
            Body,
            &self.notice,
        );
    }
    fn action(&mut self, h: HWND, id: i32, back: bool) -> Result<()> {
        if !self.enabled(id) {
            return Ok(());
        }
        self.notice.clear();
        match id {
            10 => {
                let mode = (self.mode + if back { 4 } else { 1 }) % 5;
                save(&self.file, "mode", json!(tray::MODES[mode]))?;
                self.mode = mode;
            }
            24 => {
                if let Some(path) = choose(h, false)? {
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
                SetBkMode(item.hDC, TRANSPARENT as _);
                let mut c = Canvas(item.hDC);
                let id = item.CtlID;
                let primary = id == 12 || id == 16;
                let disabled = item.itemState & ODS_DISABLED != 0;
                let pressed = item.itemState & ODS_SELECTED != 0;
                let (width, height) = (item.rcItem.right, item.rcItem.bottom);
                let (bg, fg) = if disabled {
                    (0x191b20, 0x848998)
                } else if primary {
                    (
                        if pressed {
                            0x9da6ad
                        } else {
                            crate::appearance::accent()
                        },
                        0x111215,
                    )
                } else if pressed {
                    (0x36394a, WHITE)
                } else if (17..=19).contains(&id) {
                    (BG, MUTED)
                } else {
                    (0x23252c, WHITE)
                };
                c.rect(0, 0, width, height, BG);
                c.rounded(0, 0, width, height, 7, bg);
                let mut t = [0u16; 520];
                let n = GetWindowTextW(item.hwndItem, t.as_mut_ptr(), 520);
                let text = String::from_utf16_lossy(&t[..n as usize]);
                c.text(
                    12,
                    height / 2,
                    width - 10,
                    if id >= 15 { 15 } else { 16 },
                    fg,
                    if primary { Title } else { Body },
                    &text,
                );
                if item.itemState & ODS_FOCUS != 0 {
                    DrawFocusRect(item.hDC, &item.rcItem);
                }
                1
            }
            WM_COMMAND if !ptr.is_null() => {
                let id = (w & 65535) as i32;
                if id == 2 {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                    return 0;
                }
                if !(10..=24).contains(&id) {
                    return 0;
                }
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                let res = if matches!(id, 10 | 13) && l != 0 && w >> 16 == 0 {
                    let home = &mut *ptr;
                    let choices: &[&str] = if id == 13 {
                        &ai::NAMES
                    } else if home.ru {
                        &MODES_RU
                    } else {
                        &tray::MODE_LABELS
                    };
                    let mut r = RECT::default();
                    GetWindowRect(GetDlgItem(h, id), &mut r);
                    let menu = CreatePopupMenu();
                    let selected = if id == 13 { home.client } else { home.mode };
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
            WM_TIMER if !ptr.is_null() => {
                let home = &mut *ptr;
                let mut changed = false;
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
                SetBkMode(dc, TRANSPARENT as _);
                (*ptr).paint(&mut Canvas(dc));
                EndPaint(h, &ps);
                0
            }
            WM_CLOSE if !ptr.is_null() && (*ptr).queue.is_some() => {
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
pub fn run(file: PathBuf, test: bool) -> Result<()> {
    let cfg = settings(&file)?;
    crate::appearance::apply(&cfg);
    let detected = std::array::from_fn(ai::detected);
    let mut home = Box::new(Home {
        mode: tray::MODES
            .iter()
            .position(|m| cfg["mode"] == *m)
            .unwrap_or(0),
        client: detected.iter().position(|x| *x).unwrap_or(0),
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
    }
    unsafe {
        use windows::Win32::System::Com::*;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let class = tray::class_name("Home")?;
        if !test {
            let prev = FindWindowW(class.as_ptr(), null());
            if !prev.is_null() {
                ShowWindow(prev, SW_RESTORE);
                SetForegroundWindow(prev);
                return Ok(());
            }
            if env::var_os("SIDELAB_TEST").is_none() {
                launch(&["tray"])?;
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
            right: 624,
            bottom: 548,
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
            (10, 32, 165, 155, 44),
            (11, 195, 165, 158, 44),
            (24, 361, 165, 107, 44),
            (12, 476, 165, 116, 44),
            (13, 32, 318, 202, 44),
            (14, 32, 372, 279, 42),
            (20, 319, 372, 126, 42),
            (23, 453, 372, 139, 42),
            (15, 32, 424, 188, 42),
            (22, 228, 424, 108, 42),
            (21, 344, 424, 117, 42),
            (16, 469, 424, 123, 42),
            (17, 314, 497, 114, 36),
            (18, 430, 497, 162, 36),
            (19, 494, 21, 98, 38),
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
        home.refresh(h);
        if test {
            for id in 10..=24 {
                assert!(!GetDlgItem(h, id).is_null());
            }
            assert!(!home.enabled(16));
            // Exercise client switching without reading personal settings.
            home.client = 4;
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
            DestroyWindow(h);
        } else {
            ShowWindow(h, SW_SHOW);
            SetTimer(h, 1, 1000, None);
            let mut m = MSG::default();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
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
