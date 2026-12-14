# CLI reference

Use SideLab.exe with the arguments below. Paths to checked files, programs and directories must be absolute, local and free of links.

| Command | Purpose |
| --- | --- |
| tray, settings, mode [Auto/Second/Window/Compact/Headless] | Display preferences in work/display.json |
| view dashboard, view dashboard-guest, view guest | Windows tasks, guest tasks or X11 screen |
| demo [seconds] | Exercise the panel in 0–300 seconds, default 120 |
| watch LABEL EXE [ARG...] | Run an approved child and record progress |
| report, history | Latest report or recent reports |
| check DIR [Auto/Files/Skyrim/RimWorld] | Cached static checks, nonzero for skipped, empty or failed checks |
| compare ORIGINAL TRANSLATION | Validate a tab-separated translation against an explicit reference |
| log FILE [PID [SECONDS]], log - | Count matching UTF-8 lines after optional wait or from stdin |
| init, connect, share, mcp | [Client setup](bridge/README.md) |
| start, host, window-worker, view | [Window operations](outputs/lab/windows.md) |
| guest, import | [Debian operations](outputs/lab/guest.md) |

Use settings-check and view-check dashboard for hidden UI checks. A task may replace the latest report. Monitor only one foreground job per installation. A successful static scan cannot establish that an application runs correctly.
