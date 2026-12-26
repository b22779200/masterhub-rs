# 本機控制桌初版

在專案根目錄執行：

```sh
cargo run -p hub-daemon --release -- --serve
```

開啟 <http://127.0.0.1:17890/>，點選積木上的控制鈕，再選擇動作即可自動儲存。按「立即測試」會模擬完整手勢並回報結果；「編輯保護」開啟時只顯示回饋，不執行動作。虛擬模式不會真的播放音樂、送出快捷鍵或開啟網頁。

可選參數：

```sh
hub-daemon --serve --port 17890 --mode virtual --config work/profiles.json
hub-daemon --serve --mode native --config work/profiles.json
```

預設為 `virtual`、連接埠 `17890`、目前目錄的 `profiles.json`。程式只監聽 `127.0.0.1`，不提供改成其他位址的選項。設定可能含私人網址或標籤，請將個人設定放在已忽略的 `work/`，不要提交至公開倉庫。原有 `--diagnose`、`--virtual-self-test` 保留。

同一位使用者一次只能執行一份 `--serve`，不論模式與連接埠；第二份會在接觸裝置與設定檔之前顯示說明並以代碼 1 結束。測試或刻意多開時加上 `--allow-multiple-instances`，兩份都用實機模式會讓按鍵重複反應。

## 支援範圍

- 虛擬模式提供 M0064、M4315、M003K、M032LE、M131E、M005S 六模組；經由虛擬 transport 注入報告，再經 `StandardModuleCodec` 與 `FlowDispatcher` 處理。
- 原生模式經由 `hub-cmh` 讀取按鍵與傳送圖片，會把 15 鍵面板與螢幕旋鈕切到軟體控制，正常結束時切回內建模式；原廠軟體執行時不接觸任何模組。介面停用模擬測試。設定環境變數 `MASTERHUB_NO_HARDWARE=1` 時完全不接觸實機，供測試使用。
- 旋鈕預設測試按壓，滾輪預設測試正向轉動，推桿預設測試移至 50%。旋鈕與滾輪也可由 API 傳入正負轉動量。
- 動作沿用現有 `ActionKind`。綁定可有選填的 `gesture`：`increase`（右轉、往上滾）、`decrease`（左轉、往下滾）、`press`（按下）；M003K 與 M131E 三種都有，M032LE 只有前兩種，其他機型不可使用。同一個控制項每種最多一筆。沒有 `gesture` 的綁定負責所有沒有另外設定的動作，其中音量步進在轉動時依方向決定正負。名稱與圖片取自沒有 `gesture` 的那筆，沒有時依 `increase`、`decrease`、`press` 的順序。推桿位置尚未影響動作參數。
- 每一組可有選填的 `lights`：`[{"model":"M003K","zone":0,"color":[255,0,0]}]`。只有 M003K（0–2）與 M005S（0–4），編號和控制項相同，每顆最多一筆；全 0 是關燈，沒有列出的燈不會去動。M131E 帶 `gesture` 的綁定可有選填的 `moved_picture`，是該動作後顯示 1.5 秒的圖片名稱；和 `picture` 一樣保存，匯出與匯入時拿掉。
- 每盞燈可有選填的 `effect`：`steady`（預設，不寫出）、`breathing`、`cycling`、`rainbow`。後兩種由模組自己配色，但 `color` 仍要填。
- 每一組可有選填的 `dial`，決定螢幕旋鈕平常顯示什麼：`clock`、`volume`、`temperatures`、`cpu_temperature`、`gpu_temperature`、`cpu_load`、`gpu_load`、`memory`。沒有就顯示圖示或圖片。
- 推桿上的 `SetPercent` 與 `set_brightness` 以推桿位置為準，存的數值不用；其他動作一次推動只執行一次。`step_brightness`（`{"step":10}`）調整電腦螢幕亮度。
- 在「目前設定頁」選單選擇「新增設定頁」即可建立空白頁；「切換設定頁」動作可指定已存在的頁面。此初版尚不提供重新命名或刪除設定頁。

## HTTP / JSON

所有成功的 API 回應為 JSON，失敗為 `{"error":"..."}`。錯誤不包含本機檔案路徑或原始 HID 位址。

