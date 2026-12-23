![SideLab 1.0.0 for Windows — private desktops and local task monitoring](assets/banner.png)

# SideLab

SideLab lets you follow builds, check project files and share **one application window** with an AI assistant. Launch a supported Windows app on a private desktop so the assistant can use its controls while you keep using your mouse and keyboard.

**[Download for Windows x64](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SideLab-Setup.exe)** · [Portable ZIP](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SideLab-1.0.0-windows-x64.zip) · [Watch the demo (MP4, 32 s)](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SideLab-Studio.mp4) · [Release notes and checksums](https://github.com/HITeNzOFF/SideLab/releases/tag/v1.0.0)

[Quick start](#quick-start) · [Share a window](#share-a-window) · [Studio](#studio-in-100) · [Assistant setup](#connect-an-assistant-optional) · [CLI reference](RUST.md) · [MCP guide](bridge/README.md) · [Troubleshooting](#privacy-and-troubleshooting) · [Apache 2.0](#license)

## What's new in 1.0

- **Safer upgrades.** Setup and removal check both executables and the uninstaller before replacing or removing files. If one is locked, close SideLab and its MCP sessions, then retry. Existing language and display preferences survive upgrades.
- **Trustworthy diagnostics.** A leftover grant file no longer counts as a shared window. Studio checks the lifetime of the selected application before advertising its tools.
- **Recovery and automation.** If the monitor exits unexpectedly, the next report marks the run as interrupted and keeps its last recorded progress. Check the original process before retrying. Run `SideLab.exe --version` to identify a build or `SideLab.exe --help` for the command list.

The screenshots and walkthrough show Studio 0.9.1. Version 1.0 retains that layout and the Titanium logo.

## Quick start

1. **Install.** Run `SideLab-Setup.exe`, choose English or Russian and open SideLab from Start. The installer is unsigned. Compare its SHA-256 hash with [SHA256SUMS](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SHA256SUMS) before running it.
2. **Choose a display.** Leave **Auto** selected for a second screen or a compact monitor on a single display. Choose **Window** for a resizable view.
3. **Select Run demo on Home.** Follow 24 local checks in 15 seconds. No terminal, administrator rights, VM or AI account required.

**Portable setup.** Extract the whole ZIP to a writable folder and open `SideLabUI.exe`. Keep both executables together. The tray menu can reopen the main window.

<details>
<summary>Preview the demo · 13 seconds at 2.5× speed</summary>

[![A local test runs from start to finish, followed by History, Connect, Sessions and Settings](assets/demo.gif)](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SideLab-Studio.mp4)

The [full recording](https://github.com/HITeNzOFF/SideLab/releases/download/v1.0.0/SideLab-Studio.mp4) runs at normal speed. It shows the built-in checks and interface, without a live AI session.

</details>

## Share a window

Use **Sessions** to let an MCP assistant inspect one Windows application while you keep using your mouse and keyboard. Window access is independent of the project folders you share through **Connect**.

1. Choose **Sessions → Launch app** and select a trusted Windows GUI executable. Check its path before confirming.
2. Select the window and choose **Preview** to see what the assistant will work with. Local preview works without granting screenshot access.
3. Choose a client and select **Share window**. Start with **Actions** and **Images** off. The assistant can read controls and wait for changes. Enable either permission only when the task needs it.
4. Review the settings change, then reload your client's tools. Try asking *“List the controls in the shared window and tell me which buttons are disabled.”*
5. Select **Revoke access** or close Studio to end temporary sharing. The application can keep running. Use **Close window** to request a normal close.

![Studio sharing the SideLab Settings window with Actions and Images disabled](assets/sessions.png)

Studio manages one application process at a time. It runs under your Windows account and retains your file and network access. Single-instance applications can redirect to a window on your main desktop. All local connections using the same registration can access an active grant. [Review permissions and limitations](bridge/README.md#temporary-window-access).

## Studio in 1.0.0

Home shows the latest task, elapsed time and the three most recent events. When the total is known, the progress bar follows completed steps. For commands with no fixed total, follow the output count and elapsed time. SideLab disables **Run demo** while a task is active.

![SideLab Home with the Studio sidebar, task progress and recent events](assets/home.png)

| Open | What you can do |
| --- | --- |
| **Monitor** | Follow a task on a second screen or in a window. See the event log and system-wide CPU and memory usage. |
| **History** | Review the six latest archived tasks. Press **H** in the monitor to browse saved reports. |
| **Folders** | Check up to 16 local folders in order. Pause, resume or cancel the queue without connecting an assistant. |
| **Sessions** | Launch an app, preview a window and control temporary access. |
| **Connect** | Choose an MCP client, review shared folders and test the connection. |
| **Settings** | Preview themes, select a logo color, choose a display and set limits for new commands. |

<details>
<summary>First launch and full task monitor</summary>

![The empty Home screen offers a demo or a local folder check](assets/welcome.png)

![Studio monitor showing task activity, recent tasks and Windows resource usage](assets/studio.png)

</details>

## Choose a theme and logo color

Open **Settings → Appearance**, pick a theme and logo color independently, then select **Save**. **Studio** and **Titanium** are the defaults. Short transitions on progress bars, navigation and buttons respect the Windows animation setting.

![Appearance with six theme previews and eight logo colors](assets/settings.png)

Choose **Window** or **Second display** to see a full layout. Below 900 × 500 pixels of usable space, the monitor switches to a compact layout.

| Theme | What you see |
| --- | --- |
| Studio | Task log with recent tasks and resource graphs in a sidebar |
| Signal | A wide progress bar above a two-column report |
| Orbit | Circular progress indicator |
| Folio | Serif headings and warm tones |
| Trace | A timeline of events |
| Quiet | A focused view of the current task |

Choose Titanium, Glacier, Jade, Volt, Ember, Copper, Iris or Signal for the in-app logo and accents. The executable icon stays Titanium. Studio uses [Phosphor icons](assets/Phosphor-MIT.txt) for navigation and common actions. SideLab loads Onest and JetBrains Mono privately on Windows.

Under **Display & idle**, set the display mode, preview interval and idle timers. Task monitors close after five idle minutes by default. A monitor opened manually stays open. Under **Performance**, optional CPU and memory limits apply to new Windows command trees.

## Connect an assistant (optional)

1. Open **Connect**, select a client and choose a project folder. Use **Add folder** to share up to 16 folders.
2. Select **Test MCP** to check the local server and the project list. This works before connecting.
3. Select **Connect** and review the folders and settings file. Reload the client, then ask it to **“Use SideLab to check `project` and summarize any failures.”** This last step confirms the client can reach SideLab.

![Connect with Codex selected, a project folder picker and MCP controls](assets/connect.png)

| Client | Setup |
| --- | --- |
| Codex desktop and CLI | Connect using the Codex configuration folder |
| Claude Desktop, Cursor, VS Code, Gemini CLI | Connect using the default settings folder and plain JSON |
| Claude Code | Copy the registration command, review it and run it in PowerShell |
| Other MCP clients with stdio | Copy the server configuration and adapt it to the client |

Open your client once to create its settings folder. If **Connect** stays disabled, use **Copy config**. Finding a folder does not confirm that the client has loaded the server. SideLab backs up existing settings in the same folder. It leaves custom entries and connections from other copies alone.

Use the folder menu to replace or remove a folder, then select **Save folders**. Aliases follow the list order (`project`, `project2`, …), so review them after removing a folder. **Disconnect** in **Connect** removes the managed project connection. Use **Sessions** to disconnect window access separately. Reload your client after changes. For custom paths, comments in JSON, logs and window permissions, see the [MCP guide](bridge/README.md).

## What can I do next?

- **Watch a real command.** Run a build or test suite through [watch](#follow-a-real-build). The monitor keeps timestamps, line counts and the exit result. Raw output stays out of the dashboard.
- **Check a folder.** Open **Folders**, choose your project and select **Check folders**. Validate supported files and compare results with the previous run. A project check does not run your code.
- **Use a separate desktop.** Launch a supported Windows tool on a private desktop or set up an [optional Debian guest](outputs/lab/guest.md). Some programs reuse an existing window or open dialogs on your main desktop.

## Common questions

**Do I need a second display?** No. Choose Compact or Window. Headless keeps reports without opening a monitor.

**Do I need an AI account?** No. The monitor, demo and command-line tools work independently. An assistant may send tool results to its model provider.

**How do I report a problem?** Select **Diagnostics** or run `SideLab.exe doctor` to review the version, display count, settings status and resource limits. The report excludes paths, window titles and task contents. Copy it if useful. Include the action, expected result and what happened. Leave out personal paths, logs and client settings.

**Where are my settings?** The installer uses `%LOCALAPPDATA%\Programs\SideLab`. Settings, history and project definitions live in the adjacent `work` folder. Portable installations use their own folder. Each copy has its own monitor. If the Start menu name is taken, look for **SideLab (installed)**.

**How do I update or remove SideLab?** Select **Check updates** to contact GitHub. Close the home window, viewer, tray and active SideLab MCP sessions before running the new installer or uninstalling from Windows Settings → Apps. Uninstall keeps `work`, client entries and backups. To disconnect, use **Disconnect** before uninstalling or remove the `sidelab` and optional `sidelab_window` entries in your client. Protect backups like the original settings.

## Command-line guide

Examples below run in Command Prompt from the installation directory. The remaining sections are optional.

### Automatic routing


Preview an approved target with `plan`. Replace `plan` with `auto` to execute it. The preview reads local metadata without launching the target or connecting to a VM.

```bat
SideLab.exe plan C:\Projects\Example
SideLab.exe auto C:\Logs\build.log
SideLab.exe plan C:\Tools\Example.exe
SideLab.exe plan guest:/usr/bin/uptime
```

Directories use compact validation. Text logs use local summaries. Windows executables are routed by their PE subsystem. Console programs run locally under `watch`. GUI programs start on a private desktop. An explicit `guest:` path selects Debian. SideLab never copies an application or retries it on the visible desktop automatically.

Only run trusted software. Console tools can spawn GUI children, and single-instance programs can redirect to an existing process. Use a separate guest for stronger isolation.

## Choose where the work runs

| Task | Where it runs | What to expect |
| --- | --- | --- |
| Track a build or test suite | Local Windows process | Watch line counts and the exit code while you work. |
| Validate files or summarize a log | Local filesystem | Get a short report for the directory or log you selected. |
| Inspect a new Windows application | Private Windows desktop | Open a separate instance and address its controls without switching the visible desktop. |
| Inspect an application already running | Current Windows desktop | Select an exact process and window. The application can still raise dialogs or change focus. |
| Click, type or drag in a separate session | Optional Debian VM | Input stays inside the guest. View its desktop or just its task report. |

A private Windows desktop shares your account and filesystem. Run only trusted software there. Use the VM when you need a separate operating system. An application already running on Windows stays on Windows.

## Follow a real build

Run `watch` from the directory where you normally run the command. This example assumes a Rust project, Cargo on PATH and SideLab installed in the folder above.

```bat
cd /d C:\Projects\Example
"%LOCALAPPDATA%\Programs\SideLab\SideLab.exe" watch "Unit tests" cargo test
echo Exit code %ERRORLEVEL%
"%LOCALAPPDATA%\Programs\SideLab\SideLab.exe" history
```

SideLab captures stdout and stderr, counts output lines and returns the child process's exit code. The task log keeps timestamps, output counts and the exit result. Command output stays private. Configure your build tool to write a log if you need the full output later. The built-in demo groups 24 checks by operation and shows a percentage. Commands with an unknown duration show activity and elapsed time instead.

On wide displays, the monitor shows four recent tasks and the last 60 CPU and memory samples from the system running the task. These are system-wide readings. Compact mode prioritizes the current task and its latest events.

```bat
"%LOCALAPPDATA%\Programs\SideLab\SideLab.exe" log C:\Logs\build.log
```

Log summaries count lines matching error and warning patterns, including common diagnostics in English and Russian. Review the underlying log before deciding what failed. The latest report is in `work/current.json`. SideLab keeps up to 20 recent reports in `work/history`. Use one monitored job at a time per installation.

## One display or two

Open **Settings → Display & idle**. Click a setting or use the left and right arrow keys, then select **Save**. Right-click a viewer for quick adjustments. Press Esc in the viewer to close it.

| Display mode | Behavior |
| --- | --- |
| **Auto** | Fills a secondary display when available. Otherwise opens a compact window. |
| **Second display** | Uses a secondary display, with a regular window as fallback. |
| **Window** | Opens a resizable window on the primary display. |
| **Compact** | Places a smaller window near the lower-right corner of the primary display. |
| **Headless** | Suppresses the viewer. CLI reports and history remain available. |

The frame interval ranges from 1 to 5 seconds. A longer interval reduces capture frequency. Reopen the viewer to apply a new interval. Settings are saved in `work/display.json`. The VM idle timeout ranges from 1 to 120 minutes and defaults to 5 minutes.

## Manual assistant setup

SideLab provides a local MCP server over standard input and output. A client with stdio MCP support can call the configured tools without a desktop-control extension. Start with a single project and an optional log. Use absolute local paths and keep the configuration outside your repository.

```bat
SideLab.exe init targets.json C:\Projects\Example C:\Logs\build.log
SideLab.exe connect targets.json codex
SideLab.exe connect targets.json claude
SideLab.exe connect targets.json vscode
SideLab.exe connect targets.json gemini
```

Run the `connect` command for your client. It prints a TOML fragment for Codex or a JSON fragment for Claude, VS Code or Gemini CLI. Merge the fragment into the client's MCP configuration and reload the client. Existing client settings are left untouched. See the [MCP guide](bridge/README.md) for aliases and permissions.

Try asking your assistant:

> List the SideLab targets. Check the project alias and summarize the log alias. Report failed and skipped checks separately. Leave the files unchanged.

| Tool | Availability |
| --- | --- |
| `list_targets`, `check_project`, `summarize_log` | Available by default for configured aliases |
| `check_projects` | Available with two or more project aliases |
| `window_controls`, `window_wait` | Requires an explicitly shared private desktop window |
| `window_action`, `window_batch` | Requires permission to invoke, toggle, set or select a control |
| `window_image` | Requires separate permission to share pixels |

MCP does not expose a general command runner. For Codex users who also want local CLI workflows, copy [outputs/lab](outputs/lab) into your skills directory as `lab` and check the executable path in [SKILL.md](outputs/lab/SKILL.md). The skill and MCP server work independently.

## Validate project files

Before a build, check the JSON and XML files in a configuration directory. Run the same command after an edit to see which files changed.

```bat
SideLab.exe check C:\Projects\Example\config Files
```

Add `--brief` for a compact summary. An empty result includes a reason and a count of unsupported files. Windows rejects linked paths by default. See [local junction checks](RUST.md) to allow one verified mapping for a single scan.

The first run establishes a baseline. Later runs reuse successful checks for unchanged files. Look at `changes` to see how many files changed and `cached` to see how many checks SideLab reused.

A zero exit code means the selected checks passed. For any other result, inspect `status`, `issues` and `skip`. If the selection is empty, check the directory and file extensions. Run your application's tests to verify that it accepts the configuration.

## Optional Debian workspace

The **Debian x64** archive contains a Rust guest executable and small shell helpers for an existing Hyper-V VM. Follow the [guest guide](outputs/lab/guest.md) for the VM name, SSH host verification, X11 prerequisites and installation paths. The archive excludes the VM image, keys, Wine and third-party applications.

```bat
SideLab.exe guest probe
SideLab.exe guest demo 10
SideLab.exe guest report
```

Choose **Debian tasks** for a report or **Debian desktop** for the graphical session. Starting a stopped VM may trigger Windows elevation. SideLab requests a saved state after inactivity when its own guard started the VM. For detached jobs, keep `guest wait JOB` running until the job finishes. Wine support depends on the application and its dependencies.

## Privacy and troubleshooting

- **Keep credentials out of task titles, arguments and shared windows.** MCP clients may forward results to their model provider. Leave `details` disabled unless you intend to share filenames and log samples.
- **No viewer appears.** Check `SideLab.exe mode` and select a visible mode. Open the appropriate viewer from the tray. A job can finish with the viewer closed.
- **A scan returns empty.** Select a directory containing supported files. Hidden, linked and common build directories are excluded.
- **A control is missing or an action times out.** Refresh the [window tree](outputs/lab/windows.md) and verify the application's state before retrying. Some applications expose limited accessibility information.
- **A guest connection fails.** Verify the VM identity, SSH host key and network reachability. Keep host-key verification enabled.

## Upgrade and build

Back up `work` and your MCP configuration. Close the tray and viewer before replacing both Windows executables. Update the optional guest separately. For installations predating 0.3.0, replace script-based shortcuts with `SideLabUI.exe tray` and `SideLabUI.exe settings`. The Rust release requires neither PowerShell nor Python. To build the optional installer, run makensis /INPUTCHARSET UTF8 installer.nsi with NSIS 3 after building the release binaries.

Build on Windows x64 with stable Rust, the MSVC toolchain and the Windows SDK.

```text
cargo test --release --locked
cargo build --release --locked
```

The Windows integration suite starts its GUI fixture on a private desktop. The isolation test launches the GUI fixture separately. The recovery test interrupts a disposable monitor and checks that progress survives without replaying the command.

With NSIS 3 on `PATH` or `MAKENSIS` set to the compiler executable, run `cargo test --release --locked --test installer -- --ignored`. This builds a silent test installer with a temporary installation directory, local shortcuts and a separate per-user registry key. It checks installation, locked executables, upgrades, removal and settings retention.

Build the guest from the same checkout on Linux x64 with `cargo build --release --locked --manifest-path guest/Cargo.toml`. For cross-compilation from Windows, install the `x86_64-unknown-linux-musl` Rust target, set `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER` to `rust-lld` and add `--target x86_64-unknown-linux-musl`. Run `sidelab-guest selftest` and `sidelab-guest desktop-check` in the guest.

## License

Copyright 2026 HITeNzOFF. SideLab is licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) for attribution and [third-party notices](THIRD-PARTY-NOTICES.txt) for dependency licenses.

Phosphor icons use the [MIT license](assets/Phosphor-MIT.txt). Onest and JetBrains Mono use the SIL Open Font License 1.1. Their license files ship with the Windows application.
