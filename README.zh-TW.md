<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner.zh-Hant.dark.svg">
    <img src="docs/images/banner.zh-Hant.light.svg" alt="Starlatch 星艦對接">
  </picture>
</h1>

[English](README.md) | **繁體中文**

[![CI](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/b22779200/masterhub-rs/actions/workflows/ci.yml)
[![最新版本](https://img.shields.io/github/v/release/b22779200/masterhub-rs?include_prereleases&label=release)](https://github.com/b22779200/masterhub-rs/releases)
[![授權](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![平台](https://img.shields.io/badge/platform-Windows%20x64-lightgrey.svg)](#30-秒開始)

**把 Cooler Master MasterHUB 變成會告訴你「AI 額度還剩多少、電腦現在怎麼樣」的控制桌。**

**Starlatch**（星艦對接）是非官方的開放原始碼控制程式，用 Rust 寫成。不用系統管理員權限、不用註冊帳號，關掉視窗後，按鍵可以繼續用。還沒有裝置，也能用模擬的模組試玩。

**[下載最新預覽版](https://github.com/b22779200/masterhub-rs/releases)** · [30 秒開始](#30-秒開始) · [使用說明](docs/USER_GUIDE.md) · [更新紀錄](CHANGELOG.md)

![Starlatch 控制台：裝置圖上的按鍵顯示 Claude、Codex 與反重力的剩餘額度，螢幕旋鈕顯示 Claude 的 5 小時與本週額度](docs/images/overview.zh-Hant.webp)

> [!NOTE]
> 這是獨立的社群專案，與 Cooler Master Technology Inc. **沒有隸屬、授權、背書或合作關係**。目前是預覽版：較新的功能只用模擬模組試過，詳見[實機驗證狀態](#模組支援與實機驗證狀態)。

*Starlatch 以前叫 MasterHub，也就是 masterhub-rs。下載檔、資料夾和這個專案的網址還是舊名稱。下面的畫面都用模擬模組執行，數值是示範用的。*

## 最值得試的六件事

### 1. AI 額度和狀態，直接看按鍵

![AI 額度頁：右邊列出每個帳號的 5 小時與本週剩餘額度，以及多久後重置](docs/images/ai-limits.zh-Hant.webp)

- **還剩多少**：Claude、Codex、反重力（Antigravity）的 5 小時和本週剩餘額度，以及多久後重置（例如 `3H07M`）。
- **好幾個帳號**：Claude 和 Codex 可以加入多個帳號，每顆鍵、每個旋鈕畫面各看一個，或並排比較最多三個。反重力目前只能用一個。
- **等你回覆就閃**：Claude Code 或 Codex 停下來等你確認時，按鍵或旋鈕會整個橘色閃爍。
- 額度由各家的官方程式查詢，所以要先安裝並登入。本程式不讀取也不保存登入憑證。

### 2. 十種圖示風格，一次換掉全部按鍵

![圖示風格頁：左邊的裝置套用街機風格，右邊可以比較各種風格的同一組按鍵](docs/images/icon-styles.zh-Hant.webp)

迴路、切鋼、雙鍵、鈦金、街機、圓規、小怪、疾風、儀表、摺光。每種都有自己的底圖，並為 33 種動作畫了專屬圖示。你也能放自己的圖片，或 1.5 MB 以內的 GIF 動圖。

### 3. 拼板：告訴你怎麼擺才會通電

![拼板頁：選好四個模組後，右邊列出卡得進去、也會通電的擺法](docs/images/board-builder.zh-Hant.webp)

選好模組，就列出所有卡得進去、也會通電的擺法，再一步一步帶你拼。常用的擺法可以存起來，拼成那樣時自動換成對應的按鍵組。

### 4. 螢幕旋鈕放十個畫面

![螢幕旋鈕設定：排了 Claude 額度、時鐘、Codex 額度與 CPU 溫度四個畫面](docs/images/dial-views.zh-Hant.webp)

時鐘、溫度、正在播放的歌、天氣、AI 額度，最多排 10 個。用三旋鈕或滾輪切換，或每幾秒自動輪播；螢幕旋鈕本身照樣調音量。

### 5. 十五顆鍵拼成一面影片牆

![拼圖牆頁：一張傍晚山景分成 15 格，對應 15 顆按鍵](docs/images/video-wall.zh-Hant.webp)

一張圖片或最長 30 秒的影片，鋪滿整面 15 鍵螢幕，最多存 8 面輪流播。播放時按任一顆鍵，第一下只會叫回圖示，不會誤觸動作。

### 6. 沒有裝置也能玩

![試按看看：按下按鍵後，右邊顯示模擬電腦的音量、麥克風狀態與剛剛發生的事](docs/images/try-mode.zh-Hant.webp)

模擬模式內建全部六種模組。切到「試按看看」，就能在網頁上按鍵、轉旋鈕、推推桿，看設定會有什麼效果，而且不會動到你的電腦。

## 30 秒開始

1. 先關掉原廠軟體，到 [Releases](https://github.com/b22779200/masterhub-rs/releases) 下載 `MasterHub-Setup-x64.exe`，雙擊安裝。只會裝給你自己；之後的新版直接蓋過舊版，設定會保留。那一頁還沒有安裝檔時（預覽版 5 以前只有 ZIP），請用下面的 ZIP。
2. 從開始功能表打開 **Starlatch**（舊版叫 **MasterHub**），它有自己的視窗。
3. 點圖上任一顆按鍵，選一個動作，看到「已自動存好」就完成了。

**沒有裝置，或不想安裝：** 在同一頁下載 `masterhub-rs-windows-x64.zip`，**完整解壓縮**到任一資料夾，再雙擊 **`沒有裝置先試用.cmd`**（模擬的模組）或 **`開始使用.cmd`**（真的裝置）。

> [!WARNING]
> 預覽版**沒有數位簽章**，Windows 或防毒軟體第一次可能會詢問。請只從上面的 Releases 下載，並用同一頁的 `SHA256SUMS.txt` 核對檔案；不需要關掉防毒。
>
> ```powershell
> Get-FileHash .\MasterHub-Setup-x64.exe -Algorithm SHA256
> ```

第一次關掉視窗時，會問你要縮到右下角繼續執行，還是完全結束，之後都照這次的選擇。完全結束後，螢幕會還給裝置的內建模式。

![第一次關掉視窗時的詢問：縮到右下角繼續執行，或完全結束](docs/images/closing.zh-Hant.webp)

## 其他功能

| 想做的事 | 可以怎麼做 |
| --- | --- |
| **快速排好 15 顆鍵** | 6 組快速面板（開發、AI 工作台、電腦監控、上班、遊戲、資訊看板）和 7 組現成按鍵，套用前可先預覽；也能存自己的，最多 30 組 |
| **15 顆不夠用** | 一組最多 10 頁；打開指定程式時可以自動換組 |
| **看電腦狀態** | 時鐘、日期、音量、CPU／GPU 溫度與使用率、記憶體、硬碟、網速、天氣，還有番茄鐘、倒數和碼表 |
| **一顆鍵做更多事** | 按一下、長按、連按兩下、兩個動作輪流；每顆旋鈕最多 4 種用途，還能「按住再轉」 |
| **調聲音** | 五根推桿各管電腦、麥克風或某個程式的音量，推到哪裡就是多少；一鍵切換喇叭和耳機 |
| **一次做好幾件事** | 錄下鍵盤滑鼠，或自己排步驟；可重複、可共用片段，再按一次同一顆鍵就停 |
| **燈光** | 底座、三旋鈕、五推桿可固定一色、呼吸、變色、七彩，或跟著溫度、音量變色 |
| **控制直播和語音** | OBS、Streamlabs、Discord（Discord 需要自備應用程式與授權權杖） |
| **備份和分享** | 整套備份成一個檔案、退回最近 10 次設定；匯入別人的設定前會先列出要小心的按鍵 |
| **換語言** | 繁體中文、英文、簡體中文、日文、德文。譯文還沒有母語者校對，[歡迎修正](docs/languages.md) |

完整操作方式請看[使用說明](docs/USER_GUIDE.md)。

## 為什麼可以放心一直開著

- **輕巧**：沒有 Electron。背景程式一個檔案約 7.2 MiB；視窗是另一支約 1.6 MiB 的程式，使用 Windows 內建的 WebView2，打開時才執行。安裝檔約 5.2 MiB。
- **碰不到韌體**：能送給裝置的只有圖片、螢幕亮度和不會永久保存的燈光。韌體更新、永久寫入和出廠重設都沒有對應的指令。
- **會讓位給原廠軟體**：偵測到原廠軟體在執行，就不碰任何模組。
- **只在這台電腦**：控制台只接受本機連線，沒有遙測。需要連網的顯示功能只有天氣（選了城市才開始）和 AI 額度（交給各家官方程式查詢）。
- **密碼分開放**：OBS、Discord、Streamlabs 的密碼與權杖存在 Windows 憑證保管庫，不會寫進設定檔。

## 模組支援與實機驗證狀態

六種模組都有支援。下表是 2026-12-25 與 26 日在真的裝置上試過的項目：

| 模組 | 已在實機通過 | 還沒確認 |
| --- | --- | --- |
| **M0064** 磁吸底座 | 燈光、平放時的模組位置 | 直放時的方向 |
| **M4315** 15 鍵螢幕 | 按鍵、圖片、亮度 | 拼圖牆連續播放很多小時 |
| **M131E** 螢幕旋鈕 | 旋轉、按壓、圖片與自動轉正、亮度 | 多個畫面切換 |
| **M003K** 三旋鈕 | 旋轉、按壓、位置、燈光 | 呼吸、變色、七彩燈效 |
| **M032LE** 雙滾輪 | 滾動 | — |
| **M005S** 五推桿 | 推桿位置、燈光 | 直接控制音量的手感、動態燈效 |

> [!IMPORTANT]
> - **和裝置溝通的部分後來改寫過**：預覽版 4 重寫了列出裝置與讀寫的程式，改寫後還沒有在實機上重測。上表的結果來自改寫之前的版本。
> - 預覽版 2 到 6 新增的功能（拼板、圖示風格、多帳號 AI 額度、旋鈕多畫面、USB 孔位標記）都只用模擬模組試過。
> - Discord 與 Streamlabs 只用模擬程式測過，還沒有接過真正的軟體。
> - 顯示卡溫度與使用率只支援 NVIDIA。真正的 Windows 登出與關機、筆電內建螢幕的亮度，也還沒確認。
>
> 有裝置的話，歡迎[回報測試結果](https://github.com/b22779200/masterhub-rs/issues/new?template=hardware_capture.yml)，做法見[擷取指南](docs/HARDWARE_CAPTURE_GUIDE.md)。

## 常見問題

<details>
<summary><strong>接手後 15 鍵螢幕變黑，壞了嗎？</strong></summary>

這是正常的，幾秒內就會出現圖示。如果程式曾被強制關閉，螢幕一直停在黑畫面，把底座的 USB 重新插拔就會恢復。

</details>

<details>
<summary><strong>可以和原廠軟體一起用嗎？</strong></summary>

不行，兩邊要輪流用。先關掉原廠軟體，再打開本程式；要換回去時，先從系統匣選「完全結束」。

</details>

<details>
<summary><strong>AI 額度或溫度顯示「--」？</strong></summary>

AI 額度需要先安裝並登入 Claude Code、Codex CLI 或 Antigravity CLI。顯示卡的數值只支援 NVIDIA；電腦沒有提供的溫度也會顯示「--」。

</details>

<details>
<summary><strong>視窗沒有打開，或連接埠被占用？</strong></summary>

用瀏覽器打開 `http://127.0.0.1:17890`，畫面是一樣的。如果這個連接埠被別的程式占用，可以用解壓縮的 ZIP 換一個：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

這個指令預設使用模擬的模組；有裝置時再加上 `-Mode native -Tray`。

</details>

<details>
<summary><strong>設定存在哪裡？怎麼移除？</strong></summary>

設定在 `%LOCALAPPDATA%\masterhub-rs`。要移除時，先在「連線服務」清除存過的密碼，再到 Windows「設定 → 應用程式」移除 *Starlatch*（舊版叫 *MasterHub (masterhub-rs)*）。設定資料夾會保留，不要的話再自己刪除。沒有用安裝檔的話，請關掉「開機自動啟動」、選「完全結束」，再刪除解壓縮的資料夾。

</details>

還是沒解決？看[完整的故障排除](docs/USER_GUIDE.md#設定與故障排除)，或到[取得協助](SUPPORT.md)看該去哪裡問、要附上什麼。

## 給開發者

需要 Rust 1.88 以上；在 Windows 上還需要 Visual Studio C++ Build Tools。

```powershell
# 用模擬的模組執行，再打開 http://127.0.0.1:17890
cargo run -p hub-daemon -- --serve --mode virtual

# 送出 PR 之前的檢查
git config core.hooksPath .githooks
python scripts/check-public-safety.py
python scripts/check-languages.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

參與之前請先看 [CONTRIBUTING.md](CONTRIBUTING.md)、[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)；資安問題請照 [SECURITY.md](SECURITY.md) 回報。

<details>
<summary><strong>架構與 18 個 crate</strong></summary>

```mermaid
flowchart LR
    Window["hub-window"] --> UI
    UI["app/ 控制台"] <-->|只限本機的 HTTP/JSON| Daemon["hub-daemon"]
    Daemon --> Tray["hub-tray、hub-autostart"]
    Daemon --> Profiles["hub-profiles"]
    Daemon --> Flow["hub-flow、hub-macros"]
    Flow --> Actions["hub-actions、hub-integrations"]
    Daemon --> Modules["hub-modules、hub-display"]
    Modules --> HAL["hub-hal"]
    HAL --> Cmh["hub-cmh、cmh-sdk"]
    Daemon --> Win32["hub-win32"]
```

| Crate | 做什麼 |
| --- | --- |
| `hub-daemon` | 背景引擎：本機 HTTP 服務、畫出按鍵與旋鈕的即時畫面、播放拼圖牆 |
| `hub-window` | 控制台的視窗；引擎沒有執行時會啟動它 |
| `hub-hal` | 裝置能力、限定的指令清單 `DeviceCommand`、六種模擬模組 |
| `hub-cmh` | 透過 `cmh-sdk` 操作真的模組，結束時歸還 |
| `cmh-sdk` | 收進本專案的 [cmh-sdk](https://github.com/infinitygp/cmh-sdk) 0.1.1，列出裝置與讀寫的部分已改寫（[審查紀錄](docs/cmh-sdk-review.md)） |
| `hub-modules` | 六種模組的登錄表與畫面派送 |
| `hub-display` | 圖片裁切、編碼、解碼與動畫 |
| `hub-actions` | 桌面動作：媒體、聲音、快捷鍵、網址、程式、亮度、計時 |
| `hub-macros` | 多步驟序列、重複、片段與防卡鍵 |
| `hub-flow` | 事件分派、設定存檔、跟著程式換組 |
| `hub-profiles` | 匯入前的風險審查與去敏匯出 |
| `hub-integrations` | OBS、Discord、Streamlabs 連線與憑證保管；另有尚未接上介面的 Twitch 用戶端 |
| `hub-lang` | 五種語言的文字 |
| `hub-win32` | Windows 的裝置偵測、聲音、按鍵送出、前景程式與系統匣 |
| `hub-tray` | 系統匣選單 |
| `hub-autostart` | 單一執行個體、開機啟動與去敏診斷 |
| `hub-plugins` | 外掛清單檢查；目前只能預覽，不會執行外掛 |
| `hub-probe` | 實機掃描與去敏錄製工具 |

</details>

<details>
<summary><strong>全部文件</strong></summary>

| 文件 | 內容 |
| --- | --- |
| [USER_GUIDE.md](docs/USER_GUIDE.md) | 使用說明；另有 [English](docs/USER_GUIDE.en.md)、[简体中文](docs/USER_GUIDE.zh-Hans.md)、[日本語](docs/USER_GUIDE.ja.md)、[Deutsch](docs/USER_GUIDE.de.md) |
| [languages.md](docs/languages.md) | 怎麼修正或增加語言 |
| [HARDWARE_CAPTURE_GUIDE.md](docs/HARDWARE_CAPTURE_GUIDE.md) | 用 `hub-probe` 安全地回報實機資料 |
| [cmh-sdk-review.md](docs/cmh-sdk-review.md) | 裝置通訊的審查、實機結果與完整指令清單 |
| [daemon-ipc.md](docs/daemon-ipc.md) | 本機 API |
| [daemon-console-integration.md](docs/daemon-console-integration.md) | 控制台與引擎的整合 |
| [windows-native-background.md](docs/windows-native-background.md) | Windows 背景執行與系統匣 |
| [windows-foreground-and-app-audio.md](docs/windows-foreground-and-app-audio.md) | 前景程式偵測與個別程式音量 |
| [audio-routing.md](docs/audio-routing.md) | 聲音目標與輸出切換 |
| [module-codecs-and-hid-io.md](docs/module-codecs-and-hid-io.md) | 模組編解碼 |
| [display-sync.md](docs/display-sync.md) | 圖片與動圖的派送 |
| [plugin-sdk.md](docs/plugin-sdk.md) | 外掛清單格式與規則 |

</details>

## 授權

程式碼採 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 授權，可任選其一。裝置圖、標誌和十種按鍵圖示風格由本專案自行繪製；裝置通訊與接點資料來自 [cmh-sdk](https://github.com/infinitygp/cmh-sdk)。用到的其他作品與完整聲明見 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

本儲存庫以純淨室方式開發，不含原廠的執行檔、DLL、ASAR 或原始碼。Cooler Master 與 MasterHUB 是 Cooler Master Technology Inc. 的商標，Starlatch 的名稱和標誌與該公司無關。