| 方法與路徑 | 用途 |
| --- | --- |
| `GET /api/health` | `version`、`mode`、`dispatch_mode`、`active_profile_id`、`native_input_available` 與 `official_software`（呼叫官方軟體唯讀探測器） |
| `GET /api/devices` | `{"devices":[...],"modules":[...]}`；見下方「裝置清單」 |
| `GET /api/language` | `{chosen, system, languages:[{code,name}], texts}`；`chosen` 是 `auto` 或使用者選的語言，`texts` 是目前語言的全部文字，沒翻到的已補上英文 |
| `GET /api/language/<code>` | 某一種語言的 `texts`，只看不選；沒有這種語言時回傳 `404` |
| `PUT /api/language` | `{"language":"de"}` 或 `{"language":"auto"}`。立刻換掉引擎、系統匣與裝置圖的語言，程式自己取的按鍵名稱一起換，使用者取的不動；存在設定檔旁的 `language.json` |
| `GET /api/window` | `{"on_close":"ask"}`：按下 Starlatch 視窗的 X 時要做什麼。`ask` 先問、`keep` 只關視窗、`quit` 連引擎一起結束 |
| `PUT /api/window` | 同樣的內容，存在設定檔旁的 `window.json`；其他值回傳 `400` |
| `GET /api/config` | 完整 `AppConfig` |
| `PUT /api/config` | 接受完整 `AppConfig`，原子存檔並熱更新 dispatcher，保留編輯保護模式與自動切換的手動退回目標；回傳含新 revision 的設定 |
| `GET /api/config/export` | 呼叫 `hub_profiles::export_verified_clean()`，回傳 `{config, cleaned_count}`，不改動正在使用的設定；下載時只取 `config` |
| `POST /api/profiles/import/inspect` | 接受社群設定 JSON，回傳 `review_id`、`report` 與繁體中文 `summary`；不存檔、不執行 |
| `POST /api/profiles/import/commit` | 確認已檢查的 `review_id`，只新增或自動更名，原子存檔並熱更新；詳見控制台整合文件 |
| `GET /api/integrations/status` | `{obs, discord, streamlabs}`，各有 `state`、白話 `last_error` 與 `token_configured`，永不回傳密碼或權杖；保管庫讀不到時回傳 `503` |
| `PUT /api/integrations/discord/config` | 選填 `application_id`（數字字串）、`token` 或 `clear_token`、`enabled`；權杖只寫憑證庫 |
| `PUT /api/integrations/streamlabs/config` | 選填 `token` 或 `clear_token`、`enabled`；`{}` 就是連接這台電腦的 Streamlabs Desktop |
| `GET /api/integrations/obs/status` | 本機 endpoint、port、password_configured、最後連線 state 與白話 last_error，永不回傳密碼 |
| `PUT /api/integrations/obs/config` | 本機 port、選填 password 或 clear_password；密碼只寫憑證庫，不寫 profiles.json |
| `GET /api/autostart/status` | `{"status":"disabled"}`、`enabled`、`outdated`（登錄的是另一個位置）或 `unsupported`（不是 Windows）；讀不到時回傳 `503` 或 `422` 與可直接顯示的白話原因 |
| `PUT /api/autostart` | `{"enabled":true}` 或 `{"enabled":false}`，不接受其他欄位；回傳變更後從系統讀到的狀態。登錄的是 `hub-daemon.exe` 自己（它不開視窗），固定實機模式加系統匣，並帶入完整的 `--config` 路徑 |
| `GET /api/audio/endpoints` | `{simulated, outputs, inputs}`，每個裝置只有不透明 `id` 與友善名稱 `name`。虛擬模式固定回傳示範裝置，不讀取真正的裝置；原生模式列出作用中的裝置，讀不到時（含非 Windows）回傳 `503`。`id` 每次啟動都不同，設定檔只存 `name` |
| `GET /api/diagnostics/bundle` | 去敏診斷報告，只有數字、是非與程式內建的字詞；列不出裝置時 `modules` 為 `null` |
| `POST /api/display/preview` | 縮放 PNG／GIF 並回傳首幀，不接觸裝置；詳見[控制台整合文件](daemon-console-integration.md) |
| `POST /api/display/apply` | 把圖示送到 M4315／M131E 螢幕，畫面未變時不重傳；詳見下方「套用圖示到螢幕」 |
| `GET /api/pictures` | 已保存的預設圖示清單與每片面板的送出狀態；詳見下方「按鍵圖示的保存與自動送出」 |
| `PUT /api/pictures` | 保存網頁畫好的預設圖示或使用者裁好的圖片 |
| `GET /api/pictures/<名稱>` | 取回一張保存的圖片：`{"png":"<base64>"}` |
| `POST /api/pictures/resend` | 每顆鍵都重新送一次，指定過的燈光也是 |
| `/api/wall…` | 十五屏拼圖牆；詳見下方同名段落 |
| `GET /api/brightness` | `modules`（`keys`、`dial`、`dim_after_seconds`、`dim_to`，沒設定過是 `null`）與 `computer`（每個調得動的電腦螢幕的亮度） |
| `PUT /api/brightness/modules` | 欄位同上；亮度 1 到 100，`dim_after_seconds` 為 `null` 或 10 到 86,400。存在設定檔旁的 `backlight.json` |
| `POST /api/brightness/computer` | `{"level":60}`，所有螢幕一起調，最低 5；沒有螢幕可調回傳 422 |
| `PUT /api/brightness/away` | `{"on":true}`，電腦鎖定、關螢幕或睡眠時，裝置的螢幕和燈是否一起關 |
| `GET /api/ai` | AI 額度：`minutes`、`paces`、`on`、`shown`（每家顯示哪個帳號的 `id`）與 `accounts`（`service`、`id`、`name`、`own`、`state`、`usage`、`at`、`signing_in`）。`id` 為 0 是官方程式原本的帳號。`state` 是 `unknown`、`fine`、`missing`、`signed_out`、`too_old`、`failed`。不回傳資料夾位置 |
| `PUT /api/ai` | 只改有寫的：`{"minutes":5,"on":{"codex":true},"shown":{"claude":1}}`；`minutes` 要在 `paces` 裡，0 是只在要求時更新。存在設定檔旁的 `ai-accounts.json` |
| `POST /api/ai/accounts/name` | `{"service","id","name"}`，改帳號的名字；`id` 為 0 也可以；名字 1 到 40 字 |
| `POST /api/ai/refresh` | 馬上再問一次；15 秒內問過的不重複，反重力是 2 分鐘 |
| `POST /api/ai/accounts` | `{"service","name","folder"}`，加入帳號，回傳另有 `added`；`folder` 可不填，填了就用那個已經登入的資料夾 |
| `POST /api/ai/accounts/sign-in`、`remove` | `{"service","id"}`。登入會打開官方程式的視窗，15 分鐘沒完成或引擎關閉就收掉；移除自己建立的帳號會先登出再刪掉它的資料夾（在 `ai-accounts/`，裡面有 `masterhub-account.txt` 標記、而且不是連結才刪），使用者指定的資料夾不動 |
| `GET /api/weather`、`PUT /api/weather` | 天氣的地點；`{"place":{"name","latitude","longitude"}}` 或 `{"place":null}`。沒有地點就不連網；存在設定檔旁的 `weather.json` |
| `POST /api/weather/search` | `{"name":"…"}`，向 Open-Meteo 查地點 |
| `GET /api/live-state` | 音量、最高溫度、計時器與正在播放的歌，供頁面預覽 |
| `POST /api/timers/toggle`、`reset` | 頁面上操作計時器：`model`、`control_index`，`toggle` 另有 `seconds`、`mode`（`countdown`、`pomodoro`、`stopwatch`）、`flash_seconds` |
| `POST /api/knob-mode` | `{"model","control_index","mode"}`，換旋鈕的用途；沒有這種用途是 `404` |
| `GET /api/key-faces/<名稱,名稱>` | 按鍵數值的圖，和送到裝置的相同；一次最多 15 個。Claude Code 或 Codex 等人確認時，另外有名稱後面加 `!` 的那張，兩張每 0.7 秒輪流。額度的名稱後面可以加 `:<帳號 id>`，例如 `codex_usage:2`；沒有加就用 `shown` 的帳號 |
| `POST /api/dial-page` | `{"page":2}`，螢幕旋鈕換到第幾個畫面（從 0 數）；沒有那個畫面是 404 |
| `POST /api/apps/icon` | `{"program","side"}`，程式自己的圖示：`{"available","png"}` |
| `GET /api/backup/export`、`POST /api/backup/restore` | 完整備份（設定、圖片、拼圖牆與 SHA-256）；還原會取代現在的設定，內容最大 36 MB |
| `GET /api/history`、`POST /api/history/restore` | 自動留下的最近 10 份設定：`states`（`time`、`same` 等）；`{"time":…}` 退回。存在設定檔旁的 `history` 資料夾 |
| `GET /api/apps` | 開始功能表的程式：`{"apps":[{"name","program"}]}`，`program` 可直接用在 `launch_app` |
| `GET /api/audio/programs` | 正在使用聲音的程式檔名 |
| `GET /api/activity` | 最近收到的操作、目前的電腦音量與面板送出狀態；詳見下方「剛才收到的操作」 |
| `POST /api/plugins/inspect` | 唯讀檢查外掛清單；詳見下方「外掛清單檢查」 |
| `POST /api/mode` | `{"mode":"active"}` 或 `{"mode":"editing_preview"}` |
| `POST /api/simulate/event` | 虛擬事件，單動作或多動作；回傳逐步 `steps`；原生模式回傳 `409` |
| `POST /api/simulate/foreground` | `{ "process_name": "obs64.exe" }`、`{ "process_name": null }` 或 JSON `null`；回傳 `active_profile_id` 與 `switched`；原生模式回傳 `409` |
| `POST /api/config/import` | 舊版相容 API，載入完整設定並重新計算匯入同意旗標，會替換整份設定；控制台社群匯入改用上面的兩階段流程 |
| `OPTIONS /api/*` | 引擎自己頁面的 CORS 預檢 |

