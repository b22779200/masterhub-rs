// Draws the pictures that the engine uses by itself, in crates/hub-daemon/assets: default-faces.png for
// keys when no page was ever opened, and dial-glyphs.png, the digits and words that gauges.rs puts
// together. Needed again only when an action, an icon, a colour or a word changes.
//   node scripts/draw-default-faces.mjs <address of a running virtual engine> <chrome or msedge>
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [address, browser] = process.argv.slice(2), port = 9377, sleep = ms => new Promise(go => setTimeout(go, ms));
const child = spawn(browser, ['--headless=new', '--mute-audio', '--disable-extensions', '--disable-sync', '--disable-features=msImplicitSignin,msEdgeSyncConsent', '--bwsi', '--guest', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'faces-'))}`, '--no-first-run', address], { stdio: 'ignore' });
let page;
for (let i = 0; i < 40 && !page; i++) { await sleep(250); try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(p => p.type === 'page' && p.url.startsWith(address)); } catch { /* not there yet */ } }
const socket = new WebSocket(page.webSocketDebuggerUrl); await new Promise(go => { socket.onopen = go; }); await sleep(1500);
const expression = `(async () => {
  const { ACTIONS, UNKNOWN, blockOf } = await import('/model.js'), { drawFace, toBase64 } = await import('/pictures.js');
  const all = [...Object.values(ACTIONS), UNKNOWN], sheet = document.createElement('canvas'), pen = sheet.getContext('2d', { willReadFrequently: true });
  sheet.width = 720; sheet.height = Math.ceil(all.length * 2 / 10) * 72;
  all.forEach((block, i) => {
    const action = block.id === 'sequence' ? { steps: [] } : block.make ? block.make() : { type: block.id };
    if (block.make && blockOf(action).id !== block.id) { if (block.id === 'volume') action.op = { SetPercent: 50 }; else throw Error(block.id); }
    [undefined, block.short || block.name].forEach((label, named) => { const at = i * 2 + named; pen.drawImage(drawFace({ action, label: label || '' }), at % 10 * 72, Math.floor(at / 10) * 72); });
  });
  const glyphs = document.createElement('canvas'), ink = glyphs.getContext('2d'); glyphs.width = 960; glyphs.height = 568;
  ink.fillRect(0, 0, 960, 568); Object.assign(ink, { fillStyle: '#fff', textAlign: 'center', textBaseline: 'alphabetic' });
  const font = size => { ink.font = '600 ' + size + 'px "Microsoft JhengHei UI","Noto Sans TC",sans-serif'; };
  [...'0123456789:%°/.-'].forEach((sign, i) => {
    // A wide sign is made smaller, so that it stays in its place.
    for (const [cell, top, size, base] of [[60, 0, 80, 77], [26, 96, 32, 127]]) { font(size); const wide = ink.measureText(sign).width, k = Math.min(1, (cell - 4) / wide); ink.save(); ink.translate(i * cell + cell / 2, base); ink.scale(k, k); ink.fillText(sign, 0, 0); ink.restore(); }
  });
  font(26);
  ['音量', '靜音', 'CPU 溫度', 'GPU 溫度', 'CPU 使用率', 'GPU 使用率', '記憶體', '亮度', 'CPU', 'GPU', ...[...'日一二三四五六'].map(day => '星期' + day), '下載 KB/s', '下載 MB/s', '上傳 KB/s', '上傳 MB/s', '碼表', '日期', '第幾頁', 'Claude', 'Codex', '執行中', '等您確認', '已完成', '閒置', '沒在執行', 'Claude 5 小時', 'Claude 本週', 'Codex 5 小時', 'Codex 本週', '個對話', '晴', '多雲', '陰', '霧', '毛毛雨', '下雨', '下雪', '雷雨', '天氣', '還沒選城市'].forEach((word, i) => ink.fillText(word, i % 4 * 210 + 105, 136 + Math.floor(i / 4) * 36 + 27));
  const bytes = async canvas => toBase64(new Uint8Array(await (await new Promise(done => canvas.toBlob(done, 'image/png'))).arrayBuffer()));
  return JSON.stringify({ 'default-faces.png': await bytes(sheet), 'dial-glyphs.png': await bytes(glyphs) });
})()`;
const answer = await new Promise(go => { socket.onmessage = event => go(JSON.parse(event.data)); socket.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } })); });
if (answer.result.exceptionDetails) console.error(answer.result.exceptionDetails.exception?.description);
else for (const [name, text] of Object.entries(JSON.parse(answer.result.result.value))) { const bytes = Buffer.from(text, 'base64'); writeFileSync(new URL(`../crates/hub-daemon/assets/${name}`, import.meta.url), bytes); console.log(`${name}: ${bytes.length} bytes`); }
socket.close(); child.kill();
