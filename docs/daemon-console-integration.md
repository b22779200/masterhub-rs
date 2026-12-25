# 控制台與背景服務整合

本次沿用 workspace 既有的 `hub-tray`、`hub-display`、`hub-integrations`、`hub-profiles`，
不新增 crates.io 相依。專案維持 MIT OR Apache-2.0，後端為純 Rust，控制台為
HTML/CSS/JavaScript；HTTP API、虛擬模組與影像預覽可跨平台測試，原生裝置探索僅限 Windows。

## 系統匣狀態與控制

`GET /api/tray/state` 回傳 `summary` 與 `menu`。`summary` 對應
`hub-tray::StatusSummary`，只有語言、模組數、官方軟體共存狀態、暫停狀態、
設定頁數與結束狀態，適合診斷。`menu` 是本機顯示用的繁體中文選單，包含設定頁名稱、
活動設定頁勾選狀態與可用指令；請勿將使用者的選單名稱當作公開診斷紀錄。
若探索裝置失敗，`device_discovery_available` 為 `false`、模組數為零，
控制台提示暫時無法確認；暫停與結束仍可操作，不被探索失敗阻擋。

`POST /api/tray/command` 接受以下 JSON：

```json
{"command":"select_profile","id":"default"}
```

其他 `command` 值為 `pause`、`resume`、`shutdown`。未知指令／設定頁回傳 400，
過期或重複指令回傳 409。設定頁選擇先以原子儲存方式更新版本，再切換引擎。
`TrayController::activate()` 驗證狀態後，統一由 `TrayCommand::run()` 執行。
暫停與結束依序停止動作、釋放所有按住的鍵，結束再要求服務迴圈退出；正常服務會在
回覆 HTTP 後關閉。暫停期間儲存設定或關閉編輯保護皆不會恢復動作；恢復控制仍尊重編輯保護。
此整合提供系統匣狀態機 API，不包含作業系統原生圖示繪製。

## 按鍵圖示預覽

`POST /api/display/preview`：

```json
{"data_base64":"<PNG 或 GIF 的標準 base64>","width":72,"height":72}
```

限制於讀取請求體前即檢查：JSON 最多 90,000 bytes；檔案最多 65,536 bytes；
來源畫布每邊 1–256；目標每邊 1–144（省略時 72）。只接受標準、正確 padding 的
base64，不接受 data URL。損毀／不支援影像或不合法尺寸回傳 400；檔案／請求超限回傳 413。
來源尺寸先於解碼檢查，解碼與動畫資源限制沿用 `hub-display`，動畫最多 120 幀。

回應欄位為 `frame_count`、`width`、`height`、`cache_key_hex`、`rgba_base64`。
後兩者為首幀的 32 字元內容快取鍵，以及 R/G/B/A 四通道位元組的 base64。
快取鍵由 `RenderedFrame::key()` 產生，只供圖片去重，不用於安全驗證。
所有影像只在記憶體運算，不接受、回傳或儲存檔名／本機路徑；錯誤不回顯輸入。
回應只含首幀，避免動畫放大 HTTP 回應；處理完成即釋放後端解碼影像。

控制台支援 M4315 與 M131E 上傳，利用 canvas 顯示已縮放的首幀並提示動畫幀數。
每個控制台分頁最多保留 32 個設定頁／按鍵預覽，關閉或重整分頁即清除，
不寫入設定檔，也不代表已將圖片送到實體硬體。虛擬模式可按「送到模擬螢幕」，
改用 `POST /api/display/apply` 送出，見 [daemon-ipc.md](daemon-ipc.md)。
實機模式只開放 M4315（圖片已通過實機測試），結果直接顯示引擎回傳的 `message`；M131E 大致通過，但數字圖尚未確認，先只能預覽。

## OBS 動作

控制台提供切換場景、開始／停止直播、開始／停止錄影、儲存重播、來源靜音切換。
點選動作與修改場景／來源名稱即自動儲存；選單也能加入既有多動作流程。
JSON 沿用 `IntegrationAction::to_action_kind()` 的 `external_plugin` 格式：

