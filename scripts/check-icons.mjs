// node scripts/check-icons.mjs <Chromium executable> [PNG directory]
// Runs against local modules only. No server, device or running app required.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { once } from 'node:events';
import assert from 'node:assert/strict';
import { ICONS } from '../app/icons.js';
import { KEY_STYLES, keyArt } from '../app/key-art.js';

const names = `moon arrow-left-right repeat chevron-right chevron-left chevrons-left mic mic-off volume-2
volume-x volume-1 play pause skip-forward skip-back headphones globe app-window keyboard copy
clipboard-paste rotate-cw undo-2 camera search video radio circle-dot message-square layers
settings cable check x plus calendar mail timer sun download shield hand pen-line trash-2 zap
list-ordered arrow-left arrow-right image refresh-cw move-horizontal layout-grid monitor
history align-left bell book-open bookmark bot bug calculator captions circle-play cloud-sun
code coffee command eraser fast-forward file-search file-text film flag folder gamepad-2 hash
heart house lightbulb lock log-in log-out map-pin maximize minimize music phone pointer power
presentation printer redo-2 rewind save scissors shopping-cart skull smile sparkles
square-terminal square star step-forward thumbs-up tv upload users wifi grip-vertical mouse
puzzle media-stop volume-set output-switch speaker-headphones source-mute headphones-off
push-to-talk stream-start stream-stop record-start record-stop replay-save scene-switch
brightness-set brightness-up brightness-down type-text macro-record macro-play pomodoro
alternate device-screens-off dial-next dial-prev dial-views page-next page-prev page-first
key-set board-builder usb-port light-ring video-wall temperature processor memory disk
ai-limits limit-reset accounts-compare language icon-style`.split(/\s+/);
assert.equal(names.length,153);
assert.deepEqual(Object.keys(ICONS).sort(), [...names].sort());
assert.equal(KEY_STYLES.length,10);
assert.equal(new Set(KEY_STYLES.map(s => s.id)).size,10);
for (const svg of Object.values(ICONS)) assert.match(svg,/^(?:<path d="[MmZzLlHhVvCcSsQqTtAa0-9 .,\-]+"\/>)+$/);
const [browser, out] = process.argv.slice(2);
assert(browser, 'Pass a Chromium executable path');
if (out) mkdirSync(out,{recursive:true});

function sample(style, icon) {
  if (style === 'ui' || style === 'plain') {
    const plain = style === 'plain';
    const body = plain ? ICONS[icon].replace(/<path d="([^"]*[zZ])"/g,'<path fill="url(#paint)" d="$1"') : ICONS[icon];
    return [24, '<linearGradient id="paint" x2="0" y2="1"><stop stop-color="#92faff"/><stop offset="1" stop-color="#3673cf"/></linearGradient>',
      `<g fill="none" stroke="#e3faff" stroke-width="${plain?2:1.9}" stroke-linecap="round" stroke-linejoin="round">${body}</g>`];
  }
  const art = keyArt({style,icon,place:'none',color:'cyan',uid:'sheet-',fallback:{toString(){
    throw Error('Missing '+style+'/'+icon);
  }}});
  // Remove the face clip and placement so overshoot is visible in the padded raster.
  const match = art.icon.match(/^<g clip-path="[^"]+"><g transform="[^"]+">(.+)<\/g><\/g>$/);
  assert(match, icon);
  assert.doesNotMatch(match[1],/NaN|undefined|@|<script|href=|\bid=|<text/);
  return [36,art.defs,match[1]];
}