`PUT` 需送回最近讀取的 `revision`；伺服器成功存檔後遞增，舊 revision 回傳 `409`，避免多視窗互相覆寫。無效 schema、重複設定頁、重複控制鈕或超出模組範圍的索引回傳 `400`。存檔失敗時回傳 `500` 並保留原本執行中的設定。原子替換與上一版備份沿用 `AtomicProfileStore`。

事件範例：

```json
{"model":"M4315","control_index":0,"kind":"press"}
```

```json
{"model":"M003K","control_index":1,"kind":"rotate","value":-1}
```

```json
{"model":"M005S","control_index":2,"kind":"move","value":72}
```

`control_index` 從 0 起算。`press` 支援 M4315、M003K、M131E；`rotate` 支援 M003K、M032LE、M131E，轉動量為 -127 到 127 且不可為 0；`move` 支援 M005S，數值為 0 到 100。M0064 為底座，不接受控制事件。

成功事件回應包含 `outcomes`（動作執行狀態與摘要）、`preview`、`held_keys_released`、`released_key_count`（此服務實例的累計快捷鍵釋放計數）與最新的 `active_profile_id`。每次測試結束都釋放快捷鍵，包含被匯入同意機制阻擋的失敗情況。模擬後切換的設定頁反映於執行中設定，重新啟動前如需保留請再儲存設定。

