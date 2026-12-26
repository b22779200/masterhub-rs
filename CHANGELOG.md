# Changelog

All notable changes to Starlatch (`masterhub-rs`, called MasterHub up to preview 6) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0-preview.8] - 2026-12-27

Tried with simulated modules, not yet with real ones.

### Added
- **30 icon styles instead of ten, and the screen of the dial changes with them**: background, ring, bars and colours. One of them is Starlatch, after the sign of the program.
- **Ten of the styles move.** On the dial, volume, brightness, temperatures, AI limits and reset times each have a scene of their own, and turning right or left, one press, two presses, holding, and turning while held each have a movement of their own. It goes on with the window closed. One switch stops all of it.
- **A faint original figure behind the AI limits and reset times**, one for each service. It can be a picture of your own, or none. Your own picture is not part of an export.
- The views with reset times show both the 5 hours and the week.
- **The first time, the console asks what you will use it for**: work, coding and AI, games, streaming, or do it yourself. The picture shows the 15 keys before anything changes.
- The light strip around the base in the picture can be clicked to set the base lights, and has the colour that was chosen.
- A complete key set for streaming with OBS.
- **Scenes and sounds of OBS are chosen from a list** instead of typing their names.
- **The base reminds you with its light**, if you want: Claude Code waits for your answer, Claude Code or Codex has finished, or an AI limit is almost used up. Each can be switched and tried on its own, and nothing is read for it until then. The flashing at the end of a countdown can be switched off.
- Seven ready-made sequences, such as copying a whole page, clicking on and on, or scrolling down slowly.

### Fixed
- OBS that is opened after Starlatch, or once more, is connected again by itself.
- Trying keys in the picture works with Enter and Space too.

### Changed
- **One simple view instead of “Simple” and “Advanced”.** The start page has four choices, a key shows the six most used actions and the rest by kind with a search, and everything rare is under “More settings” or “Settings”. Nothing was taken away, and saved settings stay as they are.
- “Several things in a row” is called “Record actions” and is one click away.
- Turning a knob or roller is set up in one click: volume, screen brightness or the dial view.
- The address of the project is https://github.com/b22779200/starlatch now. The old one leads there.

## [0.1.0-preview.7] - 2026-12-27

Tried on Windows with simulated modules, not yet with real ones.

### Changed
- **The program is called Starlatch.** The window, the icon beside the clock, the Start menu, the installer and every message say so, in all five languages. MasterHUB is only the hardware of Cooler Master now.
- **A sign of its own**: two clasps that lock and open into a star. It is the icon of both programs and of the installer, the one beside the clock (drawn for that small size), the one of the console in a browser, and with the name it is on the dark strip of the 15-key module in the picture of the device.
- **All icons are drawn by this project now**, 153 of them, for the interface and in all ten key styles. Lucide is not used any more.
- 42 functions have icons of their own instead of borrowed ones, such as stop, start and stop streaming, brighter and dimmer, or the views of the display dial. Keys change by themselves; pictures and icons of your own stay.
- An update puts the new name into the Start menu and onto the desktop in place of the old icon. Settings, starting with Windows, the folder of the program, file names and the address of the project stay as they are.

## [0.1.0-preview.6] - 2026-12-26

This version was not released; everything in it comes with preview 7. The window, the closing and the installer have been tried with simulated modules, not yet with real ones.

### Added
- **A window of its own**, with its own icon in the taskbar and beside the clock, instead of a browser tab. It remembers its size and place.
- **Closing asks once** whether MasterHub keeps running beside the clock or quits completely, and then does the same every time. The choice can be changed, the page says whether the engine runs, and there is a button to quit completely.
- **An installer**, `MasterHub-Setup-x64.exe`: for the current user, without administrator rights. It updates in place, keeps the settings, and can be removed from the settings of Windows. The portable ZIP is still there.

### Changed
- "Quit" in the menu of the icon is called "Quit completely".

### Fixed
- Quitting, updating or removing MasterHub no longer waits for a window that is still loading.
- "Try it" showed the volume of the computer and the microphone in Chinese, beside the translated ones, in every other language.

## [0.1.0-preview.5] - 2026-12-26

The new functions have been tried with simulated modules, not yet with real ones.

