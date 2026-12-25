// 原型：沒有連線、沒有存檔、不執行任何動作。
const S = { adv: false, mode: 'edit', sel: null, view: 'home', pending: null, slot: 'press', cfg: freshConfig(), page: 'daily', pc: freshPc(), scenario: 'typical', log: [], undo: [], query: '', saved: '已自動存好', todo: false, dialShow: 0, sim: {} };
const $ = s => document.querySelector(s);
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const range = n => [...Array(n).keys()];
const clamp = (v, a = 0, b = 100) => Math.max(a, Math.min(b, v));
const ui = (name, size = 20) => `<svg class="ui" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;
const pageOf = () => S.cfg.pages[S.page];
const ctl = id => pageOf().ctl[id];
const modOf = id => ({ k: 'keys', n: 'knobs', r: 'rollers', d: 'dial', f: 'faders' })[id[0]];
const isOff = m => SCENARIOS[S.scenario].off.includes(m);
const KNOB_POS = ['左上', '右上', '下方'];
const nameOf = id => { const i = +id.slice(1); return id[0] === 'n' ? `${KNOB_POS[i]}旋鈕` : id[0] === 'r' ? `${i ? '右' : '左'}邊滾輪` : id[0] === 'd' ? '螢幕旋鈕' : `${id[0] === 'f' ? '推桿' : '按鍵'} ${i + 1}`; };
const canPress = id => 'knd'.includes(id[0]);
const canTurn = id => 'nrdf'.includes(id[0]);
const todo = why => `<span class="todo" title="${esc(why)}">待補</span>`;

/* ---------- 鍵面：中央裝置圖、面板預覽、積木都用同一支函式畫 ---------- */
function glyph(name, color, id = '') {
  const [hi] = COLORS[color] || COLORS.white;
  const body = (ICONS[name] || ICONS.star).replace(/<(rect|circle|ellipse|polygon) /g, `<$1 fill="url(#g-${color})" `)
    .replace(/<path d="([^"]*[zZ])"/g, `<path fill="url(#g-${color})" d="$1"`);
  return `<g fill="none" stroke="${hi}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g>`;
}
function live(c) { // 跟著（模擬的）電腦狀態改變的樣子
  const a = c.press?.a, pc = S.pc;
  let icon = c.icon || PRESS[a]?.icon, color = c.color || PRESS[a]?.color || 'white', label = c.label ?? PRESS[a]?.short, on = false;
  if (a === 'play' && pc.playing && !c.icon) { icon = 'pause'; label = c.label ?? '暫停'; on = true; }
  if (a === 'mic' && !pc.mic) { icon = 'mic-off'; label = '已關麥'; color = 'white'; on = true; }
  if (a === 'mute' && pc.muted && !c.anim) { label = '已靜音'; color = 'red'; on = true; }
  if (a === 'live' && pc.live) { label = '直播中'; on = true; }
  if (a === 'rec' && pc.rec) { label = '錄影中'; on = true; }
  if (a === 'scene' && pc.live && pc.scene === c.press.param) on = true;
  return { icon, color, label, on, blink: (a === 'rec' && pc.rec) || (a === 'live' && pc.live) };
}
function face(c) { // 72×72
  if (!c) return '';
  const { icon, color, label, on, blink } = live(c);
  const units = [...(label || '')].reduce((n, ch) => n + (ch.charCodeAt(0) > 255 ? 1 : .58), 0), size = Math.min(13, 62 / Math.max(units, 1));
  const art = c.anim ? `<g fill="url(#g-${color})" stroke="${COLORS[color][0]}" stroke-width="1">${ANIMS[c.anim].art}</g>`
    : `<g transform="translate(${label ? 19 : 14} ${label ? 10 : 14}) scale(${label ? 1.42 : 1.85})" class="${blink ? 'an-blink' : ''}">${glyph(icon, color)}</g>`;
  return `${on ? `<rect width="72" height="72" fill="${COLORS[color][1]}" opacity=".32"/>` : ''}<g filter="url(#f-pop)">${art}</g>${label ? `<text x="36" y="62" text-anchor="middle" font-size="${size.toFixed(1)}" class="face-label">${esc(label)}</text>` : ''}`;
}
const KEY = i => ({ x: 50.5 + (i % 5) * 61.5, y: 53.5 + Math.floor(i / 5) * 62 });
const scene = (name = pageOf().scene) => SCENES[name].art;
// 單顆鍵的樣子，含它那一格的背景
function chip(c, size = 60, i = 7, sceneName) {
  const { x, y } = KEY(i);
  return `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true"><svg viewBox="${x - 50.5} ${y - 53.5} 53 53" width="72" height="72">${scene(sceneName)}</svg>${face(c)}</svg>`;
}
const block = (def, size) => chip({ label: '', icon: def.icon, color: def.color }, size, 7, 'plain');
function miniDeck(keys, sceneName) {
  return `<svg class="mini" viewBox="0 0 299 177" aria-hidden="true"><defs><clipPath id="mk">${range(15).map(i => `<rect x="${KEY(i).x - 50.5}" y="${KEY(i).y - 53.5}" width="53" height="53" rx="9"/>`).join('')}</clipPath></defs><rect width="299" height="177" fill="#08080a"/><g clip-path="url(#mk)">${scene(sceneName)}${range(15).map(i => `<svg x="${KEY(i).x - 50.5}" y="${KEY(i).y - 53.5}" width="53" height="53" viewBox="0 0 72 72">${face(keys[`k${i}`])}</svg>`).join('')}</g></svg>`;
}

