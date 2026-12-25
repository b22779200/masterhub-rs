// Draws the base and its modules, and keeps where they sit. The module pictures are HubDeck's
// (MIT, see NOTICE.md). Colours and positions go in SVG attributes: the page's content security
// policy allows no inline styles.
import { ICONS } from './icons.js';
import { MODULES, cid, blockOf } from './model.js';

const COLORS = {
  red: ['#ffb3a8', '#ff5d55', '#a81f2c', '#5a1f2c'], amber: ['#ffe2a6', '#ffa92e', '#a85a00', '#553612'], green: ['#c0f5c9', '#3fce78', '#0d7a47', '#14492f'],
  cyan: ['#b8f3f5', '#2fc4d6', '#0b6f8a', '#124652'], blue: ['#c3d9ff', '#4b8dff', '#1d45b5', '#1c3263'], violet: ['#e0cfff', '#9a6bff', '#5327b8', '#38255f'],
  pink: ['#ffd0e6', '#ff6aae', '#a81e6a', '#562040'], white: ['#ffffff', '#d5d8e0', '#878c9a', '#3a3c45']
};
export const esc = text => String(text ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const range = n => [...Array(n).keys()];
export const icon = (name, size = 20) => `<svg class="ui" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

export function definitions() {
  const stops = Object.entries(COLORS).map(([name, [light, main, dark, back]]) => `<linearGradient id="g-${name}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${light}"/><stop offset=".45" stop-color="${main}"/><stop offset="1" stop-color="${dark}"/></linearGradient><linearGradient id="b-${name}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${back}"/><stop offset="1" stop-color="#0f0e13"/></linearGradient>`).join('');
  return `<svg class="defs" width="0" height="0" aria-hidden="true"><defs>${stops}
<linearGradient id="board" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#2b2a32"/><stop offset="1" stop-color="#121116"/></linearGradient>
<filter id="f-glow" x="-25%" y="-25%" width="150%" height="150%"><feGaussianBlur stdDeviation="17"/></filter>
<filter id="f-shadow" x="-20%" y="-20%" width="140%" height="160%"><feDropShadow dx="0" dy="18" stdDeviation="16" flood-opacity=".6"/></filter>
<filter id="f-pop" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="1.5" stdDeviation="1.6" flood-opacity=".75"/></filter>
<mask id="knobled" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><image href="device/knobled-light.webp" width="100" height="100"/></mask>
<mask id="faderled" maskUnits="userSpaceOnUse" x="0" y="0" width="60" height="200"><image href="device/faderled-light.webp" width="60" height="200"/></mask></defs></svg>`;
}

/* ---------- what is on a key ---------- */
function glyph(name, color) {
  // Filled shapes go first, so that they do not cover the lines.
  const parts = ICONS[name].match(/<[^>]+>/g).sort((a, b) => b.startsWith('<rect') - a.startsWith('<rect')).join('');
  const body = parts.replace(/<(rect|circle|ellipse|polygon) /g, `<$1 fill="url(#g-${color})" `).replace(/<path d="([^"]*[zZ])"/g, `<path fill="url(#g-${color})" d="$1"`);
  return `<g fill="none" stroke="${COLORS[color][0]}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g>`;
}
/** 72 × 72. `pc` is the simulated computer while trying. `picture`: the id of an uploaded picture. */
export function face(binding, pc, picture) {
  if (!binding) return '<rect width="72" height="72" fill="#111015"/>';
  if (picture) return `<rect width="72" height="72" fill="#000"/><foreignObject width="72" height="72" data-picture="${esc(picture)}"></foreignObject>`;
  const block = blockOf(binding.action), { action } = binding;
  let { icon: name, color } = block, label = binding.label, on = false;
  if (pc) {
    if (block.id === 'play' && pc.playing) { name = 'pause'; on = true; }
    if (block.id === 'mute' && pc.muted['電腦']) { color = 'red'; on = true; }
    if (block.id === 'mic' && pc.muted['麥克風']) { name = 'mic-off'; color = 'white'; on = true; }
    if (/-(start|toggle)_stream$/.test(block.id) && pc.live || /-(start|toggle)_record$/.test(block.id) && pc.record) on = true;
    if (action.payload?.scene && action.payload.scene === pc.scene) on = true;
  }
  const units = [...label].reduce((n, c) => n + (c.charCodeAt(0) > 255 ? 1 : .58), 0);
  const shown = units > 8 ? `${[...label].slice(0, 7).join('')}…` : label, size = Math.min(13, 62 / Math.max(1, Math.min(units, 8)));
  return `<rect width="72" height="72" fill="url(#b-${color})"/>${on ? `<rect width="72" height="72" fill="${COLORS[color][1]}" opacity=".4"/>` : ''}<g filter="url(#f-pop)"><g transform="translate(${label ? '19 10) scale(1.42' : '14 14) scale(1.85'})">${glyph(name, color)}</g></g>${label ? `<text x="36" y="62" text-anchor="middle" font-size="${size.toFixed(1)}" class="face-label">${esc(shown)}</text>` : ''}`;
}
export const chip = (binding, size, pc, picture) => `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true">${face(binding, pc, picture)}</svg>`;
export const blockChip = (block, size) => `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true"><rect width="72" height="72" fill="url(#b-${block.color})"/><g transform="translate(14 14) scale(1.85)">${glyph(block.icon, block.color)}</g></svg>`;
const KEY = i => [50.5 + (i % 5) * 61.5, 53.5 + Math.floor(i / 5) * 62];
export function miniDeck(bindings) {
  return `<svg class="mini" viewBox="0 0 299 177" aria-hidden="true"><rect width="299" height="177" fill="#08080a"/>${range(15).map(i => { const [x, y] = KEY(i); return `<svg x="${x - 50.5}" y="${y - 53.5}" width="53" height="53" viewBox="0 0 72 72">${face(bindings.find(b => b.model === 'M4315' && b.control_index === i))}</svg>`; }).join('')}</svg>`;
}

