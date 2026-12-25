# Security & Privacy Policy

## Balanced Security Principles

`masterhub-rs` is designed to protect users without getting in the way of everyday hardware control:

1. **Zero UAC / Least Privilege**: Runs strictly in standard user mode using native user-mode HID and Core Audio APIs.
2. **Everyday Controls Work Out of the Box**: Volume, media keys, hotkeys, profile switching, display rendering, and RGB lighting do not prompt or lock out on startup.
3. **Consent Gate for Untrusted Imports**: Importing third-party profile bundles that contain external commands or script actions prompts the user with a plain-language review list before enabling those actions.
4. **Anti-Stuck-Key Watchdog**: On USB disconnect, sleep, or crash recovery, held virtual keys are automatically released.
5. **Privacy-Scrubbed Diagnostics & Exports**: Built-in profile export and diagnostic copy tools strip personal filesystem paths, USB device instance paths, and raw hardware serial numbers.

## Reporting a Vulnerability

Please report security issues privately via GitHub Security Advisories on this repository instead of opening a public issue.