/* ---------- 中央裝置圖 ---------- */
const KNOBS = [[52.5, 63.4], [147.5, 63.4], [100, 137.2]];
const PLACE = { rollers: [0, 0, 400, 100], keys: [0, 100, 400, 300], knobs: [400, 0, 200, 200], dial: [400, 200, 200, 200], faders: [100, 462, 400, 200] };
const outline = (x, y, t, fill = '#e9e6ee', size = 14) => `<text x="${x}" y="${y}" text-anchor="middle" font-size="${size}" class="cap" fill="${fill}">${esc(t)}</text>`;
function baseArt(x, y, w, h) {
  const r = (d, rx, more) => `<rect x="${x - d}" y="${y - d}" width="${w + 2 * d}" height="${h + 2 * d}" rx="${rx}" ${more}/>`;
  return `${r(20, 30, 'class="glow" fill="none" stroke="var(--lamp)" stroke-width="16" filter="url(#f-glow)"')}${r(20, 30, 'fill="url(#board)" filter="url(#f-shadow)"')}${r(18.5, 28.5, 'fill="none" stroke="var(--lamp)" stroke-width="3" class="rim"')}${r(18.5, 28.5, 'fill="none" stroke="#fff" stroke-opacity=".5" stroke-width=".7" class="rim"')}${r(7, 19, 'fill="#060608"')}`;
}
const body = (kind, w, h) => `<image href="${DEVICE[`${kind}-0`]}" width="${w}" height="${h}" preserveAspectRatio="none"/>`;
function buildDevice() {
  const second = !isOff('faders');
  const mods = ['rollers', 'keys', 'knobs', 'dial', ...(second ? ['faders'] : [])];
  return `<svg id="deck" viewBox="-46 -38 692 ${second ? 740 : 478}" role="group" aria-label="你的裝置" class="${isOff('base') ? 'nobase' : ''}">
  ${baseArt(0, 0, 600, 400)}${second ? baseArt(100, 462, 400, 200) : ''}
  ${mods.map(m => { const [x, y, w, h] = PLACE[m], off = isOff(m); return `<g id="m-${m}" class="mod ${off ? 'ghost' : ''}" transform="translate(${x} ${y})"><g class="art"><g class="under"></g>${body(m, w, h)}<g class="over"></g></g>${off ? `<g class="offtag" data-do="ghost:${m}" tabindex="0" role="button" aria-label="${MODULES[m].name}還沒接上，點一下看怎麼接"><rect x="7" y="7" width="${w - 14}" height="${h - 14}" rx="17"/><text x="${w / 2}" y="${h / 2 - 2}">${MODULES[m].name}</text><text class="s" x="${w / 2}" y="${h / 2 + 18}">還沒接上</text></g>` : `<g class="hits">${hits(m)}</g>`}</g>`; }).join('')}
  </svg>`;
}
function hits(m) {
  const g = (id, shape) => `<g class="hit" data-c="${id}" tabindex="0" role="button">${shape('ring')}${shape('area')}</g>`;
  if (m === 'keys') return range(15).map(i => { const { x, y } = KEY(i); return g(`k${i}`, c => `<rect class="${c}" x="${x - 3}" y="${y - 3}" width="59" height="59" rx="13"/>`); }).join('');
  if (m === 'knobs') return KNOBS.map(([x, y], i) => g(`n${i}`, c => `<circle class="${c}" cx="${x}" cy="${y}" r="31"/>`)).join('');
  if (m === 'dial') return g('d0', c => `<circle class="${c}" cx="100" cy="100" r="86"/>`);
  if (m === 'rollers') return [45, 217].map((x, i) => g(`r${i}`, c => `<rect class="${c}" x="${x - 5}" y="25" width="148" height="50" rx="10"/>`)).join('');
  return range(5).map(i => g(`f${i}`, c => `<rect class="${c}" x="${28 + i * 72}" y="18" width="56" height="164" rx="12"/>`)).join('');
}
const turnVal = c => S.pc[c?.turn?.a] ?? 0;
const angle = c => c?.turn && TURN[c.turn.a].range ? -135 + turnVal(c) * 2.7 : turnVal(c) * 12;
const led = c => COLORS[c?.color || TURN[c?.turn?.a]?.color || 'white'][1];
function dialScreen(c) {
  const pc = S.pc, t = TURN[c.turn.a], now = new Date(), turning = S.dialShow > Date.now();
  const bg = `<svg x="49" y="49" width="102" height="102" viewBox="150 0 120 120">${scene()}</svg><circle cx="100" cy="100" r="51" fill="#08070c" opacity=".38"/>`;
  if (turning || c.screen === 'value') {
    const v = t.range ? turnVal(c) : 100, col = COLORS[t.color][1], L = 2 * Math.PI * 42 * .75;
    return `${bg}<g fill="none" stroke-width="7" stroke-linecap="round" transform="rotate(135 100 100)"><circle cx="100" cy="100" r="42" stroke="#fff" opacity=".18" stroke-dasharray="${L} 999"/><circle cx="100" cy="100" r="42" stroke="${col}" stroke-dasharray="${L * v / 100} 999"/></g><text x="100" y="107" class="big" font-size="${t.range ? 30 : 17}">${t.range ? Math.round(turnVal(c)) : t.short}</text><text x="100" y="124" class="face-label" text-anchor="middle" font-size="10">${t.range ? t.short : ''}</text>`;
  }
  if (c.screen === 'song') return `${bg}<g transform="translate(85 58) scale(1.250)">${glyph(pc.playing ? 'pause' : 'music', 'green')}</g><text x="100" y="109" class="face-label" text-anchor="middle" font-size="13">${SONGS[pc.song][0]}</text><text x="100" y="124" class="face-label" text-anchor="middle" font-size="8.500" opacity=".8">${SONGS[pc.song][1]}</text>`;
  return `${bg}<text x="100" y="78" class="face-label" text-anchor="middle" font-size="9.500">星期${'日一二三四五六'[now.getDay()]}</text><text x="100" y="110" class="big" font-size="31">${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}</text><text x="100" y="126" class="face-label" text-anchor="middle" font-size="9">${now.getMonth() + 1} 月 ${now.getDate()} 日</text>`;
}
function paint() { // 只重畫會變的層，底圖不動
  document.documentElement.style.setProperty('--lamp', pageOf().lamp);
  const set = (m, part, html) => { const e = $(`#m-${m} .${part}`); if (e && e._h !== html) { e.innerHTML = html; e._h = html; } };
  set('keys', 'under', `<svg x="50.500" y="53.500" width="299" height="177" viewBox="0 0 299 177">${scene()}</svg>${range(15).map(i => { const { x, y } = KEY(i); return `<svg x="${x}" y="${y}" width="53" height="53" viewBox="0 0 72 72">${face(ctl(`k${i}`))}</svg>`; }).join('')}`);
  set('keys', 'over', S.mode === 'edit' ? range(15).filter(i => !ctl(`k${i}`)).map(i => { const { x, y } = KEY(i); return `<g class="addkey" transform="translate(${x + 17.500} ${y + 17.500}) scale(.75)">${ICONS.plus}</g>`; }).join('') : '');
  set('dial', 'under', dialScreen(ctl('d0')));
  set('dial', 'over', `<rect x="98.500" y="18" width="3" height="8" rx="1.500" fill="#fff" opacity=".85" transform="rotate(${angle(ctl('d0'))} 100 100)"/>`);
  set('knobs', 'over', KNOBS.map(([x, y], i) => { const c = ctl(`n${i}`); return `<g transform="translate(${x - 50} ${y - 50})" mask="url(#knobled)"><rect width="100" height="100" fill="${led(c)}"/></g><circle cx="${x}" cy="${y}" r="26.200" fill="none" stroke="#fff" stroke-opacity=".4" stroke-width="2"/><line x1="${x}" y1="${y - 8}" x2="${x}" y2="${y - 16}" stroke="#fff" stroke-width="2.200" stroke-linecap="round" transform="rotate(${angle(c)} ${x} ${y})"/>${outline(x, y + 45, c.label ?? TURN[c.turn.a].short, COLORS[c.color][0], 13)}`; }).join(''));
  set('rollers', 'over', [45, 217].map((x, i) => { const c = ctl(`r${i}`), ph = ((turnVal(c) * .2) % 1 + 1) % 1; return `<path stroke="#fff" stroke-opacity=".13" d="${range(14).map(n => 50 + 18 * Math.sin(-Math.PI / 2 + (n + ph) * Math.PI / 14)).filter(y => y > 33 && y < 67).map(y => `M${x + 1} ${y.toFixed(1)}h136`).join('')}"/>${outline(x + 69, 55, c.label ?? TURN[c.turn.a].short)}`; }).join(''));
  if ($('#m-faders')) {
    set('faders', 'under', '');
    set('faders', 'over', range(5).map(i => { const c = ctl(`f${i}`), x = 56 + i * 72, y = 156 - 1.140 * turnVal(c); return `<clipPath id="fc${i}"><rect x="${x - 30}" y="${y}" width="60" height="${200 - y}"/></clipPath><g clip-path="url(#fc${i})"><g transform="translate(${x - 30} 0)" mask="url(#faderled)"><rect width="60" height="200" fill="${led(c)}"/></g></g><rect x="${x - 22}" y="${y - 11}" width="44" height="28" rx="10" fill="#000" opacity=".35"/><g transform="translate(${x - 25} ${y - 18.500})">${body('fadercap', 50, 36)}</g>${outline(x, 186, c.label ?? TURN[c.turn.a].short, COLORS[c.color || 'white'][0], 12.500)}`; }).join(''));
  }
  if (S.mode === 'try') $('#say').textContent = `直接按、轉、推。只是模擬，不會動到你的電腦${S.page === S.cfg.page ? '' : `（現在換到「${pageOf().name}」這組）`}`;
  document.querySelectorAll('.hit').forEach(h => {
    const id = h.dataset.c, c = ctl(id), does = summary(id);
    h.classList.toggle('sel', S.mode === 'edit' && S.sel === id);
    h.setAttribute('aria-label', S.mode === 'edit' ? `改 ${nameOf(id)}，現在是：${does}` : `試 ${nameOf(id)}：${does}`);
  });
}
function summary(id) {
  const c = ctl(id); if (!c) return '還沒設定';
  return [c.turn && `${id[0] === 'f' ? '推' : id[0] === 'r' ? '滾' : '轉'}：${TURN[c.turn.a].name}`, c.press && `${canTurn(id) ? '按：' : ''}${describe(c.press)}`].filter(Boolean).join('　');
}
const describe = b => { const d = PRESS[b.a], q = b.param; return b.a === 'web' ? `打開 ${String(q).replace(/^https?:\/\/(www\.)?/, '')}` : b.a === 'app' ? `打開 ${q}` : b.a === 'page' ? `換到「${S.cfg.pages[q]?.name}」` : b.a === 'out' ? `聲音換到${q}` : b.a === 'scene' ? `換到場景「${q}」` : b.a === 'keys' ? `按 ${q}` : b.a === 'multi' ? `連續做 ${q.filter(s => s.a).length} 件事` : d.name; };

