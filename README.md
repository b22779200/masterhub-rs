# masterhub-rs

[![CI](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20Linux%20CI-lightgrey.svg)](#six-module-compatibility--%E5%85%AD%E6%A8%A1%E7%B5%84%E7%9B%B8%E5%AE%B9%E7%8B%80%E6%85%8B)

**An unofficial, clean-room, pure-Rust controller for Cooler Master MasterHUB.**  
Lightweight background daemon decoupled from the browser console — zero Electron, zero UAC elevation, zero account lock-in, and built-in 6-module simulation so anyone can try it without hardware.

**非官方、純淨室開發的 Cooler Master MasterHUB 純 Rust 開源控制工具。**  
純 Rust 輕量背景引擎與設定介面徹底分離——無 Electron、免系統管理員（零 UAC）、免綁定帳號、關閉控制台即釋放頁面記憶體，內建六模組虛擬硬體，沒有實體裝置也能 5 秒體驗。

> **Disclaimer / 免責聲明**：This is an independent community project and is not affiliated with, endorsed by, or sponsored by Cooler Master Technology Inc. Product names and trademarks belong to their respective owners. No proprietary binaries, DLLs, ASAR archives, or extracted vendor source code are included in this repository.

---

## Contents / 目錄

- [Why masterhub-rs? / 為什麼打造這個專案](#why-masterhub-rs--%E7%82%BA%E4%BB%80%E9%BA%BC%E6%89%93%E9%80%A0%E9%80%99%E5%80%8B%E5%B0%88%E6%A1%88)
- [Quick Start / 5 秒快速試玩](#quick-start--5-%E7%A7%92%E5%BF%AB%E9%80%9F%E8%A9%A6%E7%8E%A9)
- [Six-Module Compatibility / 六模組相容狀態](#six-module-compatibility--%E5%85%AD%E6%A8%A1%E7%B5%84%E7%9B%B8%E5%AE%B9%E7%8B%80%E6%85%8B)
- [Architecture / 四層解耦與 15 Crate 架構](#architecture--%E5%9B%9B%E5%B1%A4%E8%A7%A3%E8%80%A6%E8%88%87-15-crate-%E6%9E%B6%E6%A7%8B)
- [Security & Privacy / 資安、去敏與零 UAC](#security--privacy--%E8%B3%87%E5%AE%89%E5%8E%BB%E6%95%8F%E8%88%87%E9%9B%B6-uac)
- [Documentation / 完整文件索引](#documentation--%E5%AE%8C%E6%95%B4%E6%96%87%E4%BB%B6%E7%B4%A2%E5%BC%95)
- [Roadmap / 路線圖](#roadmap--%E8%B7%AF%E7%B7%9A%E5%9C%96)
- [Build & Contribute / 從原始碼建置與貢獻](#build--contribute--%E5%BE%9E%E5%8E%9F%E5%A7%8B%E7%A2%BC%E5%BB%BA%E7%BD%AE%E8%88%87%E8%B2%A2%E7%8D%BB)

---

## Why masterhub-rs? / 為什麼打造這個專案

| Aspect / 面向 | `masterhub-rs` Design / 本專案設計 |
| --- | --- |
| **Background Footprint / 背景佔用** | Pure Rust daemon without embedded WebView; closing the browser console frees UI memory completely (design budget ~6–15 MiB; portable release build tested at ~2.18 MiB EXE / ~10 MiB working set on a dev machine — not a universal benchmark). |
| **Zero-Friction Setup / 傻瓜化防呆** | Portable Windows x64 ZIP, zero installer, zero UAC, zero cloud login; visual console (easy and advanced) with auto-save, undo, in-page try-out, multi-action sequences, key macro recorder, and one-click speaker/headset switching. |
| **Fault-Tolerant Hardware / 韌體容錯** | Never hardcodes HID report lengths or demands vendor usage pages; dynamically probes Windows `HidP_GetCaps` layered with external `config/quirks.toml`. |
| **Balanced Security / 資安與體感平衡** | Everyday media/volume/hotkey controls work immediately out of the box; imported community profiles show a one-time plain-language risk review before enabling external apps or plugins. |
| **Creator Integrations / 實況整合** | Zero-async-runtime local OBS WebSocket v5, Discord Local RPC & Streamlabs Desktop named pipes, Twitch Helix offline client, and Windows Credential Manager secret storage. |

---

## Quick Start / 5 秒快速試玩

### Option A: Portable Windows x64 ZIP / 免安裝啟動

Download `masterhub-rs-windows-x64.zip` and `SHA256SUMS.txt` from [Releases](https://github.com/b22779200/masterhub-rs/releases), verify the SHA-256 hash, extract to any folder, and double-click **`開始使用.cmd`** (real modules; exit the vendor software first) or **`沒有裝置先試用.cmd`** (no hardware needed). Previews are marked *Pre-release*, and the program is not code-signed, so Windows SmartScreen may ask before the first start.

The same from PowerShell:

```powershell
# Virtual 6-module playground (no hardware required, simulates actions safely)
powershell -NoProfile -File .\scripts\start-masterhub.ps1

# Native hardware + Windows system tray (exit official vendor software first)
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray

# Custom loopback port if 17890 is occupied by another program
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

- Opens `http://127.0.0.1:17890` automatically (up to 30 s wait). No Rust, Python, installer, or admin rights required.
- Settings are stored per mode/port under `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`.
- Single-instance protection prevents two daemons from fighting over USB HID; running the launcher again simply re-opens your active console (pass `-AllowMultipleInstances` only when intentionally running a second test instance).
- Closing the browser tab leaves the lightweight background engine running; exit cleanly from the system tray ("結束") to automatically release any held keys.

### Option B: Run from Source / 從原始碼直接執行

```powershell
cargo run -p hub-daemon -- --serve --mode virtual
# Open http://127.0.0.1:17890 in your browser
```

See [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for step-by-step usage, safe profile sharing, OBS/Discord/Streamlabs setup, and troubleshooting.

---

## Six-Module Compatibility / 六模組相容狀態

| Module / 模組 | Hardware Role / 定位 | Virtual Mode / 虛擬模擬 | Physical Windows Hardware / 實機現況 |
| --- | --- | --- | --- |
| **M0064** | Base Hub & RGB / 底座 | Full simulation & tests | Real Windows HID enumeration verified (`64/64/32`); lights verified on hardware (2026-12-25) with `cmh-sdk` |
| **M4315** | 15-Key LCD / 15 鍵螢幕 | Codec, PNG/GIF, display sync tests | Real Windows HID enumeration verified (`15xKey w/ IPS, 4x3`, `64/320/32`); keys, pictures and backlight verified on hardware (2026-12-25) with `cmh-sdk`; no lights |
| **M003K** | 3-Knob Encoder / 3 旋鈕 | Rotate/press codec tests | Recognized as `3xKnob, 2x2`; rotation, direction, presses and lights verified on hardware (2026-12-25) with `cmh-sdk`; index 0 is lower left, 1 lower right, 2 the single one on top, as in the notes of `cmh-sdk`, to be confirmed once more |
| **M032LE** | Dual Roller / 雙滾輪 | Roller codec tests | Real Windows HID enumeration verified (`64/64/32`); rolling verified on hardware (2026-12-25) with `cmh-sdk`; no lights |
| **M131E** | IPS Display Dial / IPS 旋鈕 | Rotate/press & display sync tests | Real Windows HID enumeration verified (`64/320/32`); rotation, presses, plain colour pictures and backlight verified on hardware (2026-12-25) with `cmh-sdk`; icons are sent and turned to match how the module is mounted, verified on 2026-12-26; no lights |
| **M005S** | 5-Fader Slider / 5 推桿 | Codec tests; a level goes where the fader stands | Faders (index 0–4 from left to right, 0–100, no crosstalk) and lights verified on hardware (2026-12-25) with `cmh-sdk` |

> **Honest verification boundary / 實機驗證說明**: Unit and integration tests validate software logic and synthetic reports, not physical firmware certification. Want to help verify your hardware safely? Run `hub-probe --scan` and open a [Hardware Capture Issue](https://github.com/b22779200/masterhub-rs/issues/new?template=hardware_capture.yml) — see [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md).

---

## Architecture / 四層解耦與 15 Crate 架構

Hardware quirks stay isolated at the bottom layer so firmware revisions never require rewriting routing, macros, or UI logic:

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
    HAL --> Cmh["hub-cmh<br/>(Real modules through cmh-sdk)"]
    Cmh --> Win32["hub-win32<br/>(HID discovery, Core Audio, SendInput)"]
```

| Crate | Responsibility / 職責 |
| --- | --- |
| `hub-hal` | Dynamic HID capability abstraction, the closed list of device commands, `quirks.toml` loader, 6-module `VirtualHubTransport` |
| `hub-modules` | 6-module `ModuleRegistry`, 5-fader soft-takeover, `DisplaySyncPipeline` |
| `hub-display` | Integer scaling, `RGB565`/`RGBA8`/JPEG encoding, safe PNG/GIF decoding, frame scheduler & 128-bit `FrameCache` |
| `hub-actions` | Desktop actions (media, audio, hotkeys, URLs, app launch, brightness, profile switch) & safety classification |
| `hub-macros` | Flat multi-action sequences, recorded macros, mid-run cancellation & anti-stuck-key release |
| `hub-flow` | Event dispatcher, atomic dual-backup profile store (`profiles.json` + `.prev.json`), foreground auto-profile switching |
| `hub-profiles` | Two-stage community profile risk review (`ProfileImportInspector`) & deep `export_verified_clean` sanitizer |
| `hub-integrations` | Local OBS WebSocket v5 (RFC 6455), Discord RPC & Streamlabs named pipes, Twitch Helix offline client, `OsSecretStore` |
| `hub-tray` | Zero-dependency bilingual (繁中/EN) tray menu & safe-shutdown state machine |
| `hub-autostart` | Single-instance mutex (`Local\masterhub-rs-daemon`), zero-UAC `HKCU\...\Run` autostart, allowlist-only diagnostics |
| `hub-cmh` | Real modules through [`cmh-sdk`](docs/cmh-sdk-review.md): input, pictures, backlight, lights; gives the modules back at the end |
| `hub-win32` | User-mode HID discovery, salted opaque IDs, Core Audio (system/app/endpoint/switcher), `SendInput`, foreground basename monitor, native tray |
| `hub-plugins` | Phase 2 third-party plugin manifest validator & JSON-RPC 2.0 contracts (preview-only; executes no external code) |
| `hub-probe` | De-identified hardware scan, JSONL capture and guided hardware tests; asks before it opens a real module |
| `hub-daemon` | Lightweight loopback HTTP/JSON server without a console window, static `app/` host |

---

## Security & Privacy / 資安、去敏與零 UAC

- **Loopback-only IPC**: Binds strictly to `127.0.0.1` with Host/Origin validation, body/header limits, and CSP. Never expose to LAN/WAN.
- **Zero UAC & Zero Telemetry**: Runs under standard user privileges with no installer, no Windows service, and no analytics.
- **Credential Isolation**: OBS passwords and Discord/Streamlabs tokens stay in Windows Credential Manager (`OsSecretStore`) — never written to `profiles.json` and never echoed back by APIs.
- **Balanced Community Sharing**: `hub-profiles` ignores untrusted consent flags, flags external executables/plugins (and Win+Enter Run-box macro chains) in plain language, and scrubs paths/tokens on export.
- **Automated Public Safety Gate**: `.githooks/pre-commit` and CI run `scripts/check-public-safety.py` to block personal paths, raw USB instance paths, serials, secrets, and proprietary vendor binaries.

See [SECURITY.md](SECURITY.md) for vulnerability reporting guidelines.

---

## Documentation / 完整文件索引

| Document | Topic / 說明 |
| --- | --- |
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | 繁中／英文快速上手指南、安全分享、OBS/Discord/Streamlabs 與故障排除 |
| [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md) | 使用 `hub-probe` 安全錄製實機 6 模組去敏封包指南 |
| [docs/daemon-ipc.md](docs/daemon-ipc.md) | 本機 Loopback HTTP/JSON API 規格與安全邊界 |
| [docs/daemon-console-integration.md](docs/daemon-console-integration.md) | 系統匣、圖示預覽、安全匯入與 OBS/Discord/Streamlabs 控制台整合說明 |
| [docs/windows-native-background.md](docs/windows-native-background.md) | Windows 原生系統匣、背景 HID 熱插拔迴圈與無黑窗啟動 |
| [docs/windows-foreground-and-app-audio.md](docs/windows-foreground-and-app-audio.md) | Windows 前景程式 basename 偵測與個別 App 音訊控制 |
| [docs/audio-routing.md](docs/audio-routing.md) | 5 種音訊目標與一鍵切換預設輸出（`SwitchDefaultOutput`）技術說明 |
| [docs/module-codecs-and-hid-io.md](docs/module-codecs-and-hid-io.md) | 6 模組編解碼註冊表、LED 類型映射、實機連線與軟體控制 |
| [docs/cmh-sdk-review.md](docs/cmh-sdk-review.md) | `cmh-sdk` 審查結果與會對裝置送出的完整指令清單 |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | 第三方套件、圖片與圖示的授權 |
| [docs/display-sync.md](docs/display-sync.md) | `M4315` / `M131E` 螢幕圖示與 GIF 動畫快取派送管線 |
| [docs/plugin-sdk.md](docs/plugin-sdk.md) | Phase 2 第三方外掛清單格式與安全契約 |
| [CHANGELOG.md](CHANGELOG.md) | 版本變更紀錄 |

---

## Roadmap / 路線圖

- [x] **Phase 0 — Clean-Room Foundation**: Dual licensing, automated de-identification gate, 3-job Windows + Linux CI.
- [x] **Phase 1 — Full Software & OS Stack**: 15 decoupled crates, 6-module virtual playground, native Win32 HID/Core Audio/SendInput/Tray, OBS/Discord/Streamlabs/Twitch, safe profile import/export, portable Windows ZIP packager.
- [ ] **Phase 1.5 — Physical Hardware Verification**: Capture live `hub-probe --listen` input/display/RGB reports across all 6 physical modules (`M0064`, `M4315`, `M003K`, `M032LE`, `M131E`, `M005S`) and align real wire codecs.
- [x] **Phase 1.6 — UI Visual Redesign & first preview**: New console in an easy and an advanced view, `v0.1.0-preview.1`.
- [ ] **Phase 1.7 — `v0.1.0` Release**: Verify real hardware end-to-end and tag `v0.1.0`.
- [ ] **Phase 2 — Plugin Ecosystem**: Live external plugin host & Stream Deck compatible plugin bridge.

---

## Build & Contribute / 從原始碼建置與貢獻

Prerequisites on Windows: Rust stable 1.88 or later (MSVC), Visual Studio C++ Build Tools, Python 3, Git. Linux runs all portable workspace checks and tests.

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

## License / 授權

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Third-party crates and artwork (HubDeck module pictures, Lucide icons) keep their own licences: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
