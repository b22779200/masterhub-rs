# masterhub-rs

Unofficial, clean-room, open-source Rust controller for Cooler Master MasterHUB modular control surfaces.

> **Disclaimer**: `masterhub-rs` is an independent community project and is **not** affiliated with, endorsed by, or sponsored by Cooler Master Technology Inc. All product names, model numbers, and trademarks are the property of their respective owners. No proprietary Cooler Master binaries, `.asar` archives, DLLs, or extracted source maps are included in this repository.

## Design Goals

1. **Ultra-low resource footprint (Rust-first)**: The pure-Rust background engine (`hub-daemon`) runs independently of the settings UI. Closing the settings window drops UI memory to 0 MB while keeping hardware controls responsive.
2. **Phase 1 — Official feature parity**: Replicate official MasterHUB functionality cleanly across all 6 hardware modules (`M0064` base, `M4315` 15-key LCD, `M003K` 3-knob encoder, `M032LE` dual roller, `M131E` IPS dial, `M005S` 5-fader).
3. **Fault-tolerant & decoupled modular architecture**: Hardware HID transport, module drivers, action plugins, and flow routing are strictly separated crates with externalized `quirks.toml` descriptors — no hardcoded firmware report sizes or entangled flow logic.
4. **Effortless, idiot-proof UI**: Visual block canvas matching your physical desk layout. Click a key/knob, pick a big-icon action, instant auto-save. Zero engineering jargon.
5. **Balanced security & UX**: Plug-and-play for everyday desktop controls (audio, media, hotkeys, app launch, display, lighting) with zero UAC admin popups; explicit consent prompts only for untrusted imported profiles containing external scripts/commands, plus automatic anti-stuck-key protection on disconnect.
6. **Public-ready & privacy-scrubbed by default**: Pre-commit hooks and CI reject personal paths, USB device instance paths, real hardware serial numbers, secrets, and proprietary binaries.

## Workspace Architecture

```text
masterhub-rs/
├── crates/
│   ├── hub-hal/        # Dynamic HID transport traits, quirks.toml loader, Virtual Hub simulator
│   ├── hub-modules/    # 6 independent module codecs (M0064, M4315, M003K, M032LE, M131E, M005S)
│   ├── hub-actions/    # Official-parity action plugins + Phase 2 external plugin slot trait
│   ├── hub-flow/       # Event -> Profile -> Action dispatcher, atomic dual-backup store, anti-stuck-key
│   ├── hub-integrations/ # OBS WebSocket v5 client over loopback, secret store (Windows Credential Manager), Discord RPC and Streamlabs protocol clients, Twitch action models
│   ├── hub-profiles/  # Import review with one-time consent, schema migration, verified clean export
│   ├── hub-autostart/ # Single-instance guard, sign-in startup via HKCU Run (no UAC), diagnostic report without personal data
│   ├── hub-tray/       # Tray menu model and state machine (zh-TW / English), no WebView or OS code
│   └── hub-daemon/     # Lightweight pure-Rust background engine & local IPC host
├── config/
│   └── quirks.toml     # Externalized hardware capability defaults & firmware quirks overrides
├── scripts/
│   └── check-public-safety.py  # Clean-room & de-identification gate
└── .github/workflows/ci.yml    # Automated Rust checks + public-safety gate
```

## Quick Start

```powershell
# Enable local pre-commit de-identification hook
git config core.hooksPath .githooks

# Run public-safety / de-identification gate
python scripts/check-public-safety.py

# Run Rust checks and unit tests (includes Virtual Hub simulator tests)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