/* ---------- where the modules sit: one base, 6 × 4 cells lying down or 4 × 6 standing ---------- */
// The engine knows which modules are connected, not where they sit, so the user arranges them.
//   at: the last place of every module, kept while it is away
//   shown: what is on the base now
//   preview: put on the base by the user although it is not connected
//   off: connected, but taken off by the user
const STORE = 'masterhub.layout.v1';
export const grid = layout => layout.standing ? [4, 6] : [6, 4];
export const defaultLayout = () => ({ standing: false, at: { M032LE: [0, 0], M4315: [0, 1], M003K: [4, 0], M131E: [4, 2] }, shown: [], preview: [], off: [] });
const fits = (layout, model, [x, y]) => { const [cols, rows] = grid(layout), { w, h } = MODULES[model]; return x >= 0 && y >= 0 && x + w <= cols && y + h <= rows; };
const overlap = (a, [ax, ay], b, [bx, by]) => ax < bx + MODULES[b].w && bx < ax + MODULES[a].w && ay < by + MODULES[b].h && by < ay + MODULES[a].h;
/** The modules on the base that are in the way of `model` at this place. */
export const inTheWay = (layout, model, at) => layout.shown.filter(other => other !== model && overlap(model, at, other, layout.at[other]));
const free = (layout, model, at) => fits(layout, model, at) && !inTheWay(layout, model, at).length;
export function freePlace(layout, model) {
  const [cols, rows] = grid(layout);
  return range(rows).flatMap(y => range(cols).map(x => [x, y])).find(at => free(layout, model, at)) || null;
}
const drop = (list, model) => list.filter(m => m !== model);
export function takeOffBase(layout, model, connected) {
  layout.shown = drop(layout.shown, model); layout.preview = drop(layout.preview, model);
  if (connected.has(model) && !layout.off.includes(model)) layout.off.push(model);
}
/** Puts a module on a place that is free. */
export function putOnBase(layout, model, at, connected) {
  layout.at[model] = at; layout.shown = [...drop(layout.shown, model), model]; layout.off = drop(layout.off, model); layout.preview = drop(layout.preview, model);
  if (!connected.has(model)) layout.preview.push(model);
}
/** Puts a module where others sit. Those move to where it came from or to another free place, or come off. */
export function exchange(layout, model, at, connected) {
  const from = layout.shown.includes(model) ? layout.at[model] : null, others = inTheWay(layout, model, at), result = { moved: [], off: [] };
  layout.shown = layout.shown.filter(m => !others.includes(m)); putOnBase(layout, model, at, connected);
  for (const other of others) {
    const place = from && free(layout, other, from) ? from : freePlace(layout, other);
    if (place) { layout.at[other] = place; layout.shown.push(other); result.moved.push(other); } else { takeOffBase(layout, other, connected); result.off.push(other); }
  }
  return result;
}
/** Follows what is connected without moving what the user has arranged. */
export function settle(layout, connected) {
  const result = { placed: [], noRoom: [], gone: layout.shown.filter(m => !connected.has(m) && !layout.preview.includes(m)) };
  layout.shown = layout.shown.filter(m => !result.gone.includes(m)); layout.preview = layout.preview.filter(m => !connected.has(m)); layout.off = layout.off.filter(m => connected.has(m));
  for (const model of Object.keys(MODULES)) {
    if (!connected.has(model) || layout.shown.includes(model) || layout.off.includes(model)) continue;
    const place = layout.at[model] && free(layout, model, layout.at[model]) ? layout.at[model] : freePlace(layout, model);
    if (place) { layout.at[model] = place; layout.shown.push(model); result.placed.push(model); } else result.noRoom.push(model);
  }
  return result;
}
export function turnBase(layout, connected) {
  const models = [...layout.shown].sort((a, b) => MODULES[b].w - MODULES[a].w || layout.at[a][1] - layout.at[b][1] || layout.at[a][0] - layout.at[b][0]), left = [];
  layout.standing = !layout.standing; layout.at = {}; layout.shown = [];
  for (const model of models) { const place = freePlace(layout, model); if (place) { layout.at[model] = place; layout.shown.push(model); } else { takeOffBase(layout, model, connected); left.push(model); } }
  return left;
}
export function loadLayout() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE)), layout = { ...defaultLayout(), standing: saved.standing === true, at: {} };
    for (const [model, at] of Object.entries(saved.at)) if (MODULES[model] && Array.isArray(at) && at.every(Number.isInteger) && fits(layout, model, at)) layout.at[model] = at;
    for (const model of saved.shown) if (layout.at[model] && !layout.shown.includes(model) && free(layout, model, layout.at[model])) layout.shown.push(model);
    for (const list of ['preview', 'off']) layout[list] = saved[list].filter(model => MODULES[model]);
    return layout;
  } catch { return defaultLayout(); }
}
export function saveLayout(layout) { try { localStorage.setItem(STORE, JSON.stringify(layout)); return true; } catch { return false; } }

