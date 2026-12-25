# 新設定介面（原型）

這裡是評估、規劃與可點的原型，**沒有接上引擎，也沒有改動正式程式**。

- [可單獨開啟的原型](prototype/masterhub-prototype.html)：下載後用瀏覽器打開，不需要網路。
- [沿用評估](reuse-evaluation.md)
- [規劃](plan.md)
- [截圖](screenshots/)

原型底部的虛線框是示範工具：可切換「推桿沒接」「全部接上」「沒接裝置」「引擎沒開」，也可勾選「標出引擎還沒做的」。連線、匯入等按鈕只有外觀。

修改 `prototype/src/` 後執行 `python docs/ui-redesign/prototype/build.py` 重新組成單一 HTML。

第三方素材：HubDeck 模組外殼圖（MIT）、Lucide 圖示（ISC／MIT），全文在 `prototype/licenses/`。
