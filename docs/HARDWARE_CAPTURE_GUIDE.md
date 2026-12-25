# MasterHUB 實機去敏擷取指南 / Hardware capture guide

`hub-probe` 是獨立的 CLI，複用本專案的模組解碼器與裝置連線。`--scan` 只列出裝置；`--listen` 與 `--control` 會開啟模組，開始前必須由您親自確認。僅使用自行取得的實機輸入與本專案公開程式碼，不需要官方 SDK、韌體映像或專有軟體檔案。

## 安全與支援範圍

- 實機讀取支援 Windows；所有平台可執行 `--virtual` 六模組示範。非 Windows 的原生掃描會回傳空陣列及 `native_supported: false`，不代表硬體不存在。
- 不需要關閉防毒，不需要管理員身分或 UAC 提權，也不安裝驅動。不要為了擷取變更系統安全設定。
- 工具自動去敏裝置中繼資料：不匯出原始 HID 路徑、硬體序號、個人路徑或產品字串；`logical_id` 使用每次執行的鹽值生成不透明 ID。同一次 listen 內可關聯同一裝置，跨次 scan/listen 的 ID 刻意不同。
- 僅掃描 Cooler Master VID。未知型號顯示 `Unknown`，不假設找到的每個介面都代表一個實體模組。六模組不一定剛好枚舉成六筆，請回報實際數量。
- `--listen`、`--control` 會把 15 鍵面板與螢幕旋鈕切到軟體控制（否則它們不回報按鍵），面板會先變黑；結束、Ctrl+C 或關閉視窗時切回內建模式。被強制結束時請重新插拔底座 USB。
- 開始前視窗會列出全部會送的指令，並要求輸入畫面上的四位數代碼。沒有視窗、由排程或其他程式啟動、兩分鐘內沒有輸入，都會拒絕。原廠軟體執行中也會拒絕。
- 只會送出：切換軟體控制、讀取版本、亮度與推桿位置、測試圖片、螢幕亮度、燈光。不會更新韌體或寫入永久記憶，完整清單見 [cmh-sdk 審查](cmh-sdk-review.md)。
- 不執行按鍵或巨集、不自動上傳、不終止官方程式。scan 使用 `OfficialSoftwareProbe::scan()`，只輸出既定官方程式名稱及共存狀態，不輸出 PID 或執行路徑。
- 輸入封包另會將連續至少四個可列印 ASCII 字元（含 UTF-16LE 表示）置零，標示 `payload_redacted: true` 並跳過語意解碼。遮蔽可能影響正常資料。**未知二進位欄位無法保證自動辨認為序號或其他識別資料；公開附件前仍須檢視 `hex`，不要把自動去敏視為任意韌體負載皆不含個資的保證。** 工具不匯出序號。

## 一次建置，先驗證模擬器

在倉庫根目錄，以一般使用者開啟 PowerShell：

```powershell
cargo build --release -p hub-probe
./target/release/hub-probe.exe --scan --virtual
./target/release/hub-probe.exe --listen --virtual --max-events 3
```

scan 輸出單一 JSON 物件，含 `schema_version`、`devices`、`official_software`。每筆裝置包含 `logical_id`、`model`、`simulated` 及動態能力 `capabilities`：`input_report_bytes`、`output_report_bytes`、`feature_report_bytes`、`usage_page`、`usage`。模擬能力僅作示範，不能當成實機證據。

## 錄製六模組

1. 接上 MasterHUB 底座及欲驗證的模組：M0064、M4315、M003K、M032LE、M131E、M005S。停用會觸發敏感動作的個人按鍵綁定；錄製時只操作測試手勢。
2. 執行一次去敏掃描，保存 JSON：

   ```powershell
   ./target/release/hub-probe.exe --scan | Out-File -Encoding utf8 scan.json
   ```

3. 每個模組各錄一份、命名使用型號與手勢，避免姓名、序號或電腦名稱。先啟動下列指令並輸入代碼，再在 30 秒內操作該模組。達到 200 筆或 30 秒即結束，先達者為準：

   ```powershell
   ./target/release/hub-probe.exe --listen --max-events 200 --timeout-ms 30000 | Out-File -Encoding utf8 M4315-key-press-release.jsonl
   ```

4. 依序測試：M4315 各鍵按下／放開；M003K 三旋鈕左右各轉及按下／放開；M032LE 兩滾輪雙向；M131E 旋鈕雙向及按下／放開；M005S 五推桿由低至高再返回。M0064 底座可能沒有輸入手勢或封包，請直接註記「零輸入」；不要為了製造封包發送未知命令。
5. JSON Lines 每行為一個 report，含 `elapsed_ms`、`logical_id`、`model`、原始位元組數 `len`、去敏後連續小寫十六進位 `hex`、`payload_redacted` 及 `semantic`。`semantic.status` 為 `decoded`、`unrecognized`、`unsupported`、`redacted`，或 `damaged`（報告裡有不該出現的內容，部分按鍵可能無法解讀）。`hex` 是模組送出的原始報告；沒有對應動作的報告，`events` 是空的。

