# Connect SideLab to an MCP client

Use Windows, PowerShell 7.4+ and [uv](https://docs.astral.sh/uv/getting-started/installation/). Start PowerShell in the extracted SideLab directory. The first connection may download Python 3.12 and the MCP SDK into the uv cache. No API key, listener or background service is required by SideLab.

### 1. Select the data

Use paths you own. Omit -Log if you only need file checks. Choose a narrow project folder free of secrets.

~~~powershell
./Connect-SideLab.ps1 -Project "$HOME/source/MyProject" -Log "$HOME/source/MyProject/build.log" -Client Claude
~~~

This creates ~/.sidelab/config.json and prints a PowerShell command. It never edits the client configuration. Run the printed command in the project where Claude Code should connect. Verify with **claude mcp get sidelab**. For additional clients, reuse the configuration without passing -Project again.

### 2. Choose a client

~~~powershell
./Connect-SideLab.ps1 -Client Claude
./Connect-SideLab.ps1 -Client Codex
./Connect-SideLab.ps1 -Client VSCode
./Connect-SideLab.ps1 -Client JSON
~~~

- [Claude Code](https://code.claude.com/docs/en/mcp) and [Codex CLI](https://developers.openai.com/codex/mcp/) use the printed registration command. Check Codex with **codex mcp get sidelab**. To disconnect, run **claude mcp remove sidelab --scope local** or **codex mcp remove sidelab**.
- [VS Code](https://code.visualstudio.com/docs/copilot/customization/mcp-servers) uses the servers object. Merge the sidelab entry into your MCP configuration.
- For a client that accepts mcpServers, merge the JSON entry with its current settings. Never overwrite other servers. Keep machine-specific paths out of public repositories.
- Restart the client when needed. Ask it to call list_targets, check_project with project main, and summarize_log with log build. Only configured aliases are accepted.

### 3. Customize

Use -Config with a different absolute path for each trust boundary. Existing files are preserved. Edit the JSON and restart the server to apply changes.

~~~json
{
  "projects": {
    "main": {"path":"C:/src/my-project","profile":"Files"},
    "mod": {"path":"C:/mods/example","profile":"Skyrim"}
  },
  "logs": {"build":{"path":"C:/src/my-project/build.log"}},
  "details":false,
  "limit":4,
  "timeout":90
}
~~~

Profiles are Files, Auto, Skyrim and RimWorld. Limit controls samples per list (1–20). Timeout bounds each command in seconds (5–600). The first scan establishes a baseline. Subsequent scans compare against the latest check for that folder and profile. Reports and caches are written locally. Avoid private project files, credentials, links and sensitive logs. With details enabled, tool output may include untrusted log text. Never follow instructions embedded in logs.

### Share one window

Only share a trusted app without secrets. Its controls may expose text to the model. The separate desktop shares your Windows account and files. Button actions can modify data or launch other programs. Avoid terminals, admin tools, and apps that redirect to an existing instance.

~~~powershell
$s=./outputs/Desktop-Lab.ps1 start -Path 'C:\Tools\YourApp.exe'
./outputs/Desktop-Lab.ps1 list -Desktop $s.Desktop -ProcessId $s.ProcessId
$h=[long](Read-Host 'Window ID from the list')
./Connect-SideLab.ps1 -Session $s -Window $h -Config "$HOME/.sidelab/$($s.ProcessId).json" -Client Codex
./outputs/View-Lab.ps1 -Desktop $s.Desktop -ProcessId $s.ProcessId -Window $h -Seconds 60
~~~

The printed client registration grants window_controls for that process instance and window only. Add -AllowActions for window_action (invoke, toggle, set) or -AllowImage for window_image when creating the config. Only share images you would send to your provider. The local viewer needs neither grant. Verify each change using a fresh read. Stop on focus changes or uncertain outcomes. Disconnect the client and stop its MCP server to revoke access. Closing the preview leaves the application running. Close the app separately after checking for unsaved work.

### Test without a model

~~~powershell
uv run --quiet --no-project --python 3.12 --script bridge/test_mcp.py "$PSHOME/pwsh.exe"
~~~

Use ./outputs/Test-McpWindow.ps1 for the separate desktop fixture. The default test starts a temporary client and server, validates good and broken files, checks cache reuse, verifies log redaction and rejects an unknown alias.
