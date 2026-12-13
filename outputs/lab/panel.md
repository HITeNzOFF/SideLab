# Guest dashboard

Display-Lab.ps1 -Edit selects Auto, Second, Compact, Window or Headless. Start-Lab.ps1 opens the guest viewer unless headless. Invoke-Lab and its clients check SSH and X11 before executing commands. Keep host key verification enabled. Hyper-V saves the guest state after five idle minutes by default. Configure idleMinutes (1–120) and frameSeconds (1–5) as integers in work/display.json. Settings apply to new sessions. Keep long tasks attached to Invoke-Lab or Watch-Lab because detached jobs pause with the VM.

## Task monitoring

Watch-Lab.ps1 -Path <project> -Task 'Build' -Run { ... } runs trusted project commands on the Windows host. The dashboard receives progress updates. Add -Local to keep processing on Windows without the VM. Host-Lab operates locally. Exclude secrets, personal data, raw confidential logs, and unverified scripts.

Invoke-Lab.ps1 -Live -Task 'Tests' -Command '<Debian command>' runs inside the guest. Keep each GUI operation in one call for locking. Reserve -Background for tasks without input. Protect private keys. Avoid host keyboard and mouse input through VMConnect. Moving a guest GUI test to Windows requires explicit approval.

## Dashboard actions

| Request | Command |
| --- | --- |
| /lab open | Start-Lab.ps1 |
| /lab terminal | Panel-Lab.ps1 Terminal |
| /lab toggle | Panel-Lab.ps1 Toggle |
| /lab report | Panel-Lab.ps1 Report |
| /lab history | Panel-Lab.ps1 History |
| /lab test | Test-Lab.ps1 |
| /lab demo | Demo-Lab.ps1 |

History returns the last 20 reports. Check timestamps. Toggle switches between guest windows and the desktop. Inspect the current state before toggling. Reports and checks hide the service terminal. Terminal restores it. Leave user windows open.

For an authorized guest capture, run Invoke-Lab.ps1 -Background 'scrot -o /tmp/lab-preview.png && base64 -w0 /tmp/lab-preview.png' and decode the PNG into the current project's outputs directory.

Watch-Lab updates the line count about once per second as output arrives. The -ProgressText option includes up to 200 characters from the current line in saved history. Use only with safe output. The timer continues during quiet periods. Known file counts and lines such as "3 / 10 Build" enable progress display. The two-minute demo uses the SSH viewer.
