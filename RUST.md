# CLI reference

Use `SideLab.exe --version` for a single version line and `SideLab.exe --help` to list commands. Both exit without opening Studio.

Use SideLab.exe with the arguments below. Paths to checked files, programs and directories must be absolute, local and free of links.

| Command | Purpose |
| --- | --- |
| plan [--live] TARGET [ARGS], auto [--live] TARGET [ARGS] | Preview or execute routing. Use absolute paths. |
| window CONFIG | Read a JSON request on stdin for a previously shared private window |
| studio | Open the default Studio monitor, respecting saved display and theme preferences. Same as launching SideLabUI.exe. |
| welcome [folders\|connect\|sessions] | Open Home or a specific setup page |
| doctor | Print local settings status, version, architecture, display count, limits and session flags. The report excludes paths, titles, client configuration and task content. |
| session-mcp ID | Studio-managed stdio endpoint for [temporary window access](bridge/README.md#temporary-window-access). Use the generated registration. |
| appearance [THEME LOGO] | Show preferences or save both, e.g. `appearance Studio Titanium`. See [themes and colors](README.md#choose-a-theme-and-logo-color). |
| tray, settings, mode [Auto/Second/Window/Compact/Headless] | Display preferences in work/display.json |
| limits [CPU_PERCENT MEMORY_MIB] | Show or save limits for new Windows commands |
| view dashboard [--auto-close], view dashboard-guest, view guest | Windows tasks, guest tasks or X11 screen |
| demo [seconds] | Exercise the panel in 0–300 seconds, default 120 |
| watch LABEL EXE [ARG...] | Run an approved child and record progress |
| report [--brief], history [--brief] | Latest report or up to 20 recent reports. Use --brief for counts and status. |
| queue DIR [DIR...] | Run 1–16 project checks in order. Results follow input order. Exit 1 if any need attention. |
| live CONFIG [SECONDS] | Read-only preview of a private window shared with --image, 1–300 seconds, default 120 |
| check DIR [PROFILE] [--junction LINK TARGET] [--brief] | Cached static checks, nonzero for skipped, empty or failed checks |
| compare ORIGINAL TRANSLATION | Validate a tab-separated translation against an explicit reference |
| log FILE [PID [SECONDS]], log - | Count matching UTF-8 lines after optional wait or from stdin |
| init, connect, share, mcp | [Client setup](bridge/README.md) |
| start, host, window-worker, view | [Window operations](outputs/lab/windows.md) |
| guest, import | [Debian operations](outputs/lab/guest.md) |

Use `auto DIR [PROFILE]` to scan or `auto FILE.log` for line counts. A local EXE uses its console or GUI subsystem. To force a private desktop, use start. For an existing guest, use `auto guest:/path --check [PROFILE]`, `auto guest:/path.log` or `auto guest:/path/to/program [ARGS]`. The prefix is explicit and paths must already exist inside the guest.

Use `auto --live` for local projects or an executable. A single visible GUI window gets a two-minute preview. If the result says `select_window`, choose a window from that session. Never relaunch to retry a preview. Headless suppresses viewers. Use `auto DIR1 DIR2` for a queue of projects with automatic profiles.

Select **Check folders** to run a local queue from the home window. Pause, resume and cancel apply between files. Closing the home window cancels its queue. Finished projects retain their results. Select **History** or press H in the Windows dashboard, browse with the arrow keys and press Esc to return. The resource graphs always show live system usage.

On one screen in Auto mode, a manual Studio launch opens a regular window. Automatic monitors stay compact. Select the logo or press Home for the additional controls.\n\nTask monitors opened by **Check folders**, the home demo or `auto --live` for local checks and console commands close after five idle minutes. Change this in **Settings → Display & idle** or set `closeMinutes` to 0–120 in `work/display.json` (0 keeps the monitor open). Running and paused tasks and browsing history reset the timer. Use `view dashboard --auto-close` for the same behavior or `view dashboard` to keep the window open.

`limits 25 2048` caps new Windows commands at 25% CPU and 2048 MiB of committed memory across the command and its descendants. Use 1–100 for CPU and 128–1048576 MiB for memory. Zero disables either cap. Both default to zero. A low memory cap can cause allocations or entire builds to fail. If Windows cannot apply the requested limits, the command does not run. Limits apply to `watch`, console commands routed through `auto` and the demo. They exclude the monitor, private GUI launches, file checks and the guest.

If a task loses its monitoring process, the next report, dashboard refresh or task marks the old report `stopped` with code `interrupted`. Its last progress remains available. The original command may still be running. Verify its result before retrying. SideLab never replays it automatically.

For watched commands, `outputBytes` counts combined stdout and stderr. `summaryBytes` counts the UTF-8 reply including its newline. MCP project summaries measure text payload bytes only. Token counts depend on the client and model.

Windows check accepts Auto, Files, Skyrim or RimWorld. Use --brief for counts and status. Missing counters mean zero. Run without it for issue details. Unsupported files are counted separately from skipped checks. An empty selection still exits with code 1.

Only the Windows CLI can trust one exact local directory junction per call. Verify the target independently before granting access.

```bat
SideLab.exe check E:\Projects\Example Files --junction E:\Projects C:\Work\Projects --brief
```

The scanner uses the physical directory and its cache. Nested links are excluded. MCP receives no junction paths or trust options.

Use settings-check and view-check dashboard for hidden UI checks. A task may replace the latest report. Monitor only one foreground job per installation. A successful static scan cannot establish that an application runs correctly.