### Added
- **Several views on the display dial**, up to 10. A knob or roller of another module changes them (clockwise is the next one), or they change by themselves every few seconds. The display dial itself keeps controlling the volume.
- **Several accounts for AI limits**: every key and every view can show an account of its own, with its name and colour. New screens compare up to three accounts, and accounts can be renamed.
- **USB port**: mark in the picture which port of the base the cable is in. The base does not report it.

### Changed
- AI limits show the time that is left until they reset (`5D14H`, `3H07M`, `45M`) instead of a clock time or date.

### Fixed
- Icons of some styles were drawn over the neighbouring keys, and the small pictures on the action cards ran over their edge.

## [0.1.0-preview.4] - 2026-12-26

The board builder, the ten icon styles and the new way of talking to the modules have not been tried with real modules yet.

### Added
- **Board builder**: lists every arrangement of the chosen modules that fits and gets power, and guides through building it. It tells apart "does not fit" and "fits but gets no power". Arrangements can be saved and can switch the key set when they are really built.
- **Ten icon styles** for all keys, each with its own background and its own icons for 33 actions. "Two-tone" is the new usual look; "As before" brings back the earlier one. Screens with values do not change.

### Changed
- `cmh-sdk` is part of this repository now. Listing the devices no longer opens the modules, a module that hangs no longer holds up the others, and a missed plug or unplug is noticed within a second.

## [0.1.0-preview.3] - 2026-12-26

Signing in to an account and the new device picture have not been tried with real modules yet. Positions in the picture were read from published photos and are not measurements.

### Added
- **AI limits**: what is left of Claude, Codex and Antigravity, asked from the official program of each one. More than one account can be signed in, and how often to ask can be set. The engine does not read or keep any sign-in data.
- **A picture of the device of our own**, drawn from one file, `app/device-spec.json`, with the purple corner of each module, the four USB-C ports and the contacts of the base. "Arrange modules" can show the 27 contacts and compare them with what the engine reports.

### Changed
- The allowance no longer needs Orca. A Codex folder that Orca made is watched only after it is added on the page "AI limits".
- Only the page of the engine itself may call it. Pages on other ports of this computer are refused.

### Removed
- The module pictures of HubDeck.

## [0.1.0-preview.2] - 2026-12-26

The languages have not been looked at on real modules yet, and no native speaker has checked the translations.

### Added
- **English, Simplified Chinese, Japanese and German**, besides Traditional Chinese. The program starts in the language of Windows, and a list next to the globe changes it at once: the console, the pictures on keys and dial, the tray menu, messages, the review of an import and the start scripts. Names that the program gave to keys follow; names of the user stay. The choice is kept in `language.json` beside the profiles, not in them.
- The texts are in `app/lang`, one file for each language ([how to add one](docs/languages.md)). `scripts/check-languages.py` stops a build when a text is missing, unused, or has lost a value.
- The user guide in all five languages, and `Start MasterHub.cmd` and `Try without a device.cmd`.

### Changed
- Long names in Latin letters are cut by their width and not after seven letters, and words stay whole when a key shows only text.
- The search for a place of the weather answers in the language in use.

## [0.1.0-preview.1] - 2026-12-26

The first preview to try. Not everything was tried on real modules; the program is not signed, so Windows and virus scanners may ask.