```json
{"type":"external_plugin","plugin_id":"obs","action":"set_program_scene","payload":{"scene":"我的場景"}}
```

儲存單一動作或流程時，由 `hub-integrations` 解析與驗證 OBS 內容。
虛擬 `POST /api/simulate/event` 回傳「已模擬派送 OBS 動作」，不連線 OBS，
也不要求本機安裝或啟動 OBS。匯入的外部動作仍須使用者確認後才能模擬。
原生輸入的 OBS 動作由 daemon 的背景 `ObsWebSocketRunner` 執行；
虛擬按鍵測試仍只模擬。連線設定卡片可在兩種模式下明確要求連接本機 OBS。

## Discord 與 Streamlabs 動作

控制台提供 Discord 的靜音、拒聽、切換語音模式，以及 Streamlabs 的切換場景、直播、錄影、
來源靜音。格式與 OBS 相同，`plugin_id` 為 `discord` 或 `streamlabs`，儲存時一樣由
`hub-integrations` 驗證。乾淨匯出會清空 Discord 語音頻道，這種按鍵可以保存，按下時才回報失敗。
虛擬模式只回傳「已模擬派送 Discord 動作」或「已模擬派送 Streamlabs 動作」；
實機模式由各自的背景執行緒經 `DiscordPipeRunner`、`StreamlabsPipeRunner` 執行。

## 社群設定檔的安全分享

設定分享沿用倉內已合併、同為 MIT OR Apache-2.0 的 `hub-profiles` Rust API；
憑證與實機連線沿用 `hub-integrations`。HTTP 與虛擬模組可跨平台測試，
`OsSecretStore` 正式持久化僅支援 Windows，其他系統回傳 503，沒有明文檔案備援。
未加入外部套件，也不複製其他軟體實作。

「匯出乾淨設定檔」呼叫 `GET /api/config/export`，回應為 `{config, cleaned_count}`。
`config` 是 `export_verified_clean()` 產生並通過最後掃描的設定 JSON；
`cleaned_count` 是既有清理器修改數加上最後掃描遮蔽數。介面下載時只保存 `config`，
所以檔案仍可直接匯入。這個回應包裝與舊版裸設定不同，既有 API 使用者需改讀 `config`。
掃描只能辨認已知模式，無法保證辨認沒有標記的短密碼或私人姓名，分享前仍應檢查內容。

「安全匯入設定檔」先將 JSON 送至 `POST /api/profiles/import/inspect`。
回傳 `review_id`、`ImportReviewReport` 格式的 `report`、繁體中文 `summary`，
以及 `expires_in_seconds: 600`；不寫入設定、不執行按鍵。所有高風險動作依實際內容
重新判斷，檔案內自行宣稱已同意的旗標無效。介面將外來名稱、風險與目標一律當純文字顯示。
伺服器最多保留八份審查快照；十分鐘或服務重啟後失效。

使用者決定後送到 `POST /api/profiles/import/commit`：

```json
{"review_id":"<inspect 回傳的識別碼>","decision":"safe_only","conflict_policy":"rename_on_conflict"}
```

`decision` 必填，可為 `approve_all`、`safe_only`，或 `selected_ids` 搭配
`"selected_ids":[0,2]`（只接受該次報告的高風險項目編號）。安全按鍵一律保留。
`conflict_policy` 省略時也是 `rename_on_conflict`，此 API 不接受覆寫現有頁。
確認請求不能附帶新設定或其他欄位，使用的是伺服器保留的原審查內容。
`PendingImport::finish()` 後以 `ApprovedImport::merge_into()` 合併最新設定，
不採用外部版本號、不改變活動設定頁。同名頁另存並修正頁間連結。
驗證與 `AtomicProfileStore` 存檔成功後才更新 `FlowDispatcher`，保留暫停與編輯保護。
回傳 `{config, profiles, skipped_count}`；審查只能消費一次，失敗後請重新檢查檔案。
未知或過期識別碼回傳 409，無效選項回傳 400，暫存已滿回傳 429。
舊 `/api/config/import` 只供相容，仍是完整設定替換，不用於這個精靈。

