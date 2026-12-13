# Codex Lab

Codex Lab is a Windows toolkit for running builds and tests, reviewing logs, and inspecting application windows. It works with existing project commands and includes a skill for Codex. The PowerShell scripts also run independently.

## Capabilities

| Task | Tool | Result |
| --- | --- | --- |
| Run a build or test suite | Watch-Lab | Output summary and exit status, with full output on request |
| Review a running job | Log-Lab | Warning and error counts, sample lines, and optional process monitoring |
| Inspect a Windows application | Host-Lab, UI-Lab | Window details, control state, and changes between inspections |
| Preview a window | View-Lab | A live view of one selected window on a second monitor |
| Validate project files | Check-Lab | Format checks, a list of changes, and cached results |
| Run a Linux task | Invoke-Lab | Command output from a configured Debian VM |

## Quick start

Local tasks require Windows and PowerShell 7.4 or later. File validation and the self-test also require Python 3.11 or later. Local builds and log analysis work without Hyper-V or a second monitor.

1. Download **Codex-Lab-0.1.0-rc2.zip** from [GitHub Releases](https://github.com/HITeNzOFF/Codex-Lab/releases/tag/v0.1.0-rc2).
2. Extract the Codex-Lab folder to the Windows home directory.
3. Run the following commands in PowerShell 7.

~~~powershell
Set-Location "$HOME/Codex-Lab/outputs"
./Test-Local.ps1
./Watch-Lab.ps1 -Local -Path . -Task 'PowerShell version' -Run { $PSVersionTable.PSVersion.ToString() } -Full
~~~

If automatic discovery fails, Test-Local and Check-Lab accept the full path to python.exe through the -Python parameter.

### Example workflow

The following example runs a .NET test suite from a project directory and reviews an existing build log. The project path and commands depend on the build system.

~~~powershell
$lab = "$HOME/Codex-Lab/outputs"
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
- [Guest dashboard](outputs/lab/panel.md) covers second-monitor output and task history.
- [Debian and Wine](outputs/lab/guest.md) covers guest applications and selected file transfers.

The guest integration requires a preconfigured Hyper-V VM named Codex-Lab, a second monitor, OpenSSH, ThreadJob, Debian with X11, a lab account, and the [guest scripts](outputs/desktop) configured under ~/.local/lab. The distribution excludes the VM image and guest installer.

The private work directory next to outputs must contain labkey (SSH private key), lab_host (verified known_hosts entry for codex-lab), vm.id (VM GUID), and vm.mac (hyphenated adapter MAC address). Keep this directory private. Dashboard timestamps use the guest system time zone. Startup may require UAC approval. Hyper-V saves the VM state after five idle minutes.

Start-Lab, Invoke-Lab, Panel-Lab, Watch-Lab without -Local, Check-Lab with -Guest, and Test-Checks require this environment. Guest checks transfer selected file contents or headers to the VM.

## Release status

Pre-release. Local tests cover log handling, file validation, and cached results. Hyper-V and window automation still require testing on a separate system.
