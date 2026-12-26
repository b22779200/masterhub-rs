# 新設定介面：沿用評估

評估日期 2026-12-25。只讀原始碼，沒有執行兩個專案的程式或安裝腳本。

| | HubDeck | OpenMasterHUB |
| --- | --- | --- |
| 看的版本 | `7a93edd`（v1.0.0，2026-12-24） | `23938f2`（v2.11.0，2026-12-22） |
| 程式授權 | MIT 或 Apache-2.0，可任選 | MIT |
| 前端技術 | React 19、TypeScript、Vite、Tauri 2 | Svelte 5、TypeScript、Vite、Tauri 2、three.js |
| 裝置圖 | 一張 SVG 疊三層：畫面、半透明的模組外殼圖、燈與標籤 | 平面版用 SVG／CSS 畫；另有 three.js 立體模型 |
| 我們的現況 | 無框架 HTML／CSS／JS，由引擎直接內嵌 | 同左 |

## 結論

**以下是原型階段的評估紀錄。現行介面已移除八張外殼圖，改用共用規格繪製 SVG；0.1.0-preview.6 起，圖示也全部改成本專案自己畫的，不再使用 Lucide。下表與授權段落保留當時的決定。**

兩邊的元件都直接綁在自家的 Tauri 指令、資料格式和多語系上。搬元件等於同時搬框架和資料層，並且要替引擎加一套前端建置流程。外殼圖則是獨立圖檔，拿來就能用，質感也主要來自它。

## 逐項清單

| 項目 | 決定 | 理由 |
| --- | --- | --- |
| HubDeck 模組外殼圖（8 張 WebP，約 178 KB） | 直接用 | 螢幕處透明，可在下面放即時畫面。`scripts/device/render.py` 自述由作者用 Blender 從基本形狀做成，沒有原廠標誌或 CAD 檔 |
| Lucide 圖示（原型取 74 個） | 直接用 | ISC 授權，線條一致。正式版改從 Lucide 官方套件取檔，不經 HubDeck |
| HubDeck 裝置圖的疊層做法與繪圖座標 | 改了再用 | `DeckView.tsx` 有 1,107 行，相依 React、引擎狀態、多語系和排列功能。原型只參考疊法與位置，用原生 SVG 重寫 |
| HubDeck「What would you like to change?」首頁 | 改了再用 | 只取「大選項加白話」的概念，文案、選項、畫面重做 |
| HubDeck 按鍵點子清單（`ideas.ts`） | 改了再用 | 可當「現成一組」的題材來源，但動作格式不同，要自己對應 |
| HubDeck 動作選擇、設定面板（`ActionChooser`、`Inspector`） | 自己做 | 與它的動作目錄、外掛和服務狀態綁死，選項也比我們要的多 |
| HubDeck 按鍵背景場景 | 自己做 | 是它的識別特色，且由它的引擎用顯示卡畫。原型的四款背景是自畫 SVG |
| HubDeck 遊戲圖示（game-icons.net） | 不用 | CC BY 3.0，與程式授權不同，必須在介面標示作者 |
| HubDeck 名稱、標誌、Mochi 角色、作者照片與簽名 | 不用 | 屬於對方的識別 |
| OpenMasterHUB 立體模型（6 個 GLB，約 2 MB） | 不用 | 要多帶 three.js，與輕量目標不合。推桿帽是匯入的 CAD 檔，來源沒有寫明 |
| OpenMasterHUB 小元件（按鈕、分頁、滑桿等） | 自己做 | 較獨立，但仍要 Svelte 編譯，自己寫的量更小 |
| OpenMasterHUB 方向鍵在裝置圖上移動的做法 | 改了再用 | 對鍵盤操作很有幫助，照概念重寫。原型還沒做 |
| 字型 | 都不搬 | 兩邊用的 IBM Plex、Outfit、Inter 等沒有繁體中文。原型用 Windows 內建字型，不隨附字型檔 |

## 圖片、圖示、字型的授權

和程式授權**不完全相同**：

- **外殼圖**：HubDeck 的 `NOTICE.md` 沒有把它列為第三方素材，因此依專案的 MIT 或 Apache-2.0。「作者自製」是對方的說法，我們沒有另外查證。
- **Lucide**：ISC，其中一部分衍生自 Feather（MIT）。HubDeck 自畫的 `crank`、`mochi`、`modes`、`key-light` 四個圖示沒有取用。
- **字型**：對方隨附的是 SIL OFL 1.1，我們沒有取用。

需要保留的聲明，已放在根目錄的 `THIRD_PARTY_NOTICES.md`，也放進免安裝包與控制台的「關於」：

1. `Copyright (c) 2026 The HubDeck contributors` 與 MIT 全文。
2. Lucide ISC 全文，連同 Feather 的 MIT 聲明。

正式版要把這兩份放進免安裝包，並在「關於」畫面列出。

## 純淨室界線

本專案標示為純淨室開發，HubDeck 的 `PROTOCOL.md` 自述部分內容來自反組譯原廠 DLL。因此這次的範圍只有前端與素材：

- 沒有打開 `PROTOCOL.md`，沒有讀兩個專案的驅動與通訊協定程式碼，也沒有搬用。
- 沒有打開 HubDeck 的 `slots.generated.json`（底座接點與位置對照）。這是硬體知識，正式版也不要取用。
- 搜尋「圖片來源」時，結果帶出 HubDeck 說明文件的幾行文字，前端註解裡也有螢幕尺寸和旋鈕順序。這些**沒有寫進原型或規劃當作硬體事實**；實際數值要由我們自己用 `hub-probe` 錄製確認。
- 之後的人只取本表列出的檔案，不要在同一次工作中打開對方的引擎或協定檔。

## 其他專案

GitHub 上另外看到 `goniszewski/OpenStreamHub`（Apache-2.0）、`bitfocus/companion-surface-coolermaster-masterhub`（MIT）、`travispulley/icecold-masterhub`（MPL-2.0）等。這次只看了名稱與說明，沒有評估內容。
