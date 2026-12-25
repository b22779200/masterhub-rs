# Plugin SDK contract / 外掛開發契約

`hub-plugins` API 1 is a transport-free Rust contract using the workspace's existing
`serde` and `serde_json`. It adds no external package, executable loader, socket,
process launcher or filesystem access. No proprietary software or device data was used.

`hub-plugins` API 1 是純記憶體 Rust 契約，沿用工作區既有的 `serde` 與
`serde_json`，不新增外部套件、執行檔載入器、通訊端、程序啟動或檔案存取。
實作未使用專有軟體或裝置資料。

## Existing options / 現成選項

- [Stream Deck Tools](https://github.com/BarRaider/streamdeck-tools): MIT, maintained
  C#/.NET SDK with a version 7 migration guide; wraps Stream Deck's WebSocket API.
  Intended for the Stream Deck desktop ecosystem (Windows/macOS, depending on the
  plugin/runtime), rather than direct MasterHub hardware access. No Rust host or CLI
  is embedded here. Its source code is not copied or linked.
- [Stream Deck Tools](https://github.com/BarRaider/streamdeck-tools)：MIT、持續維護的
  C#/.NET SDK，提供第 7 版遷移指南與 WebSocket API 包裝，適用 Stream Deck
  桌面生態系（Windows/macOS，依外掛與執行環境而定），不直接控制 MasterHub
  硬體。本 crate 未內嵌其 CLI 或程式碼。
- [Twitch Helix](https://dev.twitch.tv/docs/api/) is an actively documented hosted
  HTTP API, independent of local OS/hardware; Twitch also provides a CLI. It is a
  service contract rather than a library licensed into this crate. Use its official
  endpoint contract and JSON-RPC's public specification instead of adding a network SDK.
- [Twitch Helix](https://dev.twitch.tv/docs/api/) 為持續更新文件的 HTTP 服務 API，
  不受本機作業系統與機型限制，另有官方 CLI；服務契約不是納入本 crate 的函式庫
  授權。本實作沿用官方端點規格與公開 JSON-RPC 規格，不新增網路 SDK。

## Manifest / 清單

```json
{
  "id": "org.example.demo",
  "name": "Demo",
  "version": "1.0.0",
  "api_version": 1,
  "permissions": ["network"],
  "actions": [{"id": "org.example.demo.run", "name": "Run"}],
  "safety_level": "high"
}
```

All fields are required; unknown fields and duplicate JSON keys are rejected. IDs
are 1–128 ASCII bytes, start with a lowercase letter, end with a lowercase letter or
digit, and otherwise allow lowercase letters, digits, `.`, `_`, `-`. Repeated dots,
slashes, backslashes, percent escapes, spaces and non-ASCII characters are rejected.
IDs are identifiers, never executable paths or filenames.

所有欄位皆必填；拒絕未知欄位與重複 JSON 欄位。ID 為 1–128 ASCII 位元組，
須以小寫字母開頭、以小寫字母或數字結尾，中間僅允許小寫字母、數字、點、底線
與連字號；拒絕連續點、斜線、反斜線、百分比編碼、空白與非 ASCII 字元。
ID 僅供識別，不能當作執行路徑或檔名。

Version is exactly three unsigned decimal `u32` components without leading zeroes
(except `0`); prerelease/build suffixes are not supported in API 1. Names must be
nonblank, at most 256 UTF-8 bytes, with no control characters. The manifest is at most
65,536 bytes and declares 1–128 actions with unique IDs. The host must bound the file
read before calling `PluginManifestValidator::from_json`; the validator checks the
input byte limit before parsing and the serialized size for constructed manifests.

版本限三段無前導零的 `u32` 十進位數（`0` 除外），API 1 不接受預發行或建置後綴。
名稱不得空白、不得含控制字元，最多 256 UTF-8 位元組。清單最多 65,536 位元組，
含 1–128 個不重複動作 ID。主機須先限制檔案讀取量，再呼叫驗證器；驗證器會在
解析前檢查輸入大小，並檢查直接建構清單的序列化大小。

## Consent and permissions / 核准與權限

Permissions are `network`, `launch_process`, `read_files`, `write_files`. Each is
high risk; any permission requires a declared `high` safety level. Empty permissions
may declare `low` or conservatively `high`. Unknown/duplicate permissions fail closed.
Every external plugin requires explicit user approval, including low-risk plugins.
Neither the manifest nor a JSON-RPC message can grant approval.

權限為 `network`、`launch_process`、`read_files`、`write_files`，全部視為高風險；
只要要求任一權限，安全等級必須宣告為 `high`。無權限可宣告 `low` 或保守宣告
`high`。未知或重複權限一律拒絕。所有外部外掛（含低風險）皆須使用者明確核准，
清單與 JSON-RPC 訊息均不得自行核准。

`PluginHostSession` begins unapproved. A trusted host UI calls `approve_by_user`
once for the immutable validated snapshot, allowing repeated declared actions until
revocation or session end. A new session, update, permission change or manifest
replacement needs new approval. Revocation clears pending requests; request IDs are
not reused within a session. This crate does not persist consent. A future persistence
layer must bind approval to the full reviewed artifact, not merely plugin ID/version.

`PluginHostSession` 初始未核准，由可信任的主機 UI 針對不可變驗證快照呼叫一次
`approve_by_user`，之後可重複使用已宣告動作，直到撤銷或工作階段結束。新工作
階段、更新、權限變更或清單替換均須重新核准。撤銷會清除待回覆請求，同一工作
階段不重用請求 ID。本 crate 不持久化核准；未來若保存，須綁定完整審查成品，
不能僅比對外掛 ID 或版本。

**Declarations and consent are not an OS sandbox.** The future executable host must
enforce permission scope, artifact integrity, process isolation, resource/time limits,
safe installation paths and IPC authentication. Never run an untrusted native plugin
assuming this validation prevents undeclared I/O. The daemon and console only preview a
manifest (`POST /api/plugins/inspect`, see [daemon-ipc.md](daemon-ipc.md)); they cannot
install, approve or run a plugin.

**宣告與核准不等於作業系統沙箱。** 未來執行主機仍須強制權限範圍、成品完整性、
程序隔離、資源與時間限制、安全安裝路徑及 IPC 驗證。不能假設通過驗證的原生外掛
無法進行未宣告 I/O。daemon 與控制台只提供清單預覽（`POST /api/plugins/inspect`，見
[daemon-ipc.md](daemon-ipc.md)），不能安裝、核准或執行外掛。

## JSON-RPC bridge / JSON-RPC 轉接

Use the [JSON-RPC 2.0 specification](https://www.jsonrpc.org/specification).
`PluginHostRequest`, `PluginHostResponse` and `PluginEvent` are separate types.
Requests have `jsonrpc: "2.0"`, an integer/string/null ID, method and structured params.
Responses have exactly one of `result` (including JSON null) or `error` (integer code,
message), and the same ID. Error responses with unknown IDs may use null. A session
only accepts its own pending positive integer IDs. Batch messages are not supported.
Use `from_json` at every untrusted boundary; parser errors do not echo input.

採用 [JSON-RPC 2.0 規格](https://www.jsonrpc.org/specification)，請求、回覆與事件
各有獨立型別。請求包含版本、整數／字串／null ID、方法與結構化參數。回覆必須
恰含 `result`（可為 JSON null）或 `error`（整數代碼與訊息）其中一項，並沿用
請求 ID；無法識別請求的錯誤可用 null。工作階段僅接受自己尚待回覆的正整數 ID，
不支援批次訊息。外來輸入一律經 `from_json`，解析錯誤不回顯輸入。

```json
{"jsonrpc":"2.0","id":1,"method":"execute","params":{"action":"org.example.demo.run","context":"key-1","payload":{}}}
```

```json
{"jsonrpc":"2.0","id":1,"result":null}
```

```json
{"jsonrpc":"2.0","method":"keyDown","params":{"action":"org.example.demo.run","context":"key-1","payload":{}}}
```

Events are notifications with no ID and no reply. Supported event names are
`keyDown`, `keyUp`, `willAppear`, `willDisappear`, `didReceiveSettings`. Requests,
responses and events are limited to 65,536 bytes. Sessions permit at most 64 pending
requests; hosts call `cancel` on timeout. Unexpected, canceled or duplicate replies
are rejected. Peer messages/payloads are redacted in `Debug`; do not log raw wire JSON.

事件是沒有 ID 且不回覆的通知，支援上述五種名稱。各訊息最多 65,536 位元組，
每個工作階段最多 64 個待回覆請求；逾時由主機呼叫 `cancel`。非預期、已取消或
重複回覆一律拒絕。對端文字與負載在 `Debug` 中遮罩，勿記錄原始 JSON。

[Stream Deck's native protocol](https://docs.elgato.com/streamdeck/sdk/references/websocket/plugin/)
uses event envelopes over WebSocket, **not JSON-RPC**. `from_stream_deck_json` and
`to_stream_deck_json` explicitly translate the five supported native events, preserving
action/context/optional device/payload. Converted events must still pass the session's
consent gate. This subset bridge does not provide binary or manifest compatibility,
registration/command support, vendor runtime emulation, or hardware model support.

[Stream Deck 原生協定](https://docs.elgato.com/streamdeck/sdk/references/websocket/plugin/)
使用 WebSocket 事件封包，**不是 JSON-RPC**。`from_stream_deck_json` 與
`to_stream_deck_json` 明確轉譯上述五種事件，保留動作、情境、選填裝置及負載；
轉譯後仍須經工作階段的核准閘門。此子集不提供二進位與清單直接相容、註冊或命令
支援、供應商執行環境模擬，也未宣稱支援任何硬體型號。

## Twitch Helix codec / Twitch 請求編碼

`hub-integrations::TwitchClient` builds POST requests for markers, clips, chat,
commercials and ad snoozes using the official [Helix endpoint reference](https://dev.twitch.tv/docs/api/reference/).
Tokens and Client IDs are `Secret`; `Debug`, errors and state expose no raw values.
Only `TwitchRequest::expose_*` reveals wire data for a transport. Keep these values
out of profiles, logs, reports and exports. The codec performs no HTTP or OAuth flow.

`TwitchClient` 依官方規格組裝五種 POST 請求；Token 與 Client ID 皆以 `Secret`
保存，`Debug`、錯誤與狀態不揭露原值。僅 `expose_*` 供傳輸層取得線路資料；
不得寫入設定檔、日誌、報告或匯出。本編碼器不執行 HTTP 或 OAuth 流程。

The caller supplies validated broadcaster/sender IDs and Unix epoch seconds, sends
one request at a time and feeds its final HTTP status plus headers into `receive`.
Clips expect 202; other implemented endpoints expect 200. HTTP 401 blocks further
requests until a new client is configured; 403 and other refusals return status-only
errors. HTTP acceptance does not guarantee an action completed (for example, chat
can report `is_sent: false` in its body); application body interpretation is future work.

呼叫端提供已驗證的帳號 ID 與 Unix 秒數，每次送出一項請求，再傳回最終 HTTP
狀態碼及標頭。剪輯預期 202，其餘端點預期 200。401 會阻擋後續請求，須以新憑證
重建客戶端；403 等拒絕只回傳狀態碼。HTTP 接受不代表動作已完成（例如聊天本文
可能回報 `is_sent: false`），應用層回應本文解析留待後續實作。

429 uses the later of numeric `Retry-After` (relative seconds) and `Ratelimit-Reset`
(Unix seconds), with a 60 second fallback when both are absent, invalid or stale.
HTTP-date Retry-After is not supported and uses that fallback. Exhausted remaining
quota also enters cooldown. Arithmetic saturates; the exact deadline permits another
request. Host time should not move backward. Timeouts call `abandon_pending`; no
automatic retry occurs, because repeating chat, ads or clips could duplicate effects.
Late responses after a timeout must be discarded by the transport before a new request.

429 採有效的相對秒數 `Retry-After` 與絕對秒數 `Ratelimit-Reset` 中較晚者，
兩者皆無效、缺少或過期時保守冷卻 60 秒。不解析 HTTP 日期格式 Retry-After，
改採保守值。剩餘配額歸零也會冷卻；運算採飽和處理，期限到達才可重送。主機時間
應避免倒退。逾時呼叫 `abandon_pending`，不自動重試以免重複聊天、廣告或剪輯；
傳輸層須先丟棄逾時的晚到回覆，才能開始下一項請求。