### Changed
- Rebuilt the browser console around a picture of one base with its modules, in an easy and an advanced view: block picker, page thumbnails, ready-made sets, undo, and a queue that reports a change as saved only after the engine confirmed it. All former settings moved to the advanced view ([old-to-new map](docs/ui-redesign/feature-map.md)).
- The keys of the M4315 and the dial (M131E) show the icon and name of what they do, or a picture of the user, without the browser being open. The engine keeps the pictures beside the configuration, sends only what changed, and draws everything again after a replug, a restart or a pause. Pictures are turned to be upright however the module is mounted.
- The name is also written on the user's own pictures. A box per key leaves it out, on the usual icon too.
- The console puts the modules where the engine finds them on a real base, turned as they are, and follows when one is moved or the base is stood up. `placement` has a new field `standing`.
- Turning right, turning left and pressing a knob or the dial, and rolling up and down, can each do something else (`gesture` in a binding). A volume step that is set for the whole control now follows the direction, also in existing files.
- Pictures of any usual size (PNG, JPG, WebP, GIF, BMP, up to 20 MB) are cropped and scaled in the browser.
- Changing the volume of the computer shows the volume bar of Windows and ends at the exact value.
- **Real modules now go through [`cmh-sdk`](docs/cmh-sdk-review.md) (`=0.1.1`, MIT OR Apache-2.0)** in the new crate `hub-cmh`. Keys, knobs, rollers and faders are read without gaps, pictures are sent as JPEG in the size of the screen, and backlight and lights have commands. Tried on hardware on 2026-12-25: keys, pictures and backlight of the M4315, rotation, presses and lights of the M003K, rolling of the M032LE, lights of the M0064, faders and lights of the M005S, and rotation, presses, plain colour pictures and backlight of the M131E. The places of the three knobs, the places on the base lying down and upright pictures on the M131E were confirmed on 2026-12-26. Not confirmed yet: a base that stands.
- The key panel and the dial are switched to software control in native mode, also after a replug, and back at a normal end, including Ctrl+C, closing the console, signing out and shutting down, with or without a console window. Nothing is touched while the official software runs.
- `HidTransport` takes a closed list of commands (`DeviceCommand`) instead of raw reports. Firmware updates, permanent memory and factory data cannot be reached.
- `hub-probe --listen` lists what it will send and needs a code typed in its window before it opens a real module.
- `quirks.toml`: `M4315`, `M032LE` and `M131E` have no lights.
- Building needs Rust 1.88.

### Fixed
- **A virus scanner took `hub-daemon-background.exe` for malware.** All it did was start the engine without a window, which is what droppers do too. It is gone: `hub-daemon.exe` is a program without a console window itself, and writes to the terminal that it is started from. `--console` asks for that terminal while it serves. Autostart entries of older versions name the old file; switching autostart off and on corrects them.
- **The console said now and then that the engine cannot be reached, and came back by itself.** The engine closed the connection after every answer, so the browser made several new ones a second, and Windows left about one in a hundred of them unanswered. Connections now stay open. One that says nothing no longer holds up the others, and a request that is too big gets its answer instead of a broken connection.
- **The song on the dial looked different in the console.** The page was not allowed to show the cover, and moved a long title at a speed of its own. It now plays the pictures that the engine draws for the dial, in step with it (`GET /api/media/now-playing/face/<speed>`). Without a track it shows the icon of the action, as the dial does.
- **Films on the keys ran at about half their speed and kept one core busy.** The engine listed all programs before every picture, to see whether the official software runs. For pictures it now uses an answer of the last half second; every other command still asks each time.
- `taskkill` without `/F`, and any other program that asks politely, now ends the engine: it saves, releases held keys and gives the modules back. Before, it either found no window to ask or closed only the hidden window that waits for the end of the session.
- **Lost key presses on the M4315.** Listing the devices asked every module for its USB strings, many times a second, and the key panel drops or spoils key reports while it answers. The model now comes from the product ID, and the SDK lists the modules when Windows announces a change instead of every second. Found in the first recording on hardware; the keys have passed the test there since.
- `hub-probe` calls a spoiled report `damaged` instead of `redacted`, and does not list devices during a recording. `--ended-file` keeps the result of giving the modules back when the window is closed.

### Removed
- `ReportChunker`, `encode_render`, `RenderCommand` and `LedTargetType`, the normalized output format that no module understands.