/* ---------- the picture ---------- */
const KNOBS = [[52.5, 63.4], [147.5, 63.4], [100, 137.2]];
const picture = (file, w, h) => `<image href="device/${file}-0.webp" width="${w}" height="${h}" preserveAspectRatio="none"/>`;
const FILES = { M4315: 'keys', M032LE: 'rollers', M003K: 'knobs', M131E: 'dial', M005S: 'faders' };
const caption = (x, y, text, color = '#e9e6ee', size = 13) => `<text x="${x}" y="${y}" text-anchor="middle" font-size="${size}" class="cap" fill="${color}">${esc([...text].length > 7 ? `${[...text].slice(0, 6).join('')}…` : text)}</text>`;
function hits(model) {
  const hit = (index, shape) => `<g class="hit" data-c="${cid(model, index)}" tabindex="0" role="button">${shape('ring')}${shape('area')}</g>`;
  if (model === 'M4315') return range(15).map(i => { const [x, y] = KEY(i); return hit(i, c => `<rect class="${c}" x="${x - 3}" y="${y - 3}" width="59" height="59" rx="13"/>`); }).join('');
  if (model === 'M003K') return KNOBS.map(([x, y], i) => hit(i, c => `<circle class="${c}" cx="${x}" cy="${y}" r="31"/>`)).join('');
  if (model === 'M131E') return hit(0, c => `<circle class="${c}" cx="100" cy="100" r="86"/>`);
  if (model === 'M032LE') return [45, 217].map((x, i) => hit(i, c => `<rect class="${c}" x="${x - 5}" y="25" width="148" height="50" rx="10"/>`)).join('');
  return range(5).map(i => hit(i, c => `<rect class="${c}" x="${28 + i * 72}" y="18" width="56" height="164" rx="12"/>`)).join('');
}
function hold(model) {
  const { name, w, h } = MODULES[model];
  return `<g class="hold" data-hold="${model}" tabindex="0" role="button" aria-label="${name}，按 Enter 或方向鍵選新位置，按 Delete 拿下來"><rect x="7" y="7" width="${w * 100 - 14}" height="${h * 100 - 14}" rx="17"/><text x="${w * 50}" y="${h * 50 + 6}">${name}</text></g><g class="takeoff" data-off="${model}" role="button" tabindex="0" aria-label="把${name}拿下來"><circle cx="${w * 100 - 24}" cy="24" r="15"/><path transform="translate(${w * 100 - 34} 14) scale(.83)" d="M18 6 6 18M6 6l12 12"/></g>`;
}
// The state is written out and has a shape of its own, so that it does not depend on colour.
export const STATES = { on: ['✓', '已接上'], preview: ['◌', '只是預覽'], simulated: ['✓', '模擬的'], unknown: ['?', '無法確認'] };
const tag = state => { const [sign, text] = STATES[state], width = [...text].length * 12.5 + 30; return `<g class="tag ${state}" transform="translate(12 1)"><g><rect width="${width}" height="21" rx="10.5"/><text x="${width / 2}" y="15.2">${sign} ${text}</text></g></g>`; };
/** The base with what is on it. `stateOf` names the state of a module; `arranging` swaps the controls for handles; `placing`: a module looks for a place. */
export function drawBase(layout, stateOf, arranging, placing) {
  const [cols, rows] = grid(layout), [w, h] = [cols * 100, rows * 100];
  const rim = (d, rx, more) => `<rect x="${-d}" y="${-d}" width="${w + 2 * d}" height="${h + 2 * d}" rx="${rx}" ${more}/>`;
  const cells = range(cols * rows).map(i => `<rect class="cell" x="${(i % cols) * 100 + 8}" y="${Math.floor(i / cols) * 100 + 8}" width="84" height="84" rx="12"/>`).join('');
  return `<svg id="deck" class="${arranging ? 'arranging' : ''}" viewBox="-46 -38 ${w + 92} ${h + 78}" role="group" aria-label="${arranging ? '排模組位置' : '你的裝置'}">
${rim(20, 30, 'class="glow" filter="url(#f-glow)"')}${rim(20, 30, 'fill="url(#board)" filter="url(#f-shadow)"')}${rim(18.5, 28.5, 'class="rim"')}${rim(7, 19, 'fill="#060608"')}${cells}
${Object.keys(MODULES).filter(m => layout.shown.includes(m)).map(model => { const [x, y] = layout.at[model], state = stateOf(model); return `<g class="mod ${state}" id="m-${model}" data-model="${model}" transform="translate(${x * 100} ${y * 100})"><g class="art"><g class="under"></g>${picture(FILES[model], MODULES[model].w * 100, MODULES[model].h * 100)}<g class="over"></g></g>${state === 'preview' ? `<rect class="outline" x="5" y="5" width="${MODULES[model].w * 100 - 10}" height="${MODULES[model].h * 100 - 10}" rx="17"/>` : ''}${arranging ? hold(model) : hits(model)}${tag(state)}</g>`; }).join('')}<rect id="landing" rx="17" visibility="hidden"/>${placing ? `<rect id="placer" width="${w}" height="${h}" tabindex="0" role="application" aria-label="幫${MODULES[placing].name}選位置。用方向鍵移動，按 Enter 放下，按 Esc 取消"/>` : ''}</svg>`;
}
/** A small picture for a module that is not on the base. */
export const moduleThumb = model => { const { w, h } = MODULES[model], k = 26; return `<svg class="thumb" width="${w * k}" height="${h * k}" viewBox="0 0 ${w * 100} ${h * 100}" aria-hidden="true">${picture(FILES[model], w * 100, h * 100)}${model === 'M005S' ? range(5).map(i => `<g transform="translate(${31 + i * 72} 82)">${picture('fadercap', 50, 36)}</g>`).join('') : ''}</svg>`; };

