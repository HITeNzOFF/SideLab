---
name: lab
description: SideLab, /lab, background tests, builds, log analysis, project validation, selected windows and secondary displays.
---

Use ~/SideLab/SideLab.exe. Read only the relevant note. Keep output short. If unavailable, explain and continue locally without taking input.

- Preview plan TARGET [ARGS]. Use auto for approved directories, logs or executables. GUI uses a private desktop. Console runs locally. Only use guest:/absolute/path for approved guest tasks.
- Run approved commands with watch LABEL EXE [ARGS] in the project directory. Verify exit codes. Use report or history. Use log FILE [PID [SECONDS]] for counts. See panel.md for viewing.
- Use check DIR Auto --brief. For linked_path, verify the local target first. Only with explicit trust, use check DIR Auto --junction LINK TARGET --brief. For specialized validation, see mods.md.
- Use windows.md for approved Windows targets. Prefer a new private desktop. No global input. Stop if focus or identity changes.
- Use guest.md for useful isolated work. Avoid VM startup for trivial tasks. Never transfer secrets or whole projects.
- Back up before edits and verify results. Ask separately for games, saves and restarting user apps. Never silently fall back to foreground automation.
