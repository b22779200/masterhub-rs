# masterhub-rs

**English** | [繁體中文](README.zh-TW.md)

[![CI](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/b22779200/masterhub-rs?include_prereleases&label=release)](https://github.com/b22779200/masterhub-rs/releases)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-lightgrey.svg)](#start-in-30-seconds)

**Turn a Cooler Master MasterHUB into a desk console that shows what is left of your AI limits and how your computer is doing.**

An unofficial open-source controller, written in Rust. No installer, no administrator rights, no account, and the keys keep working after you close the browser. Without a device, you can try it in the browser with simulated modules.

**[Download the latest preview](https://github.com/b22779200/masterhub-rs/releases)** · [Start in 30 seconds](#start-in-30-seconds) · [User guide](docs/USER_GUIDE.en.md) · [Changelog](CHANGELOG.md)

![The MasterHub console: keys show what is left of the Claude, Codex and Antigravity limits, and the dial shows the 5-hour and weekly limits of Claude](docs/images/overview.en.webp)

> [!NOTE]
> This is an independent community project. It is **not affiliated with, authorised, endorsed or sponsored by** Cooler Master Technology Inc. It is a preview: the newer functions have been tried only with simulated modules, see [what was tested on real hardware](#modules-and-what-was-tested-on-real-hardware).

*All pictures show preview 5 running with simulated modules; the values are examples.*

## Six things to try first

### 1. AI limits and status, right on the keys

![The AI limits page lists what is left of each account for 5 hours and the week, and when it resets](docs/images/ai-limits.en.webp)

- **What is left**: the 5-hour and weekly limits of Claude, Codex and Antigravity, and the time until they reset (such as `3H07M`).
- **Several accounts**: add more than one Claude or Codex account. Every key and every view of the dial can show its own, or up to three side by side. Antigravity works with one account for now.
- **Flashes when it needs you**: the whole key or dial flashes orange while Claude Code or Codex waits for your answer.
- The official program of each service is asked, so it has to be installed and signed in. This program neither reads nor keeps sign-in data.

### 2. Ten icon styles that change every key at once

![The icon style page: the device uses the Arcade style, and the list compares the same keys in each style](docs/images/icon-styles.en.webp)

Circuit, Steel, Two-tone, Titanium, Arcade, Compass, Critters, Gale, Gauge and Folded light. Each has its own backgrounds and its own icons for 33 actions. You can also use your own pictures, or animated GIFs of up to 1.5 MB.

### 3. A board builder that knows what gets power

![The board builder lists arrangements of four modules that fit and get power](docs/images/board-builder.en.webp)

Choose your modules, and it lists every arrangement that fits and gets power, then guides you through building it step by step. Arrangements can be saved, and can switch to their own key set when you build them.

### 4. Ten views on the display dial

![Settings of the display dial with four views: Claude limits, clock, Codex limits and CPU temperature](docs/images/dial-views.en.webp)

Clock, temperatures, the song that is playing, weather, AI limits: up to 10 in a row. Change them with a knob or roller, or let them change every few seconds. The display dial itself still controls the volume.

### 5. A video wall across fifteen keys

![The video wall page: a picture of evening hills cut into 15 parts, one for each key](docs/images/video-wall.en.webp)

Spread a picture, or up to 30 seconds of video, over the whole 15-key screen, and let up to 8 walls take turns. The first press during a wall only brings the icons back, so nothing starts by accident.

### 6. Try it without a device

![Try it: after some keys were pressed, the simulated computer shows its volume, microphone and what just happened](docs/images/try-mode.en.webp)

Virtual mode has all six modules built in. Choose "Try it" to press keys, turn knobs and push faders on the page and see what your settings would do, without touching your computer.

## Start in 30 seconds

1. Download `masterhub-rs-windows-x64.zip` from [Releases](https://github.com/b22779200/masterhub-rs/releases) and **extract all of it** to any folder.
2. Double-click one of these files. The browser opens by itself after a few seconds:
   - **`Start MasterHub.cmd`** if you have the device. Quit the official software first.
   - **`Try without a device.cmd`** to use simulated modules.
3. Click any key in the picture and choose an action. It is done when the page says "Saved automatically".

> [!WARNING]
> Previews are **not digitally signed**, so Windows or a virus scanner may ask the first time. Download only from the Releases page above and compare the file with `SHA256SUMS.txt` on the same page. There is no need to turn off a virus scanner.
>
> ```powershell
> Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
> ```

The program keeps running after you close the page. To end it, use the icon in the system tray; the screens then go back to their built-in mode.

## Everything else

| What you want | How |
| --- | --- |
| **Fill 15 keys quickly** | 6 quick panels (Developer, AI desk, Monitoring, Work, Games, Info board) and 7 ready-made sets, shown before they are applied; save up to 30 of your own |
| **More than 15 keys** | Up to 10 pages for a set; sets can change by themselves with the program you open |
| **Watch the computer** | Clock, date, volume, CPU/GPU temperature and load, memory, disk, network, weather, plus pomodoro, countdown and stopwatch |
| **More on one key** | Press, long press, double press, or two actions in turn; up to 4 uses for a knob, and turning while it is held |
| **Sound** | Five faders, each for the computer, the microphone or one program, set to exactly where they stand; one key switches between speakers and headset |
| **Several steps at once** | Record keyboard and mouse or build the steps yourself; repeat them, share parts, and press the key again to stop |
| **Lights** | Base, knobs and faders: steady, breathing, changing, rainbow, or following temperature or volume |
| **Streaming and voice** | OBS, Streamlabs, and Discord (which needs an application and an authorised token of your own) |
| **Backup and sharing** | Everything in one backup file, and the last 10 states to go back to; an import lists the keys to be careful with first |
| **Languages** | English, Traditional Chinese, Simplified Chinese, Japanese and German. No native speaker has checked the translations yet; [corrections are welcome](docs/languages.md) |

The [user guide](docs/USER_GUIDE.en.md) explains all of it.

## Why you can leave it running

- **Small**: no Electron and no embedded browser. The program is one file of about 7.1 MiB, and the ZIP is about 4.1 MiB (preview 5).
- **Cannot reach the firmware**: only pictures, screen brightness and lights that are not stored permanently can be sent to a module. There is no command for firmware updates, permanent memory or factory reset.
- **Makes way for the official software**: while that runs, no module is touched.
- **Stays on this computer**: the console accepts only local connections, and there is no telemetry. The only displays that need the internet are weather (after you choose a place) and AI limits (asked through the official programs).
- **Passwords are kept apart**: passwords and tokens for OBS, Discord and Streamlabs are in Windows Credential Manager, never in the settings file.

## Modules and what was tested on real hardware

All six modules are supported. This was tried on real modules on 25 and 26 December 2026:

| Module | Passed on hardware | Not confirmed yet |
| --- | --- | --- |
| **M0064** magnetic base | Lights, places of the modules while lying down | Direction while standing |
| **M4315** 15-key screen | Keys, pictures, brightness | A wall that plays for many hours |
| **M131E** display dial | Turning, pressing, pictures and turning them upright, brightness | Changing between several views |
| **M003K** three knobs | Turning, pressing, places, lights | Breathing, changing and rainbow lights |
| **M032LE** two rollers | Rolling | — |
| **M005S** five faders | Fader positions, lights | How direct volume control feels, moving light effects |

> [!IMPORTANT]
> - **The part that talks to the modules was rewritten afterwards**: preview 4 has new code for listing, reading and writing devices, and it has not been tested on hardware since. The table above is from before that.
> - What previews 2 to 5 added (board builder, icon styles, several AI accounts, several dial views, USB port mark) was tried only with simulated modules.
> - Discord and Streamlabs were tested only against simulated programs, not the real ones.
> - Temperature and load of the graphics card work only with NVIDIA. A real sign-out or shutdown of Windows, and the brightness of a built-in laptop screen, are not confirmed either.
>
> If you have a device, please [report what you find](https://github.com/b22779200/masterhub-rs/issues/new?template=hardware_capture.yml); the [capture guide](docs/HARDWARE_CAPTURE_GUIDE.md) shows how.

## Common questions

<details>
<summary><strong>The 15-key screen turned black. Is it broken?</strong></summary>

No, this is normal when the program takes over, and the icons appear within a few seconds. If the program was forced to stop and the screen stays black, unplug the USB cable of the base and plug it in again.

</details>

<details>
<summary><strong>Can I use it together with the official software?</strong></summary>

No, use one at a time. Quit the official software before you start this program. To go back, choose "Quit" in the system tray first.

</details>

<details>
<summary><strong>Why do AI limits or temperatures show "--"?</strong></summary>

AI limits need Claude Code, Codex CLI or Antigravity CLI to be installed and signed in. Graphics card values work only with NVIDIA, and a temperature that the computer does not provide shows "--" too.

</details>

<details>
<summary><strong>The browser did not open, or the port is in use</strong></summary>

Open `http://127.0.0.1:17890` yourself. If another program uses that port, choose a different one:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

This command uses simulated modules unless you add `-Mode native -Tray` for a real device.

</details>

<details>
<summary><strong>Where are my settings, and how do I remove everything?</strong></summary>

Settings are in `%LOCALAPPDATA%\masterhub-rs`. To remove everything, clear saved passwords under "Connected services", switch off starting with Windows, quit from the system tray, and then delete the extracted folder and the settings folder.

</details>

Still stuck? See [all known problems](docs/USER_GUIDE.en.md#settings-and-problems), or [how to get help](SUPPORT.md) for where to ask and what to include.

## For developers

You need Rust 1.88 or newer, and on Windows also the Visual Studio C++ Build Tools.

```powershell
# Run with simulated modules, then open http://127.0.0.1:17890
cargo run -p hub-daemon -- --serve --mode virtual

# Checks before a pull request
git config core.hooksPath .githooks
python scripts/check-public-safety.py
python scripts/check-languages.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) first. Report security problems as described in [SECURITY.md](SECURITY.md).

<details>
<summary><strong>Architecture and the 17 crates</strong></summary>

```mermaid
flowchart LR
    UI["app/ browser console"] <-->|HTTP/JSON, this computer only| Daemon["hub-daemon"]
    Daemon --> Tray["hub-tray, hub-autostart"]
    Daemon --> Profiles["hub-profiles"]
    Daemon --> Flow["hub-flow, hub-macros"]
    Flow --> Actions["hub-actions, hub-integrations"]
    Daemon --> Modules["hub-modules, hub-display"]
    Modules --> HAL["hub-hal"]
    HAL --> Cmh["hub-cmh, cmh-sdk"]
    Daemon --> Win32["hub-win32"]
```

| Crate | What it does |
| --- | --- |
| `hub-daemon` | Background engine: local HTTP service, live pictures for keys and dial, wall playback |
| `hub-hal` | Device capabilities, the closed command list `DeviceCommand`, six simulated modules |
| `hub-cmh` | Works the real modules through `cmh-sdk` and gives them back at the end |
| `cmh-sdk` | [cmh-sdk](https://github.com/infinitygp/cmh-sdk) 0.1.1, now part of this repository, with listing, reading and writing rewritten ([review](docs/cmh-sdk-review.md)) |
| `hub-modules` | Registry of the six modules, sending of pictures |
| `hub-display` | Cropping, encoding, decoding and animation |
| `hub-actions` | Desktop actions: media, sound, hotkeys, web pages, programs, brightness, timers |
| `hub-macros` | Sequences, repeats, shared parts, release of held keys |
| `hub-flow` | Event routing, saved settings, key sets that follow programs |
| `hub-profiles` | Risk review before an import, cleaned export |
| `hub-integrations` | OBS, Discord and Streamlabs connections and secrets; also a Twitch client that the console does not use yet |
| `hub-lang` | Texts in five languages |
| `hub-win32` | Windows device detection, sound, key output, foreground program, system tray |
| `hub-tray` | Tray menu |
| `hub-autostart` | Single instance, start with Windows, cleaned diagnostics |
| `hub-plugins` | Checks plugin manifests; preview only, it does not run plugins |
| `hub-probe` | Hardware scan and cleaned recording |

</details>

<details>
<summary><strong>All documents</strong></summary>

| Document | Contents |
| --- | --- |
| [USER_GUIDE.en.md](docs/USER_GUIDE.en.md) | User guide; also in [繁體中文](docs/USER_GUIDE.md), [简体中文](docs/USER_GUIDE.zh-Hans.md), [日本語](docs/USER_GUIDE.ja.md) and [Deutsch](docs/USER_GUIDE.de.md) |
| [languages.md](docs/languages.md) | Correcting or adding a language |
| [HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md) | Reporting hardware data safely with `hub-probe` |
| [cmh-sdk-review.md](docs/cmh-sdk-review.md) | Review of the device communication, hardware results and the full command list |
| [daemon-ipc.md](docs/daemon-ipc.md) | Local API |
| [daemon-console-integration.md](docs/daemon-console-integration.md) | How console and engine work together |
| [windows-native-background.md](docs/windows-native-background.md) | Running in the background on Windows, system tray |
| [windows-foreground-and-app-audio.md](docs/windows-foreground-and-app-audio.md) | Foreground program and volume of single programs |
| [audio-routing.md](docs/audio-routing.md) | Sound targets and switching outputs |
| [module-codecs-and-hid-io.md](docs/module-codecs-and-hid-io.md) | Module codecs |
| [display-sync.md](docs/display-sync.md) | Sending pictures and animations |
| [plugin-sdk.md](docs/plugin-sdk.md) | Plugin manifest format and rules |

</details>

## Licence

The code is under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you prefer. The pictures of the device are drawn by this project; the device communication and contact data come from [cmh-sdk](https://github.com/infinitygp/cmh-sdk), and the interface icons from [Lucide](https://lucide.dev). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for all notices.

This repository is developed clean-room and holds no vendor binaries, DLLs, ASAR archives or source code. Cooler Master and MasterHUB are trademarks of Cooler Master Technology Inc.