/* ---------- 試按：只改 S.pc 這台模擬的電腦 ---------- */
function runPress(b) {
  const pc = S.pc, d = b.param;
  switch (b.a) {
    case 'play': pc.playing = !pc.playing; return pc.playing ? `播放「${SONGS[pc.song][0]}」` : '音樂暫停';
    case 'next': case 'prev': pc.song = (pc.song + (b.a === 'next' ? 1 : 2)) % 3; pc.playing = true; return `播放「${SONGS[pc.song][0]}」`;
    case 'mute': pc.muted = !pc.muted; return pc.muted ? '電腦靜音了' : '聲音回來了';
    case 'mic': pc.mic = !pc.mic; return pc.mic ? '麥克風打開了' : '麥克風關掉了';
    case 'out': pc.out = d; return `聲音改從${d}出來`;
    case 'web': case 'app': pc.note = `會${describe(b)}`; return pc.note;
    case 'copy': pc.note = '會複製選取的內容'; return pc.note;
    case 'paste': pc.note = '會貼上剛才複製的內容'; return pc.note;
    case 'undo': pc.note = '會復原上一步'; return pc.note;
    case 'shot': pc.note = '會打開截圖工具'; return pc.note;
    case 'keys': pc.note = `會按下 ${d}`; return pc.note;
    case 'live': pc.live = !pc.live; return pc.live ? '開始直播' : '停止直播';
    case 'rec': pc.rec = !pc.rec; return pc.rec ? '開始錄影' : '停止錄影';
    case 'scene': pc.scene = d; return `直播畫面換到「${d}」`;
    case 'page': if (S.mode === 'try') S.page = d; return `整組按鍵換到「${S.cfg.pages[d].name}」`;
  }
}
function runTurn(a, step, abs) {
  const pc = S.pc, t = TURN[a];
  if (t.range) { pc[a] = Math.round(clamp(abs ?? pc[a] + step * 2)); if (a === 'vol') pc.muted = false; return `${t.short} ${pc[a]}%`; }
  if (a === 'zoom') { pc.zoom = clamp(pc.zoom + step * 10, 30, 300); return `縮放 ${pc.zoom}%`; }
  if (a === 'track') { pc.track += step; if (pc.track % 3 === 0) pc.song = (pc.song + (step > 0 ? 1 : 2)) % 3; return `「${SONGS[pc.song][0]}」`; }
  pc[a] += step; return a === 'scroll' ? (step > 0 ? '往下捲' : '往上捲') : (step > 0 ? '往右捲' : '往左捲');
}
function report(id, text, who = ctl(id)?.label || nameOf(id)) {
  S.log = [{ id, who, text }, ...S.log.filter((l, i) => !(i === 0 && l.id === id && id[0] !== 'k'))].slice(0, 5);
  const box = $(`.hit[data-c="${id}"] .area`), stage = $('#stage');
  if (box) {
    const r = box.getBoundingClientRect(), s = stage.getBoundingClientRect(), b = $('#bubble');
    b.textContent = text; b.style.left = `${clamp(r.left + r.width / 2 - s.left, 110, s.width - 110)}px`; b.style.top = `${r.top - s.top + (id === 'd0' || id[0] === 'f' ? 6 : -4)}px`;
    b.classList.add('on'); clearTimeout(S.bubble); S.bubble = setTimeout(() => b.classList.remove('on'), 1700);
  }
  paint(); if (S.mode === 'try') panel();
}
function tryPress(id) {
  const c = ctl(id), hit = $(`.hit[data-c="${id}"]`);
  hit?.classList.add('down'); setTimeout(() => hit?.classList.remove('down'), 160);
  if (!c?.press) return report(id, canPress(id) ? '這顆還沒設定' : canTurn(id) ? '用滾輪或上下拖曳' : '');
  const who = c.label || nameOf(id);
  if (c.press.a !== 'multi') return report(id, runPress(c.press), who);
  let wait = 0; for (const s of c.press.param) { if (s.wait) wait += s.wait; else setTimeout(() => report(id, runPress(s), who), wait), wait += 350; }
}
function tryTurn(id, step, abs) {
  const c = ctl(id); if (!c?.turn) return;
  if (id === 'd0') { S.dialShow = Date.now() + 1600; clearTimeout(S.dialT); S.dialT = setTimeout(paint, 1650); }
  report(id, runTurn(c.turn.a, step, abs));
}
function wireStage() {
  const stage = $('#stage'); let drag = null;
  const idAt = e => e.target.closest?.('.hit')?.dataset.c;
  stage.addEventListener('pointerdown', e => {
    const id = idAt(e); if (!id || S.mode !== 'try' || e.button) return;
    e.preventDefault(); drag = { id, y: e.clientY, x: e.clientX, moved: false, start: turnVal(ctl(id)) };
    if (id[0] === 'k') $(`.hit[data-c="${id}"]`).classList.add('down');
  });
  addEventListener('pointermove', e => {
    if (!drag || drag.id[0] === 'k') return;
    const d = (drag.y - e.clientY) + (drag.id[0] === 'f' || drag.id[0] === 'r' ? 0 : e.clientX - drag.x);
    if (drag.id[0] === 'f') { const k = $('#deck').getScreenCTM().a * 1.140; drag.moved = true; return tryTurn(drag.id, 0, drag.start + d / k); }
    if (Math.abs(d) < 7) return;
    drag.moved = true; drag.x = e.clientX; drag.y = e.clientY; tryTurn(drag.id, d > 0 ? 1 : -1);
  });
  addEventListener('pointerup', e => { if (!drag) return; const { id, moved } = drag; drag = null; document.querySelectorAll('.hit.down').forEach(h => h.classList.remove('down')); if (!moved) tryPress(id); });
  stage.addEventListener('wheel', e => { const id = idAt(e); if (S.mode !== 'try' || !id || !canTurn(id)) return; e.preventDefault(); const up = e.deltaY < 0; tryTurn(id, (ctl(id).turn.a.includes('scroll') ? !up : up) ? 1 : -1); }, { passive: false });
  stage.addEventListener('click', e => { const id = idAt(e); if (id && S.mode === 'edit') select(id); });
  stage.addEventListener('keydown', e => {
    const id = idAt(e); if (!id) return;
    const go = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key];
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); S.mode === 'edit' ? select(id) : tryPress(id); }
    else if (go && S.mode === 'try' && canTurn(id)) { e.preventDefault(); tryTurn(id, go); }
  });
  // 積木可以直接拖到按鍵上
  stage.addEventListener('dragover', e => { const id = idAt(e); document.querySelectorAll('.hit.drop').forEach(h => h.classList.remove('drop')); if (S.dragging && id && canPress(id)) { e.preventDefault(); e.target.closest('.hit').classList.add('drop'); } });
  stage.addEventListener('drop', e => { const id = idAt(e), a = S.dragging; document.querySelectorAll('.hit.drop').forEach(h => h.classList.remove('drop')); if (!id || !a) return; e.preventDefault(); S.sel = id; S.view = 'ctl'; S.slot = 'press'; S.dragging = null; pick(a); });
}
function select(id) { S.sel = id; S.view = 'ctl'; S.pending = null; S.query = ''; S.slot = canTurn(id) ? 'turn' : 'press'; S.pick = !ctl(id); paint(); panel(); $('#panel').scrollTop = 0; }

