# SideLab

**Rust preview** · [Build and test the Windows and Debian executables](RUST.md). The native tray, viewer, task monitor, Hyper-V controller and MCP server are available alongside the compatibility scripts. The older release below predates these changes.

**Ask your coding assistant what broke without pasting the whole build log.**

SideLab checks selected projects and summarizes logs on your Windows PC. Connect a local MCP client or use PowerShell directly. The optional dashboard follows long tasks. Local checks work with one screen and no VM.

[Download 0.2.0-rc1](https://github.com/HITeNzOFF/SideLab/releases/tag/v0.2.0-rc1) · [Connect an assistant](bridge/README.md) · [Window automation](outputs/lab/windows.md) · [Dashboard](outputs/lab/panel.md)

## Try it with an assistant

> Check main for invalid XML and JSON. How many files changed since the last scan? Summarize the build log without including log lines.

The default MCP server exposes three tools. It lists configured aliases, checks a project, and summarizes a log. The default response contains counts. To include filenames, diagnostics and log samples, enable details for a trusted configuration. Your assistant can send returned data to its model provider.

| Client | Integration | Verification |
| --- | --- | --- |
| Claude Code | Local stdio server | Connection health check passed |
| Codex CLI | Local stdio server or existing /lab skill | CLI registration verified |
| VS Code | Generated servers JSON | Configuration tested, client unverified |
| Other stdio MCP clients | Generated mcpServers JSON | Verify your client's configuration format |

The MCP SDK test calls all three tools end to end. You can also [share one separate Windows window](bridge/README.md#share-one-window) with a client. Reading controls, allowing actions and sending images have different permissions. Shell commands and VM control remain local PowerShell operations.

## PowerShell capabilities

| Task | Tool | Result |
| --- | --- | --- |
| Run a build or test suite | Watch-Lab | Output summary and exit status, with full output on request |
| Review a running job | Log-Lab | Warning and error counts, sample lines, and optional process monitoring |
| Inspect a Windows application | Host-Lab, UI-Lab | Window details, control state, and changes between inspections |
| Preview a window | View-Lab | A live view of one selected window in your preferred display mode |
| Validate project files | Check-Lab | Format checks, a list of changes, and cached results |
| Run a Linux task | Invoke-Lab | Command output from a configured Debian VM |

## Quick start

Local tasks require Windows and PowerShell 7.4 or later. File validation and the self-test also require Python 3.11 or later. Local builds and log analysis work without Hyper-V or a second monitor.

1. Download **SideLab-0.2.0-rc1.zip** from [GitHub Releases](https://github.com/HITeNzOFF/SideLab/releases/tag/v0.2.0-rc1).
2. Extract the SideLab folder to the Windows home directory.
3. Run the following commands in PowerShell 7.

~~~powershell
Set-Location "$HOME/SideLab/outputs"
./Test-Local.ps1
./Watch-Lab.ps1 -Local -Path . -Task 'PowerShell version' -Run { $PSVersionTable.PSVersion.ToString() } -Full
~~~

If automatic discovery fails, Test-Local and Check-Lab accept the full path to python.exe through the -Python parameter.

### Example workflow

The following example runs a .NET test suite from a project directory and reviews an existing build log. The project path and commands depend on the build system.

~~~powershell
$lab = "$HOME/SideLab/outputs"
$project = "$HOME/source/MyProject"
& "$lab/Watch-Lab.ps1" -Local -Path $project -Task 'Unit tests' -Run { dotnet test }
& "$lab/Log-Lab.ps1" -Path "$project/build.log"
& "$lab/Check-Lab.ps1" -Path $project -Profile Files
~~~

Log counts are estimates. Exit codes and test reports provide the final result. Watch-Lab runs commands with the current Windows account's permissions. A separate desktop shares files, network access, and the clipboard with the main desktop.

### Codex integration

Copy [outputs/lab](outputs/lab) to `~/.codex/skills/lab`. Back up any existing skill before replacing it. For a custom installation path, update $L in SKILL.md.

Example request: `/lab Run the project tests locally and summarize any failures.`

## File validation

Check-Lab validates JSON and XML syntax in a selected project directory. It compares each scan with the previous one and reports added, modified, and removed files. Use -Full to repeat validation without reusing successful results. Reports and cached results are stored under `%LOCALAPPDATA%/Codex-Lab/checks` by project ID. Reports can include file names and diagnostic messages. Errors, skipped files, and empty selections produce a nonzero exit status.

Additional [game mod profiles](outputs/lab/mods.md) cover Skyrim and RimWorld. These checks cover file structure and selected headers. Runtime compatibility requires separate testing.

## Optional environments

- [Windows applications](outputs/lab/windows.md) covers selected windows and the experimental separate desktop.
- [Guest dashboard](outputs/lab/panel.md) covers display modes and task history.
- [Debian and Wine](outputs/lab/guest.md) covers guest applications and selected file transfers.

The guest integration requires a preconfigured Hyper-V VM named Codex-Lab, OpenSSH, ThreadJob, Debian with X11, a lab account, and the [guest scripts](outputs/desktop) configured under ~/.local/lab. The distribution excludes the VM image and guest installer.

The private work directory next to outputs must contain labkey (SSH private key), lab_host (verified known_hosts entry for codex-lab), vm.id (VM GUID), and vm.mac (hyphenated adapter MAC address). Keep this directory private. Dashboard timestamps use the guest system time zone. Startup may require UAC approval. Hyper-V saves the VM state after five idle minutes by default. Existing VM and cache names remain Codex-Lab for compatibility.

Start-Lab, Invoke-Lab, Panel-Lab, Watch-Lab without -Local, Check-Lab with -Guest, and Test-Checks require this environment. Guest checks transfer selected file contents or headers to the VM.

## Personalize SideLab

- Give each workspace a different [MCP configuration](bridge/README.md) with its own aliases, profiles, timeout and output limits.
- Click the gear in the guest viewer, press Ctrl+, in a viewer, or open **Settings.cmd**. Auto uses the second monitor when present and Compact on one screen. Second falls back to Window. Window is resizable. Compact starts in the bottom right. Headless skips the viewer. Mode changes apply to running viewers. Headless closes the viewer only. Start a new preview after leaving Headless.
- Example work/display.json for the VM and separate-desktop preview: {"mode":"Auto","idleMinutes":10,"frameSeconds":2}. Idle time accepts 1–120 minutes and frame delay accepts 1–5 seconds. Defaults are 5 and 1. Changes apply on the next session.
- Set SIDELAB_ACCENT to a six-digit hex color such as "#91c9ac" in the guest launcher environment before starting the dashboard.
- Upgrading from Codex Lab? Keep the existing private work folder and VM name. Point the skill at the new outputs folder. Refresh the guest scripts separately if using the VM.

## Release status

Pre-release. Local tests cover log handling, file validation, and cached results. Hyper-V and window automation still require testing on a separate system.
