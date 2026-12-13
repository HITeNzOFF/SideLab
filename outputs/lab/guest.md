# Debian and Wine

The reference environment uses Wine 10 x64 through ~/.local/bin/lab-wine with the prefix ~/.local/share/codex-lab/win64. The built-in notepad.exe was tested on the reference system. Compatibility with other tools varies.

Wine installation does not authorize third-party executables. Game launches, restarts, and saved games require separate approval. Keep working builds read-only and verify backups before edits. Launch approved applications through Invoke-Lab.ps1 with nohup and redirected stdin, stdout, and stderr. Use ~/.local/lab/access-env for accessible GTK applications.

## Guest windows

1. Window-Lab.ps1 list returns X11 ID, PID, class, title, and size. Match the exact target and task. Stop on ambiguity. IDs are session-specific.
2. Window-Lab.ps1 tree $id $processId reads AT-SPI controls. Wine may lack a tree. Window-Lab.ps1 shot $id $processId -OutFile <new absolute PNG path> activates the window only in the guest.
3. Use the same target and a new PNG for each action. Options include click -Values X,Y, type -Values 'text', key -Values ctrl+s, drag -Values X1,Y1,X2,Y2, scroll -Values X,Y,count, and focus. Coordinates are window-relative. Keep secrets out of arguments. After errors or focus changes, check list and the capture before any further input.
4. Window-Lab.ps1 watch $id $processId -Values 10 monitors the title and process state for ten seconds. A sleeping process may still be healthy. Verify saved output, logs, and exit status. Use close only for an authorized window and confirm with list. Keep guest input inside the guest.

## Portable Windows x64 applications

App-Lab.ps1 import <name> -Root <directory> -Files <selected relative paths> verifies SHA-256 and copies selected files to C:\Lab\<name> inside Wine. Names accept up to 48 ASCII letters, digits, hyphens, and underscores, beginning with a letter or digit. Exclude secrets, full profiles, and saved games.

App-Lab.ps1 run <name> -Exe <relative path> -Arguments <array> returns a job ID. Check Window-Lab list and App-Lab.ps1 status <job>. Keep App-Lab.ps1 wait <job> active for long jobs to prevent idle suspension. Verify the exit status, ~/.local/lab/runs/<job>/output.log, and output files.

Wine does not inherit the host MO2 virtual file system. For an active MO2 profile, use Host-Lab with existing windows and authorized application commands. Avoid automatic duplicate launches.