### Added
- What is **left** of the accounts of Claude, Codex and Antigravity, each limit on its own (`claude_session`, `claude_week` and so on) or both together, with the time of the reset on the dial. `claude_usage` and `codex_usage` showed what was used of the fuller limit; they now show both.
- The key and the dial flash while Claude Code or Codex waits for the user. Free space of the system drive (`disk_free`).
- Quick panels for development, work with agents, monitoring, the office, games and a board of values, shown before they are applied, over this page or as a new one. The user can save own ones (`panels`). One button clears the 15 keys of a page.
- A key without an action that is set to show a value also gets one that fits, such as the task manager.
- When the limits of an account begin again (`claude_reset`, `codex_reset`, `antigravity_reset`).
- A key is set in two parts, what it shows and what it does, and every value that it can show is drawn as it will look.
- A set of keys and a page can be deleted above the picture, in the easy view too.
- `開始使用.cmd` and `沒有裝置先試用.cmd` start the program with a double click; the first start copies the settings of a test version.
- **An older engine rejects a configuration that uses the new values.** Keep a copy of the folder before going back.
- **Sequences can be built and not only recorded.** Steps can be added, copied, dragged and changed one by one: every action, waits, keys and buttons that stay down, clicks, moves and the wheel. The whole or a part of it repeats, so many times or until it is stopped (up to four parts inside each other). Pressing the key again stops it at once and lets go of everything. Longer sequences run on a thread of their own and keep no other key waiting.
- Recording listens in every window, with the mouse if wanted, and shows a red sign at the top of the screen all the time. Ctrl+F12, a click on the sign, five minutes or 1000 events end it. The keyboard and mouse hooks exist only during a recording.
- A library of parts: some steps under a name that several sequences use. Changing the part changes all of them.
- **An older engine rejects a configuration that uses the new steps, `mode`, `style` or the new actions.** Keep a copy of the folder before going back.
- Up to ten pages for a set of keys (`page_of`), with keys to turn them and a way back to the first one by itself.
- A key can show a value of the computer all the time (`key_faces`), or all of them while nobody uses the keys (`resting`): clock, date, volume, temperatures, load, memory, network, weather, the number of the page, and what Claude Code and Codex do.
- Weather from Open-Meteo, only after a place was chosen and while something shows it.
- Up to four uses for one knob, changed by pressing it, and turning it while it is held.
- Long press and double press. A key that switches between two outputs, or does two things in turn.
- A key flashes red for two seconds when its action has failed.
- Countdown, pomodoro and stopwatch on a key, and typing a stored text.
- The song that is playing, with its cover, on the dial. The icon of a program on the key that opens it.
- Screens and lights go off while the computer is locked, dark or asleep, and with a key.
- The direction of the pictures can be corrected by hand for each model (`picture_turns`).
- Keys change places by dragging them, and can be copied. Icon, colour, size and place of the name can be chosen (`style`). Four more ready-made sets.
- A complete backup in one file, and the last ten states of the settings to go back to.
- A wall across the fifteen keys: one picture or up to 30 seconds of film at 10, 15 (the usual) or 20 pictures a second, cropped in the browser and played by the engine until a key is pressed. That press only brings the icons back. Films that the browser cannot play are converted by Windows (`Windows.Media.Transcoding`), without extra programs.
- The dial shows for 1.5 seconds what a turn or press did, with the usual icon or a picture of the user (`moved_picture` in a binding).
- Colours for the lights of the knobs and faders, for each page of keys (`lights` in a profile). Lights without a colour are left alone. A light can also breathe, change slowly or show a rainbow (`effect`).
- The dial can show the time, the volume, temperatures of the processor and graphics card, load or memory by itself (`dial` in a profile). While a volume or brightness changes it shows the number. The processor is read from the thermal zone of Windows, the graphics card through NVML (NVIDIA only); neither needs administrator rights.
- Up to eight walls that take turns, or belong to one page of keys. The routes under `/api/wall` changed for it.
- Brightness of the M4315 and the M131E, and a lower one after a time without use.
- `launch_app` opens a program of the Start menu, a file or a folder. `set_brightness` and the new `step_brightness` change the screens of the computer (DDC/CI, and WMI for a built-in one).
- A fader with a volume (`SetPercent`) or `set_brightness` sets the level where it stands. Any other action happens once for a movement.
- Modules are detected while the page is open and shown as connected, preview only, or unknown. They can be arranged on the base by dragging, clicking or keyboard, exchanged when there is no room, and previewed while not connected. Places are remembered in the browser only.
- Modules can be turned, by button or with R, and sit only where their contacts meet the base (pad data from cmh-sdk 0.1.1), lying down or standing. Pictures, lights, click areas and gestures turn along while control numbers stay the same. Arrangements saved earlier are moved to the nearest place that fits.
- Trying controls inside the page, simulated from the saved settings without sending the engine anything to run.
- `GET`/`PUT /api/pictures`, `POST /api/pictures/resend` and `GET /api/activity`; the console shows what was pressed or turned, what it did and the volume.
- Optional `picture` of a binding. Older configurations load as they are; a copy is kept once before the first picture is saved. Exports and imports leave it out.
- `GET /api/devices` also returns `modules` (which of the six are connected) and `placement` per device; `POST /api/display/apply` returns `verified: false` and a message in native mode. Existing fields are unchanged.
- `hub-probe --control`: recording, test pictures, backlight and lights in one session that restores everything at the end.
- `THIRD_PARTY_NOTICES.md` with the licences of the Rust crates and of the console's pictures and icons, also in the portable ZIP and in the console's 關於 view.
- **Modular 15-crate pure-Rust workspace**:
  - `hub-hal`: dynamic HID capability abstraction, `config/quirks.toml` loader, and built-in 6-module `VirtualHubTransport`.
  - `hub-modules`: 6-module `ModuleRegistry`, `MultiFaderPickupManager` soft-takeover filter, and `DisplaySyncPipeline` with frame cache.
  - `hub-display`: integer center-crop/contain scaling, `RGB565`/`RGBA8` conversion, pure-Rust PNG/GIF decoding with decompression-bomb limits, animated frame scheduler, and 128-bit `FrameCache`.
  - `hub-actions` & `hub-macros`: everyday desktop actions (hotkeys, media, audio, URLs, app launch, brightness, profile switch), flat multi-action sequences, recorded macros, mid-run cancellation, and automatic anti-stuck-key release.
  - `hub-flow`: decoupled event router, atomic dual-backup profile persistence (`profiles.json` + `.prev.json`), revision conflict guard, and foreground-app auto-profile switching with manual fallback.
  - `hub-profiles`: two-stage community profile import review (`ProfileImportInspector`) with plain-language risk reports, forged-consent protection, Win+Enter Run-box macro detection, and `export_verified_clean` deep sanitizer.
  - `hub-integrations`: pure-Rust zero-async-runtime OBS WebSocket v5 client (RFC 6455 loopback runner), Discord Local RPC and Streamlabs Desktop named-pipe runners, Twitch Helix offline client, and `SecretStore` + Windows Credential Manager `OsSecretStore`.
  - `hub-tray` & `hub-autostart`: zero-WebView bilingual tray menu controller, single-instance mutex (`Local\masterhub-rs-daemon`), zero-UAC `HKCU\...\Run` autostart manager, and allowlist-only de-identified diagnostic bundle.
  - `hub-win32`: user-mode dynamic `HidP_GetCaps` HID discovery, salted opaque logical IDs, Windows Core Audio (system, foreground app, named app, named endpoint, default output switcher), `SendInput` hotkeys/media, basename-only foreground window monitor, gentle official-software coexistence probe, and native `Shell_NotifyIconW` tray icon.
  - `hub-probe`: de-identified hardware scan & JSONL report capture CLI.
  - `hub-plugins`: Phase 2 third-party plugin manifest validator and JSON-RPC 2.0 protocol contracts (preview-only; does not load external code).
  - `hub-daemon` + `app/`: lightweight loopback HTTP/JSON IPC engine and browser-based 6-module visual block console (Traditional Chinese) with zero WebView overhead when closed.
- **Portable Windows packaging & 3-job CI**:
  - `scripts/package-windows.ps1` and `scripts/start-masterhub.ps1` (portable ZIP + SHA-256 checksums, windowless background launch, single-instance focus).
  - `.github/workflows/ci.yml` (`public-safety`, `linux-check`, `rust-check`) and `.github/workflows/release.yml`.
  - `scripts/check-public-safety.py` and `.githooks/pre-commit` clean-room and de-identification safety gate.

### Fixed
- Keys pressed between two reads are no longer missed, and a lost release cannot leave a hotkey held.
- `3xKnob, 2x2` is recognized as `M003K`. The USB product ID is checked before the name, which is garbled while the key panel is in its built-in mode.
- Correctly identified physical `M4315` (`15xKey w/ IPS, 4x3`) instead of misclassifying it as `M131E` during real Windows HID enumeration.
- Shared a single `Win32HidTransport` instance between the native HID polling loop and HTTP server so device disconnect events reliably invalidate display frame caches.
- Fixed a panic in `hub-macros` path scrubbing when a full-width space (`U+3000`) preceded a home path.
