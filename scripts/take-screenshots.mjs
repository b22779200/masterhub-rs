// Takes the pictures of the front page (docs/images) from the real program with simulated modules, so
// that they can be made again whenever the console changes. The workflow "Screenshots" runs it on Windows.
//   node scripts/take-screenshots.mjs <hub-daemon> <chrome or msedge> [folder for the pictures]
// The engine gets a settings folder of its own that is thrown away; the values on the keys are the
// invented ones of virtual mode. Nothing here reads the settings or accounts of the computer.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [engine, browser, folder = 'docs/images'] = process.argv.slice(2), sleep = ms => new Promise(go => setTimeout(go, ms));
if (!engine || !browser) { console.error('usage: node scripts/take-screenshots.mjs <hub-daemon> <chrome or msedge> [folder]'); process.exit(2); }
const temporary = name => mkdtempSync(join(tmpdir(), `masterhub-${name}-`));
const until = async (what, good) => { for (let i = 0; i < 100; i++) { try { const got = await good(); if (got) return got; } catch { /* not there yet */ } await sleep(200); } throw Error(`${what} did not come`); };
mkdirSync(folder, { recursive: true });

async function take(language, port) {
  const address = `http://127.0.0.1:${port}`, programs = [];
  try {
    programs.push(spawn(engine, ['--serve', '--mode', 'virtual', '--port', String(port), '--config', join(temporary('settings'), 'profiles.json'), '--allow-multiple-instances'], { stdio: 'ignore' }));
    await until('the engine', async () => (await fetch(`${address}/api/language`)).ok);
    const chosen = await fetch(`${address}/api/language`, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ language }) });
    if (!chosen.ok) throw Error(await chosen.text());
    programs.push(spawn(browser, ['--headless=new', '--mute-audio', '--hide-scrollbars', '--disable-extensions', '--disable-sync', '--disable-features=msImplicitSignin,msEdgeSyncConsent', '--bwsi', '--guest', '--no-first-run', `--remote-debugging-port=${port + 1}`, `--user-data-dir=${temporary('browser')}`, address], { stdio: 'ignore' }));
    const target = await until('the browser', async () => (await (await fetch(`http://127.0.0.1:${port + 1}/json`)).json()).find(p => p.type === 'page' && p.url.startsWith(address)));
    const socket = new WebSocket(target.webSocketDebuggerUrl), waiting = new Map(); let asked = 0;
    await new Promise((go, fail) => { socket.onopen = go; socket.onerror = () => fail(Error('no connection to the browser')); });
    socket.onmessage = event => { const said = JSON.parse(event.data); waiting.get(said.id)?.(said); waiting.delete(said.id); };
    const call = async (method, params = {}) => { const id = ++asked, said = await new Promise(go => { waiting.set(id, go); socket.send(JSON.stringify({ id, method, params })); }); if (said.error) throw Error(`${method}: ${said.error.message}`); return said.result; };
    const run = async expression => { const { result, exceptionDetails } = await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }); if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text); return result.value; };
    const press = async (...buttons) => {
      for (const button of buttons) {
        // A control is chosen in the picture of the device, everything else with its button.
        const control = button.startsWith('select:') && button.slice(7);
        const found = await run(control ? `(() => { const c = document.querySelector('.hit[data-c="${control}"]'); c?.dispatchEvent(new MouseEvent('click', { bubbles: true })); return c ? '' : 'nothing'; })()` : `(() => { const b = [...document.querySelectorAll('[data-do^=${JSON.stringify(button)}]')].find(b => !b.disabled && b.getClientRects().length); b?.dispatchEvent(new MouseEvent('click', { bubbles: true })); return b ? '' : [...new Set([...document.querySelectorAll('[data-do]')].map(b => b.dataset.do))].join(' '); })()`);
        if (found) throw Error(`no button "${button}" among: ${found}`);
        await sleep(350);
      }
    };
    const picture = async name => {
      // The message at the bottom goes away by itself; nothing should have the keyboard mark either.
      await run('document.activeElement?.blur()'); await sleep(4500);
      const { data } = await call('Page.captureScreenshot', { format: 'webp', quality: 92 }), file = join(folder, `${name}.${language}.webp`), bytes = Buffer.from(data, 'base64');
      writeFileSync(file, bytes); console.log(`${file}: ${bytes.length} bytes`);
    };

    await call('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 1.5, mobile: false });
    await until('the picture of the device', () => run(`!!document.querySelector('#deckbox svg') && document.querySelector('#signal').classList.contains('ok')`));
    await run('document.fonts.ready.then(() => true)');

    // The first page asks what the keys are for; this console starts empty.
    await press('start:4', 'begin');
    // A console as somebody would set it up: volume, brightness and the views of the dial on the knobs, AI on the keys.
    await press('select:M003K:0', 'whole:volume', 'select:M003K:1', 'whole:light', 'select:M003K:2', 'whole:dial', 'select:M032LE:0', 'whole:volume', 'select:M032LE:1', 'whole:light');
    await press('view:home', 'view:sets', 'panel:1', 'trialover', 'select:M131E:0', 'kind:face3', 'dial:claude_usage', 'fold:turns', 'dialadd', 'dialadd', 'dialadd');
    // Each added view is shown after it was saved, so the first one is asked for when all of them are there.
    await sleep(3000); await press('dialpick:0');
    await until('the first view of the dial', async () => (await (await fetch(`${address}/api/activity`)).json()).dial_page === 0);
    await picture('dial-views');
    await press('view:base-light', 'led:ff5a00', 'view:looks', 'view:home');
    await picture('overview');
    // The window of its own asks this at the first X; a browser has no such X.
    await run(`document.querySelector('#close-dialog').showModal()`);
    await picture('closing');
    await run(`document.querySelector('#close-dialog').close()`);
    await press('view:extras', 'view:ai');
    await picture('ai-limits');
    await press('view:extras', 'view:arrange');
    await picture('board-builder');
    await press('view:extras', 'view:home', 'view:sets', 'set:0', 'trialover', 'view:looks', 'view:icons', 'keyart:tide');
    // The page draws a style once and hands it to the engine.
    await until('the pictures of the style', async () => (await (await fetch(`${address}/api/skins/tide`)).json()).stamp);
    await picture('icon-styles');
    await press('mode:try');
    await run(`(async () => { for (const id of ['M4315:0', 'M4315:3', 'M4315:4', 'M4315:3']) { const key = document.querySelector('.hit[data-c="' + id + '"]'), at = key.getBoundingClientRect(), where = { bubbles: true, pointerId: 1, isPrimary: true, button: 0, clientX: at.x + at.width / 2, clientY: at.y + at.height / 2 }; key.dispatchEvent(new PointerEvent('pointerdown', where)); key.dispatchEvent(new PointerEvent('pointerup', where)); await new Promise(go => setTimeout(go, 500)); } })()`);
    await picture('try-mode');
    await press('mode:edit', 'view:looks', 'view:home', 'view:extras', 'view:wall');
    // A picture of our own for the wall: hills in front of an evening sky.
    await run(`(async () => {
      const canvas = Object.assign(document.createElement('canvas'), { width: 1600, height: 960 }), pen = canvas.getContext('2d'), sky = pen.createLinearGradient(0, 0, 0, 960);
      [[0, '#1b1f5e'], [.45, '#a33f7c'], [.7, '#ff8a4c'], [1, '#ffd27a']].forEach(([at, colour]) => sky.addColorStop(at, colour)); pen.fillStyle = sky; pen.fillRect(0, 0, 1600, 960);
      pen.fillStyle = '#fff1c4'; pen.beginPath(); pen.arc(1080, 560, 120, 0, 7); pen.fill();
      [['#5b2a63', 640, 90, 260], ['#34204f', 740, 70, 190], ['#170f2e', 840, 50, 130]].forEach(([colour, base, high, wide]) => { pen.fillStyle = colour; pen.beginPath(); pen.moveTo(0, 960); for (let x = 0; x <= 1600; x += 10) pen.lineTo(x, base + Math.sin(x / wide) * high + Math.sin(x / wide * 2.7) * high / 3); pen.lineTo(1600, 960); pen.fill(); });
      const files = new DataTransfer(); files.items.add(new File([await new Promise(done => canvas.toBlob(done, 'image/png'))], 'evening.png', { type: 'image/png' }));
      const input = document.querySelector('#wall-file'); input.files = files.files; input.dispatchEvent(new Event('change'));
    })()`);
    await until('the picture for the wall', () => run(`!!document.querySelector('[data-do="wallput"]')`));
    await press('wallput'); await sleep(2500);
    await picture('video-wall');
    socket.close();
  } finally { for (const program of programs) program.kill(); }
}

await Promise.all(['zh-Hant', 'en'].map(async (language, i) => {
  try { await take(language, 17950 + i * 10); } catch (error) { console.error(`${language}: ${error.message}`); process.exitCode = 1; }
}));