## 裝置清單

`GET /api/devices` 每次都回傳當下的狀態，模組接上或拔下後再讀一次即可。少了任何模組都是正常狀態，不是錯誤。

- `modules`：固定六筆，依序為每種積木的 `{"model":"M4315","connected":true,"count":1}`，介面用它分辨哪些已接上。
- `devices`：實際接上的裝置。欄位與先前相同，另加 `placement`：`{"column","row","columns","rows","rotation_degrees","standing"}` 或 `null`。欄列由 USB 連接埠推算，從 1 起算、以底座平放為準；`standing` 是底座是否直放，還不知道時為 `null`。控制台依此自動排列，見 [cmh-sdk 審查](cmh-sdk-review.md)。

## 套用圖示到螢幕

`POST /api/display/apply`：

```json
{"logical_id":"sim-m4315-0","model":"M4315","slot_index":0,"width":72,"height":72,"data_base64":"<PNG 或 GIF 的標準 base64>"}
```

`logical_id` 取自 `GET /api/devices`，且機型必須相符；`slot_index` 在 M4315 為 0–14、M131E 為 0。圖片與尺寸限制和預覽相同：請求最多 90,000 bytes、檔案最多 65,536 bytes、來源每邊 1–256、目標每邊 1–144（省略時 72）。實際送出的尺寸一律是螢幕的尺寸（M4315 為 72×72，M131E 為 240×240），`width`、`height` 只檢查範圍。

```json
{"status":"synced","frames":1,"chunks_sent":7,"cache_key_hex":"<32 字元>"}
```

原生模式的回應另有 `"verified":false` 與 `message`「已送出，尚未經實機驗證，請看積木確認」：模組不會回報圖片是否真的顯示。這段文字對兩種螢幕都一樣；M4315 的圖片其實已於 2026-12-25 通過實機測試，M131E 的圖片於 2026-12-26 通過。

`frames` 與 `chunks_sent` 是這一次實際送出的幀數與封包數。同一位置的畫面相同時，`status` 為 `skipped_unchanged`，兩者皆為 0。GIF 目前只送第一幀，daemon 不播放動畫，也只保留這一幀。

| 狀態碼 | 原因 |
| --- | --- |
| `400` | 圖片、尺寸、機型或螢幕位置不正確，或裝置與機型不符 |
| `404` | 找不到這個 `logical_id`；回應不含收到的內容 |
| `413` | 請求或檔案太大 |
| `422` | 這個裝置介面不能接收這張圖片 |
| `503` | 列不出裝置，或圖片沒有送出（例如原廠軟體正在執行）；下次會完整重送 |

虛擬模式經由 `VirtualHubTransport`，不接觸任何裝置。原生模式經由 `hub-cmh` 傳送。裝置拔除或讀取失敗時會清除該裝置的畫面快取，重新接上後會自動完整重畫 M4315 與 M131E。這個 API 送的圖不會保存，下次自動更新該顆鍵時會被設定的圖示取代。圖片以 baseline JPEG 傳送，`chunks_sent` 是它需要的報告數，`synced` 只代表 Windows 已接受，見[螢幕同步文件](display-sync.md)。

## 按鍵圖示的保存與自動送出

引擎的 `panel-pictures` 執行緒讓每片 M4315 與 M131E 顯示目前設定頁的圖。它只重送有變的圖，不需要開著網頁，並依模組裝的方向把圖轉正。M131E 是圓螢幕，圖示與名字會縮小一點以免被切掉；它的 `look` 以 `r1` 開頭，與按鍵的 `1` 分開，圖片為 240 × 240。

圖的來源依序為：

1. 綁定的 `picture`：使用者自己的圖。要顯示名字時，用網頁寫好名字的那一張（`look` 是 `1|<picture 名稱>|<名字>`）；還沒有就先用原圖。
2. 網頁用同一個動作與名字畫好的圖。
3. 引擎內建、預先畫好的圖示。從沒開過網頁時就用這個，和常用名稱相同時含名字，否則只有圖示。
4. 沒有設定的鍵是單色底。

`PUT /api/pictures`，兩個欄位都可省略，合計最多 64 張：

```json
{"faces":[{"look":"1|play|播放","png":"<base64>"}],"images":["<base64>"]}
```

回傳 `{"images":["<32 字元名稱>"]}`，把名稱寫進綁定的 `picture` 即可。只收正方形、每邊 72 或 240 的 PNG，每張最多 180,000 bytes；所有圖片合計最多 512 張、16 MB，滿了先清掉沒有用到的，還是放不下就回傳 `507`。請求仍受 256 KiB 上限限制。

