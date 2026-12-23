<h1 align="center"><a name="sidelab"></a><img src="assets/readme/cover.svg" width="100%" alt="SideLab — One window for your agent. Your desktop stays yours."></h1>

<p align="center">
  Give an AI assistant access to one Windows application on a private desktop.<br>
  Keep using your mouse and keyboard while SideLab tracks builds and checks project files.
</p>

<p align="center">
  <a href="https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-Setup.exe"><img src="assets/readme/setup.svg" width="204" alt="Download the Windows x64 installer"></a>&nbsp;
  <a href="https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-1.1.0-windows-x64.zip"><img src="assets/readme/portable.svg" width="154" alt="Download the portable Windows x64 ZIP"></a>&nbsp;
  <a href="https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-Studio.mp4"><img src="assets/readme/demo.svg" width="157" alt="Watch the 32-second demo"></a>
</p>

<p align="center">
  <a href="https://github.com/HITeNzOFF/SideLab/releases/tag/v1.1.0">v1.1.0 release notes</a> &nbsp;·&nbsp;
  <a href="https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SHA256SUMS">Checksums</a> &nbsp;·&nbsp;
  <a href="RUST.md">CLI reference</a> &nbsp;·&nbsp;
  <a href="bridge/README.md">MCP guide</a> &nbsp;·&nbsp;
  <a href="LICENSE">Apache 2.0</a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#studio">Studio</a> ·
  <a href="#share-a-window">Window sharing</a> ·
  <a href="#connect-an-assistant">AI clients</a> ·
  <a href="#command-line-guide">Commands</a> ·
  <a href="#privacy-and-troubleshooting">Troubleshooting</a>
</p>

![01 · First run](assets/readme/start.svg)

## Quick start

**Run a local demo in 15 seconds.** All you need is a Windows x64 PC. The demo works without an AI account, a terminal, administrator rights or a virtual machine.

1. **Install SideLab.** The [Windows x64 installer](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-Setup.exe) is unsigned. Compare its SHA-256 hash with [SHA256SUMS](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SHA256SUMS) before running it. Choose English or Russian and open SideLab from Start.
2. **Leave the display on Auto.** The Studio monitor opens on your second display or in a regular window on a single screen.
3. **Select Run demo** in the lower-right corner. Follow 24 checks in the monitor. When the run finishes, open **History** to see the result.

**Prefer a portable copy?** Extract the entire [ZIP](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-1.1.0-windows-x64.zip) to a writable folder and open `SideLabUI.exe`. Keep both executables together. The tray menu can reopen Studio.

<details>
<summary><strong>Watch the walkthrough</strong> · 13 seconds at 2.5× speed</summary>

[![SideLab 1.1.0 runs 24 local checks, then pauses and resumes a queue of eight folders](assets/demo.gif)](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-Studio.mp4)

[Watch at normal speed (MP4, 32 seconds)](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-Studio.mp4). The walkthrough uses local checks without a live assistant.

</details>

<details>
<summary><strong>What's new in 1.1</strong> · Studio opens directly in the task monitor</summary>

- Start the built-in demo, browse History or open Folders, Connect, Sessions and Settings from the monitor.
- Follow up to 16 folders with individual start times, file counts and results. Pause, resume or cancel a queue started from Studio.
- On one display, Auto opens a regular window when you launch SideLab and a compact viewer for background jobs. Your saved display mode, theme and logo color still apply.

</details>

![02 · Workspace](assets/readme/studio.svg)

<a name="studio-in-100"></a>

## Studio

**Monitor** is the default Studio screen. Follow the active task, elapsed time and recent events alongside live CPU and memory graphs. Select the **SideLab** logo or press <kbd>Home</kbd> for diagnostics, language and update controls.

![Studio monitoring the built-in Windows self-test](assets/studio.png)

