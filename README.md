# masterhub-rs

[![繁體中文](https://img.shields.io/badge/%E8%AA%9E%E8%A8%80-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-2563eb?style=for-the-badge)](README.zh-TW.md)

**English** | [繁體中文](README.zh-TW.md)

[![CI](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/b22779200/masterhub-rs?include_prereleases&label=release)](https://github.com/b22779200/masterhub-rs/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20Linux%20Core%20CI-lightgrey.svg)](#six-module-support--hardware-verification)
[![Footprint](https://img.shields.io/badge/Zero%20Electron-~2.3%20MiB%20EXE%20%7C%20Zero%20UAC-10b981.svg)](#why-it-exists)

**An unofficial, clean-room, pure-Rust controller for the Cooler Master MasterHUB modular desk console.**
Single windowless background engine decoupled from a zero-install browser UI — zero Electron, zero UAC elevation, zero cloud account lock-in, and a built-in 6-module virtual playground so anyone can explore and configure everything without hardware.

> [!NOTE]
> **Unofficial Community Project & Trademark Disclaimer**: `masterhub-rs` is an independent open-source project and is **not** affiliated with, endorsed by, or sponsored by Cooler Master Technology Inc. All product names and trademarks belong to their respective owners. No proprietary binaries, DLLs, ASAR archives, or vendor source code are included in this repository.

![MasterHub visual console overview showing the 6-module magnetic base, 15-key LCD deck, IPS dial clock, RGB 3-knob encoder, dual roller, 5-fader tray, and intuitive settings panel](docs/images/hero-overview.png)

---

## Contents

- [Why It Exists](#why-it-exists)
- [Feature Showcase (`v0.1.0-preview.5`)](#feature-showcase-v010-preview5)
  - [Visual Magnetic Base & Profiles](#visual-magnetic-base--profiles)
  - [Smart Live Keys & IPS Display Dial](#smart-live-keys--ips-display-dial)
  - [15-Screen Puzzle Wall & Reactive RGB Lights](#15-screen-puzzle-wall--reactive-rgb-lights)
  - [Precision Gestures, Macros & Hardware-Free Try Mode](#precision-gestures-macros--hardware-free-try-mode)
  - [Creator Integrations & Safe Sharing / Backup](#creator-integrations--safe-sharing--backup)
- [Six-Module Support & Hardware Verification](#six-module-support--hardware-verification)
- [30-Second Quick Start](#30-second-quick-start)
- [Architecture & Clean-Room Safety Guarantees](#architecture--clean-room-safety-guarantees)
- [Documentation Index](#documentation-index)
- [Build & Contribute](#build--contribute)
- [License & Third-Party Notices](#license--third-party-notices)

---

## Why It Exists

Hardware desk controllers run in the background all day — they shouldn't eat hundreds of megabytes of RAM, demand administrator privileges, or risk bricking devices.

| Design Goal | How `masterhub-rs` Approaches It |
| --- | --- |
| **Ultra-Light Pure-Rust Engine** | Single windowless `hub-daemon.exe` (~2.28 MiB release binary; ~1.63 MiB private memory / ~10.08 MiB idle working set measured on a Windows dev machine in virtual mode — see [cmh-sdk-review.md](docs/cmh-sdk-review.md)). Zero Electron, zero embedded WebView: closing the browser console frees 100% of UI memory immediately. |
| **Zero UAC & Zero Account Lock-In** | Portable Windows x64 ZIP with no installer, no Windows service, no admin elevation, no telemetry, and no mandatory login. Optional autostart uses standard per-user `HKCU\...\Run`. |
| **Hardware-Safe Closed Command List** | `HidTransport` accepts only a closed enum (`DeviceCommand`: key/dial JPEG images, backlight, RGB lights). Firmware update, flash write, and factory reset commands cannot be sent. On normal exit, Ctrl+C, sign-out, or shutdown, screens automatically return to built-in mode and held keys are released. Never touches hardware while official software is running. |
| **6-Module Virtual Playground** | Built-in `VirtualHubTransport` simulates all six modules out of the box. Design profiles, test macros, and spin virtual knobs/faders directly in your browser before plugging in hardware. |

---

## Feature Showcase (`v0.1.0-preview.5`)

> Note: All features below reflect the live `v0.1.0-preview.5` implementation. The console speaks English, Traditional Chinese, Simplified Chinese, Japanese and German (the pictures show Traditional Chinese): MasterHub follows the language of Windows, and you can choose another one at the top right. See [docs/languages.md](docs/languages.md) to add yours.

### Visual Magnetic Base & Profiles

- **Board Builder**: Lists every arrangement of your modules that fits and gets power, and guides you through building it step by step. Saved arrangements can switch the key set by themselves.
- **Ten Icon Styles**: Circuit, Steel, Two-tone, Titanium, Arcade, Compass, Critters, Gale, Gauge and Folded light, each with its own backgrounds and icons for all keys at once.
- **Automatic Placement & Orientation Tracking**: Detects connected modules, their grid coordinates, and mounting rotations on a physical base lying flat, updating the visual layout and automatically rotating key/dial artwork upright. Also supports manual drag-and-drop, rotation (`R`), and previewing unconnected modules. *(Standing-base orientation is implemented in UI/SDK but not yet hardware-confirmed.)*
- **Easy & Advanced Dual Views**: Start cleanly in **Easy View** for everyday keys, dial faces, lights, and quick panels; switch to **Advanced View** for multi-step macros, OBS/Discord/Streamlabs connections, safe profile import/export, diagnostics, and full module status.
- **Quick Panels & Saved Panels**: Apply curated 15-key layouts (**Dev**, **AI Workbench**, **PC Monitor**, **Office**, **Gaming**, **Info Board**, plus 7 classic presets) with full preview before applying — overwrite the current page or append as a new page, or save up to 30 custom panels locally.
- **Multi-Page Sets & Auto-Profile Switching**: Expand any profile set up to **10 pages** with dedicated page-turn keys and optional auto-return to Page 1 after pressing a key. Bind profile sets to foreground Windows process basenames (e.g., `obs64.exe`, `Code.exe`) to switch automatically and fall back when you leave.
- **Effortless Editing**: Drag keys to swap (hold `Ctrl` to copy), `Ctrl+C` / `Ctrl+V` across pages or profiles, up to 50-step in-session Undo, and automatic confirmation only after the daemon commits changes.

### Smart Live Keys & IPS Display Dial

Turn any `M4315` LCD key or the `M131E` circular IPS dial into a live desktop telemetry widget — rendered directly by the Rust daemon even when the browser is closed.

![Live telemetry keys and IPS display dial showing clock, date, CPU and GPU temperatures, system load, memory, disk free space, network speed, Claude and Codex status and quotas, active Pomodoro countdown, and the live face picker](docs/images/live-keys-and-dial.png)

- **System & Environment Telemetry**: Live clock, date, system volume, CPU/GPU temperature & utilization, memory usage, system drive free space (GB), network download/upload speed, page number, and opt-in Open-Meteo weather (fetches only after you pick a location and only while a key/dial displays weather). *(CPU temp reads Windows thermal zones; GPU temp/load uses NVIDIA NVML without admin rights — AMD/Intel GPU temps are not yet supported.)*
- **AI Agent Status & Remaining Quotas**: Monitor **Claude Code** and **Codex** live agent state (`running`, `waiting`, `done`, `idle`), with full-key/dial amber flashing when an agent is waiting for your confirmation. Track remaining **5-hour** and **weekly** quotas plus reset times for **Claude**, **Codex**, and **Antigravity** (asked directly from each official CLI; several accounts and the update interval can be set, and no credentials are read or stored).
- **Now Playing Media Marquee**: Show the currently playing track title and album cover on the `M131E` dial via Windows GSMTC with configurable marquee speed (`slow`, `normal`, `fast`, `off`), synchronized between the browser preview and the physical dial.
- **Timers, Pomodoro & Stopwatch**: Built-in Pomodoro (focus/break), custom countdown (flashes module & base LEDs when finished), and stopwatch (press to start/pause, long-press to reset) right on any key.
- **Custom Artwork, Animated GIFs & Real App Icons**: Crop and zoom static images (`PNG`, `JPG`, `WebP`, `GIF`, `BMP` up to 20 MB), upload **single-key animated GIFs** (up to 1.5 MB), customize icon/background/text placement, automatically extract real Windows icons for launched apps, and see red visual alerts on mute or failed actions.

### 15-Screen Puzzle Wall & Reactive RGB Lights

![15-screen dynamic puzzle wall preview with panoramic aurora artwork across all 15 LCD keys alongside glowing RGB base and 3-knob encoder](docs/images/wall-and-lights.png)

- **15-Screen Dynamic Puzzle Wall**: Span a static image or up to **30 seconds of video** (`10` / `15` / `20` FPS) across all 15 `M4315` LCD keys with accurate inter-key gap cropping. Supports `MP4`, `MOV`, `WebM`, and `GIF` directly, plus automatic Windows conversion (`Windows.Media.Transcoding`) for `WMV`, `AVI`, and more without external tools.
- **Multi-Wall Rotation & Wake-on-Press**: Store up to **8 walls**, schedule timed cycling or bind walls to specific profile sets, and configure idle auto-resume. Pressing any key during wall playback or idle resting dashboard **only wakes your key icons** — never misfiring an action.
- **Reactive RGB Lighting**: Configure per-profile lighting for the **M0064 Base**, **M003K 3-Knob**, and **M005S 5-Fader** — choose steady color, breathing, slow color cycling, rainbow, **temperature-reactive (`by_temperature`)**, or **volume-reactive (`by_volume`)**.
- **Screen Brightness & Away Auto-Dark**: Adjust `M4315` / `M131E` backlight levels, set idle auto-dimming, dim external PC monitors via DDC/CI, automatically turn off all device screens and LEDs when Windows locks or sleeps, or bind a one-tap **Screens Off** key.

### Precision Gestures, Macros & Hardware-Free Try Mode

![Interactive Try Mode simulating 15-key LCD presses, dual roller scrolling, and 5 RGB faders controlling system volume, microphone, Spotify, Discord, and monitor brightness with real-time simulated PC meters and activity log](docs/images/try-mode-and-macros.png)

- **Interactive "Try It Out" Simulator (`試按看看`)**: Click keys, spin knobs/rollers, and drag all 5 faders directly inside the browser console. A simulated PC dashboard displays live volume/brightness meters, OBS/playback state badges, floating feedback bubbles, and an action log — without touching your real system or hardware.
- **Zero-Latency Gestures & Multi-Mode Knobs**: Single press fires immediately with zero delay when no secondary gesture is configured; optionally split keys and knobs into **press**, **long press**, and **double press**, or alternate between two actions. Give any `M003K` / `M131E` knob up to **4 switchable modes** (cycled by pressing) plus **hold-and-turn** bindings.
- **Direct-Level 5-Fader Mixing & One-Click Audio Switching**: Map each `M005S` fader to system volume, microphone, an individual running app (e.g., `Spotify.exe`, `Discord.exe`), or screen brightness where the level follows exact physical position. Switch Windows default audio outputs with a dedicated key or toggle cleanly between speakers and headset (`SwapDefaultOutput`).
- **Clipboard-Free Text Typing**: Type frequently used text snippets (up to 500 characters, preserving line breaks) directly into the active window without touching your clipboard; text content is automatically wiped on clean profile export.
- **Macro Recorder, Visual Sequence Builder & Snippet Library**: Record global keyboard + mouse sequences (with an always-on-top red recording indicator, `Ctrl+F12` stop, 5-minute / 1,000-event cap, and OS hooks active strictly during recording), edit steps with drag-and-drop and up to 4 nested repeat loops, share reusable steps via the **Snippet Library** (up to 100 snippets), and cancel running sequences immediately by pressing the key again with guaranteed anti-stuck-key release.

### Creator Integrations & Safe Sharing / Backup

- **Zero-Async-Runtime Local Integrations**: Control **OBS Studio** (WebSocket v5), **Discord** (local RPC named pipe), and **Streamlabs Desktop** (local named pipe), plus Windows GSMTC media transport and a Twitch Helix offline client. Passwords and tokens are stored solely in **Windows Credential Manager (`OsSecretStore`)** — never written to `profiles.json` and never echoed back by APIs.
- **Safe Community Profile Sharing**: **Clean Export** (`export_verified_clean`) strips personal paths, secrets, custom images, and typed text snippets. **Two-Stage Safe Import** (`ProfileImportInspector`) ignores forged consent flags and shows a plain-language risk review for external executables, plugins, and `Win+Enter` Run-box macro chains before you choose `safe_only` or `approve_all`.
- **Full `.mhbackup` Backup & State Rollback**: Export and restore everything in one integrity-checked `.mhbackup` file — profiles, custom key pictures/GIFs, and all puzzle walls — plus automatic rollback to the last **10** configuration snapshots.

---

## Six-Module Support & Hardware Verification

Hardware communication runs through the audited [`cmh-sdk`](docs/cmh-sdk-review.md) (`=0.1.1`, MIT OR Apache-2.0) in crate `hub-cmh`. We report software features and real-hardware verification honestly and separately:

| Module | Role | Capabilities in `masterhub-rs` | Real Windows Hardware Status (`v0.1.0-preview.1`) |
| --- | --- | --- | --- |
| **M0064** | Base Hub & RGB | 6×4 magnetic grid, RGB lighting (steady, breathing, cycling, rainbow, temp/volume reactive), orientation reporting | **Verified (2026-12-25 / 26)**: HID enumeration, base lights, and flat-base module placement confirmed. *Standing-base rotation direction not yet confirmed.* |
| **M4315** | 15-Key LCD (`4×3`) | 15 LCD keys (72×72 JPEG), press/long/double gestures, live telemetry faces, custom images/GIFs, 15-screen puzzle wall, backlight | **Verified (2026-12-25)**: HID enumeration, lossless key presses, key images, and backlight confirmed. *No module LEDs. Multi-hour puzzle wall endurance untested.* |
| **M131E** | IPS Display Dial (`2×2`) | 240×240 round IPS screen, live gauges / clock / now-playing marquee / AI status, 4-mode switching, hold-and-turn, action flash, backlight | **Verified (2026-12-25 / 26)**: Rotation, press, images, backlight, and automatic image rotation when mounted turned confirmed. *No module LEDs.* |
| **M003K** | 3-Knob Encoder (`2×2`) | 3 rotary encoders (indices: 0 lower-left, 1 lower-right, 2 top), 4-mode switching, hold-and-turn, per-knob RGB rings | **Verified (2026-12-25 / 26)**: Rotation, direction, press, knob index mapping, and lights confirmed. *Dynamic RGB effects (rainbow/cycling/breathing) not yet hardware-tested.* |
| **M032LE** | Dual Roller (`4×1`) | 2 scroll rollers (up/down separate bindings for volume, brightness, or custom actions) | **Verified (2026-12-25)**: HID enumeration and rolling input confirmed. *No write commands or module LEDs.* |
| **M005S** | 5-Fader Slider (`4×2`) | 5 direct-level faders (0–100, left to right) for system/mic/per-app volume or brightness, plus per-fader RGB strips | **Verified (2026-12-25)**: All 5 faders (0–100, zero crosstalk) and lights confirmed. *Direct-level live mapping & dynamic RGB effects not yet fully hardware-tested.* |

> [!IMPORTANT]
> **Known Limitations & Unconfirmed Items** (also listed transparently in the console's *「還不能用的功能」* view):
> - GPU temperature/load currently supports **NVIDIA (NVML)** only (AMD / Intel GPUs show `--`).
> - Standing base orientation, real OS sign-out/shutdown (tested via simulated Windows messages so far), laptop built-in WMI screen brightness, overhanging modules beyond base edges, and multi-hour continuous video puzzle walls are not yet confirmed on physical hardware.
> - Want to help test safely on your own unit? Run `hub-probe --scan` and open a [Hardware Capture Issue](https://github.com/b22779200/masterhub-rs/issues/new?template=hardware_capture.yml) — see [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md).

---

## 30-Second Quick Start

### Option A: Installer for Windows x64

Download `MasterHub-Setup-x64.exe` from [Releases](https://github.com/b22779200/masterhub-rs/releases), exit the official vendor software and double-click it. It installs for the current user without administrator rights, updates in place, keeps your settings, and can be removed from **Settings → Apps** as *MasterHub (masterhub-rs)*. MasterHub opens in a window of its own; the first time you close it, you choose whether it keeps running beside the clock or quits completely.

### Option B: Portable Windows x64 ZIP (No Rust or Installer Required)

1. Download `masterhub-rs-windows-x64.zip` and `SHA256SUMS.txt` from [Releases](https://github.com/b22779200/masterhub-rs/releases).
2. Verify the SHA-256 checksum and extract the ZIP to any folder (do not run directly from inside the ZIP):
   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```
3. Launch with a double-click:
   - **`開始使用.cmd`** — Connect to real MasterHUB modules (exit the official vendor software first).
   - **`沒有裝置先試用.cmd`** — Start the 6-module virtual playground with zero hardware attached.

> [!WARNING]
> Preview releases are marked *Pre-release* and are **not code-signed**, so Windows SmartScreen or antivirus tools may prompt before the first launch. Closing the window leaves the lightweight background daemon running unless you choose otherwise; exit cleanly with **「完全結束」** in the window or the system tray so held keys are released and screens return to built-in mode.

Prefer PowerShell with custom flags?

```powershell
# Virtual 6-module playground (opens http://127.0.0.1:17890 automatically)
powershell -NoProfile -File .\scripts\start-masterhub.ps1

# Native hardware + Windows system tray (exit official vendor software first)
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray

# Custom loopback port if 17890 is already in use
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

### Option C: Run Directly from Source

Requires Rust `1.88+` (MSVC on Windows).

```powershell
cargo run -p hub-daemon -- --serve --mode virtual
# Open http://127.0.0.1:17890 in your browser
```

---

## Architecture & Clean-Room Safety Guarantees

The workspace is split into **15 decoupled pure-Rust crates** so hardware quirks stay isolated at the bottom layer and never leak into routing, macros, or UI logic:

```mermaid
flowchart LR
    UI["app/ Browser Console<br/>(Zero WebView when closed)"] <-->|Loopback HTTP/JSON| Daemon["hub-daemon"]
    Daemon --> Tray["hub-tray & hub-autostart"]
    Daemon --> Profiles["hub-profiles<br/>(Safe Import & Clean Export)"]
    Daemon --> Flow["hub-flow & hub-macros<br/>(Routing, Auto-Profile, Anti-Stuck-Key)"]
    Flow --> Actions["hub-actions & hub-integrations<br/>(OBS v5, Discord, Streamlabs, Twitch)"]
    Flow --> Plugins["hub-plugins<br/>(Phase 2 Manifest Validator)"]
    Daemon --> Modules["hub-modules & hub-display<br/>(6-Module Codecs, PNG/GIF to JPEG)"]
    Modules --> HAL["hub-hal & config/quirks.toml"]
    HAL --> Cmh["hub-cmh<br/>(Real modules via cmh-sdk)"]
    Cmh --> Win32["hub-win32<br/>(HID discovery, Core Audio, SendInput)"]
```

<details>
<summary><strong>15-Crate Workspace Breakdown</strong></summary>

| Crate | Responsibility |
| --- | --- |
| `hub-hal` | Dynamic HID capability abstraction, closed `DeviceCommand` allowlist, `config/quirks.toml` loader, 6-module `VirtualHubTransport` |
| `hub-modules` | 6-module `ModuleRegistry`, 5-fader soft-takeover filter, `DisplaySyncPipeline` |
| `hub-display` | Integer crop/contain scaling, `RGB565`/`RGBA8`/JPEG encoding, safe PNG/GIF decoding with bomb limits, frame scheduler, 128-bit `FrameCache` |
| `hub-actions` | Desktop actions (media, audio, hotkeys, URLs, app launch, brightness, timers, text typing, profile/page switch) & safety classification |
| `hub-macros` | Multi-action sequences, nested loops, snippets, recorded macros, mid-run cancellation & anti-stuck-key release |
| `hub-flow` | Event dispatcher, atomic dual-backup profile store (`profiles.json` + `.prev.json`), foreground auto-profile switching |
| `hub-profiles` | Two-stage community profile import inspector (`ProfileImportInspector`) & deep `export_verified_clean` sanitizer |
| `hub-integrations` | Zero-async-runtime local OBS WebSocket v5 (RFC 6455), Discord RPC & Streamlabs named pipes, Twitch Helix offline client, `OsSecretStore` |
| `hub-tray` | Zero-dependency bilingual tray menu & safe-shutdown state machine |
| `hub-autostart` | Single-instance mutex (`Local\masterhub-rs-daemon`), zero-UAC `HKCU\...\Run` autostart, allowlist-only diagnostics |
| `hub-cmh` | Physical module transport via audited [`cmh-sdk`](docs/cmh-sdk-review.md): input, JPEG screens, backlight, lights, clean release on exit |
| `hub-win32` | User-mode HID discovery, salted opaque IDs, Core Audio (system/app/endpoint/switcher), `SendInput`, foreground basename monitor, native tray |
| `hub-plugins` | Phase 2 third-party plugin manifest validator & JSON-RPC 2.0 contracts (preview-only; executes no external code) |
| `hub-probe` | De-identified hardware scan, JSONL capture & guided hardware tests with explicit confirmation before opening real modules |
| `hub-daemon` | Windowless loopback HTTP/JSON server, static `app/` host, live telemetry & puzzle wall playback engine |

</details>

### Security & Clean-Room Commitments

- **Closed Device Command Allowlist**: `hub_hal::DeviceCommand` restricts all hardware writes to JPEG screen frames, backlight levels, and non-persistent RGB LEDs (`persist = 0`). Firmware flashing, permanent flash writes, and factory resets are unreachable by construction and verified by automated tests.
- **Strict Loopback IPC & Browser Hardening**: Binds strictly to `127.0.0.1` with `Host` / `Origin` checks, strict Content-Security-Policy (no inline styles/scripts), and request body/header limits. Never expose to LAN/WAN.
- **Credential & Privacy Isolation**: Integration secrets stay in Windows Credential Manager; weather queries are strictly opt-in; diagnostics and exports automatically scrub user paths, hardware serials, and tokens.
- **Automated Public Safety Gate**: `.githooks/pre-commit` and CI run [`scripts/check-public-safety.py`](scripts/check-public-safety.py) to block personal home paths, raw USB/HID instance paths, secrets, and forbidden proprietary binaries. See [SECURITY.md](SECURITY.md) for vulnerability reporting.

---

## Documentation Index

| Document | Topic |
| --- | --- |
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | Step-by-step usage guide, live faces, puzzle wall, macros, OBS/Discord/Streamlabs, and troubleshooting: [English](docs/USER_GUIDE.en.md), [简体中文](docs/USER_GUIDE.zh-Hans.md), [日本語](docs/USER_GUIDE.ja.md), [Deutsch](docs/USER_GUIDE.de.md), 繁體中文 |
| [docs/cmh-sdk-review.md](docs/cmh-sdk-review.md) | `cmh-sdk` 0.1.1 security audit, hardware test matrix, memory measurements, and exact HID command table |
| [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md) | Safely recording de-identified 6-module HID captures with `hub-probe` |
| [docs/daemon-ipc.md](docs/daemon-ipc.md) | Loopback HTTP/JSON IPC specification and security boundaries |
| [docs/daemon-console-integration.md](docs/daemon-console-integration.md) | Tray, icon preview, safe import, and creator integration design |
| [docs/windows-native-background.md](docs/windows-native-background.md) | Native Windows tray, HID hot-plug loop, and windowless background startup |
| [docs/windows-foreground-and-app-audio.md](docs/windows-foreground-and-app-audio.md) | Foreground process basename detection and per-app Windows Core Audio control |
| [docs/audio-routing.md](docs/audio-routing.md) | 5 audio targets and one-click default output switching (`SwitchDefaultOutput`) |
| [docs/module-codecs-and-hid-io.md](docs/module-codecs-and-hid-io.md) | 6-module codec registry, LED mapping, and physical HID I/O |
| [docs/display-sync.md](docs/display-sync.md) | `M4315` / `M131E` display rendering, GIF scheduling, and frame cache pipeline |
| [docs/plugin-sdk.md](docs/plugin-sdk.md) | Phase 2 third-party plugin manifest schema and security contract |
| [CHANGELOG.md](CHANGELOG.md) | Full release history |

---

## Build & Contribute

Prerequisites on Windows: Rust stable `1.88+` (MSVC), Visual Studio C++ Build Tools, Python 3, Git. Linux runs all portable workspace checks and tests (`linux-check` in CI).

```powershell
git config core.hooksPath .githooks
python scripts/check-public-safety.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build portable Windows x64 ZIP + SHA256SUMS.txt into dist/ (gitignored)
powershell -NoProfile -File .\scripts\package-windows.ps1
```

Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening a pull request.

---

## License & Third-Party Notices

Dual-licensed under either **[MIT](LICENSE-MIT)** or **[Apache-2.0](LICENSE-APACHE)**, at your option.

Third-party crates and console assets retain their original licenses — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (also bundled in the portable ZIP and viewable inside the console's *關於* page), including:
- The console draws the base and five modules in SVG from `app/device-spec.json`. The arrangement panel shows 27 logical contacts with photo-estimated physical positions.
- Contact pad layout & module geometry from [cmh-sdk](https://github.com/infinitygp/cmh-sdk) (MIT)
- UI icons from [Lucide](https://lucide.dev) (ISC, with Feather derivatives under MIT)

*Cooler Master and MasterHUB are trademarks of Cooler Master Technology Inc. This project is an independent community effort with no official affiliation or endorsement.*
