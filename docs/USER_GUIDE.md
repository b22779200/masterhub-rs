# MasterHub 使用者快速上手

不必先買硬體，也不必安裝開發工具。先用虛擬積木熟悉畫面，再決定是否連接實體裝置。本指南適用 Windows x64 免安裝包。

## 三步開始

1. 從本專案 [Releases](https://github.com/b22779200/masterhub-rs/releases) 下載 Windows ZIP 與 `SHA256SUMS.txt`。在下載資料夾的 PowerShell 執行以下指令，確認顯示的雜湊與校驗檔相同，再將 ZIP **完整解壓**到自己的資料夾；不要在 ZIP 內直接執行。

   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

2. 在解壓後的資料夾空白處開啟 PowerShell，貼上以下指令。它會以普通使用者身分啟動，準備好後自動開啟瀏覽器，通常數秒，最多 30 秒。

   ```powershell
   powershell -NoProfile -File .\scripts\start-masterhub.ps1
   ```

3. 點一塊積木上的按鍵或旋鈕，選一個想做的動作，再按「立即測試」。設定會自動保存。預設虛擬體驗只顯示模擬結果，不會真的改動電腦。

關閉網頁後，背景引擎仍在運作。啟動視窗會顯示 PID（這次執行的編號）及停止指令。建議用系統匣模式啟動，在圖示選單按「結束」正常退出：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Tray
```

已在執行時先停止舊實例再重開。無系統匣時，可使用啟動器顯示的 `Stop-Process -Id <PID>`，將 `<PID>` 換成該次數字；強制停止僅用於無法正常退出時。

## 接上實體積木

先儲存工作並退出原廠控制程式，接上裝置，再執行：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray
```

實體模式會真的執行動作，請先用無風險的按鍵測試；編輯時可勾選「編輯保護」。六種積木都有模擬測試，但不同韌體的顯示、燈光、旋轉方向與推桿校正仍需實機驗證，請勿視為原廠完整替代品。退出本引擎後才能切回原廠軟體。一般操作不要求系統管理員權限，也不會自動提權。

## 安全使用社群設定檔

向可信任來源取得本程式支援的 JSON 設定檔（小於 256 KB）。先用「匯出乾淨設定檔」備份自己的配置，再按「安全匯入設定檔」選擇檔案。

畫面會列出安全按鍵、需確認的動作與無法使用的項目。第一次建議選「只匯入安全按鍵」。出現開啟程式、命令或控制其他軟體的動作時，只有看懂並信任內容才選「全部確認匯入」。不確定就關閉視窗；選檔本身不會讓設定生效。檢查結果有效十分鐘，逾時請重新選檔。

匯入會新增設定頁，同名項目會改名避免覆蓋，原設定頁保留。分享只用「匯出乾淨設定檔」，不要傳整個本機資料夾、OBS 密碼、私人檔案路徑、裝置序號或含個資的截圖。乾淨匯出可能省略不能分享的動作，收件者需自己補上。

## 連接這台電腦的 OBS

在 OBS 的「工具 → WebSocket 伺服器設定」開啟伺服器並啟用密碼。使用支援 WebSocket v5 的 OBS，記下顯示的連接埠（通常是 `4455`）與密碼；不用開放路由器或防火牆外部存取。

在 MasterHub 的「OBS 本機連線設定」填入相同連接埠與密碼，按「保存並連接」，稍候按「查看連線狀態」。顯示已連接後，選一顆按鍵並指定 OBS 動作；切換場景或靜音時，請填寫與 OBS 完全相同的場景或聲音來源名稱。

虛擬模式只模擬按鍵動作；實際操作 OBS 請使用實體模式，先以測試場景驗證。OBS 的連接埠與控制台的 `17890` 是不同設定。

密碼存於這個 Windows 帳號的憑證保管庫，與分享設定分離。密碼欄留白會保留原密碼；移除時勾選「清除已保存密碼」再保存。只連接本機 `127.0.0.1`，不能填遠端主機。

## 設定與故障排除

設定位於 `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`，預設虛擬模式為 `virtual-17890`。換模式或連接埠會使用不同設定，並非遺失；搬移按鍵配置請用乾淨匯出／匯入。備份私人設定前先退出引擎，不要公開本機連線資料。

| 狀況 | 處理方式 |
| --- | --- |
| 找不到引擎 | 確認完整解壓，`hub-daemon.exe` 與 `scripts` 並列，未被隔離。重新核對來源及雜湊，不要停用防毒。 |
| 不允許 PowerShell 腳本 | 確認來源、雜湊與腳本內容後，依組織政策在檔案「內容」視窗解除封鎖。公司禁止腳本時請聯絡管理者，不更改全機政策；也可用下方直接啟動方式。 |
| 連接埠已被使用 | 從舊引擎系統匣退出，或改用 `-Port 17891`。啟動器不會擅自開啟已被佔用的服務。 |
| 瀏覽器沒開 | 若已顯示 ready，手動開啟 `http://127.0.0.1:17890`，自訂連接埠時一起更換。 |
| 引擎退出或等候逾時 | 用下方直接指令查看錯誤，不以系統管理員重試。回報版本、模式及去識別化錯誤文字。 |
| OBS 未連接／密碼不符 | 確認 OBS 已開啟、連接埠及密碼相同，再保存並查看狀態；不要將密碼貼到問題回報。 |
| 積木沒有實際動作 | 預設是虛擬體驗；實機用 `-Mode native -Tray`。檢查是否暫停、勾選編輯保護或與原廠軟體衝突。控制已提權程式可能受 Windows 限制。 |
| 燈光、顯示或方向異常 | 退出引擎，保留原設定；回報公開型號與韌體版本，不附序號或完整裝置識別路徑。實機支援仍在驗證。 |

不使用腳本時，在解壓後根目錄的 PowerShell 直接執行，並自行開啟瀏覽器。此方式會將設定存於目前資料夾，請確保可寫入：

```powershell
.\hub-daemon.exe --serve --mode virtual --port 17890
```

這會在視窗顯示錯誤，可用 `Ctrl+C` 退出。不要同時啟動相同連接埠的引擎。資產目前未簽章；遇到 Windows 提示時，先核對來源與雜湊，並依組織政策決定是否允許；校驗碼不能取代來源信任。

## English quick guide

1. Download the Windows x64 ZIP and `SHA256SUMS.txt` from this project's Releases. Compare `Get-FileHash` output and extract the whole archive.
2. In the extracted folder run `powershell -NoProfile -File .\scripts\start-masterhub.ps1`. The launcher waits for local health before opening your browser. No administrator rights or developer tools are required.
3. Select a virtual control, choose an action and test it. Virtual mode simulates actions. For hardware, close the vendor software and use `-Mode native -Tray`; firmware behavior still needs physical validation.

Use safe import to review community JSON before committing it. Prefer safe-only import; approve external actions only after review and share only clean exports. Enable the local OBS WebSocket v5 server with authentication, enter its port and password in the console, then check status. Windows Credential Manager keeps passwords separate from shared profiles.

Settings live under `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`. Closing the browser leaves the engine running; exit from the tray. An occupied port requires stopping the previous instance or using `-Port 17891`. Follow organization policy for restricted scripts, or run `hub-daemon.exe --serve --mode virtual --port 17890` directly and open the browser yourself. Direct mode saves in the current folder and supports `Ctrl+C`. Never post secrets, serials or personal paths in reports.
