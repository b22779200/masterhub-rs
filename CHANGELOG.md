# Changelog

All notable changes to `masterhub-rs` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- Rebuilt the browser console around a picture of one base with its modules, in an easy and an advanced view: block picker, page thumbnails, ready-made sets, undo, and a queue that reports a change as saved only after the engine confirmed it. All former settings moved to the advanced view ([old-to-new map](docs/ui-redesign/feature-map.md)).
- The keys of the M4315 show the icon and name of what they do, or a picture of the user, without the browser being open. The engine keeps the pictures beside the configuration, sends only what changed, and draws everything again after a replug, a restart or a pause. It never sends pictures to the dial (M131E) until their direction is confirmed on hardware.
- Pictures of any usual size (PNG, JPG, WebP, GIF, BMP, up to 20 MB) are cropped and scaled in the browser.
- Changing the volume of the computer shows the volume bar of Windows and ends at the exact value.
- **Real modules now go through [`cmh-sdk`](docs/cmh-sdk-review.md) (`=0.1.1`, MIT OR Apache-2.0)** in the new crate `hub-cmh`. Keys, knobs, rollers and faders are read without gaps, pictures are sent as JPEG in the size of the screen, and backlight and lights have commands. Tried on hardware on 2026-12-25: keys, pictures and backlight of the M4315, rotation, presses and lights of the M003K, rolling of the M032LE, lights of the M0064, faders and lights of the M005S, and rotation, presses, plain colour pictures and backlight of the M131E. Not confirmed yet: the direction of pictures on the M131E, the corrected places of the three knobs, and the places on the base.
- The key panel and the dial are switched to software control in native mode, also after a replug, and back at a normal end, including Ctrl+C, closing the console, signing out and shutting down, with or without a console window. Nothing is touched while the official software runs.
- `HidTransport` takes a closed list of commands (`DeviceCommand`) instead of raw reports. Firmware updates, permanent memory and factory data cannot be reached.
- `hub-probe --listen` lists what it will send and needs a code typed in its window before it opens a real module.
- `quirks.toml`: `M4315`, `M032LE` and `M131E` have no lights.
- Building needs Rust 1.88.

### Fixed
- `taskkill` without `/F`, and any other program that asks politely, now ends the engine: it saves, releases held keys and gives the modules back. Before, it either found no window to ask or closed only the hidden window that waits for the end of the session.
- **Lost key presses on the M4315.** Listing the devices asked every module for its USB strings, many times a second, and the key panel drops or spoils key reports while it answers. The model now comes from the product ID, and the SDK lists the modules when Windows announces a change instead of every second. Found in the first recording on hardware; the keys have passed the test there since.
- `hub-probe` calls a spoiled report `damaged` instead of `redacted`, and does not list devices during a recording. `--ended-file` keeps the result of giving the modules back when the window is closed.

### Removed
- `ReportChunker`, `encode_render`, `RenderCommand` and `LedTargetType`, the normalized output format that no module understands.

### Added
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
  - `hub-daemon` + `hub-daemon-background` + `app/`: lightweight loopback HTTP/JSON IPC engine and browser-based 6-module visual block console (Traditional Chinese) with zero WebView overhead when closed.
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
