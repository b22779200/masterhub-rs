// Draws crates/hub-daemon/assets/default-faces.png, the pictures that the engine uses when no page
// was ever opened. Needed again only when an action, an icon or a colour changes.
//   node scripts/draw-default-faces.mjs <address of a running virtual engine> <chrome or msedge>
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [address, browser] = process.argv.slice(2), port = 9377, sleep = ms => new Promise(go => setTimeout(go, ms));
const child = spawn(browser, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'faces-'))}`, '--no-first-run', address], { stdio: 'ignore' });
let page;
for (let i = 0; i < 40 && !page; i++) { await sleep(250); try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(p => p.type === 'page' && p.url.startsWith(address)); } catch { /* not there yet */ } }
const socket = new WebSocket(page.webSocketDebuggerUrl); await new Promise(go => { socket.onopen = go; }); await sleep(1500);
const expression = `(async () => {
  const { ACTIONS, OTHER, UNKNOWN, blockOf } = await import('/model.js'), { drawFace, toBase64 } = await import('/pictures.js');
  const all = [...Object.values(ACTIONS), ...Object.values(OTHER), UNKNOWN], sheet = document.createElement('canvas'), pen = sheet.getContext('2d', { willReadFrequently: true });
  sheet.width = 720; sheet.height = Math.ceil(all.length * 2 / 10) * 72;
  all.forEach((block, i) => {
    const action = block.id === 'sequence' ? { steps: [] } : block.make ? block.make() : { type: block.id };
    if (block.make && blockOf(action).id !== block.id) { if (block.id === 'volume') action.op = { SetPercent: 50 }; else throw Error(block.id); }
    [undefined, block.short || block.name].forEach((label, named) => { const at = i * 2 + named; pen.drawImage(drawFace({ action, label: label || '' }), at % 10 * 72, Math.floor(at / 10) * 72); });
  });
  const blob = await new Promise(done => sheet.toBlob(done, 'image/png')); return toBase64(new Uint8Array(await blob.arrayBuffer()));
})()`;
const answer = await new Promise(go => { socket.onmessage = event => go(JSON.parse(event.data)); socket.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } })); });
if (answer.result.exceptionDetails) console.error(answer.result.exceptionDetails.exception?.description);
else { const file = new URL('../crates/hub-daemon/assets/default-faces.png', import.meta.url), bytes = Buffer.from(answer.result.result.value, 'base64'); writeFileSync(file, bytes); console.log(`${bytes.length} bytes`); }
socket.close(); child.kill();
