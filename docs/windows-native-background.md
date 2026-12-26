# Windows native background engine

```text
hub-daemon --serve --mode native --tray --port 17890
```

The optional tray uses the existing `windows` crate and Win32 directly:
`RegisterClassW`, a hidden top-level `CreateWindowExW` window,
`Shell_NotifyIconW`, `CreatePopupMenu`, and `TrackPopupMenuEx`. There is no
WebView, external GUI framework, or additional crates.io dependency. The
daemon and its native input loop keep running when the browser is closed.
`--tray` also works in virtual mode. Without `--tray`, the service remains
headless. On non-Windows hosts, requesting the tray returns an explicit
unsupported-platform error; native HID discovery safely returns no devices.

The right-click menu mirrors `hub-tray`, including nested profiles, checked
selection, separators and disabled entries. Native command IDs belong to one
menu snapshot and map to `TrayCommand`, the public API exposed by `hub-tray`
(there is no `MenuItemId` type in that crate). Commands are validated again by
`TrayController::activate()` before execution. Double-click opens
`masterhub-window.exe` beside the engine, or brings its window to the front.
Without that program it opens only the controller-generated
`http://127.0.0.1:<port>` address through the existing safe browser-launch
backend. The tooltip comes exclusively from
`StatusSummary`, with at most 127 UTF-16 code units plus a terminating zero;
it never includes profile names, paths, serial numbers or raw device IDs.
Explorer restart broadcasts re-add the icon. The icon is removed before its
window is destroyed. Tray creation, message pumping and shutdown belong to
the same server thread.

`hub-daemon` is a program without a console window, so no black window opens at
sign-in that somebody could close by mistake. `--diagnose` and
`--virtual-self-test` answer in the terminal they were started from; a shell does
not wait for such a program, so the answer can come after the next prompt.
`--serve` stays out of the terminal, because closing that would end the engine.
`--serve --console` uses it: messages are shown there, and Ctrl+C ends the engine.

A second program, `hub-daemon-background`, used to start `hub-daemon` without a
window. A program that shows nothing and only starts another one looks like a
dropper: Kaspersky reported it as `VHO:Trojan-Dropper.Win32.Sysn.gen` on
2026-12-26. It is gone. A sign-in entry of an older version still points to it;
turning the switch off and on in the console replaces it.

Native mode starts two small Rust threads: HID polling and action execution.
Discovery runs every two seconds, with no-device waits of 250 ms and active
polling waits of 10 ms. `hub-cmh` reads the modules all the time on its own
threads, so these waits lose nothing. The engine retains at most 64 descriptors
and 64 queued events; overflow invalidates old gestures and releases held
keys before accepting the next generation. No raw HID packets, identifiers,
paths or transport error details are logged by the loop.

The key panel and the dial send no input in their built-in mode. The engine
switches them to software control, also after a replug, and back at a normal
end: tray command, Ctrl+C, closing the console, signing out, shutting down. **The key panel
turns black until pictures are applied, and pictures have to be applied again
after a replug.** After a crash or a forced end the modules stay under software
control until the base is unplugged. While the official software runs, the
engine leaves every module alone. See [the review of cmh-sdk](cmh-sdk-review.md)
for every command that is sent and for what has been tried on real modules. A real
sign-out or shutdown has not.

Signing out and shutting down need a window: Windows does not send the console
events for them to a program that has loaded `user32.dll`, as this one has for
hotkeys. A hidden window on its own thread therefore answers `WM_ENDSESSION`,
with or without a console and with or without `--tray`. The
answer waits until everything is cleaned up, 4.5 seconds at most, because
Windows may end a program that needs about five. The modules are given back and
the held keys released first and on another thread, so neither a slow HTTP
request nor an open tray menu delays that. Nothing happens when another program
cancels the sign-out.

`taskkill /PID <id>` without `/F`, like any program that sends `WM_CLOSE`, ends
the engine in the same orderly way, also through the window of the tray icon.

Known limits: nothing is given back when Windows is forced to shut down without
asking programs, on a power loss, when the process is killed, or when a module
does not take the command in that time. If Windows refuses the hidden window,
signing out is not noticed either. Unplug the base and plug it in again then.
Tested by sending the messages to the windows and with simulated modules, never
with a real sign-out.

When input may have been lost, everything that is held is released. As a last
resort a key is also released when nothing has been heard from its module for
60 seconds, so a hotkey cannot be held longer than that.

`M005S` input passes through a separate `MultiFaderPickupManager` for each
logical device. Pickup starts conservatively at 50% and resets after profile
changes, pause or disconnect. Endpoint/session feedback is not yet wired to
the pickup target; the filter is not a promise of exact takeover from the
current system volume. Existing flow bindings determine the action performed
by the filtered event. Live endpoint feedback and dynamic event-to-action
value mapping remain separate work in the relevant modules.

Device removal on discovery, or a failed device read, emits
`ControlEvent::DeviceDisconnected`. A separate `PlaybackControl` cancels
sleeping macros without waiting for the action mutex. Pause and shutdown
block new actions, invalidate queued gestures, cancel playback, and release
all held keys. Shutdown then joins the polling/action/foreground workers,
removes the icon and closes the HTTP listener when the server is dropped.
No hardware is needed for safe idle operation or the simulated lifecycle
tests.

`GET /api/health` reports `native_input_available` while the native input
worker is installed and `tray_active` after successful native icon creation.
Virtual mode reports native input unavailable. Shutdown clears both states.
These indicate engine availability, not verified firmware or device presence.

Implementation references: the existing `windows` crate (MIT OR Apache-2.0,
Windows bindings, direct Rust API) and Microsoft's
[notification-area API documentation](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area).
The existing workspace crates remain the integration surface. A third-party
tray framework is unnecessary for this narrowly scoped Windows adapter.

## Verification

Run the public safety script against both the working tree and index, Rust
formatting, Windows Clippy, Linux-target Clippy, and the workspace test suite.
Unit tests cover nested menu ID mapping, UTF-16 truncation, headless stubs,
mock HID removal/read failure, cancellation of a sleeping sequence, fader
pickup and pause/resume, plus worker stop with no hardware. HTTP tests cover
CLI flag parsing, availability reporting and graceful shutdown. An actual
Windows desktop smoke test can start the command above, check
`tray_active: true`, and submit `{"command":"shutdown"}` to
`POST /api/tray/command` using `Content-Type: application/json`.