/* ---------- 改設定：立刻反映在中央裝置圖 ---------- */
function change(fn, repanel = true) {
  S.undo.push(JSON.stringify(S.cfg)); if (S.undo.length > 40) S.undo.shift();
  fn(); S.saved = '正在存…'; status(); clearTimeout(S.saveT); S.saveT = setTimeout(() => { S.saved = '已自動存好'; status(); }, 450);
  paint(); if (repanel) panel();
}
function status() { const s = $('#saved'); if (s) { s.innerHTML = S.scenario === 'engine' ? '現在不能存' : `${ui('check', 16)}${S.saved}`; $('#undo').disabled = !S.undo.length; } }
function put(slot, val) { // 換動作時，名字與圖示跟著新動作，不留舊的
  const id = S.sel, old = ctl(id) || {};
  change(() => { const c = { ...old, [slot]: val }; if (slot === 'press' && !canTurn(id)) { delete c.label; delete c.icon; delete c.color; delete c.anim; const m = val.a === 'web' && WEBS.find(w => w[1] === val.param); if (m) c.label = m[0]; if (val.a === 'app') c.label = val.param; if (val.a === 'page') c.label = S.cfg.pages[val.param].name; }
    if (slot === 'turn') { delete c.label; if (id !== 'd0') c.color = TURN[val.a].color; } pageOf().ctl[id] = c; S.pending = null; S.pick = false; });
}
function pick(a) {
  if (S.slot === 'turn') return put('turn', { a });
  if (a === 'multi') return put('press', { a, param: [{ a: 'mute' }, { wait: 500 }, { a: 'play' }] });
  if (PRESS[a].param) { S.pending = a; S.pick = true; panel(); $('#panel').scrollTop = 0; $('#panel input')?.focus(); return; }
  put('press', { a });
}