async function sheet(style, entries, save) {
  const canvas = document.createElement('canvas');
  canvas.width = 9*184;
  canvas.height = 17*98+44;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#182130';
  ctx.fillRect(0,0,canvas.width,44);
  ctx.fillStyle = '#d5eafa';
  ctx.font = 'bold 16px monospace';
  ctx.fillText(style+'   /   153     •     60 px     16 px     20 px',12,28);
  const raster = document.createElement('canvas');
  raster.width = raster.height = 128;
  const pen = raster.getContext('2d',{willReadFrequently:true});
  const seen = new Map(), errors = [];
  for (const [index,[name,[side,defs,body]]] of entries.entries()) {
    const x = index%9*184, y = 44+Math.floor(index/9)*98;
    ctx.fillStyle = style==='compass'?'#b9f4f8':'#121722';
    ctx.fillRect(x,y,183,97);
    ctx.fillStyle = style==='compass'?'#133345':'#a9bccd';
    ctx.font = '13px monospace';
    ctx.fillText(name,x+9,y+87);
    const image = new Image();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128"><defs>${defs}</defs><g transform="translate(10 10) scale(${108/side})">${body}</g></svg>`;
    image.src = 'data:image/svg+xml;charset=utf-8,'+encodeURIComponent(svg);
    await image.decode();
    pen.clearRect(0,0,128,128);
    pen.drawImage(image,0,0);
    const mask = pen.getImageData(0,0,128,128).data;
    let ink = 0, spill = 0;
    for (let k=3;k<mask.length;k+=4) if (mask[k]>8) {
      const a=(k>>2)%128,b=k>>9;
      if (a<10 || a>=118 || b<10 || b>=118) spill++;
      ink++;
    }
    if (!ink || spill) errors.push(name+' ink='+ink+' spill='+spill);
    const key = raster.toDataURL();
    if (seen.has(key)) errors.push(name+' equals '+seen.get(key));
    seen.set(key,name);
    for (const [left,size] of [[10,60],[91,16],[137,20]]) {
      const top = y+37-size/2;
      ctx.drawImage(image,10,10,108,108,x+left,top,size,size);
      if (size<=20) {
        const bytes = ctx.getImageData(x+left,top,size,size).data;
        const signature = String.fromCharCode(...bytes);
        if (seen.has(signature)) errors.push(name+' equals '+seen.get(signature)+' at '+size);
        seen.set(signature,name);
      }
    }
  }
  return {errors,png:save?canvas.toDataURL().split(',')[1]:null};
}

const profile = mkdtempSync(join(tmpdir(),'check-icons-'));
const proc = spawn(browser,['--headless=new','--no-first-run','--disable-sync','--disable-extensions',
  '--disable-background-networking','--remote-debugging-port=0','--user-data-dir='+profile,'about:blank'],
  {windowsHide:true,stdio:['ignore','ignore','pipe']});
try {
  const port = await new Promise((resolve,reject)=>{
    proc.on('error',reject);
    proc.on('exit',()=>reject(Error('Browser stopped')));
    proc.stderr.on('data',buf=>{
      const match = String(buf).match(/DevTools listening on ws:\/\/127.0.0.1:(\d+)/);
      if (match) resolve(match[1]);
    });
  });
  const tabs = await (await fetch('http://127.0.0.1:'+port+'/json')).json();
  const ws = new WebSocket(tabs.find(t=>t.type==='page').webSocketDebuggerUrl);
  await once(ws,'open');
  let id = 0;
  for (const style of ['ui','plain',...KEY_STYLES.map(s=>s.id)]) {
    const entries = names.map(name=>[name,sample(style,name)]);
    const expression = `(${sheet})(${JSON.stringify(style)},${JSON.stringify(entries)},${!!out})`;
    ws.send(JSON.stringify({id:++id,method:'Runtime.evaluate',params:{expression,awaitPromise:true,returnByValue:true}}));
    let reply;
    do { reply = JSON.parse((await once(ws,'message'))[0].data); } while (reply.id!==id);
    if (reply.error || reply.result.exceptionDetails) throw Error(JSON.stringify(reply));
    const {errors,png} = reply.result.result.value;
    if (png) writeFileSync(join(out,style+'.png'),Buffer.from(png,'base64'));
    if (errors.length) process.exitCode = 1;
    console.log(style,errors.length?errors:'153 OK');
  }
  ws.send(JSON.stringify({id:++id,method:'Browser.close'}));
  await Promise.race([once(ws,'close'),new Promise(resolve=>setTimeout(resolve,1500))]);
} finally {
  if (proc.exitCode===null) {
    const exited = once(proc,'exit');
    proc.kill();
    await exited;
  }
  rmSync(profile,{recursive:true,force:true,maxRetries:5});
}
