use crate::{Result, Value, json};
use base64::Engine;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        System::{Com::*, StationsAndDesktops::*, Threading::*},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING},
};

// One short-lived worker per request. Never switch the user's input desktop.
unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
    BOOL(1)
}
fn confirm(h: HWND, pid: u32) -> Result<()> {
    let mut list = Vec::<HWND>::new();
    let mut actual = 0;
    unsafe {
        EnumWindows(Some(collect), LPARAM(&mut list as *mut _ as isize))?;
        GetWindowThreadProcessId(h, Some(&mut actual));
        if !list.contains(&h)
            || actual != pid
            || !IsWindowVisible(h).as_bool()
            || IsIconic(h).as_bool()
        {
            return Err("Window changed".into());
        }
    }
    Ok(())
}
fn shot(h: HWND, pid: u32, crop: &Value) -> Result<Value> {
    let mut rect = RECT::default();
    let (w, height, rgb) = unsafe {
        GetWindowRect(h, &mut rect)?;
        let w = rect.right.checked_sub(rect.left).ok_or("Width")?;
        let height = rect.bottom.checked_sub(rect.top).ok_or("Height")?;
        if w <= 0 || height <= 0 || i64::from(w) * i64::from(height) > 36_000_000 {
            return Err("Invalid size".into());
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut ptr = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut ptr, None, 0)?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        if ptr.is_null() || old.is_invalid() || !PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool()
        {
            return Err("Unsupported capture".into());
        }
        GdiFlush().ok()?;
        let rgb = std::slice::from_raw_parts(ptr.cast::<u8>(), (w * height * 4) as usize)
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect::<Vec<_>>();
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        (w, height, rgb)
    };
    confirm(h, pid)?;
    let (w, height, rgb) = if crop.is_null() {
        (w, height, rgb)
    } else {
        let rect = crop
            .as_array()
            .ok_or("Crop")?
            .iter()
            .map(|n| n.as_u64().and_then(|v| i32::try_from(v).ok()))
            .collect::<Option<Vec<_>>>()
            .ok_or("Crop coordinates")?;
        let &[x, y, cw, ch] = rect.as_slice() else {
            return Err("Crop x y width height".into());
        };
        if cw == 0 || ch == 0 || x > w - cw || y > height - ch {
            return Err("Crop outside window".into());
        }
        let mut data = Vec::new();
        for row in y..y + ch {
            let i = ((row * w + x) * 3) as usize;
            data.extend_from_slice(&rgb[i..i + cw as usize * 3]);
        }
        (cw, ch, data)
    };
    let mut bytes = vec![];
    let mut encoder = png::Encoder::new(&mut bytes, w as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header()?.write_image_data(&rgb)?;
    if bytes.len() > 5_000_000 {
        return Err("Image too large".into());
    }
    Ok(
        json!({"content":[{"type":"image","mimeType":"image/png","data":base64::engine::general_purpose::STANDARD.encode(bytes)}]}),
    )
}
fn state(p: &Option<IUIAutomationTogglePattern>) -> Option<&'static str> {
    unsafe {
        Some(match p.as_ref()?.CurrentToggleState().ok()?.0 {
            0 => "Off",
            1 => "On",
            _ => "Indeterminate",
        })
    }
}
pub fn host(args: &[String]) -> Result<Value> {
    let pid = args.first().ok_or("Expected PID")?.parse::<u32>()?;
    let mut list = Vec::<HWND>::new();
    if args.len() == 1 {
        let mut rows = vec![];
        unsafe {
            EnumWindows(Some(collect), LPARAM(&mut list as *mut _ as isize))?;
            for h in list {
                let mut actual = 0;
                GetWindowThreadProcessId(h, Some(&mut actual));
                if actual != pid || !IsWindowVisible(h).as_bool() {
                    continue;
                }
                let mut title = [0u16; 512];
                let len = GetWindowTextW(h, &mut title) as usize;
                rows.push(json!({"ProcessId":pid,"Window":h.0 as usize,"Title":String::from_utf16_lossy(&title[..len])}));
            }
        }
        return Ok(json!(rows));
    }
    let h = HWND(args[1].parse::<usize>()? as *mut _);
    let mut q: Value = serde_json::from_reader(std::io::stdin().lock())?;
    if !q.is_object() {
        return Err("Expected window operation".into());
    }
    q["desktop"] = json!({"actions":true,"image":true});
    if q["action"] != "wait" {
        q["seconds"] = Value::Null;
    }
    operate(h, pid, &q)
}
pub fn created(pid: u32) -> Result<u64> {
    unsafe {
        let proc = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )?;
        let mut created = FILETIME::default();
        let times = GetProcessTimes(
            proc,
            &mut created,
            &mut FILETIME::default(),
            &mut FILETIME::default(),
            &mut FILETIME::default(),
        );
        let running = WaitForSingleObject(proc, 0) == WAIT_TIMEOUT;
        CloseHandle(proc)?;
        times?;
        if !running {
            return Err("Process exited".into());
        }
        let start = (created.dwHighDateTime as u64) << 32 | created.dwLowDateTime as u64;
        Ok(start)
    }
}
// A Studio HWND check on the input desktop cannot see the private desktop.
pub fn present(d: &Value) -> Result<bool> {
    let name = d["Desktop"].as_str().ok_or("Desktop")?;
    let hwnd = HWND(d["Window"].as_u64().ok_or("Window")? as *mut _);
    let mut list = Vec::<HWND>::new();
    unsafe {
        let desk = OpenDesktopW(&HSTRING::from(name), DESKTOP_CONTROL_FLAGS(0), false, 0xC3)?;
        let result = EnumDesktopWindows(
            Some(desk),
            Some(collect),
            LPARAM(&mut list as *mut _ as isize),
        );
        CloseDesktop(desk)?;
        result?;
    }
    Ok(list.contains(&hwnd))
}
pub fn worker(q: &Value) -> Result<Value> {
    let d = &q["desktop"];
    let desktop = d["Desktop"].as_str().ok_or("Desktop")?;
    if !regex::Regex::new(r"^CodexLab_[0-9a-f]{32}$")?.is_match(desktop) {
        return Err("Invalid desktop".into());
    }
    let pid = u32::try_from(d["ProcessId"].as_u64().ok_or("PID")?)?;
    let h = HWND(d["Window"].as_u64().ok_or("Window")? as *mut _);

    unsafe {
        let desk = OpenDesktopW(
            &HSTRING::from(desktop),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            0xC3,
        )?;
        SetThreadDesktop(desk)?;
        let start = created(pid)?;
        if Some(start) != d["started"].as_u64() {
            return Err("Session expired".into());
        }
    }
    if q["action"] == "list" {
        return host(&[pid.to_string()]);
    }
    if q["action"] == "windows" {
        confirm(h, pid)?;
        return host(&[pid.to_string()]);
    }
    operate(h, pid, q)
}
fn expectation(q: &Value) -> Result<&str> {
    match q.get("expect") {
        None => Ok("visible"),
        Some(v) => match v.as_str() {
            Some(t @ ("visible" | "gone" | "enabled" | "disabled" | "On" | "Off")) => Ok(t),
            _ => Err("Unknown wait condition".into()),
        },
    }
}
fn satisfied(row: Option<&Value>, expect: &str) -> bool {
    match expect {
        "gone" => row.is_none(),
        "visible" => row.is_some(),
        "enabled" | "disabled" => row.is_some_and(|r| r["Enabled"] == (expect == "enabled")),
        _ => row.is_some_and(|r| r["State"] == expect),
    }
}
fn operate(h: HWND, pid: u32, q: &Value) -> Result<Value> {
    let action = q["action"].as_str().ok_or("Action")?;
    let d = &q["desktop"];
    unsafe {
        confirm(h, pid)?;
        if action == "shot" && d["image"] == true {
            if let Some(duration) = q["seconds"].as_u64() {
                use std::io::Write;
                let start = std::time::Instant::now();
                while start.elapsed().as_secs() < duration.min(300) {
                    confirm(h, pid)?;
                    let image = shot(h, pid, &q["crop"])?;
                    let mut out = std::io::stdout().lock();
                    writeln!(
                        out,
                        "{}",
                        image["content"][0]["data"]
                            .as_str()
                            .ok_or("Missing frame")?
                    )?;
                    out.flush()?;
                    std::thread::sleep(std::time::Duration::from_secs(
                        q["delay"].as_u64().unwrap_or(1).clamp(1, 5),
                    ));
                }
                return Ok(Value::Null);
            }
            return shot(h, pid, &q["crop"]);
        }
        if action == "wait" {
            let name = q["name"].as_str().ok_or("Name")?;
            if name.is_empty() || name.len() > 512 {
                return Err("Name".into());
            }
            let expect = expectation(q)?;
            let seconds = q["seconds"].as_u64().unwrap_or(10);
            if !(1..=600).contains(&seconds) {
                return Err("Timeout".into());
            }
            let start = std::time::Instant::now();
            loop {
                let r = operate(h, pid, &json!({"action":"tree","exact":name}))?;
                let rows = r["controls"].as_array().ok_or("Controls")?;
                if rows.len() > 1 || r["more"] != false {
                    return Err("Ambiguous".into());
                }
                if satisfied(rows.first(), expect) {
                    return Ok(json!({"found":true}));
                }
                if start.elapsed().as_secs() >= seconds {
                    return Ok(json!({"found":false}));
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
        }
        if action != "tree" && d["actions"] != true {
            return Err("Read only".into());
        }
        if action == "batch" {
            return batch(h, pid, q);
        }
        if action == "close" && d["Desktop"].is_string() {
            let mut title = [0u16; 512];
            let n = GetWindowTextW(h, &mut title) as usize;
            if n == 0 || n >= 511 || q["title"] != String::from_utf16_lossy(&title[..n]) {
                return Err("Title changed".into());
            }
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0))?;
            return Ok(json!({"requested":true}));
        }
        static COM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*COM.get_or_init(|| CoInitializeEx(None, COINIT_MULTITHREADED).is_ok()) {
            return Err("COM unavailable".into());
        }
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = ui.ElementFromHandle(h)?;
        let nodes = root.FindAll(TreeScope_Descendants, &ui.CreateTrueCondition()?)?;
        let filter = q["filter"].as_str().unwrap_or("").to_lowercase();
        let mut skip = q["offset"].as_u64().unwrap_or(0);
        let mut rows = vec![];
        let mut remaining = q["bytes"].as_u64().unwrap_or(u64::MAX);
        for i in 0..nodes.Length()? {
            let e = nodes.GetElement(i)?;
            if e.CurrentProcessId()? as u32 != pid || e.CurrentIsPassword()?.as_bool() {
                continue;
            }
            let name = e.CurrentName()?.to_string();
            let handle = e.CurrentNativeWindowHandle()?;
            let id = format!("{}:{}", handle.0 as usize, e.CurrentAutomationId()?);
            if action == "tree" {
                if let Some(exact) = q["exact"].as_str() {
                    if name != exact || e.CurrentIsOffscreen()?.as_bool() {
                        continue;
                    }
                } else if !name.to_lowercase().contains(&filter) {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                if rows.len() as u64 == q["limit"].as_u64().unwrap_or(20).clamp(1, 20) {
                    return Ok(json!({"controls":rows,"more":true}));
                }
            } else if handle.is_invalid()
                || q["control"] != id
                || q["name"] != name
                || name.is_empty()
            {
                continue;
            }
            let class = e.CurrentClassName()?.to_string();
            let toggle = e
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .ok();
            let value = e
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .ok();
            let edit = e.CurrentControlType()? == UIA_EditControlTypeId
                && value
                    .as_ref()
                    .is_some_and(|p| p.CurrentIsReadOnly().is_ok_and(|r| !r.as_bool()));
            let enabled = e.CurrentIsEnabled()?.as_bool();
            let child = !handle.is_invalid() && IsChild(h, handle).as_bool();
            let button = child
                && (matches!(
                    class.as_str(),
                    "Button" | "TButton" | "TBitBtn" | "TCheckBox" | "TRadioButton"
                ) || class.starts_with("WindowsForms")
                    && class.to_ascii_uppercase().contains(".BUTTON."));
            let style = if button {
                GetWindowLongW(handle, GWL_STYLE)
            } else {
                0
            };
            let native_push = style != 0 && (style & 15) <= 1 && toggle.is_none();
            let push = native_push
                || (button
                    && toggle.is_none()
                    && e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                        .is_ok());
            let selectable = d["Desktop"].is_string()
                && child
                && e.CurrentControlType()? == UIA_ListControlTypeId
                && !name.is_empty()
                && e.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId)
                    .is_ok_and(|p| p.CurrentCanSelectMultiple().is_ok_and(|v| !v.as_bool()));
            let before = state(&toggle);
            if action == "tree" {
                let mut row = json!({"Control":id,"Name":name,"Type":class,"Offscreen":e.CurrentIsOffscreen()?.as_bool(),"Enabled":enabled,"State":before,"Editable":edit&&child,"Invoke":push,"NativePush":native_push,"Toggle":button&&toggle.is_some()});
                if selectable {
                    row["Select"] = json!(true);
                }
                if e.CurrentControlType()? == UIA_ListItemControlTypeId
                    && let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                    && p.CurrentIsSelected().is_ok_and(|v| v.as_bool())
                {
                    row["Selected"] = json!(true)
                }
                if remaining != u64::MAX {
                    let size = row.to_string().len() as u64 + 1;
                    if size > remaining {
                        if rows.is_empty() {
                            return Err("Increase page budget".into());
                        }
                        return Ok(json!({"controls":rows,"more":true}));
                    }
                    remaining -= size;
                }
                rows.push(row);
                continue;
            }
            confirm(h, pid)?;
            let mut actual = 0;
            GetWindowThreadProcessId(handle, Some(&mut actual));
            if !enabled
                || !child
                || actual != pid
                || e.CurrentIsOffscreen()?.as_bool()
                || e.CurrentIsPassword()?.as_bool()
                || e.CurrentName()?.to_string() != name
                || !ui
                    .CompareElements(&e, &ui.ElementFromHandle(handle)?)?
                    .as_bool()
            {
                return Err("Control changed".into());
            }
            let focus = GetForegroundWindow();
            if action == "select" && selectable {
                let target = q["value"].as_str().ok_or("Item name")?;
                if target.is_empty() || target.len() > 512 || target.chars().any(char::is_control) {
                    return Err("Invalid item".into());
                }
                let list =
                    e.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId)?;
                if list.CurrentCanSelectMultiple()?.as_bool() {
                    return Err("Expected single selection".into());
                }
                let items = e.FindAll(TreeScope_Children, &ui.CreateTrueCondition()?)?;
                let mut hit = None;
                for i in 0..items.Length()? {
                    let item = items.GetElement(i)?;
                    if item.CurrentProcessId()? as u32 == pid
                        && !item.CurrentIsPassword()?.as_bool()
                        && item.CurrentControlType()? == UIA_ListItemControlTypeId
                        && item.CurrentName()? == target
                    {
                        if hit.is_some() {
                            return Err("Ambiguous item".into());
                        }
                        hit = Some(item);
                    }
                }
                let item = hit.ok_or("Missing item")?;
                let choice = item.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                )?;
                confirm(h, pid)?;
                if item.CurrentIsOffscreen()?.as_bool()
                    || !item.CurrentIsEnabled()?.as_bool()
                    || item.CurrentName()? != target
                    || !ui
                        .CompareElements(&choice.CurrentSelectionContainer()?, &e)?
                        .as_bool()
                    || focus != GetForegroundWindow()
                {
                    return Err("Item changed".into());
                }
                if !choice.CurrentIsSelected()?.as_bool() {
                    crate::session::check(d)?;
                    choice.Select()?
                }
                confirm(h, pid)?;
                let verified = choice.CurrentIsSelected()?.as_bool()
                    && item.CurrentName()? == target
                    && ui
                        .CompareElements(&choice.CurrentSelectionContainer()?, &e)?
                        .as_bool();
                return Ok(
                    json!({"Verified":verified,"FocusChanged":focus!=GetForegroundWindow()}),
                );
            }
            if action == "set" && edit {
                let s = q["value"].as_str().ok_or("Missing value")?;
                if s.is_empty() || s.len() > 1024 || s.chars().any(char::is_control) {
                    return Err("Invalid value".into());
                }
                let field = value.unwrap();
                crate::session::check(d)?;
                field.SetValue(&windows::core::BSTR::from(s))?;
                confirm(h, pid)?;
                return Ok(
                    json!({"Verified":field.CurrentValue()?.to_string()==s,"FocusChanged":focus!=GetForegroundWindow()}),
                );
            }
            if !((action == "invoke" && push) || (action == "toggle" && button && before.is_some()))
            {
                return Err("Unsupported action".into());
            }
            crate::session::check(d)?;
            if SendMessageTimeoutW(
                handle,
                0xf5,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                1500,
                None,
            )
            .0 == 0
            {
                return Err("Unconfirmed".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
            let after = state(&toggle);
            return Ok(
                json!({"Dispatched":true,"Action":action,"FocusChanged":focus!=GetForegroundWindow(),"WindowOpen":confirm(h,pid).is_ok(),"Before":before,"After":after,"ToggleVerified":before.is_some()&&after.is_some()&&before!=after}),
            );
        }
        if action == "tree" {
            return Ok(json!({"controls":rows,"more":false}));
        }
        Err("No matching control".into())
    }
}
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    let mut n = 0;
    for ch in s.chars() {
        if ch == '\\' {
            n += 1;
            continue;
        }
        if ch == '"' {
            n = n * 2 + 1
        }
        out.push_str(&"\\".repeat(n));
        n = 0;
        out.push(ch);
    }
    out.push_str(&"\\".repeat(2 * n));
    out.push('"');
    out
}
pub fn start(args: &[String]) -> Result<Value> {
    use windows::core::{PCWSTR, PWSTR};
    let file = std::path::Path::new(&args[0]);
    crate::scan::local(file)?;
    if !file.is_file()
        || !file
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
    {
        return Err("Expected local executable".into());
    }
    let name = format!("CodexLab_{:032x}", unsafe { CoCreateGuid()? }.to_u128());
    let mut desktop = name.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut cmd = args
        .iter()
        .map(|s| quoted(s))
        .collect::<Vec<_>>()
        .join(" ")
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    if cmd.len() > 32767 {
        return Err("Command too long".into());
    }
    unsafe {
        let desk = CreateDesktopW(
            PCWSTR(desktop.as_ptr()),
            PCWSTR::null(),
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0xc3,
            None,
        )?;
        let si = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        CreateProcessW(
            &HSTRING::from(&args[0]),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            &HSTRING::from(file.parent().unwrap().as_os_str()),
            &si,
            &mut pi,
        )?;
        CloseHandle(pi.hThread)?;
        let mut created = FILETIME::default();
        GetProcessTimes(
            pi.hProcess,
            &mut created,
            &mut FILETIME::default(),
            &mut FILETIME::default(),
            &mut FILETIME::default(),
        )?;
        let start = (created.dwHighDateTime as u64) << 32 | created.dwLowDateTime as u64;
        for attempt in 0..200 {
            if WaitForSingleObject(pi.hProcess, 50) != WAIT_TIMEOUT {
                return Err("App exited or redirected".into());
            }
            let mut list = Vec::<HWND>::new();
            let _ = EnumDesktopWindows(
                Some(desk),
                Some(collect),
                LPARAM(&mut list as *mut _ as isize),
            );
            let mut windows = vec![];
            for h in list {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid == pi.dwProcessId && IsWindowVisible(h).as_bool() {
                    let mut title = [0u16; 512];
                    let len = GetWindowTextW(h, &mut title) as usize;
                    windows.push(json!({"Window":h.0 as usize,"Title":String::from_utf16_lossy(&title[..len])}));
                }
            }
            // Wait briefly for a named window when helpers appear before the main UI.
            windows.sort_by_key(|w| w["Title"] == "");
            if !windows.is_empty() && (attempt >= 39 || windows[0]["Title"] != "") {
                CloseHandle(pi.hProcess)?;
                CloseDesktop(desk)?;
                return Ok(
                    json!({"Desktop":name,"ProcessId":pi.dwProcessId,"started":start,"windows":windows}),
                );
            }
        }
        Err(format!(
            "No visible window confirmed for PID {}. Inspect before retrying.",
            pi.dwProcessId
        )
        .into())
    }
}
fn batch(h: HWND, pid: u32, q: &Value) -> Result<Value> {
    let steps = q["steps"].as_array().ok_or("Steps")?;
    if !(1..=12).contains(&steps.len()) {
        return Err("Expected 1..12 steps".into());
    }
    for s in steps {
        let valid = |k: &str| {
            s[k].as_str()
                .is_some_and(|x| !x.is_empty() && x.len() <= 512)
        };
        if !valid("name")
            || !match s["action"].as_str() {
                Some("wait") => expectation(s).is_ok(),
                Some("set" | "select") => {
                    (s["action"] != "select" || q["desktop"]["Desktop"].is_string())
                        && valid("control")
                        && valid("value")
                        && !s["value"].as_str().unwrap().chars().any(char::is_control)
                }
                Some("invoke") => valid("control") && valid("expect"),
                Some("toggle") => {
                    valid("control") && matches!(s["expect"].as_str(), Some("On" | "Off"))
                }
                _ => false,
            }
        {
            return Err("Bad step".into());
        }
    }
    let focus = unsafe { GetForegroundWindow() };
    let check = || -> Result<()> {
        confirm(h, pid)?;
        if focus != unsafe { GetForegroundWindow() } {
            return Err("Focus changed".into());
        }
        Ok(())
    };
    let find = |name: &Value, id: Option<&Value>| -> Result<Option<Value>> {
        check()?;
        let r = operate(h, pid, &json!({"action":"tree","exact":name}))?;
        let mut hits = r["controls"].as_array().ok_or("Tree")?.iter().filter(|x| {
            x["Name"] == *name && x["Offscreen"] == false && id.is_none_or(|v| x["Control"] == *v)
        });
        let hit = hits.next().cloned();
        if hits.next().is_some() || r["more"] != false {
            return Err("Ambiguous result".into());
        }
        Ok(hit)
    };
    for s in steps {
        let mut name = &s["name"];
        if s["action"] != "wait" {
            let item = find(name, Some(&s["control"]))?.ok_or("Control missing")?;
            if item["Control"] != s["control"] || item["Enabled"] != true {
                return Err("Control changed".into());
            }
            if matches!(s["action"].as_str(), Some("set" | "select")) {
                check()?;
                let r = operate(
                    h,
                    pid,
                    &json!({"action":s["action"],"name":name,"control":s["control"],"value":s["value"],"desktop":q["desktop"]}),
                )?;
                check()?;
                if r["Verified"] != true || r["FocusChanged"] != false {
                    return Err("Change unconfirmed".into());
                }
                continue;
            }
            let toggle = s["action"] == "toggle";
            if toggle {
                if item["Toggle"] != true {
                    return Err("Not a toggle".into());
                }
                if item["State"] == s["expect"] {
                    continue;
                }
            } else if find(&s["expect"], None)?.is_some() {
                return Err("Result already present".into());
            }
            check()?;
            let r = operate(
                h,
                pid,
                &json!({"action":s["action"],"control":s["control"],"name":name,"desktop":q["desktop"]}),
            )?;
            check()?;
            if r["Dispatched"] != true || r["FocusChanged"] != false || r["WindowOpen"] != true {
                return Err("Inspect before retry".into());
            }
            if toggle {
                if r["ToggleVerified"] != true || r["After"] != s["expect"] {
                    return Err("Toggle unconfirmed".into());
                }
                continue;
            }
            name = &s["expect"];
        }
        let start = std::time::Instant::now();
        let expect = if s["action"] == "wait" {
            expectation(s)?
        } else {
            "visible"
        };
        while !satisfied(find(name, None)?.as_ref(), expect) {
            if start.elapsed().as_secs() >= 10 {
                return Err("Timeout. Inspect before retry".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(300))
        }
    }
    check()?;
    Ok(json!({"verified":steps.len()}))
}
