# Contributing to masterhub-rs

Thank you for helping build an open, lightweight, clean-room controller for Cooler Master MasterHUB!

## Guiding Architecture Principles

1. **Keep hardware quirks isolated**: Device-specific report sizes, PID/product classification, and wire codecs belong in `config/quirks.toml`, `crates/hub-hal`, `crates/hub-modules`, and `crates/hub-win32` — never hardcoded in `hub-flow` or `app/`.
2. **Stay lightweight**: Avoid heavy runtime dependencies (no Electron, no bundled browser/WebView inside `hub-daemon`; the window is a separate program, `hub-window`, that runs only while it is open, no unnecessary async runtimes in core crates).
3. **Honest verification**: Distinguish clearly between unit/virtual-hub verification and physical hardware verification in PR descriptions.

## Clean-Room & De-identification Rules (Mandatory)

1. **Clean-room only**: Never commit proprietary vendor binaries (`.asar`, `.dll`, `.exe`), extracted assets, decompiled vendor code, or renderer source maps.
2. **Zero personal or machine-identifying data**: Never commit local user paths, real USB HID device instance paths, hardware serial numbers, API keys, passwords, or OAuth tokens.
3. **Use a non-personal Git author identity**: Configure a GitHub noreply email locally if you want to keep your personal email out of public Git history.

## Pull Request Workflow

1. Fork or branch from `main` using a descriptive branch name (e.g., `feat/...`, `fix/...`, `docs/...`).
2. Enable the repository pre-commit safety hook once:
   ```powershell
   git config core.hooksPath .githooks
   ```
3. Run the full local verification suite before pushing:
   ```powershell
   python scripts/check-public-safety.py
   python scripts/check-public-safety.py --staged
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
4. Open a pull request against `main` using the PR template and wait for all three CI jobs (`public-safety`, `linux-check`, `rust-check`) to pass.

## Helping with Physical Hardware Verification

If you own physical MasterHUB modules (`M0064`, `M4315`, `M003K`, `M032LE`, `M131E`, `M005S`), you can contribute de-identified capability scans and packet captures using `hub-probe`:

- Follow [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md).
- Submit your sanitized output via the **Hardware Capture** issue template.

## Code of Conduct & License

All contributors are expected to follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).  
By submitting a contribution, you agree that it is dual-licensed under `MIT OR Apache-2.0`.
