<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner.en.dark.svg">
    <img src="docs/images/banner.en.light.svg" alt="Starlatch">
  </picture>
</h1>

**English** | [繁體中文](README.zh-TW.md)

[![CI](https://github.com/b22779200/starlatch/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/starlatch/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/b22779200/starlatch?include_prereleases&label=release)](https://github.com/b22779200/starlatch/releases)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-lightgrey.svg)](#start-in-30-seconds)

**Turn a Cooler Master MasterHUB into a desk console that shows what is left of your AI limits and how your computer is doing.**

**Starlatch** is an unofficial open-source controller, written in Rust. No administrator rights, no account, and the keys can keep working after you close the window. Without a device, you can try it with simulated modules.

**[Download the latest preview](https://github.com/b22779200/starlatch/releases)** · [Start in 30 seconds](#start-in-30-seconds) · [User guide](docs/USER_GUIDE.en.md) · [Changelog](CHANGELOG.md)

![The Starlatch console: keys show what is left of the Claude, Codex and Antigravity limits, and the dial shows the 5-hour and weekly limits of Claude](docs/images/overview.en.webp)

> [!NOTE]
> This is an independent community project. It is **not affiliated with, authorised, endorsed or sponsored by** Cooler Master Technology Inc. It is a preview: the newer functions have been tried only with simulated modules, see [what was tested on real hardware](#modules-and-what-was-tested-on-real-hardware).

*Starlatch was called MasterHub before, or masterhub-rs. The downloads and folders still have the old name. All pictures show it running with simulated modules; the values are examples.*

## Six things to try first

### 1. AI limits and status, right on the keys

![The AI limits page lists what is left of each account for 5 hours and the week, and when it resets](docs/images/ai-limits.en.webp)

- **What is left**: the 5-hour and weekly limits of Claude, Codex and Antigravity, and the time until they reset (such as `3H07M`).
- **Several accounts**: add more than one Claude or Codex account. Every key and every view of the dial can show its own, or up to three side by side. Antigravity works with one account for now.
- **Flashes when it needs you**: the whole key or dial flashes orange while Claude Code or Codex waits for your answer.
- The official program of each service is asked, so it has to be installed and signed in. This program neither reads nor keeps sign-in data.

### 2. 30 icon styles that change every key and the dial at once

![The icon style page: the device uses the Tide style, and the list compares the keys and the dial in each style](docs/images/icon-styles.en.webp)

Ten of them move: on the dial, volume, brightness, temperatures and AI limits each have a scene of their own, and turning, pressing and holding each have their own movement. It goes on with the window closed, and one switch stops it. Every style has its own backgrounds and its own drawing of all 153 icons. You can also use your own pictures, or animated GIFs of up to 1.5 MB.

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

1. Quit the official software. Download `MasterHub-Setup-x64.exe` from [Releases](https://github.com/b22779200/starlatch/releases) and double-click it. It installs for you only, and a newer version goes over the old one and keeps your settings.
2. Open **Starlatch** from the Start menu (older versions call it **MasterHub**). It has a window of its own.
3. Click any key in the picture and choose an action. It is done when the page says "Saved automatically".

**Without a device, or without installing:** download `masterhub-rs-windows-x64.zip` from the same page, **extract all of it** to any folder, and double-click **`Try without a device.cmd`** for simulated modules or **`Start MasterHub.cmd`** for the real ones.

> [!WARNING]
> Previews are **not digitally signed**, so Windows or a virus scanner may ask the first time. Download only from the Releases page above and compare the file with `SHA256SUMS.txt` on the same page. There is no need to turn off a virus scanner.
>
> ```powershell
> Get-FileHash .\MasterHub-Setup-x64.exe -Algorithm SHA256
> ```

The first time you close the window, you choose whether Starlatch keeps running beside the clock or quits completely; after that it does the same every time. When it quits, the screens go back to their built-in mode.

![The question when the window is closed for the first time: keep running beside the clock, or quit completely](docs/images/closing.en.webp)

## Everything else

| What you want | How |
| --- | --- |
| **Fill 15 keys quickly** | 7 complete key sets (Developer, AI desk, Monitoring, Work, Games, Streaming, Info board) and 6 ready-made ones, shown before they are applied; save up to 30 of your own |
| **More than 15 keys** | Up to 10 pages for a set; sets can change by themselves with the program you open |
| **Watch the computer** | Clock, date, volume, CPU/GPU temperature and load, memory, disk, network, weather, plus pomodoro, countdown and stopwatch |
| **More on one key** | Press, long press, double press, or two actions in turn; up to 4 uses for a knob, and turning while it is held |
| **Sound** | Five faders, each for the computer, the microphone or one program, set to exactly where they stand; one key switches between speakers and headset |
| **Record actions** | Record keyboard and mouse or build the steps yourself; repeat them, share parts, and press the key again to stop |
| **Lights** | Base, knobs and faders: steady, breathing, changing, rainbow, or following temperature or volume |
| **Streaming and voice** | OBS, Streamlabs, and Discord (which needs an application and an authorised token of your own) |
| **Backup and sharing** | Everything in one backup file, and the last 10 states to go back to; an import lists the keys to be careful with first |
| **Languages** | English, Traditional Chinese, Simplified Chinese, Japanese and German. No native speaker has checked the translations yet; [corrections are welcome](docs/languages.md) |

The [user guide](docs/USER_GUIDE.en.md) explains all of it.

## Why you can leave it running

- **Small**: no Electron. The background program is one file of about 7.2 MiB. The window is a separate one of about 1.6 MiB that uses the WebView2 of Windows and runs only while it is open. The installer is about 5.2 MiB.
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
> - What previews 2 to 8 added (board builder, icon styles, several AI accounts, several dial views, moving styles, USB port mark) was tried only with simulated modules.
> - Discord and Streamlabs were tested only against simulated programs, not the real ones.
> - Temperature and load of the graphics card work only with NVIDIA. A real sign-out or shutdown of Windows, and the brightness of a built-in laptop screen, are not confirmed either.
>
> If you have a device, please [report what you find](https://github.com/b22779200/starlatch/issues/new?template=hardware_capture.yml); the [capture guide](docs/HARDWARE_CAPTURE_GUIDE.md) shows how.

## Common questions

<details>
<summary><strong>The 15-key screen turned black. Is it broken?</strong></summary>

No, this is normal when the program takes over, and the icons appear within a few seconds. If the program was forced to stop and the screen stays black, unplug the USB cable of the base and plug it in again.

</details>

<details>
<summary><strong>Can I use it together with the official software?</strong></summary>

No, use one at a time. Quit the official software before you start this program. To go back, choose "Quit completely" in the system tray first.

</details>

<details>
<summary><strong>Why do AI limits or temperatures show "--"?</strong></summary>

AI limits need Claude Code, Codex CLI or Antigravity CLI to be installed and signed in. Graphics card values work only with NVIDIA, and a temperature that the computer does not provide shows "--" too.

</details>

<details>
<summary><strong>The window did not open, or the port is in use</strong></summary>

Open `http://127.0.0.1:17890` in a browser; it shows the same. If another program uses the port, choose a different one with the extracted ZIP:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

This command uses simulated modules unless you add `-Mode native -Tray` for a real device.

</details>

<details>
<summary><strong>Where are my settings, and how do I remove everything?</strong></summary>

Settings are in `%LOCALAPPDATA%\masterhub-rs`. To remove everything, clear saved passwords under "Connected services", and remove *Starlatch* under **Settings → Apps** in Windows (older versions are listed as *MasterHub (masterhub-rs)*). That keeps the settings folder; delete it yourself if you do not want it any more. Without the installer, switch off starting with Windows, quit completely, and delete the extracted folder.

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
<summary><strong>Architecture and the 18 crates</strong></summary>

```mermaid
flowchart LR
    Window["hub-window"] --> UI
    UI["app/ console"] <-->|HTTP/JSON, this computer only| Daemon["hub-daemon"]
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
| `hub-window` | The window of the console; starts the engine if it does not run |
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

The code is under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you prefer. The pictures of the device, the logo and all icons are drawn by this project; the device communication and contact data come from [cmh-sdk](https://github.com/infinitygp/cmh-sdk). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the other works in it and all notices.

This repository is developed clean-room and holds no vendor binaries, DLLs, ASAR archives or source code. Cooler Master and MasterHUB are trademarks of Cooler Master Technology Inc.; the name and sign of Starlatch have nothing to do with that company.
