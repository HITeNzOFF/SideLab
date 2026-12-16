use super::*;

pub(super) fn full(w: i32, h: i32) -> bool {
    w >= 900 && h >= 500 && theme() != "Signal"
}
fn rail(w: i32, u: i32) -> i32 {
    (w * 22 / 100).clamp(16 * u, 23 * u)
}
#[cfg(windows)]
pub(super) fn hit(w: i32, h: i32, x: i32, y: i32, reading: bool) -> Option<usize> {
    let u = unit(w, h);
    if theme() == "Studio" {
        let side = rail(w, u);
        if !(u..side - u).contains(&x) {
            return None;
        }
        if reading && (5 * u..8 * u).contains(&y) {
            return Some(72);
        }
        if (8 * u..11 * u).contains(&y) {
            return if !reading {
                Some(72)
            } else if x < side / 3 {
                Some(37)
            } else if x > 2 * side / 3 {
                Some(39)
            } else {
                None
            };
        }
        return None;
    }
    if !(0..5 * u).contains(&y) {
        return None;
    }
    match x / u {
        12..=16 => Some(72),
        17..=18 if reading => Some(37),
        23..=24 if reading => Some(39),
        _ => None,
    }
}
pub(crate) fn unit(w: i32, h: i32) -> i32 {
    (w / 80).min(h / 45).clamp(13, 36)
}