圖片存在設定檔旁的 `pictures/`，先寫暫存檔再改名。設定檔與上一版備份提到的圖不會被清掉。`picture` 與 `hide_name`（`true` 表示圖上不寫名字，預設圖示也適用）是選填欄位，舊設定檔可直接使用；第一次存入圖片之前，會把原本的設定留一份 `profiles.before-pictures.json`。匯出與匯入都會拿掉 `picture`。

`GET /api/pictures` 的 `panels` 每片一筆，`state` 與每顆鍵的 `keys` 為：

| 值 | 意思 |
| --- | --- |
| `sent` | Windows 已接受。模組不會回報是否真的顯示 |
| `sending` | 還在送，或剛改過設定 |
| `failed` | 失敗後隔 1、2、5、10、20 秒各再試一次，仍然不行。重新接上、改設定或 `resend` 會再開始 |
| `official_software` | 原廠軟體正在執行，等它結束後自動送 |
| `wall` | 按鍵上現在是拼圖牆，不是圖示 |

每筆另有 `turns`：圖片要順時針轉幾個 90 度才是正的。

## 螢幕旋鈕上的歌

`GET /api/live-state` 的 `now_playing` 有 `available`、`key`、`title`、`artist`、`playing`；歌名、狀態或封面不同，`key` 就不同。

`GET /api/media/now-playing/face/<slow|normal|fast|off>` 回傳引擎畫給旋鈕的同一組畫面，網頁照著播，不另外模仿：`whole` 是第一張（240 × 240 PNG），`strip` 是每一張的歌名區塊由上往下排（PNG），`title` 是區塊位置（左、上、右、下），另有 `frames`、`delay_ms`、`at_ms`（已經播了多久）和 `key`。沒有播歌時是 `404`。

## 十五屏拼圖牆

| 端點 | 作用 |
| --- | --- |
| `GET /api/wall` | `walls`（每面有 `id`、`page`、`name`、`frames`、`delay_ms`、`turns`）、`on`、`showing`（播放中的 `id` 或 `null`）、`idle_seconds`、`change_seconds`（`null` 表示不自動）、`limits` |
| `GET /api/wall/cover/<id>` | 第一張畫面的 15 格：`{"turns":0,"tiles":["<base64>"]}` |
| `POST /api/wall/begin` | `{"name","frames","delay_ms","turns"}`，回傳 `{"upload":1}` |
| `POST /api/wall/tiles` | `{"upload":1,"tiles":["<base64>"]}`，依畫面、再依按鍵編號的順序，可分很多次 |
| `POST /api/wall/finish` | 全部收齊才會加進去，並立刻播放；最多 8 面 |
| `POST /api/wall/show`、`remove` | `{"id":1}`，播放、刪除 |
| `POST /api/wall/icons` | 回到圖示 |
| `POST /api/wall/page` | `{"id":1,"page":"default"}`，只在這一組播；`null` 是每一組 |
| `POST /api/wall/settings` | `{"on":true,"idle_seconds":30,"change_seconds":60}`，5 到 3,600 秒或 `null` |

每格必須是 72 × 72、彩色的 baseline JPEG，最多 16 KiB；最多 600 張畫面、每張至少 50 毫秒、合計 32 MB。內容存在設定檔旁的 `wall/`。播放時只送和上一張不同的格子，來不及就跳過畫面。M4315 的按鍵按下時若正在播放，只會叫回圖示，不執行動作。

瀏覽器播不了的影片：`POST /api/wall/source`（`{"name","size"}`，最大 1 GB）取得編號，再以 `PUT /api/wall/source/<編號>/<位移>` 依序送出內容，類型必須是 `application/octet-stream`，每段最多 2 MiB。收齊後引擎用 Windows 的 `MediaTranscoder` 轉成 MP4（無聲、長邊最多 640、前 5 分鐘）。`GET /api/wall/source/<編號>` 回傳 `state`：`receiving`、`converting`、`ready`、`failed`；完成後 `GET …/film` 取回檔案，`POST /api/wall/source/done` 刪掉暫存檔。一次只轉一個。

## 剛才收到的操作

`GET /api/activity` 回傳 `events`（新的在前）、`volume`（`{"percent","muted"}` 或 `null`）與 `panels`。每筆 `events` 有 `number`、`model`、`control_index`、`kind`（`press`、`turn`、`slide`）、`value`、`label`、`text`、`ok`、`ago_ms`。只留在記憶體，不寫入檔案，也不進診斷報告。

`readings` 是螢幕旋鈕正在用的電腦數值（`cpu_temperature`、`gpu_temperature`、`cpu_load`、`gpu_load`、`memory`，讀不到是 `null`）；這一組沒有設定 `dial` 時整個是 `null`。`dial_page` 是現在的第幾個畫面，`dial_readings` 是每個畫面各自的數值。

## 設定檔裡的其他欄位

都可以省略，舊設定不必遷移。

