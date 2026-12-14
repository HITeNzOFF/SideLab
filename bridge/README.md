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
