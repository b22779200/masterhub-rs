# Windows 原生前景監測與應用程式音量

## 啟用方式

```sh
cargo run -p hub-daemon -- --serve --mode native --port 17890 --config profiles.json
```

Windows 上的 `--mode native` 自動啟用前景程式監測，不需要額外旗標。
預設及 `--mode virtual` 不啟動監測，保留既有模擬 API。
非 Windows 平台的前景偵測回傳 `None`，不建立無作用的監測執行緒。

`GET /api/health` 新增 `foreground_watcher_active` 布林欄位；只有監測執行緒仍在執行時才為 `true`。
`active_profile_id` 及設定 API 會反映前景自動選取的設定檔。

## 隱私與資源使用

`hub_win32::foreground::foreground_process_name()` 使用 `GetForegroundWindow`、
`GetWindowThreadProcessId`、`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` 及
`QueryFullProcessImageNameW`，僅要求唯讀權限，不需要 UAC。

完整路徑只暫存在函式內的 UTF-16 緩衝區；僅最後的執行檔名會被解碼為字串。
回傳值經驗證及小寫正規化，例如 `obs64.exe`。路徑、視窗標題與 PID 不會進入
health、設定、錯誤訊息或日誌。程序已結束、存取遭拒或前景視窗不存在時回傳 `None`。

監測每 300ms 查詢一次，只保留前一次檔名，無歷史紀錄或事件佇列。
只有檔名改變（包括變為 `None`）才呼叫 `FlowDispatcher::on_foreground_process_changed()`；
同檔名的不同視窗或 PID 不觸發重複切換。第一次有效檔名會立即檢查。
這會沿用既有的手動設定檔回退規則。

監測執行緒的要求堆疊大小為 128 KiB，程序查詢緩衝區為短暫的 64 KiB 配置。
dispatcher 透過同一把鎖與 HTTP 請求同步，因此沒有 HTTP 流量時仍可切換設定檔；
正在執行的請求或動作可能延後回呼。HTTP 閒置時每 20ms 檢查停止旗標。

Windows 主控台的 Ctrl+C／Ctrl+Break 會要求伺服器退出；回呼只設定原子旗標。
`Server::serve_until()` 結束、`Server::shutdown()` 或釋放 `Server` 時，會中斷輪詢等待、
加入監測執行緒，並呼叫 `release_all_held()`。停止為冪等操作。
既有連線的讀寫受逾時限制；強制終止程序或關機不保證執行清理。
非 Windows 嵌入者可使用 `serve_until()` 的停止旗標；此變更不新增 Unix 訊號處理器。

原生 HID 輸入迴圈仍屬後續功能；health 的 `native_input_available` 保持既有值。
此變更讓設定檔依前景程式切換，並提供可由 `Win32ActionBackend` 呼叫的應用程式音量操作。

## Core Audio 應用程式個別音量

沿用既有的 `windows` crate（MIT OR Apache-2.0）及官方 Core Audio API，沒有新增外部套件。
可整合介面為 `hub_win32::audio::apply_audio_action()`，另可透過 `Win32ActionBackend` 執行。
此功能僅支援 Windows；其他平台回傳明確的 `ActionError::ExecutionFailed`。

- `AudioTarget::ForegroundApp`：以呼叫時前景視窗的 PID 選取音訊工作階段。
- `AudioTarget::NamedApp(name)`：以執行檔 basename 比對，忽略大小寫，可省略 `.exe`。
  例如 `chrome.exe`、`Spotify`、`DISCORD.EXE`；包含資料夾路徑的名稱不會匹配。
- `SetPercent` 將百分比限制在 0–100；`StepPercent` 將結果限制在 0–100；
  `ToggleMute` 分別反轉每個匹配工作階段的靜音狀態。

會枚舉所有啟用中的輸出裝置，再透過 `IAudioSessionManager2`、`IAudioSessionEnumerator`、
`IAudioSessionControl2` 及 `ISimpleAudioVolume` 更新所有符合條件的工作階段。
PID 為零的系統音效工作階段會跳過。沒有符合條件的音訊工作階段時回傳明確錯誤。
程式必須已建立音訊工作階段；此功能不啟動程式、不建立音訊串流，也不修改系統預設裝置。

前景選取使用精確 PID，不推測瀏覽器等多程序程式的音訊子程序；此時可使用 `NamedApp`。
每次操作會重新取得當下的工作階段清單。枚舉期間消失或無法查詢 PID 的工作階段會跳過；
COM、裝置或匹配工作階段的音量操作失敗會回傳錯誤。
多工作階段更新不是交易，後續工作階段失敗時先前的變更不會回復。

參考：[Windows Core Audio 工作階段管理介面](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nn-audiopolicy-iaudiosessionmanager2)。

## 驗證範圍

單元測試涵蓋合成路徑的 basename 抽取、無效輸入拒絕、本機偵測不 panic、
程式名稱比對、音量 clamp／步進邊界、重複檔名去重及失去前景的通知。
daemon 測試驗證模式參數、health 欄位、無 HTTP 流量時的設定檔切換、
優雅停止及釋放持有按鍵。音訊測試不修改使用者現有音量。

Windows 全工作區測試與 Windows／Linux target Clippy 的實測結果記錄於 PR。
真實程式的音量變更、音訊裝置熱拔插及瀏覽器多程序行為仍需以實機人工驗收。
