# 音訊路由 / Audio routing

Windows Core Audio 後端支援下列五種目標與四種操作。無需系統管理員權限；非 Windows 平台回傳 `ActionError::ExecutionFailed`。

The Core Audio backend supports five targets and four operations without elevation. Other platforms return `ActionError::ExecutionFailed`.

| AudioTarget | 行為 / Behavior |
| --- | --- |
| `DefaultOutput` | 預設多媒體喇叭或耳機 / Default multimedia render endpoint |
| `DefaultInput` | 預設多媒體麥克風 / Default multimedia capture endpoint |
| `ForegroundApp` | 前景程序在所有作用中輸出上的音訊工作階段 / Foreground process sessions on active outputs |
| `NamedApp(name)` | 依不分大小寫的執行檔名稱比對，可省略 `.exe`，拒絕路徑 / Case-insensitive executable basename, optional `.exe`, paths rejected |
| `NamedEndpoint(name)` | 依友善名稱選取作用中的輸出或輸入端點 / Active render or capture endpoint by friendly name |

| AudioOp | 行為 / Behavior |
| --- | --- |
| `SetPercent(u8)` | 設定音量，上限 100% / Set volume, clamped to 100% |
| `StepPercent(i8)` | 增減百分點，限制於 0–100% / Add percentage points, clamp to 0–100% |
| `ToggleMute` | 切換端點或所選工作階段靜音 / Toggle endpoint or selected session mute |
| `SwitchDefaultOutput(name)` | 依操作內名稱選取輸出，依序切換 Console、Multimedia、Communications 三角色，與 target 無關 / Select output by the operation name, switch all three roles independently of target |

## Windows 音量條 / The volume bar of Windows

Windows 沒有公開的方法可以叫出音量條，它只在按下音量鍵時出現。所以調整預設輸出時，`volume_bar.rs` 先把音量調到目標旁邊 2%，按一次音量鍵，再設定準確的數值；靜音則改按靜音鍵。按鍵沒有作用時直接設定，結果一樣準確。沒有使用未公開的介面。

不按音量鍵的情況：正按著 Ctrl、Shift、Alt 或 Windows 鍵、一般與多媒體的預設輸出不是同一個、調整音量時處於靜音（音量鍵會解除靜音）、固定音量已經是那個數字，以及剛剛按過卻沒有作用的 30 秒內。

There is no public call for the volume bar, so the change ends with one volume key and then the exact value. Without an answer to the key, the value is set directly.

## 列舉與比對 / Enumeration and selection

使用 `hub_win32::audio_endpoints::list_audio_endpoints(AudioFlow::Output)` 或 `AudioFlow::Input` 列舉作用中裝置。只使用 `EnumAudioEndpoints(eRender/eCapture, DEVICE_STATE_ACTIVE)`，並透過 `OpenPropertyStore(STGM_READ)` 讀取 `PKEY_Device_FriendlyName`。

Enumerate active devices with `list_audio_endpoints(flow)`. The public `AudioEndpoint` contains only a session-salted opaque ID, friendly name and flow. Native IDs are retained locally for COM calls, never included in diagnostics. Friendly names are user-visible device labels and may contain user-provided text; callers should avoid publishing them without review.

公開端點只有 session-salted `OpaqueIdHasher` 產生的不透明 ID、友善名稱及方向；原始 Windows endpoint ID 不會送到公開結果或錯誤。程序內的列舉使用相同 salt；跨程序 ID 不保證相同，亦不是持久識別碼或密碼學匿名化保證。

名稱會先去除查詢前後空白，以 Unicode 小寫比對；精確比對優先，其次為子字串。空白名稱、找不到、同名或多筆子字串符合均明確失敗，不任選第一個。`NamedEndpoint` 合併輸入與輸出比對；切換只比對作用中輸出。

Matching trims the query and compares Unicode lowercase strings. Exact matches take priority over substrings. Empty, missing and ambiguous matches fail closed. Named endpoint volume selection searches both flows; default switching searches active outputs only. Enumeration errors are returned without native device IDs.

## 切換邊界 / Policy and verification boundary

`AudioPolicy` 與 `switch_default_output_with` 可注入替身，測試不會改動本機預設音訊設定。Windows 原生後端隔離使用未公開的 `IPolicyConfig::SetDefaultEndpoint` COM ABI；這不是 Microsoft 保證穩定的公開切換 API。介面不可用或角色切換失敗時回傳結構化錯誤，指出失敗角色；較早成功的角色可能已變更，不宣稱交易原子性或自動回復。

The native implementation isolates the undocumented Windows 7+ PolicyConfig COM ABI in Rust. Tests use an injected fake policy and cover matching, duplicates, all roles, enumeration failures and partial failures. No automated test invokes the real default-output switch. Real speaker/headphone/microphone volume changes and physical-console switching have not been manually validated; OEM policies, hot unplugging and Windows compatibility require hardware verification. A failure can leave earlier roles changed; no rollback is attempted.

使用既有 `windows` crate，不新增外部套件或引用廠商程式碼。背景資料：Microsoft 的 [EnumAudioEndpoints](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-immdeviceenumerator-enumaudioendpoints) 與 [windows-rs 對未公開 PolicyConfig 的說明](https://github.com/microsoft/windows-rs/issues/1355)。

Uses the existing `windows` crate and a clean-room ABI wrapper; no vendor binaries or implementation source are incorporated.
