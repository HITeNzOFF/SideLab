# MCP over stdio

In SideLab, open **Connect**, select a client and choose up to 16 project folders. SideLab assigns `project`, `project2` and subsequent aliases in list order with automatic file detection. Check summaries are enabled. Details, logs, screenshots and control of windows are disabled by default.

| Client | Settings used by Connect |
| --- | --- |
| Codex | `%CODEX_HOME%\config.toml` or `%USERPROFILE%\.codex\config.toml` |
| Claude Desktop | `%APPDATA%\Claude\claude_desktop_config.json` |
| [Gemini CLI](https://geminicli.com/docs/tools/mcp-server/) | `%USERPROFILE%\.gemini\settings.json` |
| Cursor | `%USERPROFILE%\.cursor\mcp.json` |
| VS Code | `%APPDATA%\Code\User\mcp.json` for the default profile |

**Test MCP** starts a temporary local server, initializes it and checks `list_targets` against your selection. To verify the client connection, reload the client and ask it to list SideLab targets.

**Connect**, **Save folders** and **Disconnect** ask for confirmation. Each change to an existing file creates a local `sidelab-*.bak` beside it. SideLab manages only standard entries for this executable with an unchanged generated project definition. For custom entries, edit the client settings yourself. Removing a folder renumbers subsequent aliases. Reload your client after each change. Disconnect leaves project definitions and backups on disk.

JSON files must use standard JSON and will be reformatted. Close other settings editors first. For Claude Code, use Copy command and review it in PowerShell. Use Copy config for other profiles or manual setup.

For a manual connection, remove the SideLab server from the client and reload it to disconnect. Avoid restoring an entire backup over subsequent edits.

## Temporary window access

Starting with SideLab 0.9.1, Studio manages one application process at a time.

1. In **Sessions**, choose **Launch app** and select a trusted Windows GUI executable. Confirm the full path. The app runs on a separate input desktop under your Windows account with your normal file and network access. Single-instance apps can redirect to an existing instance. SideLab never retries a failed launch on the main desktop.
2. Select a named window and use **Preview** to check it. Local preview lasts up to two minutes and is disabled in Headless mode. If a dialog appears, open the window list again. Windows owned by another process are excluded.
3. Choose a client. **Share window** grants control discovery and waiting. Enable **Images** for screenshots or **Actions** for supported interactions only when needed. These tools can expose application data or change files through the app.
4. Review the confirmation. Studio uses a separate `sidelab_window` server. It backs up supported client settings before editing them. For manual setup, merge the copied entry or use the copied Claude Code command. Reload the client to refresh cached tools.
5. **Revoke access** stops new requests and interrupts outstanding waits. Already dispatched actions may finish. Revoke before changing windows or permissions. **Disconnect** removes the managed server entry. Remove manual entries in the client.

Closing Studio revokes temporary access. The app can remain running. Reopen Studio to recover the process with sharing off. Use **Close window** to request a normal close and check for save dialogs. SideLab never force-closes the app. A local recovery record contains process and window identifiers. It contains no title or image.

The registration selects a local channel. All processes using the same registration can use an active grant. It cannot authenticate individual chats or protect against other programs running as your Windows user. Keep project connections separate. Existing project-only servers retain their previous definitions until the client reloads them.

## Manual setup

Run from the extracted directory. Choose a new configuration file outside the repository.

```text
SideLab.exe init targets.json C:\Projects\Example C:\Logs\build.log
SideLab.exe connect targets.json codex
SideLab.exe connect targets.json claude
SideLab.exe connect targets.json vscode
SideLab.exe mcp targets.json
```

Project and log paths are optional trailing arguments. The generated aliases are project and log. Edit projects and logs in the file to add other aliases. Each entry has a path and projects can specify profile. Use letters, digits, hyphens and underscores for aliases. Keep details false to avoid sharing file names and log samples.

Connect prints a configuration fragment. Merge it into the client's TOML or JSON settings, preserving existing servers. The client launches the last command using absolute paths. Tools include list_targets, check_project and summarize_log.

Use `{"brief":true}` alongside a project or log alias to omit details even when enabled. With multiple projects, `check_projects` accepts `{"projects":["project","project2"]}`. It validates the list before starting, checks 1–16 distinct aliases in order and returns counts by alias under one timeout. Inspect each status. Completed checks can update their caches before a later timeout. Windows records project totals in local history when the monitor is free. File names, aliases and log samples stay out of that record.

To share a private desktop window, save the JSON from start to session.json and use `SideLab.exe share targets.json HWND < session.json` in cmd.exe with the numeric handle from that session. This replaces the desktop entry after validation. Controls are readable. Add --actions or --image only with explicit permission. Manual grants persist independently of Studio. Remove the desktop entry to revoke a manual grant and reconnect. If the file changes or disappears, the old server exits before handling its next tool request. A request already in progress may finish. No command execution or regular desktop control is offered over MCP.

## Compact window requests

- Request `window_controls` with `{"brief":true,"limit":8,"bytes":4096}`. The byte limit applies to control rows before compaction and excludes protocol overhead. Page with offset when more is true. Omitted Enabled means true. Other omitted boolean flags mean false.
- Repeat the same query with `since` set to the last `rev`. An unchanged response preserves the previous page. For a patch, resize the array to length, replace the zero-based rows listed in replace and keep the new rev and more values. A full controls array replaces the page. Only the last compact page is cached per server process.
- Use `window_wait` with an exact accessible name, e.g. `{"name":"Build","expect":"enabled","seconds":15}`. Choose `visible` (default), `gone`, `enabled`, `disabled`, `On` or `Off`. The same conditions apply to batch waits. `found` indicates whether the condition was met, including disappearance. Keep the wait below the server timeout.
- For a visible single-selection list reporting `Select:true`, send `window_action` with `{"action":"select","control":"123:1","name":"Format","value":"PNG"}`. Use the actual list ID and name from a fresh controls page and the exact visible item label. Requires actions on a shared private window. SideLab checks the selection and skips an already selected item.
- With actions enabled, `window_batch` accepts up to 12 steps. Use wait, invoke, toggle, set or select. Set and select take name, control and value. See the [batch example](../outputs/lab/windows.md). The worker validates the steps before acting. Inspect the window before retrying a failed batch because earlier steps can already have completed.
- With images enabled, request `window_image` with `{"crop":[0,0,320,180]}` for a window-relative region.

Use absolute local paths. Log targets accept .log, .out and .txt. SideLab validates target definitions before connecting. The timeout (5–600 seconds, default 90) applies to project, log and window workers. After a timeout, check the current state before retrying.
