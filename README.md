# SideLab 0.3.0

Run a build, check a mod or inspect an approved application while keeping your keyboard and mouse free. SideLab uses Rust for the Windows CLI, settings, viewer, MCP server and Debian desktop. The Windows UI is in Russian. The CLI works in an ordinary terminal.

## Windows x64

Extract both executables together in a writable directory such as %USERPROFILE%\SideLab. Start SideLabUI.exe for the tray menu. Choose Настройки for display mode, frame interval and VM idle timeout. Auto fills a secondary display or uses a compact window on one display. Window and Compact stay on the main screen. Headless suppresses the viewer. Reopen the viewer after changing settings.

Open the Windows dashboard from the tray and run these commands from the extracted directory.

```text
SideLab.exe demo 10
SideLab.exe report
SideLab.exe history
SideLab.exe watch "Test suite" cargo test
SideLab.exe check C:\Projects\Example Auto
SideLab.exe log C:\Projects\Example\build.log
```

The demo performs 24 checks in the specified number of seconds. Watch inherits your current working directory, consumes output and returns the child exit code. The dashboard stores counts and task titles. Keep private data out of titles. Only the demo displays its own step text. The latest 20 reports live in work/history. See [commands](RUST.md), [MCP configuration](bridge/README.md) and [agent skill](outputs/lab/SKILL.md).

## Upgrade

Back up your existing installation and close its tray and viewer. Keep work and any VM credentials private. Replace the executables and update shortcuts to SideLabUI.exe with argument tray or settings. Replace older script integrations with the commands below. Update both ends if using the optional Debian guest. Client registration is manual.

## Scope

Local tasks require no VM. An alternate Windows desktop separates input but shares your account and files. Only run trusted programs. Existing windows can still react to automation or open dialogs. Review each target and verify the outcome before retrying. The optional [guest](outputs/lab/guest.md) requires an existing Hyper-V VM and Windows OpenSSH. No VM disk, credentials, games or third-party applications are bundled.

## Build and test

Use current stable Rust with MSVC and the Windows SDK on Windows x64.

```text
cargo test --release --locked
cargo build --release --locked
```

Build the guest from the same checkout on Linux x64 with `cargo build --release --locked --manifest-path guest/Cargo.toml`. On x64 Windows the published guest was cross-compiled with the x86_64-unknown-linux-musl target and CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER set to rust-lld. Run sidelab-guest selftest and desktop-check inside the guest. The ignored Windows fixture runs as a child of the isolated_window test.
