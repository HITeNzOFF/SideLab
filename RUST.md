# SideLab for Windows · Rust preview

Build on Windows x64 with stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK. Close the preview tray before replacing its executable.

~~~powershell
cargo test --locked --release
cargo build --locked --release
Copy-Item target/release/sidelab.exe ./SideLab.exe
./SideLab.exe mode
Start-Process ./SideLab.exe -ArgumentList tray -WindowStyle Hidden
~~~

Click the tray icon for display modes, frame interval and VM idle presets. Exit from its menu. No scheduled task or startup entry is required. The executable shares work/display.json with the existing viewer. Use the existing settings dialog for exact idle times. Frame and idle changes apply to new sessions.

~~~powershell
./SideLab.exe check C:\Projects\Example Files
./SideLab.exe log C:\Projects\Example\build.log
./Connect-SideLab.ps1 -Rust -Config "$HOME/.sidelab/config.json" -Client Codex
~~~

The [client guide](bridge/README.md) describes the configuration and permission flags. Add -Rust to generate registration for the executable. Existing client registrations stay unchanged. The stdio server uses protocol 2025-06-18. It runs locally with no Python runtime. A client can send tool output to its provider. Keep secrets out of shared inputs.

Start a trusted new instance on a separate Windows desktop with **./SideLab.exe start C:\Tools\Example.exe**. Use the returned Desktop, ProcessId and windows list to select the exact window. Pass the session and selected handle to Connect-SideLab.ps1 using -Session and -Window. The desktop shares account permissions, files and clipboard. A single-instance application can redirect to a running instance. Check before retrying. No global pointer or keyboard simulation is used. Button and edit support depends on native child handles and UI Automation. IDs are specific to this backend. Refresh controls when switching.

The Rust scanner handles UTF-8 XML and JSON, Papyrus script names, TES4 and DLL headers, SWF checks and translation tables including English/Russian pairs. It caches results separately in %LOCALAPPDATA%/SideLab/cache-v1. Use the existing scripts for custom translation references, detailed historical reports, VM management, Debian tasks, the viewer UI, host window automation and build monitoring. The Rust worker supplies frames for separate Windows desktops when the executable is installed. MCP timeout currently bounds window operations only.

## Integration tests

Run in a separate PowerShell session with uv and PowerShell 7.4+. The Python MCP SDK is the test client.

~~~powershell
$env:SIDELAB_TEST_EXE="$pwd/SideLab.exe"
./outputs/Test-Setup.ps1
uv run --quiet --no-project --python 3.12 --script bridge/test_mcp.py "$PSHOME/pwsh.exe"
./outputs/Test-McpWindow.ps1
~~~

To roll back, exit the tray, restore any previous MCP registration and move the executable out of the installation folder. The viewer then uses its PowerShell fallback.
