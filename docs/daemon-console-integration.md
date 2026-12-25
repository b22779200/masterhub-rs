# 控制台與背景服務整合

本次沿用 workspace 既有的 `hub-tray`、`hub-display`、`hub-integrations`，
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
不寫入設定檔，也不代表已將圖片送到實體硬體。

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
原生輸入仍維持既有尚未接線的界線，本次不建立 OBS 連線、不收密碼。

## 驗收範圍

`crates/hub-daemon/tests/http.rs` 包含設定頁切換／勾選、暫停跨儲存與編輯保護、
恢復與結束、動態產生 PNG、二幀 GIF、快取鍵與 RGBA、輸入格式／尺寸／大小限制，
以及七種由 `hub-integrations` 轉出的 OBS 動作儲存與模擬測試。
daemon 單元測試另以實際按住的快捷鍵驗證暫停與結束皆確實釋放且重複釋放冪等。
推送前執行公開安全掃描（工作樹與 staged）、fmt、clippy 與完整 workspace 測試；
具體結果記錄於 PR。