/* ---------- 右側面板 ---------- */
const head = (title, sub, back) => `<header class="ph">${back ? `<button class="back" data-do="${back}">${ui('arrow-left', 18)}返回</button>` : ''}<h2>${title}</h2>${sub ? `<p>${sub}</p>` : ''}</header>`;
function homePanel() {
  const pg = pageOf(), any = { press: { a: 'play' } };
  const row = (go, art, title, text) => `<button class="big" data-do="view:${go}"><span class="pic">${art}</span><span><b>${title}</b><small>${text}</small></span></button>`;
  return head('想改什麼？', '點左邊圖上的任何一顆，就能直接改它。') +
    row('which', chip(any, 58, 11), '按鍵和旋鈕', '挑一顆，選它要做的事') +
    row('look', `<svg width="58" height="58" viewBox="60 20 120 120">${scene()}</svg>`, '外觀和燈光', '換按鍵背景、底座燈的顏色') +
    row('prog', `<span class="prog">${ui('app-window', 30)}</span>`, '跟著程式換', '打開 OBS，就換成直播用的按鍵') +
    row('sets', `<span class="stack">${chip({ press: { a: 'mic' } }, 36, 0, 'sea')}${chip({ press: { a: 'live' } }, 36, 0, 'neon')}</span>`, '套用現成的一組', '日常、直播、開會，選了就能用');
}
function blocksList() {
  const q = S.query.trim(), turn = S.slot === 'turn', src = turn ? TURN : PRESS, cur = ctl(S.sel)?.[S.slot]?.a;
  const list = Object.entries(src).filter(([a, d]) => (!q || d.name.includes(q) || (d.group || '').includes(q)) && !(S.sel[0] === 'f' && !d.range));
  const tile = ([a, d]) => `<button class="tile ${cur === a ? 'on' : ''}" data-do="pick:${a}" ${turn ? '' : `draggable="true" data-drag="${a}"`} aria-pressed="${cur === a}">${block(d, 44)}<span>${d.name}${d.needs ? `<small>要先連上 ${d.needs}</small>` : ''}</span></button>`;
  if (turn) return `<div class="tiles">${list.map(tile).join('')}</div>`;
  const groups = [...new Set(list.map(([, d]) => d.group))];
  return groups.map(g => `<h3>${g}</h3><div class="tiles">${list.filter(([, d]) => d.group === g).map(tile).join('')}</div>`).join('') || `<p class="empty">找不到「${esc(q)}」。換個說法試試，例如「音樂」或「截圖」。</p>`;
}
function paramForm(a, value) {
  const opt = (v, label, pic = '') => `<button class="opt ${value === v ? 'on' : ''}" data-do="param:${esc(v)}">${pic}${esc(label)}</button>`;
  if (a === 'web') return `<h3>要打開哪個網站？</h3><div class="opts">${WEBS.map(w => opt(w[1], w[0])).join('')}</div><label class="field">或貼上網址<span class="join"><input id="web" placeholder="例如 www.youtube.com" value="${esc(value || '')}"><button class="main" data-do="web">用這個</button></span></label><p class="err" id="err" role="alert"></p>`;
  if (a === 'app') return `<h3>要打開哪個程式？</h3><div class="opts">${APPS.map(v => opt(v, v)).join('')}</div><button class="line" data-do="demo">${ui('search', 17)}找其他程式…</button>`;
  if (a === 'out') return `<h3>聲音要從哪裡出來？</h3><div class="opts">${OUTS.map(v => opt(v, v)).join('')}</div>`;
  if (a === 'scene') return `<h3>要換到哪個場景？</h3><div class="opts">${OBS_SCENES.map(v => opt(v, v)).join('')}</div>`;
  if (a === 'page') return `<h3>要換到哪一組？</h3><div class="opts">${Object.entries(S.cfg.pages).filter(([k]) => k !== S.page).map(([k, v]) => opt(k, v.name)).join('')}</div>`;
  if (a === 'keys') return `<h3>按下你想要的按鍵</h3><button class="rec" id="rec" data-do="rec">${value ? esc(value) : '點這裡，再按鍵盤'}</button><p class="hint">例如同時按 Ctrl 和 S。放開就記住了。</p>`;
  return '';
}
function steps(list) {
  return `<h3>由上往下，一件一件做</h3><ol class="steps">${list.map((s, i) => `<li>${s.wait ? `<span class="w">${ui('timer', 20)}</span><span>等 ${s.wait / 1000} 秒</span>` : `${block(PRESS[s.a], 34)}<span>${describe(s)}</span>`}<button aria-label="往上移" data-do="step:up:${i}" ${i ? '' : 'disabled'}>↑</button><button aria-label="往下移" data-do="step:down:${i}" ${i < list.length - 1 ? '' : 'disabled'}>↓</button><button aria-label="拿掉" data-do="step:del:${i}">${ui('x', 15)}</button></li>`).join('')}</ol><div class="opts">${['play', 'mute', 'mic', 'shot', 'copy', 'paste'].map(a => `<button class="opt" data-do="step:add:${a}">＋ ${PRESS[a].name}</button>`).join('')}<button class="opt" data-do="step:wait">＋ 等一下</button></div>`;
}
const PICKS = ['play', 'mic', 'headphones', 'globe', 'camera', 'folder', 'heart', 'star', 'home', 'mail', 'calendar', 'gamepad-2', 'lightbulb', 'moon', 'rocket', 'bell', 'users', 'bot'];
function lookForm(id) {
  const c = ctl(id), shown = live(c), key = id[0] === 'k';
  const swatches = `<div class="sw" role="group" aria-label="顏色">${Object.keys(COLORS).map(k => `<button aria-label="${COLOR_NAMES[k]}" title="${COLOR_NAMES[k]}" class="${(c.color || shown.color) === k ? 'on' : ''}" style="--c:${COLORS[k][1]}" data-do="color:${k}"></button>`).join('')}</div>`;
  if (id === 'd0') return `<h3>螢幕平常顯示什麼？ ${todo('即時文字要由引擎自己畫，目前只能送圖片')}</h3><div class="opts">${[['clock', '時鐘'], ['value', '目前數值'], ['song', '正在播的歌']].map(([k, n]) => `<button class="opt ${c.screen === k ? 'on' : ''}" data-do="screen:${k}">${n}</button>`).join('')}</div>`;
  if (!key) return `<label class="field">顯示的名字<input id="label" maxlength="6" value="${esc(c.label ?? TURN[c.turn.a].short)}"></label>${id[0] === 'r' ? '' : `<h3>燈的顏色 ${todo('燈光指令尚未接到設定，也沒有實機驗證')}</h3>${swatches}`}`;
  return `<label class="field">鍵上的字<input id="label" maxlength="8" value="${esc(c.label ?? PRESS[c.press.a].short)}"></label><h3>圖示 ${todo('圖示目前不會存進設定檔，關掉頁面就沒了')}</h3><div class="icons">${PICKS.map(n => `<button aria-label="${n}" class="${!c.anim && shown.icon === n ? 'on' : ''}" data-do="icon:${n}">${ui(n, 21)}</button>`).join('')}</div>
  <h3>會動的圖 ${todo('引擎目前只送動圖的第一張')}</h3><div class="anims">${Object.entries(ANIMS).map(([k, a]) => `<button class="${c.anim === k ? 'on' : ''}" data-do="anim:${k}">${chip({ anim: k, color: c.color || shown.color, label: '' }, 46, 7, 'plain')}${a.name}</button>`).join('')}<button data-do="demo">${ui('image', 24)}自己的圖</button></div><h3>顏色</h3>${swatches}`;
}
function ctlPanel() {
  const id = S.sel, c = ctl(id), both = canPress(id) && canTurn(id), slot = S.slot, turnWord = { n: '轉動', d: '轉動', r: '滾動', f: '推動' }[id[0]], i = id[0] === 'k' ? +id.slice(1) : 7;
  const pic = id[0] === 'k' ? (c ? chip(c, 76, i) : `<span class="blank">${ui('plus', 26)}</span>`) : block({ icon: TURN[c.turn.a].icon, color: c.color || TURN[c.turn.a].color }, 76);
  const back = S.adv ? '' : `<button class="back" data-do="view:home">${ui('arrow-left', 18)}返回</button>`;
  const top = `<header class="ph who">${back}<div class="idrow">${pic}<div><h2>${nameOf(id)}</h2><p>${summary(id).replace('　', '<br>')}</p>${S.adv ? `<p class="code">${MODULES[modOf(id)].name}　${MODULES[modOf(id)].code}</p>` : ''}</div></div>${c ? `<button class="once" data-do="once">${ui('hand', 18)}試一次</button>` : ''}</header>`;
  const seg = both ? `<div class="seg" role="group" aria-label="要設定哪個動作">${[['turn', turnWord], ['press', '按下']].map(([k, n]) => `<button class="${slot === k ? 'on' : ''}" data-do="slot:${k}">${n}</button>`).join('')}</div>` : '';
  const note = slot === 'turn' ? todo('引擎目前不分方向與位置，轉和按也共用同一個動作') : '';
  if (S.pending) return top + `<div class="sec"><button class="back" data-do="unpend">${ui('arrow-left', 18)}換別的動作</button><div class="almost">${block(PRESS[S.pending], 44)}<div><b>${PRESS[S.pending].name}</b><small>還差一步，選好才會換掉原本的設定</small></div></div>${paramForm(S.pending)}</div>`;
  if (!c || S.pick) return top + seg + `<div class="sec"><h3 class="ask">${slot === 'turn' ? `${turnWord}它，要改變什麼？` : '按一下，要做什麼？'} ${note}</h3>${slot === 'press' ? `<label class="find">${ui('search', 18)}<input id="q" placeholder="找動作，例如：音樂" value="${esc(S.query)}" aria-label="找動作"></label>` : ''}<div id="blocks">${blocksList()}</div>${c && slot === 'press' && id[0] === 'k' ? `<button class="line danger" data-do="clear">${ui('trash-2', 17)}清空這顆鍵</button>` : ''}</div>`;
  const b = c[slot], d = (slot === 'turn' ? TURN : PRESS)[b.a];
  return top + seg + `<div class="sec"><h3 class="ask">${slot === 'turn' ? turnWord + '時' : '按一下時'} ${note}</h3><button class="now" data-do="repick">${block(d, 44)}<span><b>${slot === 'turn' ? d.name : describe(b)}</b>${d.needs ? `<small>要先連上 ${d.needs}</small>` : ''}</span><em>換一個</em></button>${b.a === 'multi' ? steps(b.param) : S.adv && d.param ? paramForm(b.a, b.param) : ''}</div><div class="sec">${lookForm(id)}</div>${S.adv ? '' : `<div class="foot"><button class="main wide" data-do="view:home">完成</button></div>`}`;
}
const VIEWS = {
  home: homePanel, ctl: ctlPanel,
  which: () => head('點圖上的任何一顆', '按鍵、旋鈕、滾輪都可以。亮起來的就是能改的。', 'view:home') + `<div class="sec"><h3>或從這裡挑</h3><div class="opts">${[...range(15).map(i => `k${i}`), ...(isOff('knobs') ? [] : ['n0', 'n1', 'n2']), ...(isOff('rollers') ? [] : ['r0', 'r1']), ...(isOff('dial') ? [] : ['d0']), ...(isOff('faders') ? [] : range(5).map(i => `f${i}`))].map(id => `<button class="opt" data-do="sel:${id}">${esc(ctl(id)?.label || (ctl(id)?.press && !ctl(id).turn ? PRESS[ctl(id).press.a].short : nameOf(id)))}</button>`).join('')}</div></div>`,
  look: () => head('外觀和燈光', `正在改「${pageOf().name}」這一組。`, S.adv ? '' : 'view:home') + `<div class="sec"><h3>按鍵背景</h3><div class="scenes">${Object.entries(SCENES).map(([k, s]) => `<button class="${pageOf().scene === k ? 'on' : ''}" data-do="scene:${k}">${miniDeck({}, k)}<span>${s.name}</span></button>`).join('')}</div></div><div class="sec"><h3>底座燈的顏色 ${todo('燈光指令尚未接到設定，也沒有實機驗證')}</h3><div class="lamps">${Object.entries(LAMPS).map(([n, v]) => `<button class="${pageOf().lamp === v ? 'on' : ''}" style="--c:${v}" data-do="lamp:${v}"><i></i>${n}</button>`).join('')}</div></div>`,
  prog: () => head('跟著程式換', '打開左邊的程式，按鍵就換成右邊那一組。離開後會換回來。', S.adv ? '' : 'view:home') + `<div class="sec rules">${Object.entries(S.cfg.pages).filter(([, g]) => g.prog).map(([k, g]) => `<div class="rule">${ui('app-window', 24)}<b>${g.prog}</b>${ui('arrow-right', 18)}<span>${g.name}</span><button aria-label="取消 ${g.prog}" data-do="unprog:${k}">${ui('x', 16)}</button></div>`).join('') || '<p class="empty">還沒有任何程式。加一個，切換視窗時按鍵就會自己換。</p>'}<h3>再加一個</h3><div class="opts">${['Chrome', 'Spotify', 'OBS'].filter(a => !Object.values(S.cfg.pages).some(g => g.prog === a)).map(a => `<button class="opt" data-do="prog:${a}">${a} 用「${pageOf().name}」</button>`).join('')}</div></div>`,
  sets: () => head('套用現成的一組', `會換掉「${pageOf().name}」的 15 顆鍵。不喜歡就按上面的「復原」。`, 'view:home') + Object.entries(SETS).map(([k, s]) => `<button class="set" data-do="set:${k}">${miniDeck(s.keys(), { daily: 'dusk', stream: 'neon', meeting: 'sea' }[k])}<span><b>${s.name}</b><small>${s.hint}</small></span></button>`).join(''),
  ghost: () => { const m = MODULES[S.ghost]; return head(`${m.name}還沒接上`, '接上之後，這裡會自己亮起來，不用按任何按鈕。', S.adv ? '' : 'view:home') + `<div class="sec"><ol class="how"><li>把${m.name}放到底座的空位，壓到底。</li><li>看看模組有沒有亮燈。</li><li>還是沒反應，就把底座的 USB 線拔掉再接一次。</li></ol><button class="line" data-do="scenario:all">${ui('cable', 18)}看看接上後的樣子（原型示範）</button></div>`; },
  links: () => head('連線服務', '連上之後，按鍵就能控制這些程式。') + `<div class="sec rows">${[['OBS', '已連上', 1], ['Discord', '需要先填授權碼', 0], ['Streamlabs', '程式沒有打開', 0]].map(([n, t, on]) => `<div class="row"><i class="dot ${on ? 'ok' : ''}"></i><span><b>${n}</b><small>${t}</small></span><button class="line" data-do="demo">${on ? '設定' : '連線'}</button></div>`).join('')}</div>`,
  share: () => head('分享與備份', '檔案裡的個人資料夾名稱和密碼會先拿掉。') + `<div class="sec rows"><button class="line" data-do="demo">${ui('upload', 18)}存成檔案</button><button class="line" data-do="demo">${ui('download', 18)}打開別人的檔案</button><p class="hint">打開前會先列出每顆鍵要做的事，由你決定要不要用。</p><button class="line" data-do="demo">${ui('shield', 18)}檢查外掛清單</button></div>`,
  system: () => head('電腦與背景引擎', '關掉這個視窗，按鍵一樣能用。') + `<div class="sec rows"><div class="row"><span><b>開機就準備好</b><small>登入電腦後自動啟動</small></span><button class="toggle on" role="switch" aria-checked="true" aria-label="開機就準備好" data-do="toggle"></button></div><div class="row"><span><b>先不要反應</b><small>按鍵暫時不做任何事</small></span><button class="toggle" role="switch" aria-checked="false" aria-label="先不要反應" data-do="toggle"></button></div><button class="line" data-do="demo">${ui('download', 18)}下載問題報告</button></div>`
};
function tryPanel() {
  const pc = S.pc, bar = (k, name, icon, off) => `<div class="meter ${off ? 'off' : ''}">${ui(icon, 19)}<span>${name}</span><i><b style="width:${pc[k]}%"></b></i><em>${off || pc[k] + '%'}</em></div>`;
  return head('試按中', '左邊的按鍵可以按、旋鈕可以轉。下面是模擬的電腦，不會動到你真正的電腦。') +
    `<div class="pc"><div class="song ${pc.playing ? 'on' : ''}"><span class="cover">${ui(pc.playing ? 'audio-waveform' : 'music', 24)}</span><div><b>${SONGS[pc.song][0]}</b><small>${pc.playing ? '正在播放' : '暫停中'}</small></div></div>
    ${bar('vol', pc.out, 'volume-2', pc.muted && '靜音')}${bar('micVol', '麥克風', 'mic', !pc.mic && '關閉')}${bar('spotify', 'Spotify', 'music')}${bar('bright', '亮度', 'sun')}
    <div class="flags"><span class="${pc.live ? 'on' : ''}">${pc.live ? '直播中' : '沒在直播'}</span><span class="${pc.rec ? 'on' : ''}">${pc.rec ? '錄影中' : '沒在錄影'}</span><span>縮放 ${pc.zoom}%</span></div>
    ${pc.note ? `<p class="note">${ui('monitor', 18)}${esc(pc.note)}</p>` : ''}</div>
    <div class="sec"><h3>剛剛發生</h3>${S.log.length ? `<ul class="log" aria-live="polite">${S.log.map(l => `<li><b>${esc(l.who)}</b>${esc(l.text)}</li>`).join('')}</ul>` : '<ul class="log ways"><li><b>按鍵</b>點一下</li><li><b>旋鈕</b>上下拖曳，或停在上面滾滑鼠；點一下是按下</li><li><b>滾輪、推桿</b>上下拖曳</li></ul>'}</div>
    <div class="foot"><button class="main wide" data-do="mode:edit">${ui('pen-line', 18)}回去改設定</button></div>`;
}
function panel() { const e = $('#panel'), y = e.scrollTop; e.innerHTML = S.mode === 'try' ? tryPanel() : (VIEWS[S.view] || homePanel)(); e.scrollTop = y; $('#app').dataset.view = S.view; }

