# masterhub-rs

非官方、純淨室開發的 Cooler Master MasterHUB 開源控制工具。Windows x64 免安裝，以一般使用者權限執行；沒有硬體也能體驗完整六模組虛擬控制台。

Unofficial, clean-room Rust controller for MasterHUB, with a portable Windows x64 engine and browser console. Try all six virtual modules without hardware.

> 本專案與 Cooler Master Technology Inc. 無隸屬、背書或贊助關係。產品名稱與商標屬各自所有者。不收錄原廠程式、封裝檔、DLL 或擷取的原始碼。
> Independent community project; no proprietary vendor binaries or extracted source included.

## 5 秒快速試玩 / Quick start

從 [Releases](https://github.com/b22779200/masterhub-rs/releases) 下載 `masterhub-rs-windows-x64.zip` 與 `SHA256SUMS.txt`，先核對 SHA256，再完整解壓。在解壓後的根目錄開啟 PowerShell：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1
```

通常數秒內開啟 `http://127.0.0.1:17890`，最多等待 30 秒。「5 秒」指下載與解壓後的啟動體驗，非下載或編譯時間。預設虛擬模式只模擬動作，無需 Rust、Python、安裝程式或系統管理員權限。若尚未有發布資產，可依下方原始碼指令試玩。

Download, verify and extract the ZIP, then run the command above. Virtual mode simulates actions without controlling your desktop. See the [使用者指南 / User guide](docs/USER_GUIDE.md) for safe sharing, OBS, Discord, Streamlabs and troubleshooting.

```powershell
# 已有硬體：先退出原廠控制程式
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray
# 17890 被其他程式占用時，自訂控制台連接埠（與 OBS 連接埠不同）
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Port 17891
```

設定存於 `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`，不同模式與連接埠各自獨立。

同一次登入只執行一份 MasterHub，避免兩份同時控制裝置。已在執行時再跑一次啟動腳本，會直接打開原本的控制台，不論它使用哪個連接埠。確定要另開一份時才加上 `-AllowMultipleInstances`；兩份都用實機模式會讓按鍵重複反應。啟動腳本與開機自動啟動都不會留下黑色視窗。

關閉瀏覽器不會退出引擎；請從系統匣選「結束」。無系統匣時可用啟動器顯示的 `Stop-Process -Id <PID>`，強制停止僅用於無法正常退出時。

## 輕量常駐 / Lightweight engine

純 Rust 引擎與瀏覽器分離，背景不嵌入 WebView。關閉控制台即可釋放該頁面資源。「約 6 MiB 輕量常駐」是資源預算目標，**不是目前所有電腦或工作負載的保證值**。工作集、私用記憶體與執行檔大小是不同指標；打包腳本會列印 EXE 的實際 bytes、MB 與 MiB。回報常駐記憶體時請附版本、模式與量測方式。

The ~6 MiB resident footprint is a design budget, not a universal verified benchmark. Executable size differs from runtime memory; the browser uses additional memory while open.

## 六模組相容狀態 / Compatibility

| 模組 | 功能 | 虛擬模式 / Virtual | 實機 / Hardware |
| --- | --- | --- | --- |
| M0064 | 底座、模組探索 | 已有模擬與測試 | Windows HID 路徑已實作；韌體組合待驗證 |
| M4315 | 15 鍵 LCD 面板 | 按鍵編解碼、圖像處理測試 | 按鍵、顯示傳輸與回報長度待驗證 |
| M003K | 3 旋鈕 | 旋轉／按壓編解碼測試 | 方向、步進與燈光待驗證 |
| M032LE | 雙滾輪 | 滾輪編解碼測試 | 方向、靈敏度與燈光待驗證 |
| M131E | IPS 旋鈕 | 旋轉／按壓與圖像處理測試 | 顯示、方向與韌體差異待驗證 |
| M005S | 5 推桿 | 推桿編解碼測試 | 範圍、校正與燈光待驗證 |

測試通過代表軟體邏輯與合成資料的驗證，不等於實機認證。報告長度會依 Windows HID 能力動態探測；`config/quirks.toml` 保存預設描述。顯示像素格式、分段傳輸、RGB、熱插拔與各版韌體仍需去識別化實機結果。

All six models have virtual coverage. Native Windows transport exists; physical firmware, display uploads, RGB and calibration still require validation. Linux CI checks portable logic, not native Linux hardware support.

## 14 個 crate 的架構 / Workspace architecture

| Crate | 職責 / Responsibility |
| --- | --- |
| `hub-hal` | HID 抽象、能力描述、虛擬六模組 / transport and simulation |
| `hub-modules` | 六模組輸入與輸出編解碼 / module codecs |
| `hub-display` | PNG/GIF、縮放、像素轉換與快取 / image pipeline |
| `hub-actions` | 音量、媒體、熱鍵、程式與外掛動作 / action models |
| `hub-flow` | 按鍵路由、設定保存與防卡鍵 / dispatch and storage |
| `hub-macros` | 多步驟動作、取消與安全釋放 / macros |
| `hub-profiles` | 匯入審查、同意確認與乾淨匯出 / safe sharing |
| `hub-integrations` | 本機 OBS WebSocket v5、憑證、Discord RPC／Streamlabs 桌面通道與 Twitch 動作模型 / integrations |
| `hub-autostart` | 單一實例保護、目前使用者登入自啟與去識別化診斷 / instance guard, HKCU Run and diagnostics |
| `hub-win32` | Windows HID、音訊、輸入、前景程式與系統匣 / OS adapters |
| `hub-tray` | 中英文系統匣狀態與命令 / tray state model |
| `hub-plugins` | 第三方外掛清單驗證與訊息契約，不載入程式碼 / plugin manifest checks and contracts |
| `hub-probe` | 唯讀的實機去敏擷取工具 / read-only hardware capture CLI |
| `hub-daemon` | 本機 HTTP API、控制台與背景引擎 / local server |

`hub-probe` 的用法見[實機擷取指南](docs/HARDWARE_CAPTURE_GUIDE.md)，`hub-plugins` 的清單格式見[外掛開發契約](docs/plugin-sdk.md)，HTTP 介面見[本機 API](docs/daemon-ipc.md)。

控制台可以把 PNG／GIF 圖示套用到 M4315 與 M131E（GIF 只顯示第一幀），也可以貼上外掛清單預覽權限。實機螢幕顯示未經實機驗證；外掛只能預覽，還不能安裝或執行。

The console can send a PNG or the first GIF frame to M4315 and M131E screens (not verified on hardware) and preview the permissions in a plugin manifest. Plugins cannot be installed or run yet.

`app/` 為瀏覽器控制台，`config/` 為硬體描述，`scripts/` 為安全檢查、啟動與打包。Twitch 目前只有動作模型。登入自啟預設關閉，由使用者在控制台打開，不需 UAC。

Discord 與 Streamlabs 經由這台電腦的 named pipe 連接桌面版程式，只在 Windows 可用，且只以替身程式測試過，尚待真實程式驗證。Streamlabs Desktop 通常不需要權杖。Discord 需要使用者自備應用程式編號與語音授權權杖；其語音控制只開放給 Discord 核准的夥伴，未核准的應用程式只有自己名單上的測試帳號能用。

Discord and Streamlabs keys use the local named pipes of the desktop apps (Windows only, tested with stand-ins so far). Streamlabs usually needs no token. Discord limits voice control to approved partners; other applications work for their own listed testers only, with a token you provide.

## 資安與零 UAC / Security

- 只監聽本機 `127.0.0.1`，不要公開轉送。API 檢查 Host／Origin；本機帳號與可信任瀏覽器仍是安全邊界。
- 不自動提權、不裝服務、不更改全機 PowerShell 政策。若組織政策禁止腳本，請按指南處理，不要停用防護。
- 匯入先審查，可只收安全按鍵；外部程式、命令與外掛動作需確認。分享只用乾淨匯出。
- OBS、Discord 與 Streamlabs 只接本機；密碼與權杖存於 Windows 憑證保管庫，與分享設定分離，API 只回報是否已保存。不要分享本機資料夾或憑證。
- 暫停、中斷與退出包含防卡鍵保護；一般權限程序不保證能控制已提權程式。先退出原廠軟體，避免搶用硬體。
- 公開安全閘門拒絕私人路徑、原始裝置識別、秘密及專有二進位檔。問題回報也請先去識別化。

Loopback only, no elevation, no installer or service. Review external actions before importing profiles. OBS passwords and Discord or Streamlabs tokens stay in Windows Credential Manager. Never publish tokens, serials or personal paths.

## 從原始碼執行與貢獻 / Build and contribute

Windows 需要 Rust stable MSVC、Visual Studio C++ Build Tools、Python 3 及 Git。Linux 可跑工作區檢查；原生硬體控制與系統匣以 Windows 為主。

```powershell
git config core.hooksPath .githooks
python scripts/check-public-safety.py
cargo run -p hub-daemon -- --serve --mode virtual
# 瀏覽器開啟 http://127.0.0.1:17890
```

提交 PR 前須通過以下檢查。請用 GitHub noreply 信箱；只以公開規格、獨立測試與去識別化資料貢獻，不提交私人設定、原廠檔案或產出的二進位檔。

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python scripts/check-public-safety.py
python scripts/check-public-safety.py --staged
# Windows 打包：安全閘門 + 鎖定相依版本的 release build
powershell -NoProfile -File .\scripts\package-windows.ps1
```

產出 `dist/masterhub-rs-windows-x64.zip` 與 `dist/SHA256SUMS.txt`；`dist/` 已忽略。ZIP 只收引擎、無視窗啟動程式 `hub-daemon-background.exe`、追蹤中的控制台、硬體描述、啟動器、指南與授權，不含使用者設定。

手動執行 Release workflow 可取得待驗收 Artifact；合併驗收後推送 `v*` tag，才會在雙平台檢查、測試及打包通過後建立 GitHub Release。手動執行不發布 Release，也不建立 tag。資產目前未簽章；SHA256 校驗完整性，不能取代來源信任。

Open PRs against `main`. Windows and Linux CI enforce formatting, warning-free Clippy and workspace tests. Manual Release runs produce reviewable artifacts; `v*` tags publish after both platforms pass. Binaries are currently unsigned.

## 授權 / License

依你選擇採用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。Dual-licensed under MIT OR Apache-2.0.
