# Optional Debian x64 guest

Use an existing VM named Codex-Lab, account lab, X11 display :0, Openbox and SSH key authentication. The Windows work directory needs vm.id (VM GUID), vm.mac (hyphenated MAC), labkey (private SSH key with restricted permissions) and lab_host (verified known_hosts entry for codex-lab). An existing setup can use work/vm-root.txt pointing to an absolute local directory named work. The VM must be reachable through the Windows IPv4 neighbor table. A stopped VM can prompt for UAC. SideLab requests save after idle only if its guard started the VM. Keep a guest wait JOB active for longer detached jobs.

Install xdotool, wmctrl, scrot, DejaVu Sans, coreutils and util-linux. Extract the guest archive and install from its root in the guest.

```sh
mkdir -p ~/.local/lab
install -m 700 sidelab-guest desktop/start desktop/access-env desktop/terminal desktop/lab-wine ~/.local/lab/
~/.local/lab/sidelab-guest selftest
DISPLAY=:0 ~/.local/lab/sidelab-guest desktop-check
```

Use the start script once in your graphical session. Merge desktop/autostart into Openbox only after checking the display name and resolution. The reference setup uses Virtual-1 at 1920×1080. The optional terminal uses xterm. The optional access-env expects a local AT-SPI installation under ~/.local/lab/access/usr and dbus-daemon. The optional lab-wine expects a local x64 Wine tree under ~/.local/lab/wine/usr and a prepared prefix ~/.local/share/codex-lab/win64. Link ~/.local/bin/lab-wine to ~/.local/lab/lab-wine if using Wine.

From Windows run guest probe, guest demo 10, guest watch LABEL EXE [ARGS], guest check DIR PROFILE, guest report or guest history. Use guest reveal to hide the Lab terminal. Use guest window list and match both X11 ID and PID. Use guest window ACTION ID PID [ARGS] with tree, shot, focus, click X Y, drag X Y X Y, scroll X Y COUNT, key KEY, type TEXT, watch SECONDS or close. Input acts inside Debian. Inspect the returned base64 PNG after input. AT-SPI needs a matching accessible title and PID. Wine may expose no controls.

Use import NAME ROOT RELATIVE_FILE ... for an explicitly selected set of approved files. Use guest run NAME RELATIVE_EXE [ARGS], then guest status JOB or guest wait JOB. Only trusted x64 executables. Verify logs and files after completion. Never infer game or save access from a tool launch.
