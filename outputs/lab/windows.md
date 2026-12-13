# Windows application diagnostics

Use application-specific tools when available. Limit all actions to the authorized task. Computer Use requires a separate request and remains subject to its own rules. Lab must never bypass restrictions or denied actions.

## Existing windows

1. Run Host-Lab.ps1 list -ProcessName <exact name without .exe> or -ProcessId <PID>. Match the dialog title, class, and PID. Exclude unrelated windows.
2. Run Host-Lab.ps1 tree -Window <HWND> -ProcessId <PID>. For a window capture, use shot with the same arguments and -OutFile <new absolute PNG path>. Captures may contain private information. Avoid desktop captures. A blank image leaves the result unverified.
3. For an explicitly authorized operation, obtain a fresh tree. Require ButtonCandidate=True, Enabled=True, Offscreen=False and a matching action. Use Host-Lab.ps1 invoke or toggle with -Window, -ProcessId, -Control <ID>, and -Name <exact label>. Buttons require Invoke=True or NativePush=True. A Delphi TButton can appear as Type=Pane with Invoke=False and NativePush=True. Checkboxes require Toggle=True. Check State before the action and ToggleVerified afterward.
4. Verify the result through a fresh tree, capture, output file, or log. Dispatched alone does not confirm success. A dialog can change focus. Stop on FocusChanged. Avoid repeating uncertain actions.

This workflow also applies to open DynDOLOD, TexGen, xLODGen, SSEEdit, and MO2 dialogs. Report unsupported controls precisely. Never fall back automatically to global clicks, SendKeys, elevation, or application restarts. Back up affected files. Game launches, saved games, and restarts require separate authorization.

## Inspection and preview

View-Lab.ps1 -Window <HWND> -ProcessId <PID> -Seconds 15 displays a local preview in the selected display mode without input or window movement. Verify ownership and privacy first. Add -Desktop $session.Desktop for a Desktop-Lab window. This uses ThreadJob and a local pipe for periodic frames. A hidden pwsh process can host the viewer. Right-click for settings. Escape closes only the viewer.

UI-Lab.ps1 -Window <HWND> -ProcessId <PID> returns 20 rows by default. Options include -Buttons, -Filter <partial name>, -Skip N, and -Limit N. Store the complete filtered result and pass -Previous $rows in the same process to compare states. The markers <= and => indicate removed and added rows. Verify truncated labels through Host-Lab tree. The shot action accepts -Crop X,Y,W,H within the window.

For a known sequence in one window, pass an array of dictionaries to UI-Lab -Steps with fresh IDs and exact labels.

~~~powershell
@(@{Action='wait';Name='Ready'},@{Action='invoke';Control=$id;Name='Run';Expect='Done'})
~~~

Toggle expects On or Off. Each label wait uses -Timeout seconds, default 10. A focus change stops the sequence. Review completed steps before proceeding. For a single button that closes a dialog, use Host-Lab and verify with list.

## Separate desktop (experimental)

Only launch explicitly authorized, trusted local executables. The process shares the current account, files, network, and clipboard. Exclude unknown files, secrets, UAC, games, single-instance applications, and applications that redirect to existing windows. Keep existing applications in place. Avoid duplicate MO2 or generator instances. VFS inheritance is not guaranteed.

~~~powershell
$d="$L/Desktop-Lab.ps1"
$s=& $d start -Path $exe -Arguments $argv
$a=@{Desktop=$s.Desktop;ProcessId=$s.ProcessId}
& $d list @a
$a.Window=$hwnd
& $d tree @a -Filter 'OK'
~~~

Retain Desktop and ProcessId until completion. Apply the same target, permission, and verification checks as Host-Lab. The shot, invoke, and toggle actions accept the same parameters. The batch action accepts up to 12 UI-Lab steps with five seconds per wait. For a named field with Editable=True, set -Control <ID> -Name <label> -Value <text> replaces the full value. Check Verified and read back the result. Exclude secrets. Stop on errors or focus changes. Avoid duplicate launches if no window appears.

Close only the test instance with close -Name <exact title>. Check for exit or a save dialog with list without Window. Stop at unsaved changes and retain recovery details. This mode supports shot without automatic streaming.