- 綁定：`mode`（旋鈕的第幾種用途，0 到 3）、`style`（`icon`、`back` 六位十六進位、`size`、`place`）、`picture`、`moved_picture`、`hide_name`；`gesture` 另有 `long_press`、`double_press`、`hold_increase`、`hold_decrease`。
- 設定頁：`page_of`（是哪一組的後續頁面）、`back_to_first`、`key_faces`（`[{"slot","face","account"}]`，`account` 是額度帳號的 `id`，可省略）、`resting`（`{"seconds","faces"}`）、`dial`、`dial_account`、`dial_more`（後面的畫面 `[{"face","account"}]`，連 `dial` 最多 10 個）、`dial_seconds`（自動換下一個，3 到 3600 秒，省略是不自動換）、`marquee_speed`、`lights`。
- 最外層：`picture_turns`（`[{"model","turns"}]`，每個機型的圖片多轉幾個 90 度）、`snippets`、`panels`（使用者自己存的面板 `[{"id","name","bindings","key_faces"}]`，最多 30 個，只能有 15 鍵螢幕的設定；匯出和匯入都不帶）、`usb_port`（使用者標記的 USB 孔，`U1` 到 `U4`；匯入時不帶）。
- 動作：`alternate`（`first`、`second`）、`key_page`（`go` 為 `next`、`previous`、`first`）、`dial_page`（`go` 同上，換螢幕旋鈕的畫面）、`timer`、`type_text`、`screens_off`，以及 `audio` 的 `SwapDefaultOutput`。

## 外掛清單檢查

`POST /api/plugins/inspect` 的內容就是外掛清單本身，最多 65,536 bytes，在讀取內容前就檢查長度。格式見[外掛開發契約](plugin-sdk.md)。

```json
{"name":"Demo","version":"1.0.0","action_count":1,"permissions":["network"],"high_risk":true,"requires_user_approval":true}
```

只由 `PluginManifestValidator` 檢查文字，不下載、不存檔、不執行，也不記錄同意。名稱會去除使用者資料夾名稱，以及零寬與改變文字方向的隱藏字元；它仍是不可信的文字，顯示時不可當成 HTML。未通過時回傳 `400`，太大時回傳 `413`，錯誤為固定的白話說明，不含清單內容。識別碼含路徑穿越字元、未知欄位（例如自行宣告已同意）、未知或重複權限、要求權限卻未宣告高風險，都會被拒絕。

## 獨立前端與輕量設計

`app/` 是無框架、無打包、無外部 CDN 的靜態前端：`index.html`（外框與固定的設定區塊）、`app.css`、`app.js`（介面、存檔與復原、API adapter）、`model.js`（模組與動作目錄、頁面內模擬）、`deck.js`（裝置圖與模組位置）、`mount.js`（底座接口、可放位置與方向）、`pictures.js`（按鍵圖片）、`wall.js`（拼圖牆）、`steps.js`（步驟與錄製的整理）、`boards.js`（拼板的擺法）、`icons.js`、`key-art.js`（十種圖示風格）、`device-svg.js` 與 `device-spec.json`（裝置圖）。`GET /notice.txt` 回傳根目錄 `THIRD_PARTY_NOTICES.md` 的第三方授權聲明。daemon 在建置時嵌入全部檔案，執行時不需要 Node、WebView 或原始碼目錄。關閉瀏覽器頁面不會結束 daemon。

「試按看看」只在頁面內模擬，期間只會讀取 `GET /api/devices`。頁面每 5 秒讀一次裝置清單，分頁在背景時停止；所有裝置欄位只在 `app.js` 的 `readDevices()` 解讀，缺少的欄位會用預設值。接上哪些模組以 `modules` 為準；沒有這個欄位時改由 `devices` 推測並標「無法確認」，讀取失敗時保留上次的結果，也標「無法確認」。`placement` 目前不採用。模組位置存在瀏覽器的 `localStorage`，不屬於設定檔。

前端與 HTTP 之間僅透過 `app.js` 的 `api()` adapter 連接。`masterhub-window.exe`（`crates/hub-window`，使用 `wry` 與 Windows 內建的 WebView2）是另一個程式，只負責用自己的視窗顯示這個 loopback 頁面；引擎沒有執行時會先啟動它。視窗裡的頁面多一個 `window.masterhubWindow`：頁面用 `tell("busy" | "close" | "start")` 告訴視窗，視窗按下 X 時呼叫 `closing()`；2 秒沒有回應就直接關窗，引擎繼續執行。引擎結束時會關掉視窗。同一個連接埠只開一個視窗。沒有 WebView2 時改開瀏覽器。檔名不能是 `masterhub.exe`，那是原廠程式的名字，引擎看到它會停手。若需獨立開發前端，可用任何本機靜態伺服器提供 `app/` 並將 `API_BASE` 指向 daemon 的 loopback URL。直接雙擊 `file://` 不受支援，因為不允許 `null` 來源。

HTTP 使用標準庫同步 `TcpListener`，單執行緒依序處理請求，不使用 async runtime。請求標頭上限 16 KiB、內容上限 256 KiB（圖片 90,000 bytes、外掛清單 64 KiB、待轉換影片每段 2 MiB）；每次讀寫有 2 秒逾時且整個讀取另有總時間限制，拒絕重複標頭與 transfer encoding，連線會保持開啟，供瀏覽器重複使用；60 秒沒有新請求，或請求帶有 `Connection: close` 就關閉，同時最多 64 條。還沒送出請求的連線不會擋住別人，送到一半的慢速請求仍可能短暫延遲其他連線。

