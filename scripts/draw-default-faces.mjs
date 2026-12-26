// Draws the pictures that the engine uses by itself, in crates/hub-daemon/assets: default-faces.png for
// keys when no page was ever opened, and dial-glyphs.png, the digits and words that gauges.rs puts
// together; and the same for each other language. Needed again only when an action, an icon, a colour
// or a word changes.
//   node scripts/draw-default-faces.mjs <address of a running virtual engine> <chrome or msedge>
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [address, browser] = process.argv.slice(2), port = 9377, sleep = ms => new Promise(go => setTimeout(go, ms));
const languages = ['', 'en', 'zh-Hans', 'ja', 'de'];
const child = spawn(browser, ['--headless=new', '--mute-audio', '--disable-extensions', '--disable-sync', '--disable-features=msImplicitSignin,msEdgeSyncConsent', '--bwsi', '--guest', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'faces-'))}`, '--no-first-run', address], { stdio: 'ignore' });
let page;
for (let i = 0; i < 40 && !page; i++) { await sleep(250); try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(p => p.type === 'page' && p.url.startsWith(address)); } catch { /* not there yet */ } }
const socket = new WebSocket(page.webSocketDebuggerUrl); await new Promise(go => { socket.onopen = go; }); await sleep(500);
const expression = `(async () => {
  const { ACTIONS, UNKNOWN, blockOf } = await import('/model.js'), { drawFace, toBase64 } = await import('/pictures.js'), { T, FONT } = await import('/lang.js');
  const all = [...Object.values(ACTIONS), UNKNOWN], sheet = document.createElement('canvas'), pen = sheet.getContext('2d', { willReadFrequently: true });
  sheet.width = 720; sheet.height = Math.ceil(all.length * 2 / 10) * 72;
  for (const [i, block] of all.entries()) {
    const action = block.id === 'sequence' ? { steps: [] } : block.make ? block.make() : { type: block.id };
    if (block.make && blockOf(action).id !== block.id) { if (block.id === 'volume') action.op = { SetPercent: 50 }; else throw Error(block.id); }
    for (const [named, label] of ['', block.short || block.name].entries()) { const at = i * 2 + named; pen.drawImage(await drawFace({ action, label }), at % 10 * 72, Math.floor(at / 10) * 72); }
  }
  const tongue = document.documentElement.lang, glyphs = document.createElement('canvas'), ink = glyphs.getContext('2d'); glyphs.width = 960; glyphs.height = 604;
  ink.fillRect(0, 0, 960, 604); Object.assign(ink, { fillStyle: '#fff', textAlign: 'center', textBaseline: 'alphabetic' });
  // The digits are the same in every language, because their places are.
  const usual = '"Microsoft JhengHei UI","Noto Sans TC",sans-serif', font = (size, family) => { ink.font = '600 ' + size + 'px ' + family; };
  [...'0123456789:%°/.-DHM'].forEach((sign, i) => {
    // A wide sign is made smaller, so that it stays in its place. The letters are only ever small, and stay as high as the digits.
    for (const [cell, top, size, base] of [[60, 0, 80, 77], [26, 96, 32, 127]].slice(i < 16 ? 0 : 1)) { font(size, usual); const wide = ink.measureText(sign).width, k = Math.min(1, (cell - 4) / wide); ink.save(); ink.translate(i * cell + cell / 2, base); ink.scale(k, i < 16 ? k : 1); ink.fillText(sign, 0, 0); ink.restore(); }
  });
  font(26, tongue === 'zh-Hant' ? usual : FONT);
  const LEFT = { 'zh-Hant': '剩餘', 'zh-Hans': '剩余', en: 'left', ja: '残り', de: 'übrig' };
  ['音量', '靜音', 'CPU 溫度', 'GPU 溫度', 'CPU 使用率', 'GPU 使用率', '記憶體', '亮度', 'CPU', 'GPU', ...[...'日一二三四五六'].map(day => '星期' + day), '下載 KB/s', '下載 MB/s', '上傳 KB/s', '上傳 MB/s', '反重力', '重置', '第幾頁', 'Claude', 'Codex', '執行中', '等您確認', '已完成', '閒置', '沒在執行', '5 小時剩餘', '本週剩餘', '5 小時', '本週', '個對話', '晴', '多雲', '陰', '霧', '毛毛雨', '下雨', '下雪', '雷雨', '天氣', '還沒選城市', '硬碟剩餘 GB', '剩餘', '後重置'].forEach((word, i) => {
    const said = word === '個對話' ? T('{0} 個對話', 2).replace('2', '').trim() : word === '剩餘' ? LEFT[tongue] : T(word), k = Math.min(1, 204 / ink.measureText(said).width);
    if (said === word && !/^(zh|ja)/.test(tongue) && /[\\u3400-\\u9fff]/.test(word)) throw Error('not translated: ' + word);
    ink.save(); ink.translate(i % 4 * 210 + 105, 136 + Math.floor(i / 4) * 36 + 27); ink.scale(k, k); ink.fillText(said, 0, 0); ink.restore();
  });
  const bytes = async canvas => toBase64(new Uint8Array(await (await new Promise(done => canvas.toBlob(done, 'image/png'))).arrayBuffer()));
  return JSON.stringify({ 'default-faces.png': await bytes(sheet), 'dial-glyphs.png': await bytes(glyphs) });
})()`;
let asked = 0;
const call = (method, params) => new Promise(go => { const id = ++asked; socket.onmessage = event => { const said = JSON.parse(event.data); if (said.id === id) go(said); }; socket.send(JSON.stringify({ id, method, params })); });
for (const language of languages) {
  await call('Page.navigate', { url: `${address}/?lang=${language || 'zh-Hant'}` }); await sleep(1500);
  const answer = await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (answer.result.exceptionDetails) { console.error(language, answer.result.exceptionDetails.exception?.description); process.exitCode = 1; continue; }
  for (const [name, text] of Object.entries(JSON.parse(answer.result.result.value))) {
    const bytes = Buffer.from(text, 'base64'), file = language ? name.replace('.png', `.${language}.png`) : name;
    writeFileSync(new URL(`../crates/hub-daemon/assets/${file}`, import.meta.url), bytes); console.log(`${file}: ${bytes.length} bytes`);
  }
}
socket.close(); child.kill();
