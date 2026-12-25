# cmh-sdk 審查 / Review of cmh-sdk 0.1.1

本專案以 [`cmh-sdk`](https://github.com/infinitygp/cmh-sdk) 讀取按鍵、傳送圖片與設定燈光。它是獨立的社群專案，授權為 MIT 或 Apache-2.0，協定由作者對自己的裝置觀察而來。本頁記錄 2026-12-25 對 `=0.1.1` 的審查。換版本必須重新審查並更新本頁；測試會比對 `Cargo.lock` 的校驗碼。

**以下只根據原始碼審查與模擬器測試。本專案還沒有對實機送過任何指令。**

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
- 列出裝置時，Windows 會讀取 USB 名稱字串。

### 不能呼叫的部分

韌體更新、寫入快閃記憶體、出廠資料與重設在裝置協定中存在，但：

1. SDK 沒有對應的函式，也沒有送出任意報告的函式。
2. `hub_hal::DeviceCommand` 是封閉的列舉，只有上表的圖片、亮度與燈光；軟體控制與唯讀查詢由 `hub-cmh` 自己處理。
3. `hub-cmh` 的測試展開每一種指令與每一個可接受的數值，比對實際產生的報告只落在上表；另一個測試確認專案其他程式碼沒有寫入 HID 的途徑。

## 連續讀取與拔插

- 每個模組有自己的讀取執行緒與開啟中的連線，Windows 端再緩衝 64 筆，不會像先前的輪詢方式那樣在兩次讀取之間漏掉按鍵。
- 以共用讀寫方式開啟，不獨占裝置。
- 緩衝滿或報告無法解讀時，`hub-cmh` 回報一次錯誤，背景引擎會放開所有按住的快捷鍵。SDK 之後會補報目前仍按住的按鍵。
- 每秒檢查一次裝置清單；重新接上會再次切換到軟體控制。
- SDK 結束時**不會**切回內建模式，由 `hub-cmh` 補上：正常結束、Ctrl+C、關閉視窗、登出與關機時都會切回，有沒有主控台視窗或系統匣圖示都一樣，最多等 4.5 秒。程式被強制結束、當機、斷電或強制關機時做不到，重新插拔底座 USB 即可恢復。
- 原廠軟體執行時不開啟任何模組；使用中才啟動原廠軟體，會立刻放手且不再送指令。

## 模組的位置

SDK 能由 USB 連接埠的順序推算模組在底座 6×4 格上的欄、列、大小與旋轉角度，對照表是作者量測自己的一座底座。`GET /api/devices` 以 `placement` 提供；推算不出來時是 `null`。**我們還沒有用自己的底座核對過**，介面不應把它當成已確認的位置。

## English summary

Reviewed 2026-12-25 from source and with the SDK's simulator only; nothing was sent to real hardware. The published crate matches its public repository, opens no network connections, runs no programs and has no known advisories. It offers neither raw reports nor firmware, factory or storage commands, and `hub-cmh` narrows it further to the table above. Opening a key panel or a dial switches it to software control, and `hub-cmh` switches it back at the end because the SDK does not.
