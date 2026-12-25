# Display synchronization / 螢幕同步

`hub-modules::DisplaySyncPipeline` connects the existing `hub-display` renderer,
animation clock and 128-bit `FrameCache` to `ReportChunker` and `HidTransport`.
It adds only a local workspace dependency; no external packages are introduced.

`hub-modules::DisplaySyncPipeline` 串接既有影格縮放、動畫時序、128-bit 快取、HID 分片與傳輸；只新增 workspace 內部相依，未引入外部套件。

## Calling contract / 呼叫契約

1. Prepare an `AnimatedIcon` with `hub_display::render_icon` (PNG/GIF) or `render`
   and `AnimatedIcon::new`. Choose the target dimensions, pixel format and byte
   order explicitly; the pipeline does not guess firmware display settings.
2. Call `bind_icon(logical_id, &model, slot_index, icon)`. M4315 accepts slots
   0 through 14; M131E accepts slot 0. One logical ID has one model.
3. Call `sync_frame(&mut transport, logical_id, &model, slot_index, elapsed_ms,
   output_report_bytes)` with elapsed time since binding and the current probed
   report limit. Use `icon.frame_at(elapsed_ms)` to schedule future calls; `Sent`
   also returns its `FrameTick`. Identical pixels skip even across animation frames.
4. Notify `on_device_disconnected(logical_id)` on disconnect or reset. Bindings
   survive, but every slot must be redrawn. `bind_icon` also forces a redraw, so
   compare with `bound_icon` first when the same picture may be applied again. `unbind_icon` releases an individual
   binding without sending a blank image.

1. 使用 `render_icon` 解碼 PNG／GIF，或以 `render` 與 `AnimatedIcon::new` 建立影格；呼叫端明確指定尺寸、像素格式與位元組序。
2. 呼叫 `bind_icon` 綁定不含識別資訊的邏輯 ID、機型與槽位：M4315 為 0–14，M131E 為 0；同一邏輯 ID 不可混用機型。
3. `sync_frame` 接收綁定後經過的毫秒數及即時探測的報告長度；使用 `frame_at` 安排下次呼叫，送出結果亦附時序。畫面內容相同即跳過，不產生 USB 寫入。
4. 拔除或重設時呼叫 `on_device_disconnected`，保留圖示綁定並清空全部槽位快取，重新連線後完整重畫；`bind_icon` 也會強制重畫，可能重複套用同一圖示時請先以 `bound_icon` 比對；`unbind_icon` 可釋放單一綁定，不會送出空白畫面。

## Normalized wire envelope / 正規化封包

The report ID is `0x20`. `ReportChunker` retains its 13-byte header (report ID,
zero-based u32 LE sequence, u32 LE chunk count, u32 LE chunk payload length).
Reassembled frame payload is: version `1` (u8), slot (u8), width (u32 LE), height
(u32 LE), format (u8: RGB565=0, RGBA8=1), byte order (u8: little=0, big=1), then
rendered pixel bytes. These 12 metadata bytes are chunked together with pixels.
Every report, including its header, fits the caller's dynamic limit (tested at
64 and 320 bytes). Reports are ordered, synchronous and unpadded.

報告 ID 為 `0x20`；沿用既有 13-byte 分片標頭。重組後內容依序為版本、槽位、寬、高、像素格式、位元組序與像素，前 12 bytes 為中繼資料。中繼資料與像素一起分片，包含標頭的每包總長均受動態能力上限約束（測試涵蓋 64 與 320 bytes），同步依序寫入、不補齊固定長度。

The per-device cache commits only after **all** writes succeed. A write failure
invalidates the slot and returns `ModuleError::DisplayWrite` with its slot,
zero-based failing chunk index, total chunks and original `HalError`. Retrying
starts at chunk zero, including when returning to the previously shown frame.
Preflight validation errors write nothing. Only the affected slot is invalidated.

全部封包成功後才提交快取；任一寫入失敗會使該槽位快取失效，並回傳包含槽位、失敗封包序號、總包數與原始 HAL 錯誤的結構化錯誤。下次從第零包完整重送，即使回到失敗前的影格也一樣；事前驗證失敗不寫入。其他槽位與裝置快取不受影響。

## Hardware verification boundary / 實機待驗邊界

This is a clean-room **normalized protocol**, not a claim of working M4315/M131E
firmware commands. Actual report ID, slot addressing, dimensions, encoding,
padding requirements, acknowledgements, pacing, USB bandwidth and reset behavior
must be verified independently on authorized hardware before native use. A
successful `write_output` confirms transport acceptance, not a screen ACK. The
caller must serialize other writers to the same device and deliver disconnect
notifications. `hub-daemon` does both for `POST /api/display/apply`, see
[daemon-ipc.md](daemon-ipc.md); its native path has not been verified on hardware.

本實作是純淨室正規化協定，尚未宣稱相容 M4315／M131E 韌體。報告 ID、槽位定址、實際尺寸、編碼、補齊要求、確認回應、傳輸節奏、USB 頻寬與重設行為，均須在獲授權實機上獨立驗證。`write_output` 成功只表示傳輸接受，並非螢幕 ACK；呼叫端須序列化同裝置其他寫入並傳遞斷線事件。`hub-daemon` 的 `POST /api/display/apply` 已負責這兩件事，見 [daemon-ipc.md](daemon-ipc.md)；其原生路徑未經實機驗證。

Virtual six-module integration tests cover both display models, full payload
reassembly, frame timing, independent slots/devices, disconnect redraw, invalid
requests, rebind/unbind and first/middle/last chunk failures with full retries.

虛擬六模組整合測試涵蓋兩款顯示器、完整像素重組、動畫時序、槽位／裝置隔離、拔插重畫、錯誤輸入、重新綁定與解除綁定，以及首包／中間包／末包失敗後完整重送。
