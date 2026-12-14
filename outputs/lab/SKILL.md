---
name: lab
description: Run project builds, tests, diagnostics, log analysis, file checks, and selected window operations on Windows. Supports /lab requests and optional Debian tasks.
---

SideLab. Use PowerShell 7.4 or later. Set $L=Join-Path $HOME "SideLab/outputs". For legacy installs use ~/Codex-Lab/outputs. Run scripts with & "$L/Name-Lab.ps1". Read only the relevant guide in this directory. When SideLab.exe is installed, prefer the native commands in RUST.md for local tasks, dashboards and configured Rust guests. Keep existing scripts for unsupported operations.

- Windows commands: Watch-Lab -Local -Path <project> -Task <label> -Run { trusted commands }. Check the exit status of each step. Omit -Local only for a configured VM dashboard. Use -ProgressText only for safe output.
- Logs: Log-Lab -Path <log> [-WaitProcessId <PID> -Seconds 300]. Counts are estimates. Use -Full where supported. Avoid repeating actions solely to collect output.
- Windows applications: see windows.md. For existing windows, use Host-Lab list -ProcessName <name>, then UI-Lab with the HWND and PID. Limit actions to the authorized window. Stop on focus changes. Desktop-Lab supports explicitly approved new instances.
- Files: Check-Lab -Path <folder> -Profile Files. For Skyrim and RimWorld, see mods.md. Check before and after changes. Report skips and limitations. Add -Guest only for approved VM transfers.
- Debian: Invoke-Lab -Live -Command <command>. Reserve -Background for tasks without input. See guest.md for GUI applications and Wine.
- Dashboard: Display-Lab -Edit configures the viewer. Start-Lab opens it unless headless. Panel-Lab Report -Brief displays a summary. See panel.md.

Use the VM only when needed. Announce possible UAC prompts. The VM suspends after five idle minutes by default. Report failures and continue locally when safe. Guest output persists. Keep secrets, personal data, and entire projects out of transfers. Back up files before edits. Computer Use, global input, restarts, games, and saved games require separate authorization. Respect access limits and verify results.