/* ---------- 外框 ---------- */
function sidebar() {
  const nav = (v, i, n) => `<button class="nav ${S.view === v ? 'on' : ''}" data-do="view:${v}">${ui(i, 19)}${n}</button>`;
  return `<nav id="side" aria-label="進階"><h3>按鍵組</h3>${Object.entries(S.cfg.pages).map(([k, g]) => `<button class="pg ${S.page === k ? 'on' : ''}" data-do="page:${k}">${miniDeck(g.ctl, g.scene)}<span><b>${esc(g.name)}</b><small>${g.prog ? `打開 ${g.prog} 時` : '平常使用'}</small></span></button>`).join('')}<button class="nav" data-do="addpage">${ui('plus', 19)}新增一組</button>
  <h3>模組</h3><ul class="mods">${Object.entries(MODULES).map(([k, m]) => `<li class="${isOff(k) ? 'off' : ''}"><i class="dot ${isOff(k) ? '' : 'ok'}"></i>${m.name}<span>${isOff(k) ? '沒接' : m.code}</span></li>`).join('')}</ul>
  <h3>其他設定</h3>${nav('look', 'palette', '外觀和燈光')}${nav('prog', 'app-window', '跟著程式換')}${nav('links', 'cable', '連線服務')}${nav('share', 'layers', '分享與備份')}${nav('system', 'settings', '電腦與背景引擎')}</nav>`;
}
function shell() {
  const n = Object.keys(MODULES).filter(m => !isOff(m)).length, eng = S.scenario === 'engine', none = S.scenario === 'none';
  const app = $('#app'); app.className = `${S.adv ? 'adv' : 'easy'} ${S.mode} ${eng ? 'down' : ''} ${S.todo ? 'show-todo' : ''}`;
  app.innerHTML = `<header id="top"><span class="brand"><svg width="30" height="30" viewBox="0 0 30 30" aria-hidden="true"><rect width="30" height="30" rx="8" fill="var(--lamp)"/><rect x="6" y="6" width="8" height="8" rx="2.500"/><rect x="6" y="16" width="8" height="8" rx="2.500"/><circle cx="20.500" cy="11" r="4.500"/><rect x="16.500" y="18" width="8" height="5" rx="2.500"/></svg>MasterHub</span>
  <label class="pagepick">現在這組<select id="page" aria-label="現在這組按鍵">${Object.entries(S.cfg.pages).map(([k, g]) => `<option value="${k}" ${S.page === k ? 'selected' : ''}>${esc(g.name)}</option>`).join('')}</select></label>
  <span class="gap"></span><span id="saved" role="status"></span><button id="undo" class="quiet" data-do="undo">${ui('undo-2', 17)}復原</button>
  <span class="conn"><i class="dot ${eng || none ? '' : 'ok'}"></i>${eng ? '引擎沒開' : none ? '沒找到裝置' : `${n} 個模組已接上`}</span>
  <div class="seg lvl" role="group" aria-label="畫面簡單或完整"><button class="${S.adv ? '' : 'on'}" data-do="adv:0">簡易</button><button class="${S.adv ? 'on' : ''}" data-do="adv:1">進階</button></div></header>
  ${S.adv ? sidebar() : ''}
  <main id="stage"><div id="modes" role="group" aria-label="點裝置圖時要做什麼"><button class="${S.mode === 'edit' ? 'on' : ''}" aria-pressed="${S.mode === 'edit'}" data-do="mode:edit">${ui('pen-line', 19)}改設定</button><button class="${S.mode === 'try' ? 'on' : ''}" aria-pressed="${S.mode === 'try'}" data-do="mode:try">${ui('hand', 19)}試按看看</button></div>
  <p id="say">${S.mode === 'edit' ? '點一顆，就能改它要做的事' : '直接按、轉、推。只是模擬，不會動到你的電腦'}</p>
  <div id="deckbox">${buildDevice()}</div>
  ${isOff('faders') && !none ? `<button class="spare" data-do="ghost:faders"><svg viewBox="0 0 400 200" width="104" height="52" aria-hidden="true">${body('faders', 400, 200)}${range(5).map(i => `<g transform="translate(${31 + i * 72} ${70 + (i * 37) % 50})">${body('fadercap', 50, 36)}</g>`).join('')}</svg><span><b>五推桿</b><small>還沒接上</small></span></button>` : ''}
  ${eng ? `<div class="notice" role="alert"><h2>背景引擎沒有在執行</h2><p>按鍵現在不會有反應。你的設定都還在。</p><button class="main" data-do="scenario:typical">${ui('refresh-cw', 18)}重新啟動</button></div>` : none ? `<div class="notice"><h2>還沒找到你的裝置</h2><p>把底座的 USB 線接上電腦，這裡會自己亮起來。</p><button class="main" data-do="scenario:all">先用模擬的裝置逛逛</button></div>` : ''}
  <div id="bubble" role="status"></div>
  <footer><span>關掉這個視窗也沒關係，按鍵照樣能用。</span><span class="demo">原型示範<select id="scenario" aria-label="示範狀態">${Object.entries(SCENARIOS).map(([k, s]) => `<option value="${k}" ${S.scenario === k ? 'selected' : ''}>${s.name}</option>`).join('')}</select><label><input type="checkbox" id="todo" ${S.todo ? 'checked' : ''}>標出引擎還沒做的</label></span></footer></main>
  <aside id="panel" aria-label="設定"></aside><div id="toast" role="status"></div>`;
  wireStage(); status(); paint(); panel();
}
function toast(t) { const e = $('#toast'); e.textContent = t; e.classList.add('on'); clearTimeout(S.toastT); S.toastT = setTimeout(() => e.classList.remove('on'), 2600); }

