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

## 支援範圍

- 虛擬模式提供 M0064、M4315、M003K、M032LE、M131E、M005S 六模組；經由虛擬 transport 注入報告，再經 `StandardModuleCodec` 與 `FlowDispatcher` 處理。
- 原生模式使用 `Win32HidTransport` 探索並回傳既有去敏裝置描述。既有 transport 的實機輸入輪詢尚未實作，本次不改動該層，`native_input_available` 明確回傳 `false`；介面標示實機探索並停用模擬測試。
- 旋鈕預設測試按壓，滾輪預設測試正向轉動，推桿預設測試移至 50%。旋鈕與滾輪也可由 API 傳入正負轉動量。
- 動作沿用現有 `ActionKind`。音量動作使用設定中的固定百分比／步進量；現有 dispatcher 尚未依轉動方向或推桿位置改寫動作參數。
- 在「目前設定頁」選單選擇「新增設定頁」即可建立空白頁；「切換設定頁」動作可指定已存在的頁面。此初版尚不提供重新命名或刪除設定頁。

## HTTP / JSON

所有成功的 API 回應為 JSON，失敗為 `{"error":"..."}`。錯誤不包含本機檔案路徑或原始 HID 位址。

| 方法與路徑 | 用途 |
| --- | --- |
| `GET /api/health` | `version`、`mode`、`dispatch_mode`、`active_profile_id`、`native_input_available` 與 `official_software`（呼叫官方軟體唯讀探測器） |
| `GET /api/devices` | `{"devices":[...]}`；模擬器或 Win32 原生探索結果 |
| `GET /api/config` | 完整 `AppConfig` |
| `PUT /api/config` | 接受完整 `AppConfig`，原子存檔並重建 dispatcher，保留編輯保護模式；回傳含新 revision 的設定 |
| `GET /api/config/export` | 呼叫既有 `export_sanitized()`，不改動正在使用的設定 |
| `POST /api/mode` | `{"mode":"active"}` 或 `{"mode":"editing_preview"}` |
| `POST /api/simulate/event` | 虛擬事件；原生模式回傳 `409` |
| `OPTIONS /api/*` | localhost / 127.0.0.1 的 CORS 預檢 |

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

成功事件回應包含 `outcomes`（動作執行狀態與摘要）、`preview`、`held_keys_released`、`released_key_count`（自載入設定以來的快捷鍵釋放計數）與最新的 `active_profile_id`。每次測試結束都釋放快捷鍵，包含被匯入同意機制阻擋的失敗情況。模擬後切換的設定頁反映於執行中設定，重新啟動前如需保留請再儲存設定。

## 獨立前端與輕量設計

`app/index.html`、`app/app.css`、`app/app.js` 是無框架、無打包、無外部 CDN 的靜態前端；daemon 在建置時嵌入這三個檔案，執行時不需要 Node、WebView 或原始碼目錄。關閉瀏覽器頁面不會結束 daemon。

前端與 HTTP 之間僅透過 `app.js` 的 `api()` adapter 連接。未來 Tauri v2 可將視窗指向這個 loopback 頁面，或以打包資源搭配獨立 transport adapter；本次不帶入 Tauri 相依套件或安裝流程。若需獨立開發前端，可用任何本機靜態伺服器提供 `app/` 並將 `API_BASE` 指向 daemon 的 loopback URL。直接雙擊 `file://` 不受支援，因為不允許 `null` 來源。

HTTP 使用標準庫同步 `TcpListener`，單執行緒依序處理請求，不使用 async runtime。請求標頭上限 16 KiB、內容上限 256 KiB；每次讀寫有 2 秒逾時且整個讀取另有總時間限制，拒絕重複標頭與 transfer encoding，使用 `Connection: close`。慢速或閒置連線可能短暫延遲其他連線，此初版適用單機低流量設定介面。

只接受實際 loopback Host，CORS 只回覆明確的 `http(s)://localhost[:port]` 或 `http(s)://127.0.0.1[:port]` 來源；拒絕 `null`、任意網域及 localhost 偽裝後綴。寫入需要 `application/json`。不帶 Origin 的本機 CLI 可呼叫，沒有遠端驗證或權限管理；本機可信程式可管理設定。頁面附 CSP，禁止外部腳本及被第三方頁面嵌入。

匯出沿用既有去敏器：處理執行檔與參數中的受支援使用者路徑，並重設高風險動作的匯入同意狀態；不保證清除自由文字、網址或所有作業系統路徑。分享前仍需檢視內容。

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
