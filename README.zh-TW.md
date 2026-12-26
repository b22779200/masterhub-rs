# masterhub-rs

[![English](https://img.shields.io/badge/Language-English-2563eb?style=for-the-badge)](README.md)

[English](README.md) | **繁體中文**

[![CI](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/b22779200/masterhub-rs?include_prereleases&label=release)](https://github.com/b22779200/masterhub-rs/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20Linux%20Core%20CI-lightgrey.svg)](#六模組支援與實機驗證狀態)
[![Footprint](https://img.shields.io/badge/無%20Electron-~2.3%20MiB%20主程式%20%7C%20零%20UAC-10b981.svg)](#為什麼打造這套軟體)

**非官方、純淨室開發的 Cooler Master MasterHUB 純 Rust 開源控制工具。**
極致輕量的純 Rust 無視窗背景引擎，搭配免安裝瀏覽器控制台——沒有 Electron 肥大記憶體、免系統管理員（零 UAC）、免登入雲端帳號；內建完整六模組虛擬體驗場，還沒入手實體裝置也能立刻在瀏覽器裡試按、轉旋鈕、推推桿。

> [!NOTE]
> **非官方社群專案與商標聲明**：`masterhub-rs` 為獨立開放原始碼社群專案，與 Cooler Master Technology Inc. 官方**無任何隸屬、背書、授權或合作關係**。相關產品名稱與商標均屬其各自權利人所有。本儲存庫完全以純淨室方式開發，不包含任何原廠二進位檔、DLL、ASAR 封裝或擷取之原始碼。

![MasterHub 視覺化控制台總覽：呈現六模組磁吸底座、15 鍵螢幕、螢幕旋鈕時鐘、三旋鈕 RGB 燈環、雙滾輪、五推桿與直覺設定面板](docs/images/hero-overview.png)

---

## 目錄

- [為什麼打造這套軟體？](#為什麼打造這套軟體)
- [核心功能全覽（`v0.1.0-preview.4`）](#核心功能全覽v010-preview4)
  - [視覺化磁吸底座與按鍵組管理](#視覺化磁吸底座與按鍵組管理)
  - [智慧動態按鍵與螢幕旋鈕](#智慧動態按鍵與螢幕旋鈕)
  - [十五屏動態拼圖牆與連動燈光](#十五屏動態拼圖牆與連動燈光)
  - [零延遲手勢、巨集錄製與免硬體「試按看看」](#零延遲手勢巨集錄製與免硬體試按看看)
  - [直播語音整合與安全分享／整套備份](#直播語音整合與安全分享整套備份)
- [六模組支援與實機驗證狀態](#六模組支援與實機驗證狀態)
- [30 秒快速開始](#30-秒快速開始)
- [架構與純淨室安全承諾](#架構與純淨室安全承諾)
- [完整文件索引](#完整文件索引)
- [從原始碼建置與參與貢獻](#從原始碼建置與參與貢獻)
- [授權與第三方聲明](#授權與第三方聲明)

---

## 為什麼打造這套軟體？

桌面控制硬體每天都會在背景常駐——它應該輕巧安靜、不搶資源、不要求管理員權限，更不該有誤觸韌體的風險。

| 設計核心 | `masterhub-rs` 的做法 |
| --- | --- |
| **極致輕量純 Rust 單一引擎** | 無黑窗背景主程式 `hub-daemon.exe` 僅約 2.28 MiB（開發機虛擬模式實測閒置私有記憶體約 1.63 MiB、工作集約 10.08 MiB，詳見 [cmh-sdk-review.md](docs/cmh-sdk-review.md)）。完全捨棄 Electron 與內嵌 WebView，關掉瀏覽器分頁立刻歸還全部介面記憶體，按鍵照樣在背景運作。 |
| **免安裝、零 UAC、免綁帳號** | Windows x64 免安裝綠色 ZIP，不裝系統服務、不跳 UAC 權限視窗、不要求登入、無任何遙測追蹤。開機自動啟動僅使用標準使用者層級的 `HKCU\...\Run`。 |
| **絕不碰韌體的安全指令白名單** | 底層僅接受封閉列舉指令（`DeviceCommand`：螢幕圖示、背光亮度與非永久性燈光），從架構上徹底隔絕韌體更新、快閃記憶體寫入與出廠重設。正常結束、Ctrl+C、登出或關機時會自動將螢幕歸還給裝置內建模式並釋放所有按住的按鍵；偵測到原廠軟體執行時會立刻退讓不干擾。 |
| **免硬體六模組虛擬體驗場** | 內建 `VirtualHubTransport` 完整模擬全部六種模組。不需要先接實體硬體，打開網頁就能實際排模組、設計按鍵、測試多步驟巨集與操作推桿。 |

---

## 核心功能全覽（`v0.1.0-preview.4`）

### 視覺化磁吸底座與按鍵組管理

- **拼板**：列出所有卡得進去、也會通電的擺法，一步一步帶你拼；存下的擺法拼好時可以自動換按鍵組。
- **十種圖示風格**：迴路、切鋼、雙鍵、鈦金、街機、圓規、小怪、疾風、儀表、摺光，各有自己的底圖與圖示，一次換掉全部按鍵。
- **自動偵測位置與方向跟隨**：實機平放於底座時，會自動偵測接上哪些模組、裝在哪一格以及旋轉方向，插拔或移動後幾秒內自動同步畫面，並將 15 鍵螢幕與螢幕旋鈕上的圖示自動轉正。亦支援手動拖曳換位、按 `R` 旋轉方向，以及將尚未接上的模組先放到底座上預覽。*（底座直放的方向旋轉尚未於實機確認。）*
- **簡易／進階雙模式切換**：日常改按鍵、選面板、調燈光在「簡易」模式一目了然；切到「進階」即可展開左側按鍵組縮圖、六模組即時連線清單、多步驟巨集編排、OBS／Discord／Streamlabs 連線、安全匯入匯出與去敏診斷工具。
- **快速面板與「我的面板」**：內建**開發、AI 工作台、電腦監控、上班、遊戲、資訊看板**等 6 組智慧看板，外加日常、直播、開會、剪輯影片、寫程式、簡報、看影片等 7 組現成套組；套用前先完整預覽每一顆鍵的功能，可選擇「蓋掉這一頁」或「加成新的一頁」，也能將自己排好的 15 顆鍵存成「我的面板」（最多 30 組）。
- **分頁擴充與前景程式自動切換**：同一組按鍵最多可擴充到 **10 頁**（旋鈕、滾輪、推桿與燈光跨頁共用），支援設定「在別頁按完一顆鍵自動回第 1 頁」。可將按鍵組綁定特定前景程式檔名（如 `obs64.exe`、`Code.exe`），切過去自動換組、離開自動退回。
- **順手防呆的日常編輯**：拖曳按鍵直接互換位置（按住 `Ctrl` 變複製），支援 `Ctrl+C`／`Ctrl+V` 跨頁跨組貼上、單次工作階段最多 50 步復原，且所有變更均在背景引擎確認寫入後才顯示「已自動存好」。

### 智慧動態按鍵與螢幕旋鈕

讓 15 鍵螢幕（`M4315`）與圓形螢幕旋鈕（`M131E`）直接化身桌面即時儀表板——由 Rust 背景引擎直接繪製派送，瀏覽器關掉一樣即時更新。

![智慧動態資訊按鍵與螢幕旋鈕：顯示時鐘、日期、CPU 與 GPU 溫度、系統負載、記憶體、硬碟剩餘空間、網速、Claude 與 Codex 狀態及額度、運作中的番茄鐘倒數，以及右側即時預覽選擇器](docs/images/live-keys-and-dial.png)

- **系統監控與環境資訊**：即時顯示時鐘、日期、系統音量、CPU／GPU 溫度與使用率、記憶體用量、系統槽剩餘空間（GB）、網路上下傳速度、目前頁碼，以及手動啟用的天氣資訊（僅在選擇城市且畫面實際顯示天氣時，約每 20 分鐘向 Open-Meteo 查詢一次）。*（CPU 溫度取自 Windows 系統溫度區，GPU 溫度與負載透過 NVIDIA NVML 免管理員讀取；AMD／Intel 顯卡溫度目前尚未支援。）*
- **AI 助手狀態與剩餘額度監看**：即時顯示 **Claude Code** 與 **Codex** 目前在做什麼（執行中、等您確認、已完成、閒置），當 AI 正在等您確認時，按鍵與螢幕旋鈕會**整顆橘色閃爍提醒**。亦可監看 **Claude、Codex、反重力（Antigravity）** 的 5 小時與本週**剩餘額度**及重置時間（直接問各家官方程式；可用多個帳號、可設更新頻率，不讀取也不保存登入憑證）。
- **現正播放歌名與專輯封面跑馬燈**：透過 Windows GSMTC 讀取目前播放的歌曲封面與歌名，在螢幕旋鈕上同步播放跑馬燈（支援慢速、適中、快速、不捲動），沒有播歌時自動退回原本動作圖示。
- **番茄鐘、倒數計時與碼表**：按一下啟動或暫停、長按歸零，剩餘時間直接顯示在按鍵螢幕上；倒數結束時會讓所有亮燈模組（含底座）閃燈提醒。
- **自訂圖片、單鍵 GIF 動圖與程式真實圖示**：支援靜態圖（PNG／JPG／WebP／GIF／BMP，上限 20 MB，網頁內建填滿裁切、完整放入與縮放微調）與**單鍵 GIF 動圖**（上限 1.5 MB 直接在按鍵上播放動畫）；可自訂圖示、底色、文字大小與排版位置；設定「打開程式」時會自動抓取 Windows 程式的真實圖示；系統靜音或動作失敗時亦會以紅框／紅閃即時提示。

### 十五屏動態拼圖牆與連動燈光

![十五屏拼圖牆設定預覽與 RGB 底座及三旋鈕燈光：呈現跨 15 顆按鍵螢幕的極光全景拼圖預覽與待機輪播設定](docs/images/wall-and-lights.png)

- **十五屏動態拼圖牆**：把一張全景圖片或最長 **30 秒影片**（可選 10／15／20 FPS）精準裁切並保留按鍵間距，鋪滿整面 15 鍵螢幕。原生支援 MP4、MOV、WebM、GIF，瀏覽器讀不了的 WMV、AVI 等格式會自動呼叫 Windows 內建轉碼（`Windows.Media.Transcoding`）轉換，無需外掛 FFmpeg。
- **多面輪播、待機儀表與防誤觸喚醒**：最多存放 **8 面拼圖牆**，可排程定時輪播或綁定特定按鍵組；另提供「待機畫面」讓閒置時 15 顆鍵自動變成系統數據看板。播放拼圖牆或待機畫面時，**按任一顆鍵的第一下只會喚醒原本按鍵圖示**，絕不誤觸動作（旋鈕、滾輪與推桿不受影響）。
- **底座／旋鈕／推桿連動 RGB 燈光**：為 **M0064 底座**、**M003K 三旋鈕**與 **M005S 五推桿** 依按鍵組設定專屬燈效——支援固定一色、呼吸、慢慢變色、七彩，以及**跟著 CPU／GPU 溫度自動變色**、**跟著系統音量自動變色**。
- **螢幕亮度連動與離開自動熄屏**：可分別調整 15 鍵螢幕與螢幕旋鈕亮度、設定閒置自動變暗，亦可透過 DDC/CI 調整外接電腦螢幕亮度；電腦鎖定、睡眠或關閉螢幕時自動熄滅裝置螢幕與燈光，也能放一顆「關螢幕」快捷鍵一鍵休眠。

### 零延遲手勢、巨集錄製與免硬體「試按看看」

![「試按看看」互動模擬模式：展示 15 鍵螢幕、雙滾輪與五推桿實裝於底座上，右側即時呈現系統音量、麥克風、Spotify、Discord、螢幕亮度計量表、直播與播放狀態與操作紀錄](docs/images/try-mode-and-macros.png)

- **免接硬體「試按看看」互動模擬**：切到「試按看看」即可直接在網頁上點擊按鍵、滾動滾輪、旋轉旋鈕與拖拉五根推桿；右側虛擬電腦面板會即時跳動音量／亮度條、直播與播放狀態燈號、氣泡回饋與操作紀錄，完全不會動到真實電腦。
- **零延遲手勢分流與多用途旋鈕**：按鍵只設「按一下」時按下瞬間零延遲執行；需要時可分開綁定「按一下」「長按」「連按兩下」或「兩個動作輪流做」。三旋鈕與螢幕旋鈕每顆最多可設 **4 種用途**（按一下旋鈕切換下一種），並支援「按住再轉」第二層手勢。
- **五推桿精準混音與一鍵切換喇叭／耳機**：將五根推桿分別指定給電腦音量、麥克風、個別程式音量（如 `Spotify.exe`、`Discord.exe`）或電腦螢幕亮度，推到哪裡就是多少；音訊輸出支援一鍵切換指定裝置或「喇叭與耳機來回換」。
- **常用文字免剪貼簿直打**：一鍵將常用回覆或指令（上限 500 字，換行自動送 Enter）直接輸入到目前視窗，不覆蓋剪貼簿內容；匯出乾淨設定檔時會自動清空文字內容以保護隱私。
- **全域錄製、視覺化步驟編排與片段庫**：內建全域鍵盤／滑鼠錄製（錄製期間螢幕最上方常駐紅色「正在錄製」提示牌，`Ctrl+F12` 停止，上限 5 分鐘／1,000 事件，掛鉤僅於錄製期間存在）；支援單步拖曳調整、最多 4 層巢狀重複與**片段庫**（最多 100 個共用片段，改一處全部連動）；執行中再按同一顆鍵立刻中止並確保所有按住的按鍵完全放開。

### 直播語音整合與安全分享／整套備份

- **零非同步執行期本機整合**：原生純 Rust 實作 **OBS Studio**（WebSocket v5）、**Discord**（本機 RPC 具名管道）、**Streamlabs Desktop**（本機具名管道）、Windows GSMTC 媒體控制與 Twitch Helix 離線用戶端。密碼與權杖僅存放於 **Windows 憑證保管庫（`OsSecretStore`）**，絕不寫入 `profiles.json`，API 亦不回傳明文。
- **安全匯出與兩階段風險審查匯入**：匯出乾淨設定檔（`export_verified_clean`）會自動移除個人路徑、憑證與常用文字內容；匯入別人分享的設定檔時，引擎會忽略未受信任的同意旗標，以白話清單標示外部程式、外掛與 `Win+Enter` 執行框巨集風險，由你勾選「僅匯入安全按鍵」或「全部確認匯入」。
- **`.mhbackup` 整套備份與最近 10 次時光回溯**：一鍵將全部按鍵組、自訂圖片／動圖與所有拼圖牆打包成附完整性檢查的 `.mhbackup` 單一備份檔，換電腦一次完整還原；每次修改前也會自動保留最近 **10 次**設定狀態，隨時一鍵退回。

---

## 六模組支援與實機驗證狀態

本專案透過經過原始碼審查的 [`cmh-sdk`](docs/cmh-sdk-review.md)（`=0.1.1`，MIT OR Apache-2.0）與實體模組溝通。以下如實區分軟體支援能力與目前的實體硬體驗證現況：

| 模組 | 硬體定位 | `masterhub-rs` 支援功能 | Windows 實體硬體驗證現況（`v0.1.0-preview.1`） |
| --- | --- | --- | --- |
| **M0064** | 磁吸底座與燈效 | 6×4 磁吸底座配置、RGB 燈光（固定、呼吸、慢變、七彩、溫控／音控變色）、橫／直放狀態回報 | **已實機確認（2026-12-25／26）**：HID 列舉、底座燈光與底座平放時的模組位置皆已通過。*底座直放方向尚未實機確認。* |
| **M4315** | 15 鍵螢幕（`4×3`） | 15 顆 72×72 JPEG 螢幕鍵、三種手勢、即時儀表數據、自訂圖片與 GIF 動圖、十五屏拼圖牆、背光 | **已實機確認（2026-12-25）**：HID 列舉、無漏鍵讀取、按鍵圖片與背光皆已通過。*模組本身無燈光；拼圖牆連續多小時播放尚未長測。* |
| **M131E** | 螢幕旋鈕（`2×2`） | 240×240 圓形 IPS 螢幕、時鐘／溫度／歌名封面跑馬燈／AI 狀態、四用途切換、按住旋轉、操作提示畫面、背光 | **已實機確認（2026-12-25／26）**：旋轉、按壓、圖片、背光與旋轉安裝後自動轉正皆已通過。*模組本身無燈光。* |
| **M003K** | 三旋鈕（`2×2`） | 3 顆編碼旋鈕（編號 0 左下、1 右下、2 上方單顆）、四用途切換、按住旋轉、各顆獨立 RGB 燈環 | **已實機確認（2026-12-25／26）**：旋轉方向、按壓、三顆編號位置與燈光皆已通過。*七彩／呼吸等動態燈效尚未於實機逐項驗證。* |
| **M032LE** | 雙滾輪（`4×1`） | 2 顆滾輪（上／下滾動分開綁定音量、螢幕亮度或任意動作） | **已實機確認（2026-12-25）**：HID 列舉與滾動輸入皆已通過。*無寫入指令，模組本身無燈光。* |
| **M005S** | 五推桿（`4×2`） | 5 根推桿（左至右編號 0–4，0–100 推到哪就是多少）控制系統／麥克風／個別程式音量或螢幕亮度、獨立 RGB 燈條 | **已實機確認（2026-12-25）**：5 根推桿讀值（0–100、無串擾）與燈光皆已通過。*推桿直控實機手感與動態燈效尚待完整實測。* |

> [!IMPORTANT]
> **已知限制與尚未實機確認項目**（控制台的「還不能用的功能」頁面亦如實列出）：
> - 顯示卡溫度與使用率目前僅支援 **NVIDIA（NVML）**，AMD 與 Intel 顯示卡會顯示 `--`。
> - 底座直放時的角度方向、真實 Windows 登出／關機流程（目前已以模擬訊息通過測試）、筆電內建螢幕 WMI 亮度調整、模組伸出底座邊緣的擺放，以及十五屏拼圖牆連續播放多小時，皆尚未在實體硬體上完成驗證。
> - 歡迎協助安全回報實機測試結果：執行 `hub-probe --scan` 並提交 [Hardware Capture Issue](https://github.com/b22779200/masterhub-rs/issues/new?template=hardware_capture.yml)，操作方式請見 [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md)。

---

## 30 秒快速開始

### 方式一：下載 Windows x64 免安裝 ZIP（不需安裝 Rust 或任何執行期）

1. 前往 [Releases](https://github.com/b22779200/masterhub-rs/releases) 下載 `masterhub-rs-windows-x64.zip` 與 `SHA256SUMS.txt`。
2. 校驗 SHA-256 雜湊值後，將 ZIP **完整解壓縮**到任意資料夾（請勿在壓縮檔內直接點開）：
   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```
3. 雙擊啟動檔，幾秒後即會自動開啟瀏覽器控制台：
   - **`開始使用.cmd`** — 連接實體 MasterHUB 模組（使用前請先結束原廠軟體）。
   - **`沒有裝置先試用.cmd`** — 開啟六模組虛擬體驗場，免接硬體直接體驗完整功能。

> [!WARNING]
> 預覽版標記為 *Pre-release* 且**未經數位簽章**，Windows SmartScreen 或防毒軟體在首次執行時可能會跳出確認視窗。關閉瀏覽器分頁後背景引擎仍會維持極低資源常駐；欲正常結束請從右下角系統匣選單點選**「結束」**，以確保放開按鍵並將螢幕歸還給裝置內建模式。

亦可使用 PowerShell 自訂模式與連接埠：

```powershell
# 六模組虛擬體驗模式（自動開啟 http://127.0.0.1:17890）
powershell -NoProfile -File .\scripts\start-masterhub.ps1

# 實體硬體＋Windows 系統匣模式（請先關閉原廠軟體）
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray

# 若 17890 埠已被占用，可改用其他本機埠
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

### 方式二：從原始碼直接編譯執行

Windows 環境需安裝 Rust `1.88+`（MSVC）。

```powershell
cargo run -p hub-daemon -- --serve --mode virtual
# 開啟瀏覽器前往 http://127.0.0.1:17890
```

---

## 架構與純淨室安全承諾

整個工作區拆分為 **15 個低耦合純 Rust Crate**，讓底層硬體細節與上層事件路由、巨集引擎及瀏覽器介面徹底分離：

```mermaid
flowchart LR
    UI["app/ 瀏覽器控制台<br/>（關閉即釋放全部介面記憶體）"] <-->|本機 Loopback HTTP/JSON| Daemon["hub-daemon"]
    Daemon --> Tray["hub-tray & hub-autostart"]
    Daemon --> Profiles["hub-profiles<br/>（安全匯入與去敏匯出）"]
    Daemon --> Flow["hub-flow & hub-macros<br/>（事件路由、自動換組、防卡鍵）"]
    Flow --> Actions["hub-actions & hub-integrations<br/>（OBS v5、Discord、Streamlabs、Twitch）"]
    Flow --> Plugins["hub-plugins<br/>（Phase 2 外掛清單驗證器）"]
    Daemon --> Modules["hub-modules & hub-display<br/>（六模組編解碼、PNG/GIF 轉 JPEG）"]
    Modules --> HAL["hub-hal & config/quirks.toml"]
    HAL --> Cmh["hub-cmh<br/>（透過 cmh-sdk 驅動實體模組）"]
    Cmh --> Win32["hub-win32<br/>（HID 偵測、Core Audio、SendInput）"]
```

<details>
<summary><strong>展開 15 個 Crate 職責一覽</strong></summary>

| Crate | 職責說明 |
| --- | --- |
| `hub-hal` | 動態 HID 能力抽象、封閉式 `DeviceCommand` 指令白名單、`config/quirks.toml` 載入器、六模組 `VirtualHubTransport` |
| `hub-modules` | 六模組 `ModuleRegistry`、五推桿軟接管濾波器、`DisplaySyncPipeline` 顯示派送管線 |
| `hub-display` | 整數縮放裁切、`RGB565`/`RGBA8`/JPEG 編碼、具炸彈防護的純 Rust PNG/GIF 解碼、動畫排程器與 128-bit `FrameCache` |
| `hub-actions` | 桌面動作引擎（媒體、音訊、快捷鍵、網址、啟動程式、螢幕亮度、計時器、常用文字、換組換頁）與風險分類 |
| `hub-macros` | 多步驟序列、巢狀重複、片段庫、錄製巨集、執行中即時取消與防卡鍵強制釋放 |
| `hub-flow` | 事件分派器、雙備份原子寫入設定檔（`profiles.json` + `.prev.json`）、前景程式自動切換按鍵組 |
| `hub-profiles` | 兩階段社群設定檔風險審查（`ProfileImportInspector`）與深度去敏匯出（`export_verified_clean`） |
| `hub-integrations` | 零非同步執行期本機 OBS WebSocket v5（RFC 6455）、Discord RPC 與 Streamlabs 具名管道、Twitch Helix 離線用戶端與 `OsSecretStore` |
| `hub-tray` | 零外部相依雙語系統匣選單與安全結束狀態機 |
| `hub-autostart` | 單一執行個體互斥鎖（`Local\masterhub-rs-daemon`）、零 UAC `HKCU\...\Run` 開機啟動與白名單去敏診斷 |
| `hub-cmh` | 透過已審查之 [`cmh-sdk`](docs/cmh-sdk-review.md) 控制實體模組：輸入讀取、JPEG 圖示、背光、燈光與結束自動歸還 |
| `hub-win32` | 使用者層級 HID 探索、加鹽不透明邏輯 ID、Windows Core Audio（系統／程式／端點／一鍵切換）、`SendInput`、前景檔名監聽、原生系統匣 |
| `hub-plugins` | Phase 2 第三方外掛清單驗證器與 JSON-RPC 2.0 契約（僅預覽檢查，不執行任何外部程式碼） |
| `hub-probe` | 去敏硬體掃描、JSONL 封包錄製與互動式實機檢測工具（開啟實體模組前須明確確認） |
| `hub-daemon` | 無黑窗本機 Loopback HTTP/JSON 伺服器、`app/` 靜態宿主、即時數據繪圖與拼圖牆播放引擎 |

</details>

### 安全性與隱私保護承諾

- **限定指令白名單**：`hub_hal::DeviceCommand` 嚴格限定只能送出螢幕圖片、背光與非永久性燈光（`persist = 0`）；韌體更新、寫入永久記憶體與出廠重設無法觸及，並由自動化測試把關。
- **嚴格本機 Loopback 與 CSP 防護**：HTTP 介面只監聽 `127.0.0.1`，具備 `Host`／`Origin` 驗證、請求大小上限與嚴格 Content-Security-Policy（禁止 inline script/style），絕不對區域網路或外網開放。
- **憑證與隱私隔離**：整合密碼與權杖僅存於 Windows 憑證保管庫；天氣查詢預設關閉、僅於手動選定地點後啟用；診斷報告與乾淨匯出均自動過濾本機路徑、硬體序號與敏感內容。
- **自動化公開安全閘門**：`.githooks/pre-commit` 與 CI 皆會執行 [`scripts/check-public-safety.py`](scripts/check-public-safety.py)，阻擋個人路徑、原始 USB 實例路徑、金鑰權杖與原廠二進位檔。資安漏洞通報請參閱 [SECURITY.md](SECURITY.md)。

---

## 完整文件索引

| 文件 | 說明 |
| --- | --- |
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | 繁體中文完整上手指南、智慧數值、拼圖牆、巨集、OBS／Discord／Streamlabs 與故障排除。另有 [English](docs/USER_GUIDE.en.md)、[简体中文](docs/USER_GUIDE.zh-Hans.md)、[日本語](docs/USER_GUIDE.ja.md)、[Deutsch](docs/USER_GUIDE.de.md) |
| [docs/languages.md](docs/languages.md) | 可選繁體中文、英文、簡體中文、日文、德文；這裡說明怎麼增加語言 |
| [docs/cmh-sdk-review.md](docs/cmh-sdk-review.md) | `cmh-sdk` 0.1.1 審查結果、實機測試紀錄、記憶體實測與完整裝置指令清單 |
| [docs/HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md) | 使用 `hub-probe` 安全錄製六模組去敏封包指南 |
| [docs/daemon-ipc.md](docs/daemon-ipc.md) | 本機 Loopback HTTP/JSON API 規格與安全邊界 |
| [docs/daemon-console-integration.md](docs/daemon-console-integration.md) | 系統匣、圖示預覽、安全匯入與直播語音整合架構說明 |
| [docs/windows-native-background.md](docs/windows-native-background.md) | Windows 原生系統匣、背景 HID 熱插拔迴圈與無黑窗啟動 |
| [docs/windows-foreground-and-app-audio.md](docs/windows-foreground-and-app-audio.md) | Windows 前景程式檔名偵測與個別 App 音訊控制 |
| [docs/audio-routing.md](docs/audio-routing.md) | 5 種音訊目標與一鍵切換預設輸出（`SwitchDefaultOutput`）技術說明 |
| [docs/module-codecs-and-hid-io.md](docs/module-codecs-and-hid-io.md) | 六模組編解碼註冊表、LED 類型映射與實機 HID 通訊 |
| [docs/display-sync.md](docs/display-sync.md) | `M4315`／`M131E` 螢幕圖示與 GIF 動圖快取派送管線 |
| [docs/plugin-sdk.md](docs/plugin-sdk.md) | Phase 2 第三方外掛清單格式與安全契約 |
| [CHANGELOG.md](CHANGELOG.md) | 完整版本變更紀錄 |

---

## 從原始碼建置與參與貢獻

Windows 開發環境需求：Rust stable `1.88+`（MSVC）、Visual Studio C++ Build Tools、Python 3 與 Git。Linux 可執行全部可攜工作區檢查與單元測試（對應 CI 的 `linux-check`）。

```powershell
git config core.hooksPath .githooks
python scripts/check-public-safety.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 打包 Windows x64 免安裝 ZIP 與 SHA256SUMS.txt 至 dist/（已加入 .gitignore）
powershell -NoProfile -File .\scripts\package-windows.ps1
```

提交 Pull Request 前請先參閱 [CONTRIBUTING.md](CONTRIBUTING.md) 與 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)。

---

## 授權與第三方聲明

本專案程式碼採 **[MIT](LICENSE-MIT)** 與 **[Apache-2.0](LICENSE-APACHE)** 雙重授權，使用者可任選其一。

第三方套件與前端素材均保留原始授權，完整聲明請見 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)（亦隨附於免安裝 ZIP 與控制台的「關於」頁面）：
- 控制台依共用規格 `app/device-spec.json` 繪製底座與五款模組的 SVG。接點座標依照片估算，可在「排模組位置」查看 27 個邏輯接點。
- 底座接口位置與模組幾何取自 [cmh-sdk](https://github.com/infinitygp/cmh-sdk)（MIT）
- 介面圖示取自 [Lucide](https://lucide.dev)（ISC，部分衍生自 Feather 採 MIT）

*Cooler Master 與 MasterHUB 為 Cooler Master Technology Inc. 之註冊商標。本專案為獨立社群開源作品，與 Cooler Master 官方無任何隸屬或背書關係。*
