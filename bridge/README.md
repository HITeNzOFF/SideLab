# MCP over stdio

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

To share a private desktop window, save the JSON from start to session.json and use `SideLab.exe share targets.json HWND < session.json` in cmd.exe with the numeric handle from that session. This replaces the desktop entry after validation. Controls are readable. Add --actions or --image only with explicit permission. Restart the MCP server to reload changes. Remove desktop and reload to revoke the session. No command execution or regular desktop control is offered over MCP.

## Compact window requests

- Request `window_controls` with `{"brief":true,"limit":8,"bytes":4096}`. The byte limit applies to control rows before compaction and excludes protocol overhead. Page with offset when more is true. Omitted Enabled means true. Other omitted boolean flags mean false.
- Repeat the same query with `since` set to the last `rev`. An unchanged response preserves the previous page. For a patch, resize the array to length, replace the zero-based rows listed in replace and keep the new rev and more values. A full controls array replaces the page. Only the last compact page is cached per server process.
- Use `window_wait` with an exact name and optional seconds below the server timeout (default 90 seconds). A timeout returns found=false unless the worker itself times out.
- With actions enabled, `window_batch` accepts up to 12 steps. Use wait, invoke, toggle or set. Set takes name, control and value. See the [batch example](../outputs/lab/windows.md). The worker validates the steps before acting. Inspect the window before retrying a failed batch because earlier steps can already have completed.
- With images enabled, request `window_image` with `{"crop":[0,0,320,180]}` for a window-relative region.

Use absolute local paths. Log targets accept .log, .out and .txt. SideLab validates target definitions before connecting. The timeout (5–600 seconds, default 90) applies to project, log and window workers. After a timeout, check the current state before retrying.
