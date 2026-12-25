# Module codecs and native HID I/O

`hub-modules` preserves `StandardModuleCodec` and all existing public APIs.
`ModuleRegistry::new()` registers normalized `WireModuleCodec` strategies for
M0064, M4315, M003K, M032LE, M131E and M005S. `register(Box<dyn ModuleCodec>)`
replaces a model strategy at runtime; `get(&ModuleModel)` retrieves it. Wire
input rejects controls that do not exist on the selected module.

## Compatibility boundary

Verified LED targets: Base/M0064 = 0, Fader/M005S = 1,
Knob/M003K/M131E = 2. The normalized RGB command is
`[0x10, target, r, g, b, brightness]`. Other opcodes and chunk headers are
clean-room normalized formats, **not verified firmware layouts**. No vendor
binary, extracted implementation, serial number, device path or capture is
included. Independently validate firmware fixtures before live display/RGB use.
M4315/M032LE keep the standard RGB format because their LED type is unknown.
Custom firmware codecs can be registered without modifying flow routing.

## Runtime quirks

`registry.apply_quirks_toml(&text)` accepts the existing quirks file plus optional
strategy fields in its module entries. Entries without `codec` preserve current
strategies. Updates are atomic: any parse/construction error leaves all registered
codecs unchanged. The caller reloads/applies the file; there is no implicit watcher.

```toml
[[modules]]
model = "M005S"
codec = "wire" # or "standard" for the original normalized layout
led_target = "Fader" # optional Base/Fader/Knob; requires codec = wire
```

## Dynamic reports and pickup

`ReportChunker::new(&live_capabilities, report_id)` uses the detected output limit,
including report ID. The 13-byte normalized header consists of report ID (u8),
zero-based sequence (u32 LE), chunk count (u32 LE), payload length (u32 LE).
Payload begins at offset 13. No report exceeds the detected limit. Empty data emits
one header; limits without payload capacity are rejected. `reassemble` checks
order, counts, lengths, IDs and limits, and permits zero padding. Callers serialize
transfers on a device; the header has no transfer ID. Large display buffers can be
chunked directly without the legacy 48-byte key-label encoder.

`MultiFaderPickupManager::new([target; 5])` owns five independent filters.
`update(channel, percent)` returns a value after that channel reaches its pickup
band. Call `reset_all_targets([new_target; 5])` on profile changes. Indices are
zero-based; invalid indices return an error. Existing filter behavior is preserved:
crossing the target without a sample inside the pickup band does not engage.

## Windows I/O

Discovery privately stores each device path and live `HidP_GetCaps` lengths.
Unknown IDs return `DeviceNotFound` without echoing untrusted input. Oversized
output/feature reports return `ReportTooLarge` before opening a native handle.
Payloads include the report ID. Short nonempty payloads are zero-padded to the
runtime report size. Empty reports/zero capabilities are rejected.

`CreateFileW` uses `FILE_SHARE_READ | FILE_SHARE_WRITE` with required access.
`ReadFile`/`WriteFile` use overlapped I/O and RAII handles. Reads wait 5 ms and
outputs wait 1000 ms before cancellation. Cancellation is drained before releasing
buffer/event/OVERLAPPED storage; driver cancellation completion can extend these
waits. Completion racing cancellation is preserved. Features use `HidD_SetFeature`.
Access/sharing failures return `HalError::Io` with `PermissionDenied` and a fixed
competing-software hint; other open failures use `NotConnected`. Raw OS error text
and arbitrary firmware product strings never cross the public boundary.

Each call opens/closes its own handle. This polling baseline is not a persistent
high-rate background input session. Non-Windows discovery returns an empty list;
unknown-device polling returns a safe error. Hardware interoperability and official
software contention require separate real-device validation.

## Tests

Coverage includes six registry models, LED bytes, atomic strategy switching,
14/31/64/320/1024-byte report limits and reassembly, five independent pickup
channels/profile reset, oversized reports, unknown IDs and sanitized Windows open
failures. No physical hardware is required by these tests.