只接受實際 loopback Host，來源只接受引擎自己的頁面，也就是 `http://localhost` 或 `http://127.0.0.1` 加上引擎目前的埠；同一台電腦上其他埠的網頁、`null`、任意網域及 localhost 偽裝後綴都拒絕。寫入需要 `application/json`。不帶 Origin 的本機 CLI 可呼叫，沒有遠端驗證或權限管理；本機可信程式可管理設定。頁面附 CSP，禁止外部腳本及被第三方頁面嵌入。

匯出現在會巡覽全部字串與物件鍵，包含設定頁名稱、控制鈕標籤、序列名稱、每個動作的字串與巢狀擴充資料，沿用 `hub_macros::scrub_user_paths` 去除 Windows、macOS、Linux 使用者家目錄中的名稱。一般 http(s) 網址保留原樣；自由文字若含非路徑的個資仍需分享前檢視。高風險動作會重設匯入同意狀態，匯出不修改執行中的設定。

## 驗證

`crates/hub-daemon/tests/http.rs` 使用 `127.0.0.1:0` 配置獨立測試實例，驗證實際 TCP 請求與完整 codec / dispatcher 流程：健康狀態、六模組、嵌入資源、設定原子替換與備份復原、存檔失敗保留原狀、版本衝突、預覽熱更新、所有控制家族、設定頁切換、匯入同意阻擋、匯出去敏、本機來源與請求限制、原生探索邊界。

