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

The Rust scanner handles UTF-8 XML and JSON, Papyrus script names, TES4 and DLL headers, SWF checks and translation tables including English/Russian pairs. It caches results separately in %LOCALAPPDATA%/SideLab/cache-v1. The existing scripts remain available for custom translation references, AT-SPI inspection, UI batches, the original guest desktop and the full settings dialog. The native dashboard runs on Windows. MCP timeout currently bounds window operations only.

## Native commands

~~~powershell
./SideLab.exe watch "Build" cargo.exe build --locked
./SideLab.exe report
./SideLab.exe history
./SideLab.exe view dashboard
./SideLab.exe view $s.Desktop $s.ProcessId $h $s.started 60
./SideLab.exe host $app.Id
'{"action":"tree"}' | ./SideLab.exe host $app.Id $h
~~~

Run the dashboard in another process or from the tray. Right-click for display settings. Escape closes the viewer. Dashboard updates include task name, line count and exit code. The monitor consumes stdout and stderr and retains counts only. Avoid sensitive task names. Only run trusted commands. Host mode is local CLI only. Select an authorized PID and HWND before sending tree, shot, set, invoke or toggle requests. Unlike separate desktops, host apps can change focus.

## Optional Debian guest

Use the preconfigured Hyper-V environment described in the README. The Windows executable uses WMI, the installed Windows OpenSSH client and a pinned host key. Keep labkey, lab_host, vm.id and vm.mac in the private work directory. To reuse an existing installation, work/vm-root.txt can hold the absolute location of its work directory. Never commit that file. Starting a saved VM requires UAC. The guard saves a VM it started after the configured idle interval. An open viewer alone does not keep it running. Avoid running two different VM managers concurrently.

~~~powershell
rustup target add x86_64-unknown-linux-musl
$env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="rust-lld"
cargo build --manifest-path guest/Cargo.toml --release --locked --target x86_64-unknown-linux-musl
~~~

Install guest/target/x86_64-unknown-linux-musl/release/sidelab-guest as ~/.local/lab/sidelab-guest with mode 700 for the lab account. Run its selftest in Debian. The guest uses X11, xdotool, scrot, flock and the existing wmctrl and Wine installation. Input stops if pointer ownership cannot be confirmed. Wine apps must be explicitly trusted. Import only selected, non-sensitive files under a new name. The transfer checks SHA-256, rejects existing destinations and reserves 512 MiB of free space.

~~~powershell
./SideLab.exe guest probe
./SideLab.exe guest watch "Test" /usr/bin/true
./SideLab.exe guest history
./SideLab.exe guest window list
./SideLab.exe view guest
./SideLab.exe view dashboard-guest
./SideLab.exe import Example C:\Tools\Example Example.exe lib/Example.dll
./SideLab.exe guest run Example Example.exe
./SideLab.exe guest status $job
~~~

The guest also accepts check, log, report, wait and window actions. Use the hex window ID and numeric PID from list. Supported actions are watch, focus, shot, click, scroll, drag, key, type and close. Avoid credentials and sensitive arguments. Keep the compatibility scripts until your workflows have passed on the target machine.

## Integration tests

Run in a separate PowerShell session with uv and PowerShell 7.4+. The Python MCP SDK is the test client.

~~~powershell
$env:SIDELAB_TEST_EXE="$pwd/SideLab.exe"
./outputs/Test-Setup.ps1
uv run --quiet --no-project --python 3.12 --script bridge/test_mcp.py "$PSHOME/pwsh.exe"
./outputs/Test-McpWindow.ps1
./outputs/Test-HostLab.ps1
./SideLab.exe view-check dashboard
~~~

To roll back, exit the tray, restore any previous MCP registration and move the executable out of the installation folder. The viewer then uses its PowerShell fallback.