const DO = {
  view: v => { S.view = v; S.sel = null; S.pending = null; S.adv ? shell() : (paint(), panel()); $('#panel').scrollTop = 0; $('#app').classList.toggle('pulse', v === 'which'); },
  sel: select, mode: m => { S.mode = m; S.page = S.cfg.page; S.log = []; if (m === 'try') S.pc.note = ''; else S.pc = freshPc(); shell(); },
  adv: v => { S.adv = v === '1'; S.mode = 'edit'; S.page = S.cfg.page; S.pending = null; S.pick = false; if (S.adv) { S.sel = S.sel || 'k0'; S.view = 'ctl'; S.slot = canTurn(S.sel) ? 'turn' : 'press'; } else { S.sel = null; S.view = 'home'; } shell(); },
  slot: s => { S.slot = s; S.pick = !ctl(S.sel)?.[s]; panel(); }, pick, unpend: () => { S.pending = null; S.pick = true; panel(); }, repick: () => { S.pick = true; panel(); },
  once: () => { const id = S.sel; if (S.slot === 'turn') { for (const i of range(5)) setTimeout(() => tryTurn(id, 1), i * 90); } else tryPress(id); clearTimeout(S.onceT); S.onceT = setTimeout(() => { if (S.mode === 'edit') { S.pc = freshPc(); paint(); } }, 2200); }, // 看完就回到原樣
  param: v => put('press', { a: S.pending || ctl(S.sel).press.a, param: v }),
  web: () => { let v = $('#web').value.trim(); if (v && !/^https?:\/\//.test(v)) v = `https://${v}`; let ok = false; try { ok = /^[^\s]+\.[^\s.]{2,}$/.test(new URL(v).hostname); } catch {} if (!ok) { $('#err').textContent = '這不像網址。網址通常長得像 www.youtube.com'; return; } put('press', { a: 'web', param: v }); },
  rec: () => { const b = $('#rec'); b.classList.add('on'); b.textContent = '正在聽，請按鍵盤…'; S.rec = true; b.focus(); },
  step: (op, x) => { const l = structuredClone(ctl(S.sel).press.param), i = +x; if (op === 'add') l.push({ a: x }); if (op === 'wait') l.push({ wait: 500 }); if (op === 'del') l.splice(i, 1); if (op === 'up') [l[i - 1], l[i]] = [l[i], l[i - 1]]; if (op === 'down') [l[i + 1], l[i]] = [l[i], l[i + 1]]; change(() => { ctl(S.sel).press.param = l; }); },
  icon: n => change(() => { const c = ctl(S.sel); c.icon = n; delete c.anim; }), color: n => change(() => { ctl(S.sel).color = n; }), anim: n => change(() => { ctl(S.sel).anim = n; }),
  screen: n => change(() => { ctl(S.sel).screen = n; }), scene: n => change(() => { pageOf().scene = n; }), lamp: v => change(() => { pageOf().lamp = v; }),
  clear: () => { change(() => { delete pageOf().ctl[S.sel]; S.pick = true; }); toast('這顆鍵清空了，按「復原」可以拿回來'); },
  set: k => { change(() => { for (const i of range(15)) delete pageOf().ctl[`k${i}`]; Object.assign(pageOf().ctl, SETS[k].keys()); }); toast(`已換成「${SETS[k].name}」的按鍵`); },
  page: k => { S.page = S.cfg.page = k; S.pending = null; shell(); }, prog: a => change(() => { pageOf().prog = a; }), unprog: k => change(() => { S.cfg.pages[k].prog = ''; }),
  addpage: () => { const k = `p${Date.now()}`; change(() => { S.cfg.pages[k] = { ...makePage('daily', '', 'plain', '#e9edf5'), name: '新的一組' }; for (const i of range(15)) delete S.cfg.pages[k].ctl[`k${i}`]; S.page = S.cfg.page = k; }, false); shell(); },
  undo: () => { if (!S.undo.length) return; S.cfg = JSON.parse(S.undo.pop()); S.page = S.cfg.page; S.pending = null; S.pick = S.sel ? !ctl(S.sel) : false; shell(); toast('已復原'); },
  ghost: m => { S.ghost = m; S.mode = 'edit'; S.view = 'ghost'; S.sel = null; shell(); }, scenario: k => { S.scenario = k; if (S.sel && isOff(modOf(S.sel))) S.sel = S.adv ? 'k0' : null; if (S.view === 'ghost' || !S.sel) S.view = S.adv ? 'look' : 'home'; shell(); },
  toggle: () => {}, demo: () => toast('原型沒有接這一步')
};
document.addEventListener('focusin', e => { if (e.target.id === 'label') S.typing = null; });
document.addEventListener('click', e => { const b = e.target.closest('[data-do]'); if (!b || b.disabled) return; if (b.classList.contains('toggle')) { const on = b.classList.toggle('on'); b.setAttribute('aria-checked', on); return; } const [f, ...rest] = b.dataset.do.split(':'); f === 'step' ? DO.step(...rest) : DO[f](rest.join(':')); });
document.addEventListener('input', e => { if (e.target.id === 'q') { S.query = e.target.value; $('#blocks').innerHTML = blocksList(); } if (e.target.id === 'label') { const prev = S.undo.length; change(() => { ctl(S.sel).label = e.target.value; }, false); if (S.typing === S.sel && S.undo.length > prev) S.undo.pop(); S.typing = S.sel; } else S.typing = null; });
document.addEventListener('change', e => { if (e.target.id === 'page') DO.page(e.target.value); if (e.target.id === 'scenario') DO.scenario(e.target.value); if (e.target.id === 'todo') { S.todo = e.target.checked; $('#app').classList.toggle('show-todo', S.todo); } });
document.addEventListener('dragstart', e => { const t = e.target.closest?.('[data-drag]'); if (t) { S.dragging = t.dataset.drag; e.dataTransfer.setData('text/plain', t.textContent); } });
document.addEventListener('dragend', () => { S.dragging = null; document.querySelectorAll('.hit.drop').forEach(h => h.classList.remove('drop')); });
document.addEventListener('keydown', e => {
  if (S.rec) { e.preventDefault(); if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return; S.rec = false; const k = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win', e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key].filter(Boolean).join(' + '); return put('press', { a: 'keys', param: k }); }
  if (e.key === 'Escape' && S.mode === 'try') DO.mode('edit');
  if (e.key === 'Enter' && e.target.id === 'web') DO.web();
  if ((e.key === 'Enter' || e.key === ' ') && e.target.closest('.offtag')) { e.preventDefault(); DO.ghost(e.target.closest('.offtag').dataset.do.split(':')[1]); }
});
const grads = Object.entries(COLORS).map(([k, [a, b, c]]) => `<linearGradient id="g-${k}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${a}"/><stop offset=".45" stop-color="${b}"/><stop offset="1" stop-color="${c}"/></linearGradient>`).join('');
const rad = (id, c) => `<radialGradient id="${id}"><stop stop-color="${c}"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient>`;
document.body.insertAdjacentHTML('afterbegin', `<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>${grads}${rad('sc-n1', '#c23aa0')}${rad('sc-n2', '#3157e0')}${rad('sc-n3', '#7a3be0')}
<linearGradient id="sc-dusk" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#1d1b45"/><stop offset=".38" stop-color="#6a3a78"/><stop offset=".62" stop-color="#e07a5f"/><stop offset=".8" stop-color="#f2b46b"/></linearGradient>
<linearGradient id="sc-sea" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#4bb6c9"/><stop offset="1" stop-color="#0b3a62"/></linearGradient>
<linearGradient id="board" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#2b2a32"/><stop offset="1" stop-color="#121116"/></linearGradient>
<filter id="f-glow" x="-25%" y="-25%" width="150%" height="150%"><feGaussianBlur stdDeviation="17"/></filter><filter id="f-shadow" x="-20%" y="-20%" width="140%" height="160%"><feDropShadow dx="0" dy="18" stdDeviation="16" flood-opacity=".6"/></filter>
<filter id="f-pop" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="1.500" stdDeviation="1.600" flood-opacity=".75"/></filter>
<mask id="knobled" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><image href="${DEVICE['knobled-light']}" width="100" height="100"/></mask><mask id="faderled" maskUnits="userSpaceOnUse" x="0" y="0" width="60" height="200"><image href="${DEVICE['faderled-light']}" width="60" height="200"/></mask></defs></svg>`);
shell(); setInterval(paint, 20000);
