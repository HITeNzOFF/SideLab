# <img src="assets/sidelab.svg" width="36" alt=""> SideLab

**Follow a Windows task while you keep working.** See progress, elapsed time and the result on a second screen or in a small window. Give your AI assistant access to project checks only when you choose.

## [Download SideLab for Windows x64](https://github.com/HITeNzOFF/SideLab/releases/latest/download/SideLab-Setup.exe)

[Portable ZIP](https://github.com/HITeNzOFF/SideLab/releases/download/v0.8.0/SideLab-0.8.0-windows-x64.zip) · [Release notes and checksums](https://github.com/HITeNzOFF/SideLab/releases/latest) · [CLI reference](RUST.md) · [MCP guide](bridge/README.md)

### Try it in three steps

1. **Run SideLab-Setup.exe** and choose English or Russian. It installs for your Windows account and adds a Start menu shortcut. The installer is unsigned. If Windows shows an unknown publisher, verify the release and checksum before proceeding.
2. **Open SideLab** from Start. Leave **Auto** selected for a second monitor or a compact window on one display.
3. **Select Run demo.** Watch 24 local checks finish in 15 seconds. No terminal, administrator account, virtual machine or AI subscription is needed for the demo.

![Studio in Titanium during a local self-test, with task history and system-wide CPU and memory usage](assets/studio.png)

## What's new in 0.8.0

- **Run a queue locally.** Choose up to 16 folders and select **Check folders**. Pause, resume or cancel the queue. Press **H** in the monitor to review results. For an assistant, `check_projects` checks several aliases in one request and `brief` keeps replies short.
- **Follow a private window.** Choose **Live view** for a configured window with image permission. Use `auto --live` for a temporary preview. With separate action permission, an assistant can select an item in a supported list and verify the selection. It can also wait for a button to become enabled or a message to disappear.
- **Connect Gemini CLI.** Choose Gemini CLI on the start screen or use the [manual setup](#manual-assistant-setup). Existing connections keep their permissions.
- **Control resource use.** Set optional CPU and memory limits for new Windows command trees. Task monitors close after five idle minutes by default. A monitor opened manually stays open. If a task is marked interrupted, inspect the result before retrying.

## Choose a theme and logo color

Open **Settings**, choose **Theme** and **Logo color** independently, then select **Save**. **Studio** with **Titanium** is the default. Choose **Window** or **Second display** to see a full layout. Below 900 × 500 pixels of usable space, the monitor switches to a compact layout.

| Theme | What you see |
| --- | --- |
| Studio | Task log with recent tasks and resource graphs in a sidebar |
| Signal | A wide progress bar above a two-column report |
| Orbit | Circular progress indicator |
| Folio | Serif headings and warm tones |
| Trace | A timeline of events |
| Quiet | A focused view of the current task |

Choose Titanium, Glacier, Jade, Volt, Ember, Copper, Iris or Signal for the in-app logo and accents. The executable icon stays Titanium. SideLab loads Onest and JetBrains Mono privately on Windows.

![Settings with independent theme and logo color controls, display mode, timers and resource limits](assets/settings.png)

**Using the ZIP?** Extract the whole folder to a writable location and open **SideLabUI.exe**. Keep the two executables together. The tray menu can reopen the main window after you close it.

## Connect an assistant (optional)

1. Select a client and choose a project folder. Use **+ Add folder** to share up to 16 folders.
2. Select **Test MCP** to check the local server and the project list. This works before connecting.
3. Select **Connect** and review the folders and settings file. Reload the client, then ask it to **“Use SideLab to check `project` and summarize any failures.”** This last step confirms the client can reach SideLab.

![SideLab start screen with display options, demo and optional assistant setup](assets/welcome.png)

| Client | Setup |
| --- | --- |
| Codex desktop and CLI | Connect using the Codex configuration folder |
| Claude Desktop, Cursor, VS Code, Gemini CLI | Connect using the default settings folder and plain JSON |
| Claude Code | Copy the registration command, review it and run it in PowerShell |
| Other MCP clients with stdio | Copy the server configuration and adapt it to the client |

Open your client once to create its settings folder. If **Connect** stays disabled, use **Copy config**. Finding a folder does not confirm that the client has loaded the server. SideLab backs up existing settings in the same folder. It leaves custom entries and connections from other copies alone.

Use the folder menu to replace or remove a folder, then select **Save folders**. Aliases follow the list order (`project`, `project2`, …), so review them after removing a folder. **Disconnect** removes the entire managed connection. Reload your client after changes. For custom paths, comments in JSON, logs and window permissions, see the [MCP guide](bridge/README.md).

## What can I do next?

- **Watch a real command.** Run a build or test suite through [watch](#follow-a-real-build). The monitor keeps timestamps, line counts and the exit result. Raw output stays out of the dashboard.
- **Check a folder.** Validate supported files and compare results with the previous run. A project check does not run your code.
- **Use a separate desktop.** Launch a supported Windows tool on a private desktop or set up an [optional Debian guest](outputs/lab/guest.md). Some programs reuse an existing window or open dialogs on your main desktop.

## Common questions

**Do I need a second display?** No. Choose Compact or Window. Headless keeps reports without opening a monitor.

**Do I need an AI account?** No. The monitor, demo and command-line tools work independently. An assistant may send tool results to its model provider.

**Where are my settings?** The installer uses `%LOCALAPPDATA%\Programs\SideLab`. Settings, history and project definitions live in the adjacent `work` folder. Portable installations use their own folder. Each copy has its own monitor. If the Start menu name is taken, look for **SideLab (installed)**.

**How do I update or remove SideLab?** Select **Check updates** to contact GitHub. Close the home window, viewer, tray and active SideLab MCP sessions before running the new installer or uninstalling from Windows Settings → Apps. Uninstall keeps `work`, client entries and backups. To disconnect, use **Disconnect** before uninstalling or remove the `sidelab` entry in your client. Protect backups like the original settings.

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

Open **Settings** from the tray. Click a setting or use the arrow keys, then select **Save**. Right-click a viewer for quick adjustments. Press Esc in the viewer to close it.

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

The Windows integration suite starts its GUI fixture on a private desktop. The fixture is marked ignored for direct runs because the isolation test launches it separately.

Build the guest from the same checkout on Linux x64 with `cargo build --release --locked --manifest-path guest/Cargo.toml`. For cross-compilation from Windows, install the `x86_64-unknown-linux-musl` Rust target, set `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER` to `rust-lld` and add `--target x86_64-unknown-linux-musl`. Run `sidelab-guest selftest` and `sidelab-guest desktop-check` in the guest.