`--listen` 未指定上限時，預設最多 1000 筆或 30000 ms。`--max-events 0` 或 `--timeout-ms 0` 會立即正常結束。沒有輸入時等到逾時，錄製途中可以接上模組。可用 Ctrl+C 提前停止；完整輸出行均為獨立 JSON，若中斷發生在寫入中請刪除最後一個不完整行。

若讀取失敗，工具以非零結束碼及固定去敏訊息回報；可能原因為裝置被拔除、權限不足或其他軟體正在占用。由一般介面自行退出官方 MasterHUB 軟體或本專案 daemon 後再試，勿終止不明系統程序、提權或停用防毒。重新執行 scan 確認。

## 圖片、亮度與燈光

`--control` 從標準輸入逐行接受指令，直到 `quit` 或輸入結束，每行輸出一個 JSON 物件：

```text
record M4315 30             錄 30 秒，最長 600；stop 可提早結束
status M4315                韌體版本與螢幕亮度
picture M4315 all numbers   numbers、colors 或 black；位置從 0 起算
backlight M4315 20          1 到 100，結束時恢復原本亮度
light M003K 0 static ff0000 60   效果 off、static、breathing、rainbow；顏色與亮度可省略
quit
```

模組接上、拔下或換位置時，會輸出一行 `devices`：`models` 是接上的型號，`placements` 是 SDK 由 USB 連接埠推算的欄、列、大小與旋轉角度，推算不出來時為 `null`。取得它不需要送任何指令。

結束時，改過的燈光會回到 `rainbow`、亮度 100（模組開機時的預設）。最後一行的 `ended` 會列出已切回內建模式的模組；加上 `--ended-file 路徑` 會另外寫成檔案，視窗被直接關閉時仍查得到。每次錄製結束的 `recorded` 會列出筆數、損壞筆數 `damaged` 與是否漏讀 `lost`。加上 `--virtual` 可用模擬模組練習；`--virtual --confirm` 可練習輸入代碼。

## 回報 GitHub Issue 與校對 quirks.toml

檢視附件後，在本倉庫 GitHub 新增 Issue，建議標題 `Hardware capture: M4315 key press/release`。附上去敏 `scan.json`、各型號 JSONL，以及下列非個人資訊：

- `hub-probe` 使用的 commit、Windows 版本、型號、可公開的韌體版本（不知道就寫 unknown）。
- 官方軟體是否執行、實際連接模組數量、每個檔案的手勢順序、控制編號及預期方向。
- 是否零事件、是否有 `payload_redacted`、是否所有事件皆 `unrecognized`。

不要附上官方執行檔／SDK、完整裝置管理員識別路徑、序號、未去敏的系統紀錄或含個人設定的截圖。工具不會代為發布 Issue。若無法確認二進位內容是否含識別資訊，先只回報 scan 與手勢說明，請維護者協助確認。

維護者可將實機探測的 report 長度／usage 與根目錄 `quirks.toml` 比較，再以手勢與時間順序推導純淨室 codec 測試。不要直接把模擬器資料當成實機布局，也不要因為一台機器的長度不同便改成全域固定長度；以動態 `HidCapabilities` 為準。本工具不會改寫 `quirks.toml`。

## English quick steps

1. Build with `cargo build --release -p hub-probe`. Native HID capture supports Windows; use `--virtual` on any platform. No antivirus changes, administrator account, UAC elevation, driver installation, or proprietary SDK are required.
2. Run `hub-probe --scan` and save stdout as `scan.json`. Metadata is automatically de-identified; per-invocation salted IDs do not correlate across separate runs.
3. Run `hub-probe --listen --max-events 200 --timeout-ms 30000` and save stdout as a model/gesture-named `.jsonl` file. Exercise one module at a time. The base may emit no input. Limits count received reports, including undecodable reports. The tool lists what it will send and asks for a code in the window first; it switches the key panel and the dial to software control and back at the end.
4. ASCII/UTF-16LE text runs are zeroed in exported hex and marked `payload_redacted`. Unknown binary identifiers cannot be reliably recognized: review every attachment before publication. The probe never exports serial numbers. Every command it can send is listed in [the review of cmh-sdk](cmh-sdk-review.md).
5. Open a repository Issue with reviewed captures, commit, OS/firmware versions, model and gesture order. Never attach proprietary binaries, raw instance paths, serial numbers or personal screenshots. Maintainers compare dynamic capabilities and observed gestures with `quirks.toml`; decoding is not verified firmware compatibility.
