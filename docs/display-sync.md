# Display synchronization / 螢幕同步

`hub-modules::DisplaySyncPipeline` connects the existing `hub-display` renderer,
animation clock and 128-bit `FrameCache` to `HidTransport`. A frame is sent as one
baseline JPEG; the transport cuts it into reports.

`hub-modules::DisplaySyncPipeline` 串接影格縮放、動畫時序、128-bit 快取與傳輸。每一幀以一張 baseline JPEG 送出，由傳輸層切成報告。

## Calling contract / 呼叫契約

1. Prepare an `AnimatedIcon` with `hub_display::render_icon` (PNG/GIF) or `render`
   and `AnimatedIcon::new`, as `Rgba8` in the size of the screen
   (`hub_hal::display_size`: 72 for M4315, 240 for M131E). Another size is refused.
2. Call `bind_icon(logical_id, &model, slot_index, icon)`. M4315 accepts slots
   0 through 14; M131E accepts slot 0. One logical ID has one model.
3. Call `sync_frame(&mut transport, logical_id, &model, slot_index, elapsed_ms)`
   with elapsed time since binding. Use `icon.frame_at(elapsed_ms)` to schedule future calls; `Sent`
   also returns its `FrameTick`. Identical pixels skip even across animation frames.
4. Notify `on_device_disconnected(logical_id)` on disconnect or reset. Bindings
   survive, but every slot must be redrawn. `bind_icon` also forces a redraw, so
   compare with `bound_icon` first when the same picture may be applied again. `unbind_icon` releases an individual
   binding without sending a blank image.

1. 使用 `render_icon` 解碼 PNG／GIF，或以 `render` 與 `AnimatedIcon::new` 建立影格；格式為 `Rgba8`，尺寸必須等於螢幕（M4315 為 72、M131E 為 240），否則拒絕。
2. 呼叫 `bind_icon` 綁定不含識別資訊的邏輯 ID、機型與槽位：M4315 為 0–14，M131E 為 0；同一邏輯 ID 不可混用機型。
3. `sync_frame` 接收綁定後經過的毫秒數；使用 `frame_at` 安排下次呼叫，送出結果亦附時序。畫面內容相同即跳過，不產生 USB 寫入。
4. 拔除或重設時呼叫 `on_device_disconnected`，保留圖示綁定並清空全部槽位快取，重新連線後完整重畫；`bind_icon` 也會強制重畫，可能重複套用同一圖示時請先以 `bound_icon` 比對；`unbind_icon` 可釋放單一綁定，不會送出空白畫面。

## Direction / 圖片方向

The screens show pictures upright as seen on the module. A module that is mounted turned would show
them turned as well, so `DisplaySyncPipeline::turn_pictures(logical_id, quarter_turns)` takes what
`ModulePlacement::turns_to_upright` works out from the placement and from whether the base stands.
It is applied in one place: after fitting, before the comparison and the JPEG.

螢幕顯示的圖是以模組本身為準。模組轉了方向裝，圖也會跟著歪，所以引擎依 `placement` 的旋轉角度與底座是否直放，由 `turns_to_upright` 算出要轉幾個 90 度，再以 `turn_pictures` 交給同步管線。套用點只有一個：在裁切縮放之後、比對與 JPEG 編碼之前，所以「同一張圖不重送」比對的是轉過之後的結果。兩款螢幕都適用。

## Picture format / 圖片格式

`hub_display::encode_jpeg` writes a baseline JPEG with three components and no chroma
subsampling, and lowers the quality until it fits in 18 KiB. The transport sends 312
picture bytes in each 320-byte report. Source: [`cmh-sdk`](cmh-sdk-review.md).

`hub_display::encode_jpeg` 產生三分量、不做色度抽樣的 baseline JPEG，並降低品質直到不超過 18 KiB；傳輸層每個 320 bytes 報告放 312 bytes 圖片資料。來源見 [cmh-sdk 審查](cmh-sdk-review.md)。

The per-device cache commits only after the whole picture was sent. A failure
invalidates the slot and returns `ModuleError::DisplayWrite` with its slot and the
original `HalError`. The next call sends the whole picture again, including when
returning to the previously shown frame.
Preflight validation errors write nothing. Only the affected slot is invalidated.

整張圖片送出後才提交快取；失敗會使該槽位快取失效，並回傳包含槽位與原始 HAL 錯誤的結構化錯誤。下次完整重送，即使回到失敗前的影格也一樣；事前驗證失敗不寫入。其他槽位與裝置快取不受影響。

## Hardware verification boundary / 實機待驗邊界

The format comes from `cmh-sdk`, whose author observed it on their own modules. Pictures on
the M4315 passed our test on hardware on 2026-12-25. On the M131E plain colour pictures
passed as well. One with digits appeared turned 90 degrees clockwise there. On 2026-12-26 the
placement of the same dial read 90 degrees clockwise, which explains it; that the pictures
are upright now was confirmed on it the same day.
A successful `send_command` means that Windows
took the reports; the modules do not acknowledge a picture. The daemon therefore answers
`verified: false`, see [daemon-ipc.md](daemon-ipc.md).

格式來自 `cmh-sdk`，由其作者在自己的模組上觀察而得。M4315 的圖片已於 2026-12-25 通過我們的實機測試，M131E 的顏色圖也通過，當時數字圖整張順時針轉了 90 度。2026-12-26 讀到同一顆旋鈕的 `placement` 正是順時針 90 度，原因吻合；轉正後的結果也在同一天實機確認。`send_command` 成功只表示 Windows 已接受，模組不會回報圖片是否顯示，所以 daemon 固定回覆 `verified: false`，見 [daemon-ipc.md](daemon-ipc.md)。

Tests cover both models, frame timing, independent slots and devices, disconnect redraw,
refused requests, rebinding and full retries after a failure.

測試涵蓋兩款螢幕、動畫時序、槽位與裝置隔離、拔插重畫、錯誤輸入、重新綁定與失敗後完整重送。