## OBS 本機連線與密碼

`GET /api/integrations/obs/status` 提供 `endpoint`（固定 127.0.0.1 加設定位址埠）、
`port`、`password_configured`、`state`（disconnected / connecting / ready / auth_failed）
與不含外來內容的繁體中文 `last_error`。狀態來自真正 runner，保存成功不代表已連線。

`PUT /api/integrations/obs/config` 接受 1–65535 的 `port`（預設 4455），
可提供 `password` 寫入 `SecretStore`，或 `clear_password: true` 刪除；兩者不能同時提供。
不提供密碼代表保留原值；空密碼請改用清除選項。所有非本機 endpoint 與未知欄位會被拒絕。
正式服務使用 Windows 憑證保管庫 `OsSecretStore`，介面只顯示是否已保存，不回填密碼。
連接埠單獨保存在與 profiles.json 同目錄的 `obs-local.json`，只包含 `{port}`，
不進入分享內容。重啟時僅重新連接曾明確保存的本機設定。

背景連線與回應各有兩秒期限，不阻塞 HTTP 狀態查詢；失敗或密碼不符不自動重試，
請確認 OBS 已開啟、伺服器已啟用後，再按「保存並連線」。本機設定切換時不會把舊連線的
狀態顯示為新連線結果，服務結束時會關閉連線並等待背景工作結束。
`Server::bind_with_secret_store()` 供測試注入 `MemorySecretStore`，全部 daemon 測試
與瀏覽器驗收皆使用記憶體憑證，不存取測試機的真實 Windows 憑證庫。

## Discord 與 Streamlabs 連線

`crates/hub-daemon/src/pipe_connection.rs` 為兩個程式各開一條背景執行緒，只使用本機 named pipe。
`GET /api/integrations/status` 一次回報三個服務；`state` 為 disconnected / connecting / ready /
auth_failed，`last_error` 是可直接顯示的固定句子，不含對方傳來的文字。

- Discord 需要 `application_id` 與 `token`，缺一就不嘗試連線。權杖須有 `rpc`、`rpc.voice.read`、
  `rpc.voice.write` 授權；本程式不代為取得。語音控制只開放給 Discord 核准的夥伴，
  其他應用程式只有自己名單上的測試帳號能用。
- Streamlabs 的本機 pipe 不需要權杖，送出 `{}` 即可連線，`{"enabled": false}` 停止連線。
- 權杖只進 `SecretStore`。`discord-local.json` 只有 `{application_id, enabled}`，
  `streamlabs-local.json` 只有 `{enabled}`，都不進入分享內容。檔案損壞時不影響啟動，只提示重新保存。
- 對方沒有開啟或中途關閉時，每 10 秒自動再試；權杖被拒絕時不重試，等使用者換一組。
- 連線期限 3 秒、每次回應 1.5 秒、按鍵最多等 4 秒，等待都在背景執行緒，不阻塞 HTTP 查詢。
  開始直播這類需要較久的操作會先回報「已送出，對方正在處理」。

測試以 `UserServices::detached()` 取得隔離的環境：記憶體憑證、不支援的開機啟動、沒有任何桌面程式；
需要時再換成 `tests/common/apps.rs` 的替身。

## 驗收範圍

`crates/hub-daemon/tests/http.rs` 包含設定頁切換／勾選、暫停跨儲存與編輯保護、
恢復與結束、動態產生 PNG、二幀 GIF、快取鍵與 RGBA、輸入格式／尺寸／大小限制，
以及七種由 `hub-integrations` 轉出的 OBS 動作儲存與模擬測試。
daemon 單元測試另以實際按住的快捷鍵驗證暫停與結束皆確實釋放且重複釋放冪等。
推送前執行公開安全掃描（工作樹與 staged）、fmt、clippy 與完整 workspace 測試；
具體結果記錄於 PR。