| Open | What you can do |
| --- | --- |
| **Monitor** | Watch the event log alongside system-wide CPU and memory usage. |
| **History** | Review the six latest archived tasks. Press <kbd>H</kbd> in the monitor to browse saved reports. |
| **Folders** | Check up to 16 local folders in order. Pause, resume or cancel between files. |
| **Sessions** | Launch an app on a private desktop and [share one window](#share-a-window). |
| **Connect** | Choose a client, select project folders and [test the MCP connection](#connect-an-assistant). |
| **Settings** | Choose a display, customize the appearance or set resource limits for new commands. |

<details>
<summary><strong>See the first launch and Home controls</strong></summary>

![Studio before the first task, with Run demo in the lower-right corner](assets/welcome.png)

![Home during a local self-test, with diagnostics and language controls](assets/home.png)

</details>

**Folder queue** · Choose **Folders → Add folder → Check folders**. Each row shows the folder's start time, file count, elapsed time and status. Use <kbd>Page Up</kbd> and <kbd>Page Down</kbd> to browse longer lists. Pause, resume and cancel are available for queues started from Studio.

![A paused queue with four folders complete and three waiting](assets/folder-queue.png)

### One display or two

Open **Settings → Display & idle**, choose a mode and select **Save**. Right-click a viewer for quick adjustments. Press <kbd>Esc</kbd> to close it. A job can finish with the viewer closed.

| Mode | Where the monitor opens |
| --- | --- |
| **Auto** | Full screen on a second display. On one display, manual launches open a regular window and background jobs open a compact viewer. |
| **Second display** | Full screen on a second display, a regular window if unavailable |
| **Window** | A resizable window on the primary display |
| **Compact** | A small window near the lower-right corner |
| **Headless** | No viewer. Reports and history stay available through the CLI. |

Compact and Headless modes open Home when you launch the app. A saved alternative theme also keeps Home as the entry point. Task-launched monitors close after five idle minutes by default. A monitor opened manually stays open. Change the capture interval from 1 to 5 seconds to reduce preview frequency, then reopen the viewer. Under **Performance**, CPU and memory limits apply to new Windows command trees.

### Choose a theme and logo color

**Studio** and **Titanium** are the defaults. Open **Settings → Appearance** to change either one. Full layouts need at least 900 × 500 pixels of usable space. Smaller viewers switch to a compact layout.

<details>
<summary><strong>Preview six themes and eight accent colors</strong></summary>

![Appearance settings with six layout previews and eight logo colors](assets/settings.png)

| Theme | Monitor layout |
| --- | --- |
| Studio | Task monitor with top navigation, folder progress and resource graphs |
| Signal | Wide progress bar above a two-column report |
| Orbit | Circular progress indicator |
| Folio | Serif headings and warm tones |
| Trace | Timeline of events |
| Quiet | Focused view of the current task |

Choose Titanium, Glacier, Jade, Volt, Ember, Copper, Iris or Signal for the in-app logo and accents. The executable icon stays Titanium. Transitions respect the Windows animation setting.

</details>

![03 · Assistants](assets/readme/mcp.svg)

## Share a window

Use **Sessions** for an application and **Connect** for project folders. Each has its own permissions and disconnect control. You can use either independently.

1. In **Sessions → Launch app**, select a trusted Windows GUI executable. Confirm the path.
2. Select its window and choose **Preview**. You can inspect the window locally before sharing anything.
3. Choose your client and select **Share window**. Start with **Actions** and **Images** off.
4. Review the registration change, reload your client's tools and try this request.

> List the controls in the shared window. Which buttons are disabled? Leave everything unchanged.

<p align="center"><img src="assets/sessions.png" alt="A private Settings window selected for Codex before sharing, with Actions and Images off"></p>

| Permission | What the assistant can do |
| --- | --- |
| **Share window** | Read supported controls and wait for a change. |
| **Actions** | Invoke a button, toggle a setting, enter a value or select an item in a supported control. |
| **Images** | Request a screenshot or a crop of the shared window. |

**Revoke access** or close Studio to end temporary sharing. An action already in progress may finish. The app can keep running. Use **Close window** to request a normal close and check for save dialogs.

**A private desktop shares your Windows account, files and network access.** Studio manages one application process at a time. Some single-instance apps redirect to an existing window on the main desktop. All local connections using the same registration can use an active grant. [Read the access limits](bridge/README.md#temporary-window-access).

<a name="connect-an-assistant-optional"></a>

## Connect an assistant

SideLab provides a local Model Context Protocol (MCP) server over standard input and output. A compatible client can use the configured tools without a desktop-control extension.

1. Open your client once so it creates its settings folder. In **Connect**, select the client and a project. Use **Add folder** for more projects, up to 16.
2. Select **Test MCP** to start a temporary server and check the folder list locally.
3. Select **Connect**, review the changes and reload the client. Verify the connection from the client with a request like this one.

> Use SideLab to check `project`. Summarize failed and skipped checks separately. Leave the files unchanged.

| Client | Setup |
| --- | --- |
| Codex desktop and CLI | Use the Codex configuration folder. |
| Claude Desktop, Cursor, VS Code, Gemini CLI | Use the default settings folder and standard JSON. |
| Claude Code | Choose **Copy command**, review the command and run it in PowerShell. |
| Other stdio MCP clients | Choose **Copy config** and adapt the registration to your client. |

<details>
<summary><strong>See Connect and manage existing folders</strong></summary>

![Connect with Codex selected, a project folder picker and MCP controls](assets/connect.png)

If **Connect** stays disabled, use **Copy config**. SideLab backs up existing settings beside the original file. It leaves custom entries and registrations from other copies alone. Close other settings editors before changing a connection.

Use the folder menu to replace or remove a folder, then select **Save folders**. Aliases follow list order (`project`, `project2`, …). Check them again after removing a folder. **Disconnect** removes the managed project connection. Disconnect temporary window access separately in **Sessions**. Reload the client after changes.

</details>

<a name="manual-assistant-setup"></a>

<details>
<summary><strong>Manual assistant setup and available MCP tools</strong></summary>

Keep the configuration outside the project. Run these Command Prompt examples from the SideLab installation folder. Replace the sample paths and choose the client you use.

```bat
SideLab.exe init targets.json C:\Projects\Example C:\Logs\build.log
SideLab.exe connect targets.json codex
```

Replace `codex` with `claude`, `vscode` or `gemini` as needed. The CLI prints a TOML or JSON fragment. Merge it into the client's settings and reload the client. The CLI leaves existing settings untouched.

| Tool | Required access |
| --- | --- |
| `list_targets`, `check_project`, `summarize_log` | Configured project or log aliases |
| `check_projects` | At least two project aliases |
| `window_controls`, `window_wait` | A shared private desktop window |
| `window_action`, `window_batch` | Actions enabled |
| `window_image` | Images enabled |

MCP has no general command runner. For Codex CLI workflows, copy [outputs/lab](outputs/lab) into your skills directory as `lab` and check the executable path in [SKILL.md](outputs/lab/SKILL.md). The skill and MCP server work independently.

[Read the MCP guide](bridge/README.md) for client paths, permissions, logs and manual registration.

</details>

![04 · Command line](assets/readme/cli.svg)

## Command-line guide

Examples use **Command Prompt**. Start in the installation directory or use the full path to `SideLab.exe`. Run one monitored job at a time per installation.

### Follow a real build

Open **Monitor** in Studio. In a Rust project with Cargo on `PATH`, run the following commands. Adjust the installation path for a portable copy.

```bat
cd /d C:\Projects\Example
set "LAB=%LOCALAPPDATA%\Programs\SideLab\SideLab.exe"
"%LAB%" watch "Unit tests" cargo test
echo Exit code %ERRORLEVEL%
"%LAB%" report --brief
```

SideLab counts combined stdout and stderr lines and returns the child process's exit code. The monitor records timestamps, counts and the result. For a full transcript, configure the build tool to write a log.

<details>
<summary><strong>Read logs and saved reports</strong></summary>

```bat
SideLab.exe log C:\Logs\build.log
SideLab.exe history --brief
```

Log summaries count matches for common English and Russian error and warning patterns. Check the original log to confirm the cause. The latest report is in `work/current.json`. SideLab keeps up to 20 past reports in `work/history`.

In the Windows monitor, press <kbd>H</kbd> for history, use the arrow keys to browse and press <kbd>Esc</kbd> to return. The resource graphs show live, system-wide CPU and memory readings even when viewing an older task.

</details>

### Validate project files

```bat
SideLab.exe check C:\Projects\Example\config Files
```

The **Files** profile parses JSON and XML without running the project. The first run establishes a baseline. Repeat after an edit and compare `changes` with `cached`. Add `--brief` for a compact summary.

A zero exit code means the selected checks passed. For a nonzero result, inspect `status`, `issues` and `skip`. An empty selection reports the reason and the number of unsupported files. Windows rejects linked paths by default. See the [CLI reference](RUST.md) for a one-time trusted junction mapping.

<a name="automatic-routing"></a>

### Choose where the work runs

Use `plan` to preview a target before launching it. Replace `plan` with `auto` to execute. The preview reads local metadata without launching the selected program or connecting to a VM.

```bat
SideLab.exe plan C:\Projects\Example
SideLab.exe plan C:\Tools\Example.exe
SideLab.exe plan guest:/usr/bin/uptime
```

| Target | Where it runs |
| --- | --- |
| Directory or text log | Local validation or log summary |
| Windows console executable | Local process under `watch` |
| Windows GUI executable | New instance on a private Windows desktop |
| An already running application | Its existing desktop, using an [explicit process and window](outputs/lab/windows.md) |
| Explicit `guest:` target | An optional Debian virtual machine |

Windows executables are routed by their PE subsystem. Console programs can open GUI children. SideLab never copies an application into the VM or retries a failed private launch on the visible desktop automatically.

<a name="optional-debian-workspace"></a>

<details>
<summary><strong>Optional Debian workspace</strong> · Hyper-V and SSH</summary>

The [Debian x64 archive](https://github.com/HITeNzOFF/SideLab/releases/download/v1.1.0/SideLab-1.1.0-debian-x64.zip) provides a Rust guest executable and shell helpers for an existing VM. Bring your own VM image and SSH keys. Follow the [guest guide](outputs/lab/guest.md) for SSH host verification, X11 prerequisites and installation.

```bat
SideLab.exe guest probe
SideLab.exe guest demo 10
SideLab.exe guest report
```

Choose **Debian tasks** for a report or **Debian desktop** for the graphical session. Starting a stopped VM may trigger Windows elevation. SideLab requests a saved state after inactivity only when its own guard started the VM. The default timeout is five minutes. Keep `guest wait JOB` running for longer detached jobs. Wine and third-party apps are separate installations.

</details>

![05 · Maintenance](assets/readme/care.svg)

<a name="common-questions"></a>

## Privacy and troubleshooting

During a Studio queue, the local monitor can display folder names and the current filename. SideLab stores them temporarily in `work/queue-view.json` and removes the file when the queue ends or an interrupted queue is recovered. Saved queue reports use project aliases.

Keep credentials out of task titles, arguments and shared windows. An MCP client may send results to its model provider. Leave `details` disabled unless you intend to share filenames and log samples.

| Symptom | First check |
| --- | --- |
| The monitor is missing | Run `SideLab.exe mode`, choose a visible mode and reopen the viewer from the tray. |
| A scan returns `empty` | Check the directory and file extensions. Hidden, linked and common build directories are excluded. |
| A control is missing or times out | Refresh the [window tree](outputs/lab/windows.md) and check what the application exposes. |
| A run says `interrupted` | Check the original process before retrying. It may still be running. |
| The guest cannot connect | Verify the VM identity, SSH host key and network reachability. Keep host-key verification enabled. |

**[Report a bug](https://github.com/HITeNzOFF/SideLab/issues/new?template=bug.md)** with steps, expected behavior and the actual result. Review **Diagnostics** or run `SideLab.exe doctor` for the version, display count, settings status and limits. Leave personal paths, raw logs and client settings out of public reports.

## Upgrade and build

<details>
<summary><strong>Update or remove SideLab</strong></summary>

**Check updates** contacts GitHub. Back up `work` and your MCP settings, then close Studio, the tray, the monitor and any active SideLab MCP sessions. Run the new installer or replace both portable executables. Update a Debian guest separately.

The default location is `%LOCALAPPDATA%\Programs\SideLab`. Each copy has its own `work` folder for settings, history and project definitions. Display preferences live in `work/display.json`. If the Start menu name was taken, look for **SideLab (installed)**. For installations predating 0.3.0, replace script-based shortcuts with `SideLabUI.exe tray` and `SideLabUI.exe settings`.

To remove the app, disconnect managed clients first, then use **Windows Settings → Apps**. Removal preserves `work`, client entries and backups. For manual connections, remove `sidelab` and, if present, `sidelab_window` from client settings. Protect backups like the originals.

</details>

<details>
<summary><strong>Build and test on Windows x64</strong> · Rust, MSVC and the Windows SDK</summary>

Use stable Rust with the MSVC toolchain and the Windows SDK. The Windows application runs without Python or PowerShell.

```bat
cargo test --release --locked
cargo build --release --locked
```

The integration suite runs its GUI fixture on a private desktop. A separate recovery test interrupts a disposable monitor and verifies that the next report preserves progress without replaying the command.

To build the installer, put NSIS 3 on `PATH` and run the following commands. For the test alone, you can also set `MAKENSIS` to the compiler executable.

```bat
makensis /INPUTCHARSET UTF8 installer.nsi
cargo test --release --locked --test installer -- --ignored
```

The installer test uses a temporary folder, local shortcuts and a separate per-user registry key. It checks installation, locked executables, upgrades, removal and settings retention.

</details>

<details>
<summary><strong>Build the optional Debian guest</strong></summary>

On Linux x64, build from the same checkout.

```sh
cargo build --release --locked --manifest-path guest/Cargo.toml
```

To cross-compile from Windows, install the `x86_64-unknown-linux-musl` Rust target, set `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER` to `rust-lld` and add `--target x86_64-unknown-linux-musl`. Run `sidelab-guest selftest` and `sidelab-guest desktop-check` in the guest.

</details>

## License

Copyright 2026 HITeNzOFF. SideLab is released under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and [third-party notices](THIRD-PARTY-NOTICES.txt).

[Phosphor icons](assets/Phosphor-MIT.txt) use the MIT license. Onest and JetBrains Mono use the SIL Open Font License 1.1. Their licenses ship with the Windows application.

[![Back to the top of SideLab](assets/readme/end.svg)](#sidelab)
