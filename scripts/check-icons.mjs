// node scripts/check-icons.mjs <Chromium executable> [PNG directory]
// Runs against local modules only. No server, device or running app required.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { once } from 'node:events';
import assert from 'node:assert/strict';
import { ICONS } from '../app/icons.js';
import { KEY_STYLES, keyArt } from '../app/key-art.js';
import { DIAL_SKINS, dialArt, valueBack, AI_MARKS, aiMark } from '../app/dial-art.js';
import { MOTION, keyMotion, dialMotion, sceneBack, sceneLevel, sceneMove, sceneText } from '../app/motion-art.js';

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
assert.equal(KEY_STYLES.length,30);
assert.equal(new Set(KEY_STYLES.map(s => s.id)).size,30);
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
  const ctx = canvas.getContext('2d',{willReadFrequently:true});
  ctx.fillStyle = '#182130';
  ctx.fillRect(0,0,canvas.width,44);
  ctx.fillStyle = '#d5eafa';
  ctx.font = 'bold 16px monospace';
  ctx.fillText(style+'   /   153     •     60 px     16 px     20 px',12,28);
  const raster = document.createElement('canvas');
  raster.width = raster.height = 128;
  const pen = raster.getContext('2d',{willReadFrequently:true});
  const seen = new Map(), errors = [];
  // Pack a style into a single SVG. Prefix ids per cell, retaining the
  // ten-pixel gutter around each glyph for the spill test.
  const cells=entries.map(([, [side,defs,body]],i)=>{
    const local=('<defs>'+defs+'</defs>'+body).replace(/(id="|url\(#)([^")]+)/g,'$1cell'+i+'-$2');
    return `<g transform="translate(${128*(i%9)+10} ${128*Math.floor(i/9)+10}) scale(${108/side})">${local}</g>`;
  });
  const image=new Image();
  image.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="1152" height="2176">'+cells.join('')+'</svg>');
  await image.decode();
  const atlas=document.createElement('canvas');
  atlas.width=1152;atlas.height=2176;
  atlas.getContext('2d',{willReadFrequently:true}).drawImage(image,0,0);
  for (const [index,[name]] of entries.entries()) {
    const x = index%9*184, y = 44+Math.floor(index/9)*98;
    ctx.fillStyle = style==='compass'?'#b9f4f8':'#121722';
    ctx.fillRect(x,y,183,97);
    ctx.fillStyle = style==='compass'?'#133345':'#a9bccd';
    ctx.font = '13px monospace';
    ctx.fillText(name,x+9,y+87);
    const sx=index%9*128,sy=Math.floor(index/9)*128;
    pen.clearRect(0,0,128,128);
    pen.drawImage(atlas,sx,sy,128,128,0,0,128,128);
    const mask = pen.getImageData(0,0,128,128).data;
    let ink = 0, spill = 0;
    for (let k=3;k<mask.length;k+=4) if (mask[k]>8) {
      const a=(k>>2)%128,b=k>>9;
      if (a<10 || a>=118 || b<10 || b>=118) spill++;
      ink++;
    }
    if (!ink || spill) errors.push(name+' ink='+ink+' spill='+spill);
    // Bucket by ink count and compare every channel on a collision.
    const matches=seen.get(ink)??[];
    const words=new Uint32Array(mask.buffer);
    for(const prior of matches)if(words.every((v,i)=>prior.words[i]===v))
      errors.push(name+' equals '+prior.name);
    matches.push({name,words});
    seen.set(ink,matches);
    for (const [left,size] of [[10,60],[91,16],[137,20]]) {
      const top = y+37-size/2;
      ctx.drawImage(atlas,sx+10,sy+10,108,108,x+left,top,size,size);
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

function screens() {
  assert.deepEqual(Object.keys(DIAL_SKINS).sort(), KEY_STYLES.map(s=>s.id).sort());
  assert.deepEqual(Object.keys(AI_MARKS).sort(), ['antigravity','claude','codex']);
  const samples = [];
  for (const style of ['plain', ...Object.keys(DIAL_SKINS)]) {
    const {ink,soft} = DIAL_SKINS[style] ?? {ink:'#f4f1ec',soft:'#b4b0bd'};
    for (const kind of ['gauge','open','key']) {
      const size = kind==='key'?72:240, uid = 'screen-'+samples.length;
      const base = style==='plain'?{defs:'',back:'<rect width="100%" height="100%" fill="#111015"/>'}
        : size===72?valueBack({style,uid}):dialArt({style,kind,uid});
      for (const service of ['', ...Object.keys(AI_MARKS)]) {
        const mark = service?aiMark({service,style,size,uid}):null;
        const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><defs>${base.defs}</defs>${base.back}</svg>`;
        assert.doesNotMatch(svg,/<(?:text|filter|image|foreignObject|script|use|animate)|href=|NaN|undefined/i);
        for (const [,id] of svg.matchAll(/\bid="([^"]+)"/g)) assert.ok(id.startsWith(uid));
        samples.push({name:[style,kind,service].join('/'),size,ink,soft,svg,mark});
      }
      if(MOTION[style] && size===240) {
        for(let frame=1;frame<MOTION[style].dialFrames;frame++) {
          const part=dialMotion({style,kind,frame,uid});
          const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240"><defs>${part.defs}</defs>${part.back}</svg>`;
          for(const service of Object.keys(AI_MARKS)) {
            const mark=aiMark({service,style,size,uid});
            samples.push({name:[style,kind,service,frame].join('/'),size,ink,soft,svg,mark});
          }
        }
      }
    }
  }
  return samples;
}

// Check complete composites so masks, gradients and moving objects are
// included when measuring the contrast under each text run.
function frames(style) {
  const {keyFrames,dialFrames}=MOTION[style], {ink,soft}=DIAL_SKINS[style];
  const samples=[], uid='loop-'+style;
  function add(name,frame,part,cycle=false,size=240) {
    const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><defs>${part.defs}</defs>${part.back}</svg>`;
    samples.push({name:style+'/'+name+'/'+frame,cycle:cycle?name:null,size,ink,soft,svg});
  }
  for(let frame=0;frame<keyFrames;frame++) {
    const opts={style,icon:'play',color:'cyan',place:'bottom',frame,uid};
    const k=keyArt(opts), m=keyMotion(opts);
    add('button',frame,{defs:k.defs+m.defs,back:k.back+m.under+'<g transform="'+m.transform+'">'+k.icon+'</g>'+m.over},true,72);
  }
  for(let frame=0;frame<dialFrames;frame++){
    const opts={style,frame,uid,kind:'volume',value:45};
    add('open',frame,dialMotion({...opts,kind:'open'}),true);
    add('sky',frame,sceneBack(opts),true);
    // The five additional kinds share a drifting backdrop.
    add('sky-reading',frame,sceneBack({...opts,kind:'quota'}),true);
  }
  return samples;
}

const kinds=['volume','brightness','temperature','usage','quota','reset'];
const gestures=['right','left','press','long','double','hold_right','hold_left'];
function layers(style) {
  const opts={style,uid:'test-'+style};
  const moves=gestures.flatMap(move=>Array.from({length:8},(_,frame)=>({
    name:move+'/'+frame,part:sceneMove({...opts,move,frame})
  })));
  const readings=kinds.flatMap(kind=>Array.from({length:kind==='volume'?22:21},(_,i)=>{
    const o={...opts,kind,value:i%21*5,muted:i===21};
    return {name:kind+'/'+i,part:sceneLevel(o),runs:sceneText(o),
      marks:['quota','reset'].includes(kind)?Object.keys(AI_MARKS).map(service=>aiMark({style,service,size:240})):[]};
  }));
  return {style,moves,readings};
}

// Prove all 24 background phases at once: the reading must be opaque over
// every text pixel, and each independent gesture must be transparent there.
// Check the actual composited portrait variants, including their alpha.
async function checkLayers({style,moves,readings},portraits){
  const c=document.createElement('canvas');
  c.width=c.height=240;
  const ctx=c.getContext('2d',{willReadFrequently:true});
  const load=async src=>{const img=new Image();img.src=src;await img.decode();return img};
  const raster=({defs,back})=>load('data:image/svg+xml;charset=utf-8,'+encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240"><defs>'+defs+'</defs>'+back+'</svg>'));
  const decoded={};
  for(const [src,data] of Object.entries(portraits))if(src.endsWith('-240.webp'))
    decoded[src]=await load('data:image/webp;base64,'+data);
  const pixels=()=>ctx.getImageData(0,0,240,240).data;
  const obstruction=new Uint8Array(240*240);
  const frames=await Promise.all(moves.map(m=>raster(m.part)));
  for(const [i,img] of frames.entries()){
    ctx.clearRect(0,0,240,240);ctx.drawImage(img,0,0);
    const data=pixels();
    for(let j=0;j<obstruction.length;j++)if(data[j*4+3])obstruction[j]=i+1;
  }
  const linear=Array.from({length:256},(_,i)=>i<=10?i/3294.6:((i/255+.055)/1.055)**2.4);
  const lum=(r,g,b)=>.2126*linear[r]+.7152*linear[g]+.0722*linear[b];
  const minima=[Infinity,Infinity];
  const images=await Promise.all(readings.map(r=>raster(r.part)));
  for(const [i,{name,runs,marks}] of readings.entries()){
    for(const mark of [null,...marks]){
      ctx.clearRect(0,0,240,240);ctx.drawImage(images[i],0,0);
      if(mark){
        ctx.globalAlpha=mark.opacity;ctx.drawImage(decoded[mark.src],0,0);ctx.globalAlpha=1;
      }
      const d=pixels();
      for(const [role,run] of Object.entries(runs)){
        const j=Number(role==='label'), fg=lum(...run.fill.slice(1).match(/../g).map(s=>parseInt(s,16)));
        const left=run.anchor==='start'?run.x:run.x-run.maxWidth/2;
        const fail=msg=>{throw Error(style+'/'+name+'/'+role+' '+msg)};
        for(const sample of j?['音量','使用率','重置倒數']:['100%','5D14H','23H59M']){
          ctx.font='bold '+run.size+'px "Segoe UI","Microsoft JhengHei"';
          const width=ctx.measureText(sample).width;
          const fitted=Math.min(run.size,run.size*run.maxWidth/width);
          ctx.font='bold '+fitted+'px "Segoe UI","Microsoft JhengHei"';
          if(fitted<(j?10:18)||ctx.measureText(sample).width>run.maxWidth+.1)fail('fit '+sample);
        }
        for(let y=Math.floor(run.y-run.size*.8);y<run.y+run.size*.1;y++)
          for(let x=Math.floor(left);x<left+run.maxWidth;x++){
            const pos=y*240+x,k=pos*4;
            if((x-120)**2+(y-120)**2>=118**2)fail('outside circle '+x+','+y);
            if(d[k+3]!==255)fail('background exposed '+x+','+y);
            if(obstruction[pos])fail('overlap '+moves[obstruction[pos]-1].name+' '+x+','+y);
            const bg=lum(d[k],d[k+1],d[k+2]);
            const ratio=(Math.max(fg,bg)+.05)/(Math.min(fg,bg)+.05);
            if(ratio<(j?4.5:7))fail('contrast '+ratio+' at '+x+','+y);
            minima[j]=Math.min(minima[j],ratio);
          }
      }
    }
  }
  return readings.length*moves.length+' combinations, ink/soft '+minima.map(x=>x.toFixed(2)).join('/');
}

// Test rasterized output including compositing, gradients and antialiasing.
async function contrast(samples,portraits={}) {
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d',{willReadFrequently:true});
  const decoded={};
  for(const [src,data] of Object.entries(portraits)){
    const img=new Image();
    img.src='data:image/webp;base64,'+data;
    await img.decode();
    const side=src.endsWith('-144.webp')?144:240;
    if(img.width!==side||img.height!==side)throw Error(src+' dimensions');
    canvas.width=canvas.height=side;
    ctx.drawImage(img,0,0);
    const bytes=ctx.getImageData(0,0,side,side).data;
    const alpha=bytes.filter((_,i)=>i%4===3);
    if(!alpha.includes(0)||!alpha.some(v=>v>=250))throw Error(src+' transparency');
    decoded[src]=img;
  }
  const linear = Array.from({length:256},(_,i)=>i<=10?i/3294.6:((i/255+.055)/1.055)**2.4);
  const luminance = (r,g,b)=>.2126*linear[r]+.7152*linear[g]+.0722*linear[b];
  const color = hex=>luminance(...hex.slice(1).match(/../g).map(s=>parseInt(s,16)));
  const ratio = (a,b)=>(Math.max(a,b)+.05)/(Math.min(a,b)+.05);
  let main=Infinity, secondary=Infinity;
  const loops=new Map();
  for (const {name,size,ink,soft,svg,cycle,mark} of samples) {
    canvas.width=canvas.height=size;
    const image = new Image();
    image.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(svg);
    await image.decode();
    ctx.drawImage(image,0,0);
    if(mark){
      ctx.globalAlpha=mark.opacity;
      ctx.drawImage(decoded[mark.src],0,0,size,size);
      ctx.globalAlpha=1;
    }
    const bytes=ctx.getImageData(0,0,size,size).data, a=color(ink), b=color(soft);
    if(cycle) {
      if(!loops.has(cycle))loops.set(cycle,[]);
      loops.get(cycle).push(bytes);
      if(cycle==='button'||cycle.startsWith('sky'))continue;
    }
    const dx=size===72?4:26, dy=size===72?4:28;
    for(let y=dy;y<size-dy;y++) for(let x=dx;x<size-dx;x++) {
      if(size===240 && (x+.5-120)**2+(y+.5-120)**2>=118**2) continue;
      const k=(y*size+x)*4, bg=luminance(bytes[k],bytes[k+1],bytes[k+2]);
      const m=ratio(a,bg), s=ratio(b,bg);
      if(!bytes[k+3] || m<7 || s<4.5) throw Error(`${name} (${x},${y}) ink=${m} soft=${s}`);
      main=Math.min(main,m);
      secondary=Math.min(secondary,s);
    }
  }
  // Sum absolute RGB differences, including the last-to-first transition.
  // A 25% seam margin allows for antialiasing and subpixel rounding.
  let worst=0, area=0;
  for(const [name,frames] of loops) {
    const diff=frames.map((p,i)=>{
      const q=frames[(i+1)%frames.length];
      let sum=0,changed=0;
      for(let k=0;k<p.length;k+=4){
        const delta=Math.abs(p[k]-q[k])+Math.abs(p[k+1]-q[k+1])+Math.abs(p[k+2]-q[k+2]);
        sum+=delta;
        if(delta>15)changed++;
      }
      if(name==='button')area=Math.max(area,changed*4/p.length);
      return sum;
    });
    const seam=diff.pop(),max=Math.max(...diff);
    if(!max||seam>max*1.25)throw Error(name+' seam '+seam+' vs '+max);
    worst=Math.max(worst,seam/max);
  }
  if(area>.12)throw Error('key changes more than 12% of its area');
  return `${samples.length} screens, minimum ink ${main.toFixed(2)}, soft ${secondary.toFixed(2)}`
    +(loops.size?`, seam ${worst.toFixed(2)}, key ${(100*area).toFixed(1)}%`:'');
}

const started=performance.now();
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
  async function evaluate(expression) {
    ws.send(JSON.stringify({id:++id,method:'Runtime.evaluate',params:{expression,awaitPromise:true,returnByValue:true}}));
    let reply;
    do { reply = JSON.parse((await once(ws,'message'))[0].data); } while (reply.id!==id);
    if (reply.error || reply.result.exceptionDetails) throw Error(JSON.stringify(reply));
    return reply.result.result.value;
  }
  const portraits={};
  for(const files of Object.values(AI_MARKS))for(const src of Object.values(files)){
    const bytes=readFileSync(new URL('../app/'+src,import.meta.url));
    assert.ok(bytes.length<=30000);
    portraits[src]=bytes.toString('base64');
  }
  console.log(await evaluate(`(${contrast})(${JSON.stringify(screens())},${JSON.stringify(portraits)})`));
  for(const style of Object.keys(MOTION)) {
    const data=JSON.stringify(layers(style));
    try {
      console.log(style,await evaluate(`Promise.all([(${contrast})(${JSON.stringify(frames(style))}),
      (${checkLayers})(${data},${JSON.stringify(portraits)})])`));
    } catch(error){
      console.error(style,error.message);
      process.exitCode=1;
    }
  }
  const styles=['ui','plain',...KEY_STYLES.map(s=>s.id)];
  for(let n=0;n<styles.length;n+=4){
    const batch=styles.slice(n,n+4);
    const jobs=batch.map(style=>{
      const entries=names.map(name=>[name,sample(style,name)]);
      return `(${sheet})(${JSON.stringify(style)},${JSON.stringify(entries)},${!!out})`;
    });
    const results=await evaluate('Promise.all(['+jobs.join(',')+'])');
    for(const [i,{errors,png}] of results.entries()){
      const style=batch[i];
      if (png) writeFileSync(join(out,style+'.png'),Buffer.from(png,'base64'));
      if (errors.length) process.exitCode = 1;
      console.log(style,errors.length?errors:'153 OK');
    }
  }
  console.log('Raster checks: '+((performance.now()-started)/1000).toFixed(1)+'s');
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
