use crate::{
    appearance::{accent, theme},
    dashboard::{self, Style::*, Surface},
    jobs, studio, tray,
    view::Canvas,
    welcome,
};
use serde_json::Value;
use std::cell::Cell;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
const BG: u32 = 0x151619;
const BAR: u32 = 0x1c1d20;
const PANEL: u32 = 0x1b1c20;
const RULE: u32 = 0x303136;
const FG: u32 = 0xe8ecf1;
const MUTED: u32 = 0xabb4c1;
const OK: u32 = 0x8bd5b8;
const BAD: u32 = 0xefaf9d;
const TABS: [(i32, i32, i32, &str, &str); 6] = [
    (161, 130, 11, "Monitor", "Монитор"),
    (291, 124, 26, "History", "История"),
    (415, 110, 27, "Folders", "Папки"),
    (525, 149, 28, "Connect", "Подключение"),
    (674, 120, 29, "Sessions", "Сеансы"),
    (794, 143, 17, "Settings", "Настройки"),
];
thread_local! {static PAGE:Cell<Option<(u64,usize)>>=const{Cell::new(None)};}
pub fn enabled(w: i32, h: i32) -> bool {
    w >= 900 && h >= 500 && theme() == "Studio"
}
fn tr<'a>(ru: bool, en: &'a str, local: &'a str) -> &'a str {
    if ru { local } else { en }
}
fn active(s: &Value) -> bool {
    matches!(s["status"].as_str(), Some("running" | "paused"))
}
fn queue(s: &Value) -> bool {
    s["results"].is_array() && (1..=16).contains(&num(&s["total"]))
}
fn num(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}
fn key(s: &Value) -> u64 {
    s["start"].as_f64().unwrap_or_default().to_bits()
}
fn rows(s: &Value) -> &[Value] {
    s.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn pages(s: &Value) -> usize {
    let n = if queue(s) {
        num(&s["total"])
    } else {
        rows(&s["lines"]).len()
    };
    n.div_ceil(8).max(1)
}
fn page(s: &Value) -> usize {
    PAGE.get()
        .filter(|(k, _)| *k == key(s))
        .map(|(_, i)| i)
        .unwrap_or_else(|| {
            if queue(s) {
                num(&s["output"]) / 8
            } else {
                pages(s) - 1
            }
        })
        .min(pages(s) - 1)
}
fn interactive(s: &Value) -> bool {
    queue(s) && active(s) && s["interactive"] == true && s["archive"].is_null()
}
pub fn hit(x: i32, y: i32, s: &Value, reading: bool) -> Option<usize> {
    if (0..54).contains(&y) {
        if (12..154).contains(&x) {
            return Some(25);
        }
        if reading && (958..1012).contains(&x) {
            return Some(37);
        }
        if reading && (1110..1172).contains(&x) {
            return Some(39);
        }
        for (left, width, id, _, _) in TABS {
            if (left..left + width).contains(&x) {
                return match id {
                    26 if reading => None,
                    26 => Some(72),
                    11 if reading => Some(72),
                    11 => None,
                    _ => Some(id as usize),
                };
            }
        }
    }
    if !reading && !active(s) && (650..690).contains(&y) && (928..1060).contains(&x) {
        return Some(68);
    }
    let history_left = if reading { 924 } else { 1066 };
    if (642..698).contains(&y) && (history_left..1180).contains(&x) && (reading || !interactive(s))
    {
        return Some(72);
    }
    if !reading && (650..690).contains(&y) && interactive(s) {
        if (928..1060).contains(&x) {
            return Some(if s["status"] == "paused" { 24 } else { 23 });
        }
        if (1066..1180).contains(&x) {
            return Some(12);
        }
    }
    if pages(s) > 1 && (65..109).contains(&y) && (367..500).contains(&x) {
        return Some(if x < 430 { 33 } else { 34 });
    }
    None
}
pub fn action(id: usize, s: &Value) {
    match id {
        33 | 34 | 37 | 39 => PAGE.set(Some((
            key(s),
            if matches!(id, 33 | 37) {
                page(s).saturating_sub(1)
            } else {
                (page(s) + 1).min(pages(s) - 1)
            },
        ))),
        17 | 25 | 27..=29 | 68 => {
            let args: &[&str] = match id {
                17 => &["settings"],
                25 => &["welcome"],
                27 => &["welcome", "folders"],
                28 => &["welcome", "connect"],
                29 => &["welcome", "sessions"],
                _ if active(s) || !s["archive"].is_null() => return,
                _ => &["demo", "15"],
            };
            if let Ok(exe) = std::env::current_exe() {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new(exe)
                    .args(args)
                    .creation_flags(0x08000000)
                    .spawn();
            }
        }
        12 | 23 | 24 if interactive(s) => {
            if let Ok(class) = tray::class_name("Home") {
                unsafe {
                    let h = FindWindowW(class.as_ptr(), std::ptr::null());
                    if !h.is_null() {
                        PostMessageW(h, welcome::QUEUE_CONTROL, id, key(s) as isize);
                    }
                }
            }
        }
        _ => {}
    }
}
fn state(status: &str, ru: bool) -> (&'static str, u32) {
    match status {
        "ok" => (tr(ru, "Done", "Готово"), OK),
        "error" => (tr(ru, "Failed", "Ошибка"), BAD),
        "empty" => (tr(ru, "Empty", "Пусто"), MUTED),
        "skip" => (tr(ru, "Skipped", "Пропуск"), BAD),
        "paused" => (tr(ru, "Paused", "Пауза"), 0xe8c58d),
        "stopped" => (tr(ru, "Stopped", "Остановлено"), BAD),
        "running" | "progress" => (tr(ru, "Running", "В работе"), accent()),
        "wait" => (tr(ru, "Waiting", "Ожидает"), MUTED),
        "info" => (tr(ru, "Info", "Событие"), MUTED),
        _ => (tr(ru, "Idle", "Ожидание"), MUTED),
    }
}
pub fn draw(c: &mut Canvas, w: i32, h: i32, s: &Value) {
    let x = |n: i32| n * w / 1200;
    let y = |n: i32| n * h / 698;
    let z = |n: i32| x(n).min(y(n)).max(1);
    let ru = s["ru"] == true;
    let t = |a: &'static str, b: &'static str| tr(ru, a, b);
    let archive = s["archive"].as_str();
    let status = s["status"].as_str().unwrap_or("");
    let (label, color) = state(status, ru);
    let start = s["start"].as_f64().unwrap_or_default();
    let end = if status == "running" {
        jobs::now()
    } else {
        s["end"].as_f64().unwrap_or(start)
    };
    let elapsed = dashboard::duration(end - start);
    let q = queue(s);
    let count = num(&s["output"]);
    let total = num(&s["total"]);
    let complete = count.min(total);
    let events = rows(&s["lines"]);
    let results = rows(&s["results"]);
    let items = if q { total } else { events.len() };
    let running = active(s) && complete < total;
    let n = page(s);
    let file_count = results.iter().fold(num(&s["partial"]), |sum, r| {
        sum.saturating_add(num(&r["done"]))
    });
    let progress = studio::fraction(s);
    let tab = if archive.is_some() { 26 } else { 11 };
    macro_rules! text {
        ($a:expr,$b:expr,$d:expr,$f:expr,$ink:expr,$style:expr,$v:expr) => {
            c.text(x($a), y($b), x($d), z($f), $ink, $style, $v)
        };
    }
    macro_rules! rect {
        ($a:expr,$b:expr,$d:expr,$e:expr,$ink:expr) => {
            c.rect(x($a), y($b), x($d) - x($a), (y($e) - y($b)).max(1), $ink)
        };
    }
    rect!(0, 0, 1200, 698, BG);
    rect!(0, 0, 1200, 54, BAR);
    rect!(898, 54, 1200, 642, PANEL);
    rect!(0, 642, 1200, 698, BAR);
    rect!(0, 53, 1200, 54, RULE);
    rect!(897, 54, 898, 642, RULE);
    rect!(0, 641, 1200, 642, RULE);
    c.logo(x(25), y(27) - z(33) / 2, z(33));
    text!(68, 27, 154, 21, FG, Title, "SideLab");
    for (a, b, id, en, local) in TABS {
        let ink = if id == tab { FG } else { MUTED };
        if id == tab {
            rect!(a + 5, 51, a + b - 5, 53, accent());
        }
        studio::scaled_icon(c, id, x(a + 12), y(27) - z(18) / 2, z(18), ink, BAR);
        text!(
            a + 37,
            27,
            a + b,
            15,
            ink,
            if id == tab { Title } else { Body },
            t(en, local)
        );
    }
    if let Some(position) = archive {
        text!(958, 27, 1012, 22, FG, Center, "‹");
        text!(1012, 27, 1110, 15, FG, Center, position);
        text!(1110, 27, 1172, 22, FG, Center, "›");
    } else {
        text!(
            950,
            27,
            1175,
            14,
            MUTED,
            Right,
            &dashboard::clock(&serde_json::json!(jobs::now()))
        );
    }
    let title = if q {
        t("Folder queue", "Очередь проверок")
    } else {
        s["task"]
            .as_str()
            .unwrap_or(t("Task monitor", "Монитор задач"))
    };
    text!(
        25,
        92,
        if pages(s) > 1 { 364 } else { 636 },
        23,
        FG,
        Title,
        title
    );
    if pages(s) > 1 {
        text!(
            367,
            88,
            500,
            16,
            MUTED,
            Center,
            &format!("‹     {} / {}     ›", n + 1, pages(s))
        );
    }
    let current = if status == "ok" {
        t("Completed", "Завершено")
    } else if status == "running" {
        t("Running", "В работе")
    } else if s["code"] == "interrupted" {
        t("Interrupted", "Прервано")
    } else {
        label
    };
    c.rounded(x(673), y(93) - z(4), z(8), z(8), z(4), color);
    text!(693, 93, 803, 15, color, Body, current);
    text!(
        801,
        93,
        873,
        if elapsed.len() > 5 { 14 } else { 17 },
        FG,
        Number,
        &elapsed
    );
    if let Some(p) = progress {
        text!(
            25,
            131,
            178,
            15,
            FG,
            Time,
            &format!(
                "{} / {} {}",
                count,
                total,
                if q {
                    t("folders", "папок")
                } else {
                    t("checks", "проверок")
                }
            )
        );
        rect!(181, 129, 823, 133, RULE);
        let frac = if archive.is_none() && active(s) {
            studio::shown(p)
        } else {
            p
        };
        rect!(181, 129, 181 + (642. * frac) as i32, 133, accent());
        text!(826, 131, 873, 15, FG, Number, &format!("{:.0}%", 100. * p));
    } else {
        text!(
            25,
            131,
            873,
            15,
            MUTED,
            Body,
            if start == 0. {
                t("No active task", "Нет активной задачи")
            } else {
                t("Task log", "Журнал задачи")
            }
        );
    }
    rect!(25, 159, 873, 193, BAR);
    text!(39, 176, 77, 14, MUTED, Body, "№");
    text!(
        112,
        176,
        383,
        15,
        MUTED,
        Body,
        if q {
            t("Folder", "Папка")
        } else {
            t("Event", "Событие")
        }
    );
    if q {
        text!(397, 176, 495, 15, MUTED, Right, t("Start", "Старт"));
        text!(506, 176, 606, 15, MUTED, Right, t("Files", "Файлы"));
    }
    text!(613, 176, 712, 15, MUTED, Right, t("Time", "Время"));
    text!(746, 176, 868, 15, MUTED, Body, t("Status", "Статус"));
    for i in n * 8..items.min(n * 8 + 8) {
        let top = 193 + 40 * (i % 8) as i32;
        let cy = top + 20;
        let row = events.get(i).unwrap_or(&Value::Null);
        let r = &s["results"][i];
        let live = if q {
            running && i == complete
        } else {
            active(s) && i + 1 == items
        };
        let row_status = if !q {
            row[1].as_str().unwrap_or("info")
        } else if let Some(v) = r["status"].as_str() {
            v
        } else if live {
            status
        } else if status == "stopped" {
            "stopped"
        } else {
            "wait"
        };
        let (word, ink) = state(row_status, ru);
        let bg = if live {
            0x292c31
        } else if i % 2 == 1 {
            0x18191c
        } else {
            BG
        };
        rect!(25, top, 873, top + 40, bg);
        rect!(25, top + 39, 873, top + 40, RULE);
        if live {
            rect!(25, top, 28, top + 40, accent());
        }
        text!(39, cy, 75, 14, MUTED, Time, &format!("{:02}", i + 1));
        studio::scaled_icon(
            c,
            if q { 27 } else { 11 },
            x(81),
            y(cy) - z(18) / 2,
            z(18),
            if live { accent() } else { MUTED },
            bg,
        );
        if q {
            let default = crate::integrations::alias(i);
            let name = s["view"]["names"][i]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(&default);
            text!(112, cy, 389, 16, FG, if live { Title } else { Body }, name);
            let at = &s["times"][i][0];
            let clock = dashboard::clock(at);
            let span = at
                .as_f64()
                .map(|a| dashboard::duration(s["times"][i][1].as_f64().unwrap_or(end) - a));
            let value = if live || status == "stopped" && i == complete && at.is_number() {
                Some(num(&s["partial"]) as u64)
            } else {
                r["done"].as_u64()
            };
            text!(
                394,
                cy,
                495,
                15,
                FG,
                Number,
                if at.is_number() { &clock } else { "—" }
            );
            text!(
                502,
                cy,
                606,
                15,
                FG,
                Number,
                &value.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
            );
            text!(615, cy, 712, 15, FG, Number, span.as_deref().unwrap_or("—"));
        } else {
            text!(
                112,
                cy,
                605,
                15,
                FG,
                if live { Title } else { Body },
                row[2].as_str().unwrap_or("—")
            );
            text!(608, cy, 712, 15, FG, Number, &dashboard::clock(&row[0]));
        }
        if live {
            studio::scaled_icon(c, 11, x(745), y(cy) - z(17) / 2, z(17), ink, bg);
        } else {
            text!(
                741,
                cy,
                769,
                16,
                ink,
                Center,
                match row_status {
                    "ok" => "✓",
                    "error" | "empty" | "skip" => "!",
                    "wait" => "◷",
                    _ => "·",
                }
            );
        }
        text!(
            772,
            cy,
            871,
            if ru && word.len() > 18 { 13 } else { 15 },
            ink,
            Body,
            word
        );
    }
    if items == 0 {
        text!(
            35,
            241,
            860,
            16,
            MUTED,
            Body,
            t(
                "Choose Folders to check a project or Run demo to try all 24 checks.",
                "Выберите «Папки» для проверки проекта или «Демо» для запуска 24 тестов."
            )
        );
    }
    rect!(25, 532, 873, 533, RULE);
    let stats = if q {
        [
            (
                t("Files checked", "Проверено файлов"),
                file_count.to_string(),
            ),
            (t("Folders done", "Готово папок"), complete.to_string()),
            (
                t("Waiting", "Ожидают"),
                if status == "stopped" {
                    0
                } else {
                    total - complete - running as usize
                }
                .to_string(),
            ),
            (
                t("Needs attention", "Требуют внимания"),
                num(&s["errors"]).to_string(),
            ),
        ]
    } else {
        [
            (
                if total > 0 {
                    t("Checks", "Проверки")
                } else if s["pid"].is_number() {
                    t("Output lines", "Строк вывода")
                } else {
                    t("Files checked", "Проверено файлов")
                },
                count.to_string(),
            ),
            (
                t("Started", "Старт"),
                if start == 0. {
                    "—".into()
                } else {
                    dashboard::clock(&s["start"])
                },
            ),
            (t("Elapsed", "Прошло"), elapsed),
            (t("Errors", "Ошибки"), num(&s["errors"]).to_string()),
        ]
    };
    for (i, (a, b)) in stats.iter().enumerate() {
        let left = [37, 275, 477, 679][i];
        text!(left, 558, left + 190, 15, MUTED, Body, a);
        text!(
            left,
            586,
            left + 190,
            18,
            if i == 3 && b != "0" { BAD } else { FG },
            Time,
            b
        );
    }
    text!(919, 86, 1098, 19, FG, Title, t("System", "Система"));
    text!(1098, 86, 1178, 14, MUTED, Right, t("60 s", "За 60 с"));
    for (j, key) in ["cpu", "ram"].iter().enumerate() {
        let top = 127 + 145 * j as i32;
        let vals = rows(&s[*key]);
        let ink = if j == 0 { accent() } else { 0xa8c9ef };
        let val = if j == 0 {
            vals.last()
                .and_then(Value::as_u64)
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "—".into())
        } else if num(&s["memory"][1]) > 0 {
            let gib = |i: usize| num(&s["memory"][i]) as f64 / 1073741824.;
            format!("{:.1} / {:.1} {}", gib(0), gib(1), t("GiB", "ГиБ"))
        } else {
            "—".into()
        };
        text!(
            919,
            top,
            1020,
            15,
            FG,
            Body,
            if j == 0 {
                t("Processor", "Процессор")
            } else {
                t("Memory", "Память")
            }
        );
        text!(
            1010,
            top,
            1178,
            if val.len() > 16 { 14 } else { 16 },
            ink,
            Number,
            &val
        );
        for yy in [top + 20, top + 56, top + 92] {
            rect!(919, yy, 1178, yy + 1, RULE);
        }
        for (k, v) in vals.iter().rev().take(60).enumerate() {
            let px = x(1178) - (k as i32 + 1) * (x(1178) - x(919)) / 60;
            let height = (y(72) * num(v).min(100) as i32 / 100).max(1);
            c.rect(px, y(top + 92) - height, (x(259) / 85).max(1), height, ink);
        }
        text!(919, top + 106, 1012, 13, MUTED, Time, t("−60 s", "−60 с"));
        text!(1038, top + 106, 1178, 13, MUTED, Right, t("Now", "Сейчас"));
    }
    rect!(919, 431, 1178, 432, RULE);
    text!(
        919,
        463,
        1178,
        19,
        FG,
        Title,
        t("Recent tasks", "Недавние задачи")
    );
    let recent = rows(&s["recent"]);
    if recent.is_empty() {
        text!(
            919,
            510,
            1178,
            15,
            MUTED,
            Body,
            t("No earlier tasks", "Нет предыдущих задач")
        );
    }
    for (i, a) in recent.iter().take(3).enumerate() {
        let cy = 510 + 44 * i as i32;
        let title = a["task"].as_str().unwrap_or("—");
        studio::scaled_icon(
            c,
            if title == "Project queue" { 27 } else { 29 },
            x(919),
            y(cy) - z(18) / 2,
            z(18),
            if a["status"] == "error" { BAD } else { MUTED },
            PANEL,
        );
        text!(
            946,
            cy,
            1121,
            15,
            FG,
            Body,
            if title == "Project queue" {
                t("Folder queue", "Очередь проверок")
            } else {
                title
            }
        );
        text!(
            1123,
            cy,
            1178,
            14,
            MUTED,
            Right,
            dashboard::clock(&a["start"]).get(..5).unwrap_or("—")
        );
    }
    let last = events.last().and_then(|v| v[2].as_str()).unwrap_or("");
    let line = if start == 0. && archive.is_none() {
        t(
            "Select the SideLab logo to open Home.",
            "Нажмите на логотип SideLab, чтобы открыть главную.",
        )
    } else if q && running {
        s["view"]["file"]
            .as_str()
            .or_else(|| s["view"]["names"][complete].as_str())
            .unwrap_or(last)
    } else if q {
        current
    } else {
        last
    };
    text!(25, 670, 913, 15, FG, Body, line);
    if interactive(s) {
        c.rounded(x(928), y(650), x(132), y(40), z(6), 0x2a2d32);
        text!(
            928,
            670,
            1060,
            15,
            FG,
            Center,
            if status == "paused" {
                t("Resume", "Продолжить")
            } else {
                t("Ⅱ   Pause", "Ⅱ   Пауза")
            }
        );
        text!(1066, 670, 1180, 15, BAD, Center, t("Cancel", "Отменить"));
    } else {
        if archive.is_none() && !active(s) {
            c.rounded(x(928), y(650), x(132), y(40), z(6), accent());
            text!(928, 670, 1060, 15, BG, Center, t("Run demo", "Демо"));
        }
        text!(
            if archive.is_some() { 924 } else { 1066 },
            670,
            1175,
            14,
            MUTED,
            Right,
            if archive.is_some() {
                t("Esc   Back to monitor", "Esc   Вернуться")
            } else {
                t("H   History", "H   История")
            }
        );
    }
}
#[test]
fn dense_nav() {
    let mut s = serde_json::json!({"status":"running","total":16,"results":[],"output":8,"interactive":true,"start":123.});
    assert_eq!(page(&s), 1);
    assert_eq!(hit(400, 85, &s, true), Some(33));
    assert_eq!(hit(1150, 30, &s, true), Some(39));
    assert_eq!(hit(990, 670, &s, false), Some(23));
    assert_eq!(hit(1120, 670, &s, false), Some(12));
    assert_eq!(hit(1120, 670, &s, true), Some(72));
    s["status"] = serde_json::json!("paused");
    assert_eq!(hit(990, 670, &s, false), Some(24));
    action(37, &s);
    assert_eq!(page(&s), 0);
    s["start"] = serde_json::json!(124.);
    assert_eq!(page(&s), 1);
    s["interactive"] = serde_json::json!(false);
    assert_eq!(hit(990, 670, &s, false), None);
    assert_eq!(hit(340, 22, &s, false), Some(72));
    assert_eq!(hit(340, 22, &s, true), None);
    assert_eq!(hit(200, 22, &s, true), Some(72));
    assert_eq!(hit(48, 22, &s, false), Some(25));
    assert_eq!(hit(585, 22, &s, false), Some(28));
    assert_eq!(hit(990, 670, &Value::Null, false), Some(68));
    assert_ne!(hit(990, 670, &Value::Null, true), Some(68));
}
