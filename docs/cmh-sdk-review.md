# cmh-sdk 審查 / Review of cmh-sdk 0.1.1

本專案以 [`cmh-sdk`](https://github.com/infinitygp/cmh-sdk) 讀取按鍵、傳送圖片與設定燈光。它是獨立的社群專案，授權為 MIT 或 Apache-2.0，協定由作者對自己的裝置觀察而來。本頁記錄 2026-12-25 對 `=0.1.1` 的審查。換版本必須重新審查並更新本頁。

**2026-12-26 起原始碼收在 `crates/cmh-sdk`**，協定部分沿用，只重寫列出裝置與讀寫，並移除 `hidapi`。以下「來源與內容」記錄的是當時未修改的套件；改過的部分見「列出裝置與讀寫」。

審查根據原始碼與模擬器測試，之後在同一天接上真的模組測試：

| 項目 | 實機結果 |
| --- | --- |
| M4315 按鍵、圖片、亮度 | 通過 |
| M003K 旋轉、方向、按壓、燈光 | 通過；單獨那顆朝上時，左下＝0、右下＝1、上＝2，2026-12-26 實機確認，和 cmh-sdk 實驗 0009 相同 |
| M032LE 滾動 | 通過 |
| M0064 燈光 | 通過 |
| M005S 推桿、燈光 | 通過；索引 0 到 4 由左到右，最低 0、最高 100，彼此沒有串擾 |
| M131E 旋轉、按壓、顏色圖、亮度 | 通過 |
| M131E 圖片方向 | 通過；圖片會依模組裝的方向自動轉正，2026-12-26 在順時針裝 90 度的模組上確認 |
| 模組在底座的位置（`placement`） | 底座平放時通過，2026-12-26 確認四個模組的位置與角度都和桌上一致；底座直放**尚未確認** |
| 真正的登出與關機 | **尚未測試**，只以模擬的 Windows 訊息測過 |

## 來源與內容

| 項目 | 結果 |
| --- | --- |
| crates.io 套件 | SHA-256 `a950fd618328cfb7e76df37d3e62657be9d2f001b58edbeec8e96561526b1c31`，未撤回 |
| 對應的公開原始碼 | 由提交 `674f4a8` 建置；原始碼、測試、範例與授權和公開倉相同，只有 Cargo 自動產生的檔案不同 |
| 建置腳本、程序巨集 | 本身沒有。相依的 `hidapi` 會編譯隨附的 C 原始碼，`thiserror` 有程序巨集 |
| 網路、執行外部程式 | 沒有 |
| 檔案 | Windows 不讀寫檔案；只有 Linux 路徑、測試與範例會 |
| `unsafe` | Windows 的裝置樹查詢與裝置通知、Linux 的 `inotify`／`poll` |
| 相依套件 | 授權皆為 MIT、Apache-2.0、BSD、Zlib、0BSD、Unlicense 或 Unicode-3.0 可選；當日查詢 OSV，沒有已知漏洞。清單見 [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |
| Rust 版本 | 需要 1.88。CI 使用 stable，不受影響 |
| 其他平台 | Linux 需要系統的 `libudev`，所以本專案只在 Windows 使用它，Linux CI 不需要安裝套件 |

大小與記憶體（release 版 `hub-daemon.exe`，同一台電腦，虛擬模式閒置）：

| | 接入前 | 接入後 |
| --- | --- | --- |
| 執行檔 | 2,035,712 bytes | 2,281,984 bytes（多 0.23 MiB，約 12%） |
| 閒置工作集 | 9.92 MiB | 10.08 MiB |
| 閒置私有記憶體 | 1.55 MiB | 1.63 MiB |

以實機模式啟動但不接觸裝置時，私有記憶體為 1.70 MiB。接上模組後的用量尚未量測；每個模組會多一個讀取執行緒。

## 會送出的指令

`F` 是 feature 報告、`O` 是 output 報告，數字是報告 ID 與指令（十六進位）。

| 指令 | 15 鍵面板 M4315 | 螢幕旋鈕 M131E | 底座 M0064、3 旋鈕 M003K、5 推桿 M005S |
| --- | --- | --- | --- |
| 軟體控制開／關 | `F 03 3a` | `F 03 49` | 沒有 |
| 螢幕亮度 1–100 | `F 03 34` | `F 03 44` | 沒有 |
| 圖片（baseline JPEG，最大 18 KiB） | `O 02 36`，72×72 | `O 02 45`，240×240 | 沒有 |
| 燈光效果、顏色、亮度 | 沒有 | 沒有 | `O 02 2c`、`2d`、`2e` |

雙滾輪 M032LE 沒有任何寫入指令。顏色指令有一個「永久儲存」位元組，SDK 固定送 0，測試會檢查。

唯讀查詢：韌體版本 `2e`／`38`／`48`、螢幕亮度 `3c`／`4c`、推桿位置 `33`。

### 自動送出的部分

開啟裝置時不必呼叫任何函式就會發生：

- **M4315、M131E**：讀取韌體版本，並切換到軟體控制。兩者在內建模式不回報按鍵與旋轉。切換後面板會先變黑，直到收到圖片。
- **M005S**：讀取五支推桿的位置。
- **M0064、M003K、M032LE**：不送任何指令。
- 列出裝置時不開啟裝置，也不讀取 USB 字串。見下方「列出裝置與讀寫」。

### 不能呼叫的部分

韌體更新、寫入快閃記憶體、出廠資料與重設在裝置協定中存在，但：

1. SDK 沒有對應的函式，也沒有送出任意報告的函式。
2. `hub_hal::DeviceCommand` 是封閉的列舉，只有上表的圖片、亮度與燈光；軟體控制與唯讀查詢由 `hub-cmh` 自己處理。
3. `hub-cmh` 的測試展開每一種指令與每一個可接受的數值，比對實際產生的報告只落在上表；另一個測試確認專案其他程式碼沒有寫入 HID 的途徑。

## 連續讀取與拔插

- 每個模組有自己的讀取執行緒與開啟中的連線，Windows 端再緩衝 64 筆，不會像先前的輪詢方式那樣在兩次讀取之間漏掉按鍵。
- 以共用讀寫方式開啟，不獨占裝置。
- 緩衝滿或報告無法解讀時，`hub-cmh` 回報一次錯誤，背景引擎會放開所有按住的快捷鍵。SDK 之後會補報目前仍按住的按鍵。
- Windows 通知裝置插拔時重新列出裝置，另外每秒核對一次，漏掉通知也會補上；重新接上會再次切換到軟體控制。
- SDK 結束時**不會**切回內建模式，由 `hub-cmh` 補上：正常結束、Ctrl+C、關閉視窗、登出與關機時都會切回，有沒有主控台視窗或系統匣圖示都一樣，最多等 4.5 秒。程式被強制結束、當機、斷電或強制關機時做不到，重新插拔底座 USB 即可恢復。
- 原廠軟體執行時不開啟任何模組；使用中才啟動原廠軟體，會立刻放手且不再送指令。

## 列出裝置會造成漏鍵

第一次實機錄製（2026-12-25）發現 M4315 漏掉大約一半的按下與放開，另有幾筆報告夾著 `26 03` 與一段文字。那是 USB 字串的開頭：長度 38 位元組、類型 3，接著是 18 個字的產品名稱。面板被詢問名稱時，會弄壞或漏掉正要送出的按鍵報告；同一段時間的 M003K 沒有遺漏。當時還沒有傳過圖片，所以與圖片無關。

- 我們自己的裝置清單（`hub-win32`）原本每次都詢問產品名稱，錄製時每秒數十次。改由 Windows 路徑中的產品編號判斷後，M4315 的按鍵在 2026-12-25 通過實機測試。因果關係由資料內容推得。
- SDK 原本在啟動、任何 HID 裝置插拔，以及有模組打不開而每秒重試時，仍會向每個模組讀三個字串，這些時刻 M4315 仍可能漏鍵。`crates/cmh-sdk` 已改寫，任何時候都不再讀取，測試會擋下這些函式。

## 列出裝置與讀寫

2026-12-26 改寫，**尚未在實機確認**，只以假裝置、模擬器與虛擬模式測過。

- 清單、型號、用途與 USB 連接埠都取自 Windows 已有的資料，不開啟裝置。序號只有詢問裝置才拿得到，所以不再使用；SDK 內改以 Windows 的介面路徑分辨同型號的兩個模組。引擎對外的識別碼原本就由這個路徑算出，沒有改變。
- 每個模組開兩個連線，一個只負責讀取。傳圖片或列出裝置都不會中斷讀取。
- 讀取逾時會取消那一次等待；剛好在取消時送達的報告會留下，不會丟掉。
- 寫入最多等 1 秒，和 `hidapi` 相同；feature 報告最多等 3 秒，`hidapi` 沒有上限。單次指令失敗只回報錯誤，不會中斷連線；模組拔除由讀取端發現。
- 報告長度的補零、截短與編號 0 的處理和 `hidapi` 相同。

## 模組的位置

SDK 能由 USB 連接埠的順序推算模組在底座 6×4 格上的欄、列、大小與旋轉角度，對照表是作者量測自己的一座底座。`GET /api/devices` 以 `placement` 提供；推算不出來時是 `null`。底座直放或平放由底座自己回報，維持 1.5 秒才採用，放在 `placement.standing`；直放時往哪一邊轉是假設，還沒確認。控制台與圖片方向都依這些資料。

## English summary

Reviewed 2026-12-25 from source and with the SDK's simulator, then tried on real modules the same day. Passed: keys, pictures and backlight of the M4315; rotation, direction, presses and lights of the M003K; the rollers of the M032LE; the lights of the M0064; the faders of the M005S (index 0 to 4 from left to right, 0 to 100, no crosstalk) and their lights; rotation, presses, plain colour pictures and backlight of the M131E. The places of the three knobs, the places on the base lying down and upright pictures on an M131E mounted turned were confirmed on 2026-12-26. Not confirmed yet: which way a standing base is turned, and a real sign-out or shutdown. The published crate matches its public repository, opens no network connections, runs no programs and has no known advisories. It offers neither raw reports nor firmware, factory or storage commands, and `hub-cmh` narrows it further to the table above. Opening a key panel or a dial switches it to software control, and `hub-cmh` switches it back at the end because the SDK does not. The first recording on hardware lost key reports of the M4315 whenever it was asked for its USB strings, which both our own device list and the SDK's did on a timer. The keys passed the test on hardware after the timers were gone. Since 2026-12-26 the source is kept in `crates/cmh-sdk`, where listing and report I/O were rewritten on the Windows API: modules are never asked for strings, listing opens nothing, and reading goes on during writes. That part has only been tested with fake devices and the simulator so far.