fn resources(c: &mut impl Surface, s: &Value, x: i32, r: i32, y: i32, h: i32, u: i32) {
    let gib = |i: usize| s["memory"][i].as_f64().unwrap_or(0.) / 1073741824.;
    for (i, key, title) in [(0, "cpu", "CPU"), (1, "ram", "Memory")] {
        let y = y + i * h / 2;
        let samples = s[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let value = if i == 0 {
            samples
                .last()
                .and_then(Value::as_u64)
                .map(|p| format!("{p}%"))
                .unwrap_or("—".into())
        } else if gib(1) > 0. {
            format!("{:.1} / {:.1} GiB", gib(0), gib(1))
        } else {
            "—".into()
        };
        c.text(x, y + u, r, u - 1, MUTED, Body, title);
        c.text(x + 4 * u, y + u, r, u - 1, WHITE, Right, &value);
        let base = y + h / 2 - u / 2;
        c.rect(x, base, r - x, 1, RULE);
        for (n, v) in samples.iter().rev().take(60).enumerate() {
            let size = (v.as_u64().unwrap_or(0).min(100) as i32 * (h / 2 - 2 * u) / 100).max(2);
            c.rect(
                r - (n as i32 + 1) * (r - x) / 60,
                base - size,
                ((r - x) / 95).max(1),
                size,
                if i == 0 { accent() } else { MUTED },
            );
        }
    }
}
fn recent(c: &mut impl Surface, s: &Value, x: i32, r: i32, y: i32, step: i32, u: i32) {
    let list = s["recent"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if list.is_empty() {
        c.text(x, y, r, u - 1, MUTED, Body, "No earlier tasks")
    }
    for (i, task) in list.iter().take(4).enumerate() {
        let y = y + i as i32 * step;
        let (status, color, _) = state(task);
        c.text(
            x,
            y,
            x + u,
            u,
            color,
            Body,
            if status == "Completed" { "✓" } else { "!" },
        );
        c.text(
            x + 3 * u / 2,
            y,
            r - 3 * u,
            u - 1,
            WHITE,
            Body,
            task["task"].as_str().unwrap_or("—"),
        );
        let t = clock(&task["start"]);
        c.text(
            r - 3 * u,
            y,
            r,
            u - 2,
            MUTED,
            Right,
            t.get(..5).unwrap_or(""),
        );
    }
}

pub(super) fn draw(c: &mut impl Surface, w: i32, h: i32, s: &Value) {
    let u = unit(w, h);
    let scheme = theme();
    let studio = scheme == "Studio";
    let folio = scheme == "Folio";
    let trace = scheme == "Trace";
    let orbit = scheme == "Orbit";
    let quiet = scheme == "Quiet";
    let bg = match scheme {
        "Folio" => 0x181513,
        "Orbit" => 0x0f131a,
        "Trace" => 0x111411,
        _ => 0x101215,
    };
    c.rect(0, 0, w, h, bg);
    let (label, color, _) = state(s);
    let now = jobs::now();
    let running = s["status"] == "running";
    let start = s["start"].as_f64().unwrap_or(now);
    let end = if running {
        now
    } else {
        s["end"].as_f64().unwrap_or(start)
    };
    let time = duration(end - start);
    let host = s["system"].as_str().unwrap_or("Debian");
    let archive = s["archive"].as_str();
    let title = s["task"].as_str().unwrap_or("Waiting for a task");
    let rows = s["lines"].as_array().map(Vec::as_slice).unwrap_or_default();
    let total = s["total"].as_u64().unwrap_or(0);
    let n = s["output"].as_u64().unwrap_or(0);
    let ratio = if total > 0 {
        Some((n as f64 / total as f64).min(1.))
    } else if s["status"] == "ok" {
        Some(1.)
    } else {
        None
    };
    let pct = ratio.map(|p| format!("{:.0}%", 100. * p));
    let metric = if s["task"].is_null() {
        "No active task".into()
    } else if total > 0 {
        format!(
            "{n} / {total} {}",
            if s["results"].is_array() {
                "projects"
            } else {
                "checks"
            }
        )
    } else if s["pid"].is_number() {
        format!("{n} output lines")
    } else {
        format!("{n} files")
    };
    let [year, month, day, hour, min, sec] = date(now);
    let stamp = format!("{day:02}.{month:02}.{year}     {hour:02}:{min:02}:{sec:02}");
    let side = if studio { rail(w, u) } else { 0 };
    let m = if studio { 3 * u / 2 } else { 3 * u };
    let x = if studio { side + 5 * u / 2 } else { m };
    let r = w - 5 * u / 2;
    let a = accent();
    let live = s["local"] == true || archive.is_some();
    if studio {
        c.rect(0, 0, side, h, 0x191c20);
        c.rect(side - 1, 0, 1, h, RULE);
        let edge = side - m;
        let active = if archive.is_none() { 5 * u } else { 8 * u };
        c.rounded(u, active, side - 2 * u, 5 * u / 2, u / 3, 0x292d34);
        c.text(
            m,
            6 * u + u / 4,
            edge,
            u,
            if archive.is_none() { a } else { WHITE },
            Title,
            if archive.is_some() {
                "‹   Back to live"
            } else {
                "Current task"
            },
        );
        if let Some(page) = archive {
            let y = 9 * u + u / 4;
            c.text(m, y, side / 3, u + 4, a, Title, "‹");
            c.text(side / 3, y, edge - u, u, a, Body, page);
            c.text(edge - 2 * u, y, edge, u + 4, a, Right, "›");
        } else if live {
            c.text(m, 9 * u + u / 4, edge, u, WHITE, Body, "History");
            c.text(edge - 2 * u, 9 * u + u / 4, edge, u - 2, MUTED, Right, "H");
        }
        let split = h * 64 / 100;
        c.text(m, 12 * u, edge, u - 2, MUTED, Title, "RECENT TASKS");
        recent(
            c,
            s,
            m,
            edge,
            14 * u,
            ((split - 15 * u) / 4).min(5 * u / 2),
            u,
        );
        c.rect(m, split, edge - m, 1, RULE);
        c.text(m, split + 2 * u, edge, u, WHITE, Title, host);
        c.text(m, split + 2 * u, edge, u - 2, MUTED, Right, "Live");
        resources(c, s, m, edge, split + 3 * u, h - split - 4 * u, u);
    } else if live {
        let y = 5 * u / 2;
        c.text(
            12 * u,
            y,
            17 * u,
            u,
            a,
            Body,
            if archive.is_some() {
                "‹  Live"
            } else {
                "History"
            },
        );
        if let Some(page) = archive {
            c.text(17 * u, y, 19 * u, u + 3, a, Body, "‹");
            c.text(19 * u, y, 23 * u, u - 1, WHITE, Body, page);
            c.text(23 * u, y, 25 * u, u + 3, a, Body, "›");
        }
    }
    c.logo(m, 3 * u / 2, 2 * u);
    c.text(
        m + 5 * u / 2,
        5 * u / 2,
        m + 17 * u / 2,
        7 * u / 5,
        WHITE,
        Title,
        "SideLab",
    );
    let crumb = if archive.is_some() {
        format!("History    /    {}", clock(&s["start"]))
    } else {
        format!("{host}    /    Task monitor")
    };
    if studio {
        c.text(x, 5 * u / 2, r - 14 * u, u, MUTED, Body, &crumb)
    }
    c.text(r - 15 * u, 5 * u / 2, r, u - 1, MUTED, Right, &stamp);
    let detail = if let Some(code) = s["exit"].as_i64() {
        format!("Exit code {code}")
    } else if let Some(limits) = s["limits"].as_str() {
        limits.to_owned()
    } else if s["task"].is_string() {
        format!("{} errors", s["errors"].as_u64().unwrap_or(0))
    } else {
        host.into()
    };
    let foot = h - 2 * u;
    let hint = if archive.is_some() {
        "←  →   Browse      ·      Esc   Live"
    } else if live {
        "H   History      ·      Right-click for settings"
    } else {
        host
    };
    let track = |c: &mut dyn Surface, x: i32, r: i32, y: i32, tall: bool| {
        let parts = if tall {
            96
        } else if (1..=32).contains(&total) {
            total as i32
        } else {
            1
        };
        let height = if tall { 2 * u } else { (u / 3).max(3) };
        let gap = if parts == 1 {
            0
        } else {
            (u / 4).min((r - x) / parts / 3)
        };
        let width = r - x;
        #[cfg(windows)]
        let ratio = if studio && archive.is_none() {
            ratio.map(crate::studio::shown)
        } else {
            ratio
        };
        for i in 0..parts {
            let left = x + i * width / parts;
            let len = x + (i + 1) * width / parts - left - gap;
            c.rect(left, y, len, height, RULE);
            if let Some(p) = ratio {
                let fill = if !tall && !studio && parts > 1 {
                    if (i as u64) < n { len } else { 0 }
                } else {
                    ((width as f64 * p).round() as i32 + x - left).clamp(0, len)
                };
                if fill > 0 {
                    c.rect(left, y, fill, height, color)
                }
            }
        }
        if running && ratio.is_none() {
            let offset = ((now - start).max(0.) as i32 % 16 - 8).abs();
            c.rect(x + offset * width / 10, y, width / 5, height, color);
        }
    };
    if quiet {
        let mid = h / 2;
        c.text(x, mid - 9 * u, r, u + 3, color, Center, label);
        c.text(x, mid - 5 * u, r, 7 * u / 2, WHITE, Center, title);
        c.text(
            x,
            mid - u,
            r,
            u + 2,
            MUTED,
            Center,
            &format!("{metric}     /     {time}"),
        );
        track(c, w / 6, w * 5 / 6, mid + 2 * u, true);
        c.text(
            x,
            mid + 6 * u,
            r,
            3 * u / 2,
            a,
            Center,
            pct.as_deref().unwrap_or(&detail),
        );
        c.text(
            x,
            h - 8 * u,
            r,
            u + 2,
            WHITE,
            Center,
            rows.last().and_then(|v| v[2].as_str()).unwrap_or(""),
        );
        c.text(x, foot, r, u - 1, MUTED, Body, hint);
        c.text(w / 2, foot, r, u - 1, MUTED, Right, &detail);
        return;
    }
    let mut left = x;
    let mut top = 7 * u;
    if orbit {
        let rad = ((r - x) / 6).min((h - 15 * u) / 2);
        let (cx, cy) = (x + rad, (h - 5 * u) / 2);
        for i in 0i32..120 {
            let ang = std::f64::consts::TAU * i as f64 / 120.;
            let lit = ratio.map_or(
                running && (i - ((now - start) as i32 % 30) * 4).rem_euclid(120) < 16,
                |p| (i as f64) < 120. * p,
            );
            let len = if i % 10 == 0 { 2 * u } else { u };
            for j in (0..len).step_by(2) {
                let d = (rad - j) as f64;
                c.rect(
                    cx + (d * ang.sin()) as i32,
                    cy - (d * ang.cos()) as i32,
                    3,
                    3,
                    if lit { color } else { RULE },
                );
            }
        }
        c.text(
            cx - rad,
            cy - u,
            cx + rad,
            4 * u,
            WHITE,
            Center,
            pct.as_deref().unwrap_or(&time),
        );
        c.text(cx - rad, cy + 3 * u, cx + rad, u, MUTED, Center, &metric);
        left = cx + rad + 4 * u;
        top = h / 6;
    }
    if !studio {
        c.rect(x, 5 * u, r - x, 1, RULE)
    }
    let title_size = if folio { 3 * u } else { 2 * u + u / 4 };
    let title_end = if folio {
        r - 11 * u
    } else if orbit {
        r
    } else {
        r - 16 * u
    };
    c.text(
        left,
        top + u,
        title_end,
        title_size,
        WHITE,
        if folio { Editorial } else { Title },
        title,
    );
    if folio {
        c.text(
            title_end,
            top + u,
            r,
            3 * u,
            a,
            Right,
            pct.as_deref().unwrap_or(&time),
        );
    } else if !orbit {
        c.text(r - 16 * u, top + u, r - 7 * u, u, color, Right, label);
        c.text(r - 7 * u, top + u, r, u + u / 3, WHITE, Right, &time);
    }
    let y = top + 4 * u;
    if orbit || folio {
        c.text(
            left,
            y,
            r,
            u,
            color,
            Body,
            &format!("{label}    /    {metric}    /    {time}"),
        )
    } else {
        c.text(left, y, r - 6 * u, u, MUTED, Body, &metric);
        c.text(r - 6 * u, y, r, u, a, Right, pct.as_deref().unwrap_or(""));
    }
    if !orbit {
        track(c, left, r, y + 3 * u / 2, false)
    }
    let mut edge = r;
    let mut bottom = h - 4 * u;
    if folio {
        edge = x + (r - x) * 46 / 100;
        let mid = edge + (r - edge) / 2;
        for xx in [edge, mid] {
            c.rect(xx, y + 4 * u, 1, bottom - y - 5 * u, RULE)
        }
        c.text(
            edge + 2 * u,
            y + 4 * u,
            mid - u,
            u + u / 3,
            WHITE,
            Editorial,
            "History",
        );
        recent(c, s, edge + 2 * u, mid - u, y + 7 * u, 3 * u, u);
        c.text(
            mid + 2 * u,
            y + 4 * u,
            r,
            u + u / 3,
            WHITE,
            Editorial,
            "Resources",
        );
        resources(
            c,
            s,
            mid + 2 * u,
            r,
            y + 6 * u,
            (bottom - y - 6 * u).min(15 * u),
            u,
        );
        edge -= u;
    }
    if orbit {
        bottom = h - 10 * u;
        c.rect(x, bottom, r - x, 1, RULE);
        resources(c, s, x, x + (r - x) / 2, bottom + u, 8 * u, u);
    }
    let header = y + 4 * u;
    let time_end = left + 7 * u;
    let content = time_end + 2 * u;
    let chart = left + (edge - left) * 54 / 100;
    c.text(left, header, time_end, u - 2, MUTED, Title, "TIME");
    c.text(
        content,
        header,
        edge - 5 * u,
        u - 2,
        MUTED,
        Title,
        "ACTIVITY",
    );
    c.text(
        edge - 9 * u,
        header,
        edge,
        u - 2,
        MUTED,
        Right,
        if trace { "Timeline" } else { "Status" },
    );
    let base = header + 3 * u / 2;
    let space = bottom - base;
    let step = (space / 8).clamp(2 * u, 3 * u);
    let capacity = (space / step).max(1) as usize;
    let first = rows.len().saturating_sub(capacity);
    if rows.is_empty() {
        c.text(
            left,
            base + 2 * u,
            edge,
            u,
            MUTED,
            Body,
            if running {
                "Waiting for output…"
            } else {
                "No task events yet"
            },
        )
    }
    for (i, row) in rows.iter().enumerate().skip(first) {
        let y = base + (i - first) as i32 * step;
        let center = y + step / 2;
        let last = i + 1 == rows.len();
        let active = last && running && !matches!(row[1].as_str(), Some("ok" | "error"));
        let (symbol, ink, mut status) = match row[1].as_str() {
            Some("ok") => ("✓", MINT, "Done"),
            Some("error") => ("×", RED, "Error"),
            Some("progress") => ("›", a, "Active"),
            _ => ("·", MUTED, "Info"),
        };
        if last && (!running || active) {
            status = label
        }
        let ink = if last && (!running || active) {
            color
        } else {
            ink
        };
        if active {
            c.rect(left, y, edge - left, step, 0x252930);
            c.rect(left, y, 3, step, a);
        } else {
            c.rect(left, y, edge - left, 1, RULE)
        }
        c.text(
            left + u / 2,
            center,
            time_end,
            u - 1,
            MUTED,
            Time,
            &clock(&row[0]),
        );
        c.text(
            time_end,
            center,
            content,
            u + 2,
            ink,
            Body,
            if active { "›" } else { symbol },
        );
        c.text(
            content,
            center,
            if trace { chart - u } else { edge - 6 * u },
            u,
            if active { a } else { WHITE },
            Body,
            row[2].as_str().unwrap_or(""),
        );
        if trace {
            let pos = |n: f64| {
                chart
                    + (((n - start) / (end - start).max(0.001)).clamp(0., 1.)
                        * (edge - chart) as f64) as i32
            };
            let from = pos(rows
                .get(i.wrapping_sub(1))
                .and_then(|v| v[0].as_f64())
                .unwrap_or(start));
            let to = pos(row[0].as_f64().unwrap_or(end));
            c.rect(chart, center, edge - chart, 1, RULE);
            c.rect(
                from.min(edge - 3),
                center - u / 3,
                (to - from).max(3),
                2 * u / 3,
                ink,
            );
        } else {
            c.text(
                edge - 6 * u,
                center,
                edge - u / 2,
                u - 2,
                ink,
                Right,
                status,
            )
        }
    }
    c.text(
        if orbit { w / 2 + 2 * u } else { x },
        foot,
        r,
        u - 2,
        MUTED,
        Body,
        hint,
    );
    c.text(
        if orbit { w / 2 + 2 * u } else { w / 2 },
        if orbit { foot - 3 * u } else { foot },
        r,
        u - 1,
        MUTED,
        Right,
        &detail,
    );
}
