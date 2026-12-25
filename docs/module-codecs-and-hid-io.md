# Module codecs and native HID I/O

`hub-modules` preserves `StandardModuleCodec` and all existing public APIs.
`ModuleRegistry::new()` registers normalized `WireModuleCodec` strategies for
M0064, M4315, M003K, M032LE, M131E and M005S. `register(Box<dyn ModuleCodec>)`
replaces a model strategy at runtime; `get(&ModuleModel)` retrieves it. Wire
input rejects controls that do not exist on the selected module.

## Compatibility boundary

Codecs decode the normalized frame `[event, control, value]`: 1 key, 2 encoder rotation,
3 encoder press, 4 roller, 5 fader. `hub-cmh` turns the reports of real modules into these
frames; the simulator of `hub-hal` produces them directly. Custom codecs can be
registered without modifying flow routing.

## Runtime quirks

`registry.apply_quirks_toml(&text)` accepts the existing quirks file plus optional
strategy fields in its module entries. Entries without `codec` preserve current
strategies. Updates are atomic: any parse/construction error leaves all registered
codecs unchanged. The caller reloads/applies the file; there is no implicit watcher.

```toml
[[modules]]
model = "M005S"
codec = "wire" # or "standard" for the original normalized layout
```

## Fader pickup

`MultiFaderPickupManager::new([target; 5])` owns five independent filters.
`update(channel, percent)` returns a value after that channel reaches its pickup
band. Call `reset_all_targets([new_target; 5])` on profile changes. Indices are
zero-based; invalid indices return an error. Existing filter behavior is preserved:
crossing the target without a sample inside the pickup band does not engage.

## Windows I/O

`hub-win32::Win32HidDiscovery` only lists modules, with their live `HidP_GetCaps` lengths,
under salted IDs. It never opens one for reading or writing. A module is recognized by its
USB product ID first, because the key panel returns a garbled name in its built-in mode.

`hub-cmh::CmhTransport` is the only way to a real module. It implements
`hub_hal::HidTransport` with [`cmh-sdk`](cmh-sdk-review.md):

- One thread reads each module all the time, so nothing is missed between two calls.
- The key panel and the dial are switched to software control when they appear, also after
  a replug, and back to their built-in mode at a normal end. After a crash or a forced end,
  unplug the base and plug it in again.
- `send_command` takes a `DeviceCommand`: picture, backlight 1–100, light effect, colour and
  brightness. There is no way to send raw reports. `check` refuses what a model does not have.
- While the official software runs nothing is opened. If it starts later, every module is
  let go of at once without another command.
- `poll_input` fails once when input may have been lost or a module went away. The caller
  then releases everything that is held.
- The left roller is control 0 and turning up is positive; the SDK counts the other way.
  Not confirmed on our hardware yet.

Outside Windows no real module can be used. Lights have no HTTP endpoint and no control in
the console yet.

## Tests

`crates/hub-cmh/tests/simulated.rs` runs the whole path with the simulator of the SDK. Unit
tests compare every report that can be written with a fixed list. **Tests never open a real
module**; `MASTERHUB_NO_HARDWARE=1` keeps a daemon started by a test away from them.