/** Redraws only what changes. `view`: { find, pc, turns, faders, pictureOf, editing } */
export function paint(root, view) {
  const put = (model, part, html) => { const e = root.querySelector(`#m-${model} .${part}`); if (e && e.drawn !== html) { e.innerHTML = html; e.drawn = html; } };
  const light = b => COLORS[b ? blockOf(b.action).color : 'white'], text = b => b ? b.label || blockOf(b.action).name : '';
  const turn = id => (view.turns[id] || 0) * 14;
  put('M4315', 'under', range(15).map(i => { const [x, y] = KEY(i), id = cid('M4315', i); return `<svg x="${x}" y="${y}" width="53" height="53" viewBox="0 0 72 72">${face(view.find(id), view.pc, view.pictureOf(id))}</svg>`; }).join(''));
  put('M4315', 'over', view.editing ? range(15).filter(i => !view.find(cid('M4315', i))).map(i => { const [x, y] = KEY(i); return `<g class="addkey" transform="translate(${x + 17.5} ${y + 17.5}) scale(.75)">${ICONS.plus}</g>`; }).join('') : '');
  const dial = cid('M131E', 0), db = view.find(dial);
  put('M131E', 'under', `<circle cx="100" cy="100" r="51" fill="#111015"/>${db ? `<svg x="49" y="49" width="102" height="102" viewBox="0 0 72 72">${face(db, view.pc, view.pictureOf(dial)).replaceAll('y="62"', 'y="58"')}</svg>` : view.editing ? `<g class="addkey" transform="translate(82 82) scale(1.5)">${ICONS.plus}</g>` : ''}`);
  put('M131E', 'over', `<rect x="98.5" y="18" width="3" height="8" rx="1.5" fill="#fff" opacity=".85" transform="rotate(${turn(dial)} 100 100)"/>`);
  put('M003K', 'over', KNOBS.map(([x, y], i) => { const id = cid('M003K', i), b = view.find(id); return `<g transform="translate(${x - 50} ${y - 50})" mask="url(#knobled)" opacity="${b ? 1 : .35}"><rect width="100" height="100" fill="${light(b)[1]}"/></g><line x1="${x}" y1="${y - 8}" x2="${x}" y2="${y - 16}" stroke="#fff" stroke-width="2.2" stroke-linecap="round" transform="rotate(${turn(id)} ${x} ${y})"/>${caption(x, y + 45, text(b) || (view.editing ? '還沒設定' : ''), light(b)[0])}`; }).join(''));
  put('M032LE', 'over', [45, 217].map((x, i) => { const id = cid('M032LE', i), phase = (((view.turns[id] || 0) * .2) % 1 + 1) % 1; return `<path stroke="#fff" stroke-opacity=".13" d="${range(14).map(n => 50 + 18 * Math.sin(-Math.PI / 2 + (n + phase) * Math.PI / 14)).filter(y => y > 33 && y < 67).map(y => `M${x + 1} ${y.toFixed(1)}h136`).join('')}"/>${caption(x + 69, 55, text(view.find(id)) || (view.editing ? '還沒設定' : ''), '#e9e6ee', 14)}`; }).join(''));
  put('M005S', 'over', range(5).map(i => { const id = cid('M005S', i), b = view.find(id), x = 56 + i * 72, y = 156 - 1.14 * (view.faders[id] ?? 50); return `<clipPath id="fc${i}"><rect x="${x - 30}" y="${y}" width="60" height="${200 - y}"/></clipPath><g clip-path="url(#fc${i})" opacity="${b ? 1 : .35}"><g transform="translate(${x - 30} 0)" mask="url(#faderled)"><rect width="60" height="200" fill="${light(b)[1]}"/></g></g><rect x="${x - 22}" y="${y - 11}" width="44" height="28" rx="10" fill="#000" opacity=".35"/><g transform="translate(${x - 25} ${y - 18.5})">${picture('fadercap', 50, 36)}</g>${caption(x, 186, text(b) || (view.editing ? '還沒設定' : ''), light(b)[0], 12.5)}`; }).join(''));
}
