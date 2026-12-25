# Contributing to masterhub-rs

## Clean-Room & De-identification Rules

1. **Clean-room only**: Never commit proprietary binaries (`.asar`, `.dll`, `.exe`), decompiled vendor source code, or extracted renderer source maps.
2. **No personal or machine-identifying data**: Never commit local user paths (`C:\Users\<name>`), real USB device instance paths (`\\?\hid#...`), raw hardware serial numbers, API keys, or tokens.
3. **Run checks locally before pushing**:
   ```powershell
   git config core.hooksPath .githooks
   python scripts/check-public-safety.py
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

## License

All contributions are dual-licensed under `MIT OR Apache-2.0`.