```sh
python scripts/check-public-safety.py
python scripts/check-public-safety.py --staged
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

不將記憶體目標當成跨平台保證；請以 release 版並分別量測 daemon 與瀏覽器程序。

## 多動作與自動切換設定頁

「一次做好幾件事」可以錄製，也可以自己加步驟，並自動儲存。虛擬模式不會影響桌面。單一等待最多 60,000 毫秒、總等待最多 300,000 毫秒、最多 512 個步驟，沿用 `hub-macros` 的驗證限制。

步驟除了 `action` 與 `delay_ms`，還有：

| 步驟 | 內容 |
| --- | --- |
| `{"input":…}` | `{"key_down":"W"}`、`{"key_up":"W"}`、`{"click":{"button":"left","count":2,"at":[640,360]}}`、`{"button_down":{"button":"left"}}`、`{"button_up":…}`、`{"move_to":[x,y]}`、`{"wheel":-3}`。`button` 為 `left`、`right`、`middle`、`back`、`forward`；`at` 是以主螢幕左上角為 0 的實際像素，省略就是滑鼠現在的位置 |
| `{"repeat":3}`、`{"repeat_end":{}}` | 中間的步驟重複幾次，`0` 是直到停止；要成對，最多四層 |
| `{"snippet":"<id>"}` | 放入設定最外層 `snippets`（`[{"id","name","steps"}]`，最多 100 個）的步驟；片段內不能再有片段 |

序列本身可加 `repeat`（預設 1，`0` 是直到停止，最多 9,999）。沒有用到新功能的序列，存檔格式和以前相同；**舊版引擎讀不懂新的步驟，會拒絕整份設定**，要換回舊版請用當時的設定資料夾。匯出與匯入時，片段會先展開成一般步驟。含 `input` 的匯入序列要使用者同意才執行。

沒有任何等待的重複，每一輪會休息 10 毫秒。序列只有動作、等待合計不超過 1 秒且不重複時，照舊在事件執行緒直接做完；其他的由 `player.rs` 的執行緒執行，`handle_event` 立即返回「開始了」，不會擋住其他按鍵。結束、失敗或取消時，按住的鍵和滑鼠鍵都會放開。同一個控制項再按一次就取消，由 `QueuedTarget` 在排隊之前處理。

| 路徑 | 說明 |
| --- | --- |
| `POST /api/record/start` | `{"mouse":true}`，開始用低階掛鉤聽鍵盤（與滑鼠）。螢幕上方同時出現置頂的紅色牌子，畫不出來就不錄。Ctrl+F12 或點牌子會停止；最多 300 秒或 1,000 筆。會先停止正在執行的序列；程式送出的按鍵不記 |
| `GET /api/record` | `recording`、`count`、`ended`（`by_user`、`too_long`、`too_many` 或 `null`），不含內容 |
| `POST /api/record/stop` | 結束並交出 `events`；沒有在錄製時是 `409`。內容只在記憶體，交出後就清掉。虛擬模式不聽鍵盤，固定回傳一段示範 |
| `GET /api/pointer` | 滑鼠現在的 `x`、`y` |
| `POST /api/play/stop` | 停止正在執行的序列 |

`GET /api/activity` 的 `playing`（`name`、`model`、`control_index` 或 `null`）是正在獨立執行的序列，`ended`（`number`、`name`、`text`、`ok`）是上一個怎麼結束的。把事件整理成步驟在前端的 `app/steps.js`；`tests/http.rs` 會比對前端與 `hub-macros` 的上限。

原本的單動作 `action` JSON 不需遷移。多動作使用同一欄位，內容如下：

```json
{
  "model": "M4315",
  "control_index": 0,
  "label": "直播準備",
  "action": {
    "name": "直播準備",
    "steps": [
      { "action": { "type": "hotkey", "keys": ["Ctrl", "M"] } },
      { "delay_ms": 250 },
      { "action": { "type": "switch_profile", "profile_id": "stream" } }
    ],
    "awaiting_import_consent": false
  },
  "awaiting_import_consent": false
}
```

Rust 呼叫端使用 `BindingAction::Single(ActionKind)` 或 `BindingAction::Sequence(ActionSequence)`，也可透過 `.into()` 建立。序列內切換設定頁會立即生效，後續步驟繼續執行原本的序列；找不到目標頁時停止後續步驟。每個快捷鍵步驟執行完或失敗時都立即釋放，不會跨等待持續按住。單動作的按住／放開行為維持相容。

`steps` 回應是按原始順序排列的 `{index, executed, summary}`，索引從 0 開始；成功等待也有一筆結果，取消或失敗後尚未執行的步驟標記 `executed: false`。`outcomes` 保留原本介面，一次序列有一筆整體完成摘要。序列動作失敗會回傳 `200` 與 `outcomes[].executed: false`，匯入同意阻擋仍回傳 `422`，保護模式則回傳空 `outcomes` 和 `steps`。

分享設定需透過 `AppConfig::import_json` 或 `/api/config/import` 載入；不可信檔案無法自行清除高風險動作的旗標。`PUT /api/config` 用於使用者已信任的本機編輯。序列內任一步含啟動程式或外部擴充動作，整個綁定與序列都需同意；介面允許使用者檢查後一次允許，之後儲存為自己的設定。原子儲存的本機設定載入不會重新要求已給予的同意。

展開「設定頁管理」，輸入 `obs64.exe` 等檔名或點範本，將目前設定頁綁定程式。測試時先手動選擇日常頁，再輸入想體驗的程式並點「模擬切換前景程式」；點「模擬離開程式」退回最後手動選擇的頁面。比對不分大小寫，接受事件來源傳入完整路徑但只比對檔名；多頁綁同一程式時採設定順序的第一頁。沒有相符頁面或前景為 `None` 時，只會從自動切換狀態退回；手動選擇的頁面會保留。設定中的 `match_process` 是跨平台資料，目前本機 HTTP 服務提供模擬入口，尚未新增作業系統前景程式監看器。

`key_art`（選填）是全部按鍵的圖示風格，最多 16 個小寫英文字母；省略是 `twokey`，`plain` 是還沒有風格以前的樣子。圖由控制台照 `app/key-art.js` 畫好後送來，引擎只用它分辨哪些圖屬於哪種風格（`look` 開頭是 `1-<風格>`，旋鈕是 `r1-<風格>`，`plain` 沒有後綴）。

`boards`（選填，最多 20 個）是使用者存下的擺法：`{id, name, standing, modules: [{model, column, row, rotation_degrees}], profile_id}`。欄、列從 1 起算，與 `placement` 相同。`profile_id` 有值時，每個模組都通電、位置與方向都相符，並且連續兩次讀到一樣，才切到該頁；同一個擺法只切一次，之後手動換頁不會被蓋回。欄列超出底座、角度不是四個直角之一、同型號重複或編號重複會被拒絕；指到的頁已經不存在時不切換。匯入分享的設定時會清掉 `boards`。

使用者手動選頁時，`PUT /api/config` 可附加請求專用的 `manual_profile_selection: true`（不存入設定檔）；選到同一頁也會將該頁明確設為手動目標。一般編輯不改變手動退回頁，刪除退回頁則改以目前有效頁作為退回目標。執行期自動切換不寫磁碟；重新啟動以已儲存的目前頁為手動目標。

### 取消與執行緒邊界

`SequenceRunner` 在呼叫執行緒等待，請將 `handle_event` 放在播放執行緒，事先複製 `FlowDispatcher::playback_control()` 給輸入／介面監看器。斷線監看器立即呼叫 `PlaybackControl::on_device_disconnected(device_id)`；保護模式監看器呼叫 `PlaybackControl::set_mode(EditingPreview)`。兩者透過 `CancelToken` 喚醒等待，不必先取得 dispatcher 的鎖，尚未執行的步驟不會執行。其他裝置斷線不影響目前序列；保護模式也會阻擋之後的新事件。既有 `FlowDispatcher::set_mode` 與斷線事件同樣會送出取消訊號並釋放其追蹤按鍵。

取消可打斷等待並阻止下一步，無法搶占正在執行的同步 `ActionBackend::execute`；backend 必須及時返回。HTTP 體驗服務維持單執行緒、循序處理請求，等待合計 1 秒以內的短序列會延後其他 HTTP 請求；較長的在自己的執行緒，不影響請求。跨執行緒斷線／保護模式取消由流程層測試驗證，未將尚未接入的原生監看器當作已交付功能。
