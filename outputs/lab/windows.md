# Windows

Use start EXE [ARGS] for a permitted new process on a private desktop. Save Desktop, ProcessId, started and the chosen Window from windows. For approved read-only previews use auto --live EXE [ARGS]. If preview=select_window, choose one window from the returned session, never relaunch. Use view DESKTOP PID HWND STARTED SECONDS or live CONFIG [SECONDS] with --image permission. Respect Headless.

Use window CONFIG for a shared private session. Use action windows for the process list of windows, wait with name, seconds and expect (visible, gone, enabled, disabled, On, Off), batch for up to 12 verified steps. In MCP use window_controls with brief and reuse rev as since. Prefer window_wait and window_batch over repeated reads. Crop images when possible.

Pass one JSON request on stdin to window-worker. Set desktop to the four saved fields plus boolean actions and image permissions. Begin with action tree. Use filter and offset for paging. Use shot with optional crop [x,y,width,height] only when authorized. For invoke, toggle or set, supply the exact control ID from Control and name from Name. Set requires value. On private windows, select uses the Select list ID and name plus the visible item name as value. Close requires action close and exact title. Verify the result independently.

For an approved existing process, host PID lists its windows. Use host PID HWND with the same JSON minus desktop. No close on the ordinary desktop. Avoid interaction with the user's active window.

Batch example for a known window, with IDs taken from a fresh tree.

```json
{"action":"batch","steps":[{"action":"invoke","control":"123:1","name":"Run","expect":"Done"},{"action":"wait","name":"Done"}]}
```

Use On or Off as toggle expect. At most 12 steps. Stop on focus change or ambiguity. Earlier actions may already have completed. Never blindly retry.
