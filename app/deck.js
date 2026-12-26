// Clean-room vector hardware. Live faces, lighting and interaction layers stay independent.
import { T } from './lang.js';
import { ICONS } from './icons.js';
import { KEY_STYLES, keyArt } from './key-art.js';
import { MOTION, keyMotion } from './motion-art.js';
import { MODULES, KNOB_PLACES, USUAL_ART, cid, blockOf, nameOn } from './model.js';
import { placesOf, sizeOf, distance } from './mount.js';
import { SPEC, controlsOf, controlAt, hardwareDefinitions, moduleBody, coverGlass, flutes, faderCap, baseHardware, basePorts } from './device-svg.js';

export const COLORS = {
  red: ['#ffb3a8', '#ff5d55', '#a81f2c', '#5a1f2c'], amber: ['#ffe2a6', '#ffa92e', '#a85a00', '#553612'], green: ['#c0f5c9', '#3fce78', '#0d7a47', '#14492f'],
  cyan: ['#b8f3f5', '#2fc4d6', '#0b6f8a', '#124652'], blue: ['#c3d9ff', '#4b8dff', '#1d45b5', '#1c3263'], violet: ['#e0cfff', '#9a6bff', '#5327b8', '#38255f'],
  pink: ['#ffd0e6', '#ff6aae', '#a81e6a', '#562040'], white: ['#ffffff', '#d5d8e0', '#878c9a', '#3a3c45']
};
export const esc = text => String(text ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const range = n => [...Array(n).keys()];
export const icon = (name, size = 20) => `<svg class="ui" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

export function definitions() {
  const stops = Object.entries(COLORS).map(([name, [light, main, dark, back]]) => `<linearGradient id="g-${name}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${light}"/><stop offset=".45" stop-color="${main}"/><stop offset="1" stop-color="${dark}"/></linearGradient><linearGradient id="b-${name}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${back}"/><stop offset="1" stop-color="#0f0e13"/></linearGradient>`).join('');
  return `<svg class="defs" width="0" height="0" aria-hidden="true"><defs><marker id="way-end" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="4.5" markerHeight="4.5" orient="auto"><path d="M0 0 10 5 0 10z" fill="#f4f2f7"/></marker>${stops}
<linearGradient id="g-rainbow"><stop stop-color="#ff3030"/><stop offset=".2" stop-color="#ffb000"/><stop offset=".4" stop-color="#30e050"/><stop offset=".6" stop-color="#20c8ff"/><stop offset=".8" stop-color="#6040ff"/><stop offset="1" stop-color="#ff30b0"/></linearGradient>
<linearGradient id="darker" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#000" stop-opacity="0"/><stop offset="1" stop-opacity=".55"/></linearGradient>
<linearGradient id="shade" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#000" stop-opacity="0"/><stop offset=".5" stop-opacity=".6"/><stop offset="1" stop-opacity=".8"/></linearGradient>
<linearGradient id="board" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#2b2a32"/><stop offset="1" stop-color="#121116"/></linearGradient>
<filter id="f-glow" x="-25%" y="-25%" width="150%" height="150%"><feGaussianBlur stdDeviation="17"/></filter>
<filter id="f-shadow" x="-20%" y="-20%" width="140%" height="160%"><feDropShadow dx="0" dy="18" stdDeviation="16" flood-opacity=".6"/></filter>
<filter id="f-pop" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="1.5" stdDeviation="1.6" flood-opacity=".75"/></filter>
${hardwareDefinitions()}</defs></svg>`;
}

/* ---------- what is on a key ---------- */
function glyph(name, color) {
  // Filled shapes go first, so that they do not cover the lines.
  const parts = ICONS[name].match(/<[^>]+>/g).sort((a, b) => b.startsWith('<rect') - a.startsWith('<rect')).join('');
  const body = parts.replace(/<(rect|circle|ellipse|polygon) /g, `<$1 fill="url(#g-${color})" `).replace(/<path d="([^"]*[zZ])"/g, `<path fill="url(#g-${color})" d="$1"`);
  return `<g fill="none" stroke="${COLORS[color][0]}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g>`;
}
const wideLetter = c => c.charCodeAt(0) > 0x2e7f, lettersWide = text => [...text].reduce((n, c) => n + (wideLetter(c) ? 1 : .58), 0);
/** The whole text if it is not wider than `most` Chinese letters; if it is, `kept` of it. */
function cutText(text, most, kept) {
  if (lettersWide(text) <= most) return text;
  let shown = ''; for (const c of text) { if (lettersWide(shown + c) > kept) break; shown += c; }
  return `${shown.trim()}…`;
}
/** What of a name fits on a key, and how big. */
export function labelOnFace(label) {
  const units = lettersWide(label);
  return { shown: cutText(label, 8, 7), size: Math.min(13, 62 / Math.max(1, Math.min(units, 8))).toFixed(1) };
}
/** Where the name of a key goes, on 72 × 72: its lines from top to bottom, and how big. `style`: what the user has chosen (`FaceStyle` in hub-flow). */
export function nameLayout(label, style, spot) {
  const { size, place } = style || {}, width = lettersWide, room = spot?.maxWidth || 64;
  if (place === 'only') {
    // As many lines as make it biggest. Words stay whole; Chinese and Japanese can end a line anywhere.
    const letters = [...label].slice(0, 16).join('').match(/[^\s\u2e80-\uffff]+\s*|[\s\S]/gu) || [], most = { small: 13, large: 30 }[size] || 21, split = n => { const total = width(letters.join('')), lines = ['']; let used = 0; for (const c of letters) { if (used >= total * lines.length / n - .01 && lines.length < n) lines.push(''); lines[lines.length - 1] += c; used += width(c); } return lines.map(line => line.trim()).filter(Boolean); };
    const best = [1, 2, 3].map(n => { const lines = split(n); return { lines, size: Math.min(most, room / Math.max(1, ...lines.map(width)), (spot ? room : 62) / 1.18 / Math.max(1, lines.length)) }; }).reduce((a, b) => b.size > a.size + .5 ? b : a);
    return { size: best.size.toFixed(1), lines: best.lines.map((text, i) => ({ text, y: +(36 + best.size * (.36 + (i - (best.lines.length - 1) / 2) * 1.18)).toFixed(1) })) };
  }
  const { shown, size: usual } = labelOnFace(label), fits = Math.min(8, Math.max(1, width(shown)));
  const real = size === 'small' ? Math.min(9.5, usual) : size === 'large' ? Math.min(17, 68 / fits) : Number(usual);
  if (spot) { const small = Math.min(real, room / fits); return { size: small.toFixed(1), lines: [{ text: shown, y: +(spot.y - (13 - small) * .3).toFixed(1) }] }; }
  return { size: real.toFixed(1), lines: [{ text: shown, y: place === 'top' ? +(9 + real * .72).toFixed(1) : 62 }] };
}
const nameSvg = (label, style) => { if (!label) return ''; const { size, lines } = nameLayout(label, style); return lines.map(({ text, y }) => `<text x="36" y="${y}" text-anchor="middle" font-size="${size}" class="face-label">${esc(text)}</text>`).join(''); };
/* The styles of `key-art.js`. One is in use for all keys; 'plain' is the look from before there were any. */
export const ARTS = [...KEY_STYLES.map(({ id }) => id), 'plain'];
let art = USUAL_ART;
export const useArt = name => { art = ARTS.includes(name) ? name : USUAL_ART; return art; };
const drawnArt = new Map();
/** Everything of a key but its name, 72 × 72, and where the name goes. The same as on the device. */
export function artOf(binding, name, color, label, on = false, style = art) {
  const { back = null, place } = binding.style || {}, round = binding.model === 'M131E', spot = !label ? 'none' : place || 'bottom', key = [style, name, color, back, spot, round, on].join('~');
  if (!drawnArt.has(key)) {
    // Every picture of its own has names of its own, so that several fit on one page.
    const part = keyArt({ style, icon: name, color, back: back && `#${back}`, place: spot, round, on, fallback: ICONS[name], uid: `k${drawnArt.size}-` });
    drawnArt.set(key, { svg: `<defs>${part.defs}</defs><rect width="72" height="72" fill="#111015"/>${part.back}${part.icon}`, text: part.text });
  }
  return drawnArt.get(key);
}
/** Every picture of a key in a style that moves, and where the name goes. */
export function reelOf(binding, name, color, label, style = art) {
  const { back = null, place } = binding.style || {}, spot = !label ? 'none' : place || 'bottom', own = { style, icon: name, color, back: back && `#${back}`, place: spot, on: false };
  const part = keyArt({ ...own, round: false, fallback: ICONS[name], uid: 'reel-' });
  const svgs = range(MOTION[style].keyFrames).map(frame => {
    const m = keyMotion({ ...own, frame, uid: `reel${frame}-` });
    // The names of the drawing would be there once for each picture.
    const mine = text => text.replaceAll('reel-', `reel${frame}k-`);
    return `<defs>${mine(part.defs)}${m.defs}</defs><rect width="72" height="72" fill="#111015"/>${mine(part.back)}${m.under}<g transform="${m.transform}">${mine(part.icon)}</g>${m.over}`;
  });
  return { svgs, text: part.text };
}
/** An icon as it looks on a key, without a name. */
export const iconChip = (name, color, size, style = art) => `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true">${style === 'plain' ? `<rect width="72" height="72" fill="url(#b-${color})"/><g transform="translate(14 14) scale(1.85)">${glyph(name, color)}</g>` : artOf({}, name, color, '', false, style).svg}</svg>`;
export const currentArt = () => art;
/** What is behind the icon when the user has chosen a colour: from it to a darker one. */
export const backTones = back => [`#${back}`, `#${[0, 2, 4].map(i => Math.round(parseInt(back.slice(i, i + 2), 16) * .45).toString(16).padStart(2, '0')).join('')}`];
/** Where the icon goes: [x, y, scale], or null for none. */
export const iconPlace = (label, style) => !label ? [14, 14, 1.85] : style?.place === 'only' ? null : style?.place === 'top' ? [19, 26, 1.42] : [19, 10, 1.42];
/** The shade under a name on a picture: [top, height, stops from top to bottom]. */
export const shadeOf = style => style?.place === 'only' ? [0, 72, [[0, .5], [1, .5]]] : style?.place === 'top' ? [0, 30, [[0, .8], [.5, .6], [1, 0]]] : [42, 30, [[0, 0], [.5, .6], [1, .8]]];
// The screen of the dial is round: what is drawn on it is smaller, so that the edge cuts nothing off.
const within = (binding, html) => binding.model === 'M131E' ? `<g transform="translate(7.2 7.2) scale(.8)">${html}</g>` : html;
const shadeSvg = style => style?.place === 'only' ? '<rect width="72" height="72" fill="#000" opacity=".5"/>' : style?.place === 'top' ? '<rect width="72" height="30" fill="url(#shade)" transform="rotate(180 36 15)"/>' : '<rect y="42" width="72" height="30" fill="url(#shade)"/>';
/** 72 × 72. `shown`: the picture of a value that the key shows instead, as the engine draws it; 'dark' for none. `pc` is the simulated computer while trying. `picture`: the id of an uploaded picture. */
export function face(binding, pc, picture, timer, shown, look = art) {
  if (shown && !timer) return `<rect width="72" height="72" fill="#111015"/>${shown === 'dark' ? '' : `<foreignObject width="72" height="72" data-picture="${esc(shown)}"></foreignObject>`}`;
  if (!binding) return '<rect width="72" height="72" fill="#111015"/>';
  if (timer) {
    const tone = timer.phase === 'flashing' ? 'red' : timer.phase === 'paused' ? 'white' : 'amber';
    const accent = timer.phase === 'flashing' ? '#ff5d55' : timer.phase === 'paused' ? '#ffa92e' : '#ffb057';
    const sub = timer.phase === 'flashing' ? T('時間到') : timer.phase === 'paused' ? T('已暫停') : timer.phase === 'counting' ? T('計時中') : T('倒數中');
    const mark = timer.phase === 'paused'
      ? `<rect x="31" y="9" width="3.5" height="9" rx="1" fill="${accent}"/><rect x="37.5" y="9" width="3.5" height="9" rx="1" fill="${accent}"/>`
      : `<circle cx="36" cy="13.5" r="3.8" fill="${accent}"/>`;
    return `<rect width="72" height="72" fill="url(#b-${tone})"/><rect x="1.5" y="1.5" width="69" height="69" fill="none" stroke="${accent}" stroke-width="${timer.phase === 'flashing' ? 3 : 1.5}" opacity=".85"/>${within(binding, `${mark}<text x="36" y="42" text-anchor="middle" font-size="18" font-weight="700" fill="#f4f1ec">${esc(timer.display)}</text><text x="36" y="60" text-anchor="middle" font-size="11.5" class="face-label">${sub}</text>`)}`;
  }
  if (picture) return `<rect width="72" height="72" fill="#000"/><foreignObject width="72" height="72" data-picture="${esc(picture)}"></foreignObject>${nameOn(binding) ? `${shadeSvg(binding.style)}${within(binding, nameSvg(nameOn(binding), binding.style))}` : ''}`;
  const block = blockOf(binding.action), { action } = binding;
  const { style } = binding;
  let { icon: name, color } = block, label = nameOn(binding), on = false;
  if (ICONS[style?.icon]) name = style.icon; if (style?.back) color = 'white';
  if (pc) {
    if (block.id === 'play' && pc.playing) { name = 'pause'; on = true; }
    if (block.id === 'mute' && pc.muted[T('電腦')]) { color = 'red'; on = true; }
    if (block.id === 'mic' && pc.muted[T('麥克風')]) { name = 'mic-off'; color = 'white'; on = true; }
    if (/-(start|toggle)_stream$/.test(block.id) && pc.live || /-(start|toggle)_record$/.test(block.id) && pc.record) on = true;
    if (action.payload?.scene && action.payload.scene === pc.scene) on = true;
  }
  if (look !== 'plain') {
    const { svg, text } = artOf(binding, name, block.color, label, on, look);
    if (!label) return svg;
    const { size, lines } = nameLayout(label, style, text);
    return `${svg}${lines.map(({ text: line, y }) => `<text x="36" y="${y}" text-anchor="middle" font-size="${size}" font-weight="700" fill="${text.fill}">${esc(line)}</text>`).join('')}`;
  }
  const own = style?.back && backTones(style.back)[0], at = iconPlace(label, style);
  return `${own ? `<rect width="72" height="72" fill="${own}"/><rect width="72" height="72" fill="url(#darker)"/>` : `<rect width="72" height="72" fill="url(#b-${color})"/>`}${on ? `<rect width="72" height="72" fill="${COLORS[color][1]}" opacity=".4"/>` : ''}${within(binding, `${at ? `<g filter="url(#f-pop)"><g transform="translate(${at[0]} ${at[1]}) scale(${at[2]})">${glyph(name, color)}</g></g>` : ''}${nameSvg(label, style)}`)}`;
}
export const chip = (binding, size, pc, picture) => `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true">${face(binding, pc, picture)}</svg>`;
export const blockChip = (block, size) => art !== 'plain' ? iconChip(block.icon, block.color, size) : `<svg class="chip" width="${size}" height="${size}" viewBox="0 0 72 72" aria-hidden="true"><rect width="72" height="72" fill="url(#b-${block.color})"/><g transform="translate(14 14) scale(1.85)">${glyph(block.icon, block.color)}</g></svg>`;
/** What the screen dial shows by itself, 240 × 240, laid out as gauges.rs does it. `reading`: from `readingOf` in model.js. */
export function dialFace(reading) {
  const TONES = { soft: '#b4b0bd', cyan: '#2fc4d6', green: '#3fce78', amber: '#ffa92e', red: '#ff5d55' }, text = (x, y, size, words, fill = '#f4f1ec', anchor = 'middle') => `<text x="${x}" y="${y}" text-anchor="${anchor}" font-size="${size}" font-weight="600" fill="${fill}">${esc(words)}</text>`;
  const point = turn => { const a = (turn - 135) * Math.PI / 180; return `${(120 + 106 * Math.sin(a)).toFixed(1)} ${(120 - 106 * Math.cos(a)).toFixed(1)}`; }, arc = (percent, color) => `<path d="M${point(0)}A106 106 0 ${percent * 2.7 > 180 ? 1 : 0} 1 ${point(percent * 2.7)}" fill="none" stroke="${color}" stroke-width="12" stroke-linecap="round"/>`;
  let inside;
  if (reading.nowPlaying) {
    // Drawn by the engine for the dial itself; song.js plays it here.
    inside = '<foreignObject width="240" height="240" data-song></foreignObject>';
  } else if (reading.calling && reading.lit) {
    inside = `<circle cx="120" cy="120" r="117" fill="${TONES.amber}"/>` + text(120, 142, 168 / reading.text.length, reading.text, '#111015') + text(120, 199, 26, reading.word, '#111015') + (reading.note ? text(120, 74, 26, reading.note, '#111015') : '');
  } else if (reading.resetsAt) {
    inside = text(120, 55, 26, reading.word, reading.hue || TONES.soft) + reading.resetsAt.map((one, i) => text(26, 106 + i * 52, 26, one.word, TONES.soft, 'start') + text(214, 110 + i * 52, Math.min(37, 180 / one.text.length), one.text, undefined, 'end')).join('') + text(120, 205, 26, T('重置'), TONES.soft);
  } else if (reading.all) {
    const many = reading.all.length > 2, step = many ? 42 : 60;
    inside = text(120, 45, 26, reading.word, TONES.soft) + reading.all.map((one, i) => { const y = 54 + i * step, name = [...one.word].slice(0, 7).join(''); return text(26, y + 33, 24, name, one.hue, 'start') + text(214, y + (many ? 36 : 43), many ? 30 : 37, one.text, TONES[one.ink], 'end') + (many ? '' : `<rect x="26" y="${y + 53}" width="188" height="8" fill="#33313c"/><rect x="26" y="${y + 53}" width="${1.88 * one.level}" height="8" fill="${TONES[one.color]}"/>`); }).join('') + text(120, 211, 26, reading.below, TONES.soft);
  } else if (reading.limit || reading.both) {
    const resets = y => reading.resets ? text(118, y + 25, 23, reading.resets, TONES.soft, 'end') + text(124, y + 24, 20, T('後重置'), TONES.soft, 'start') : '', bar = (y, level, color) => `<rect x="26" y="${y}" width="188" height="8" fill="#33313c"/><rect x="26" y="${y}" width="${1.88 * level}" height="8" fill="${TONES[color]}"/>`;
    inside = reading.limit ? arc(100, '#33313c') + (reading.level > 0 ? arc(reading.level, TONES[reading.color]) : '') + text(120, 61, 26, reading.word, reading.hue || TONES.soft) + text(120, 136, 76, reading.text, TONES[reading.ink]) + text(120, 173, 26, reading.below) + resets(186)
      : text(120, 45, 26, reading.word, reading.hue || TONES.soft) + reading.both.map((one, i) => { const y = 54 + i * 60; return text(26, y + 39, 26, one.word, TONES.soft, 'start') + text(214, y + 43, 37, one.text, TONES[one.ink], 'end') + bar(y + 53, one.level, one.color); }).join('') + resets(178);
  } else {
    const singleSize = /[^\x00-\x7f°]/.test(reading.text ?? '') ? 168 / reading.text.length : String(reading.text ?? '').length > 6 ? 28 : String(reading.text ?? '').length > 4 ? 52 : 76;
    inside = reading.time ? text(120, 68, 26, reading.day, TONES.soft) + text(120, 146, 74, reading.time) + text(120, 198, 30, reading.date, TONES.soft)
      : reading.two ? reading.two.map(({ word, text: words, color }, i) => text(36, 92 + i * 74, 22, word, TONES.soft, 'start') + text(148, 104 + i * 74, 56, words, TONES[color])).join('')
        : reading.bare ? (reading.note ? text(120, 53, 26, reading.word, TONES[reading.tone] || (reading.tone ? undefined : TONES.soft)) + text(120, 134, 76, reading.text) + text(120, 195, 26, reading.note, TONES.soft) : text(120, 134, 76, reading.text) + text(120, 187, 26, reading.word, TONES.soft)) : (reading.note ? text(120, 74, 26, reading.note, TONES.soft) : '') + arc(100, '#33313c') + (reading.level > 0 ? arc(Math.min(100, reading.level), TONES[reading.color]) : '') + text(120, 142, singleSize, reading.text, TONES[reading.ink]) + text(120, 191, 26, reading.word, TONES.soft);
  }
  return `<svg width="100%" height="100%" viewBox="0 0 240 240"><defs><clipPath id="dial-round-clip"><circle cx="120" cy="120" r="118"/></clipPath></defs><g clip-path="url(#dial-round-clip)"><rect width="240" height="240" fill="#111015"/>${inside}</g></svg>`;
}
const KEY = i => { const c = controlAt('M4315', i); return [c.x-26.5, c.y-26.5]; };
/** `shownOf`: the picture of the value that a key shows instead, as in `face`. */
export function miniDeck(bindings, shownOf, pictureOf) {
  const keys = range(15).map(i => { const mine = bindings.filter(b => b.model === 'M4315' && b.control_index === i); return mine.find(b => !b.gesture) || mine[0]; });
  return `<svg class="mini" viewBox="0 0 299 177" aria-hidden="true"><rect width="299" height="177" fill="#08080a"/>${keys.map((b, i) => { const [x, y] = [(i % 5)*61.5, Math.floor(i/5)*62]; return `<svg x="${x}" y="${y}" width="53" height="53" viewBox="0 0 72 72">${face(b, undefined, pictureOf?.(b), undefined, shownOf?.(i))}</svg>`; }).join('')}</svg>`;
}

/* ---------- where the modules sit: one base, 6 × 4 cells lying down or 4 × 6 standing ---------- */
// The engine knows which modules are connected and, on a real base, where they sit. The user can arrange them
// as well; that holds until the module is really moved.
//   at: the last place of every module as the user sees it, [column, row, degrees clockwise], kept while it is away
//   shown: what is on the base now
//   preview: put on the base by the user although it is not connected
//   off: connected, but taken off by the user
//   seen: where the engine last said that a module sits, and whether the base stands
// Only places where the contacts meet (mount.js) are ever used.
const STORE = 'masterhub.layout.v1';
export const grid = layout => layout.standing ? [...SPEC.base.cells].reverse() : SPEC.base.cells;
export const defaultLayout = (standing = false) => ({ standing, at: standing ? { M4315: [0, 0, 0], M032LE: [0, 3, 0], M003K: [0, 4, 0], M131E: [2, 4, 0] } : { M032LE: [0, 0, 0], M4315: [0, 1, 0], M003K: [4, 0, 0], M131E: [4, 2, 0] }, shown: [], preview: [], off: [], seen: {} });
/** Every place where a module can sit, one direction or all of them. */
export const placesFor = (layout, model, turn) => placesOf(model, layout.standing).filter(p => turn === undefined || p.turn === turn).map(p => [p.x, p.y, p.turn]);
export const allowed = (layout, model, at) => !!at && placesFor(layout, model).some(p => p.every((n, i) => n === at[i]));
const overlap = (a, [ax, ay, at], b, [bx, by, bt]) => { const p = sizeOf(a, at), q = sizeOf(b, bt); return ax < bx + q.w && bx < ax + p.w && ay < by + q.h && by < ay + p.h; };
/** The modules on the base that are in the way of `model` at this place. */
export const inTheWay = (layout, model, at) => layout.shown.filter(other => other !== model && overlap(model, at, other, layout.at[other]));
const free = (layout, model, at) => allowed(layout, model, at) && !inTheWay(layout, model, at).length;
/** The best of some places: turned as asked, otherwise upright, and as near as possible. */
const best = (model, places, near) => places.map(at => ({ at, cost: (at[2] === near[2] ? 0 : at[2] ? 200 : 100) + distance(model, at, near) })).sort((a, b) => a.cost - b.cost)[0]?.at || null;
/** The nearest place where the contacts meet, free or not. */
export const nearestPlace = (layout, model, near) => best(model, placesFor(layout, model, near[2]), near);
/** The nearest free place for a module, or null. */
export const freePlace = (layout, model, near = layout.at[model] || [0, 0, 0]) => best(model, placesFor(layout, model).filter(at => free(layout, model, at)), near);
/** Where a module can go when it turns clockwise to the next direction that fits: exactly here if possible. */
export function turned(layout, model, at, taken = false) {
  for (const by of [90, 180, 270]) {
    const near = [at[0], at[1], (at[2] + by) % 360], places = placesFor(layout, model, near[2]).filter(p => taken || free(layout, model, p));
    if (places.length) return places.find(p => p[0] === at[0] && p[1] === at[1]) || best(model, places, near);
  }
  return null;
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
/** Puts a module where others sit. Those move to where it came from or to the nearest free place, or come off. */
export function exchange(layout, model, at, connected) {
  const from = layout.shown.includes(model) ? layout.at[model] : null, others = inTheWay(layout, model, at), result = { moved: [], off: [] };
  layout.shown = layout.shown.filter(m => !others.includes(m)); putOnBase(layout, model, at, connected);
  for (const other of others) {
    const own = layout.at[other], place = freePlace(layout, other, from ? [from[0], from[1], own[2]] : own);
    if (place) { layout.at[other] = place; layout.shown.push(other); result.moved.push(other); } else { takeOffBase(layout, other, connected); result.off.push(other); }
  }
  return result;
}
/**
 * Puts the modules where the engine says they are, whenever that has changed. `places`: [column, row, degrees] by
 * model, seen on the base lying down; `standing`: whether it stands, if that is known.
 */
export function followBase(layout, places, standing, connected) {
  const { seen } = layout, before = JSON.stringify([layout.at, layout.shown, layout.standing]), result = { moved: [], outside: [], changed: false }, away = [];
  if (typeof standing === 'boolean' && seen.standing !== standing) { seen.standing = standing; if (layout.standing !== standing) turnBase(layout); }
  for (const model of Object.keys(MODULES)) if (!connected.has(model)) delete seen[model];
  const fresh = Object.keys(places).filter(model => MODULES[model] && connected.has(model) && seen[model] !== String(places[model]));
  layout.shown = layout.shown.filter(model => !fresh.includes(model));
  for (const model of fresh) {
    const [x, y, turn] = places[model]; seen[model] = String(places[model]);
    let at = layout.standing ? [y, 6 - x - sizeOf(model, turn).w, (turn + 270) % 360] : [x, y, turn];
    // A module can hang over the edge; the console shows only what is fully on the base.
    if (!allowed(layout, model, at)) { result.outside.push(model); at = best(model, placesFor(layout, model), at); }
    const others = inTheWay(layout, model, at); away.push(...others); layout.shown = layout.shown.filter(m => !others.includes(m));
    putOnBase(layout, model, at, connected); result.moved.push(model);
  }
  for (const model of away) { const at = freePlace(layout, model); if (at) { layout.at[model] = at; layout.shown.push(model); } else layout.preview = drop(layout.preview, model); }
  result.changed = JSON.stringify([layout.at, layout.shown, layout.standing]) !== before;
  return result;
}
/** Follows what is connected without moving what the user has arranged. */
export function settle(layout, connected) {
  const result = { placed: [], noRoom: [], gone: layout.shown.filter(m => !connected.has(m) && !layout.preview.includes(m)) };
  layout.shown = layout.shown.filter(m => !result.gone.includes(m)); layout.preview = layout.preview.filter(m => !connected.has(m)); layout.off = layout.off.filter(m => connected.has(m));
  for (const model of Object.keys(MODULES)) {
    if (!connected.has(model) || layout.shown.includes(model) || layout.off.includes(model)) continue;
    const place = freePlace(layout, model);
    if (place) { layout.at[model] = place; layout.shown.push(model); result.placed.push(model); } else result.noRoom.push(model);
  }
  return result;
}
/** Turns the base with everything on it, a quarter counterclockwise to stand and back to lie down. Nothing changes its place on the base. */
export function turnBase(layout) {
  for (const [model, [x, y, turn]] of Object.entries(layout.at)) {
    const { w, h } = sizeOf(model, turn);
    layout.at[model] = layout.standing ? [6 - y - h, x, (turn + 90) % 360] : [y, 6 - x - w, (turn + 270) % 360];
  }
  layout.standing = !layout.standing;
}
/** Moves modules as little as possible so that all contacts meet. Returns those that find no place. */
function repair(layout) {
  const models = [...layout.shown];
  let least = Infinity, found = null;
  const look = (done, cost) => {
    if (cost >= least) return;
    const model = models[done.length]; if (!model) { least = cost; found = done; return; }
    const near = layout.at[model];
    const places = placesFor(layout, model).map(at => ({ at, cost: cost + (at[2] === near[2] ? 0 : 3) + distance(model, at, near) })).sort((a, b) => a.cost - b.cost);
    for (const { at, cost: sum } of places) if (!done.some((other, i) => overlap(model, at, models[i], other))) look([...done, at], sum);
  };
  look([], 0);
  if (found) { models.forEach((model, i) => { layout.at[model] = found[i]; }); return []; }
  const left = models.at(-1); layout.shown = drop(layout.shown, left); layout.preview = drop(layout.preview, left);
  return [...repair(layout), left];
}
/** The saved arrangement. `repaired`: modules that had to move, because older versions allowed places where the contacts do not meet. */
export function loadLayout() {
  let saved; try { saved = JSON.parse(localStorage.getItem(STORE)); } catch { /* nothing usable is saved */ }
  const layout = defaultLayout(saved?.standing === true), list = name => Array.isArray(saved?.[name]) ? [...new Set(saved[name])].filter(model => MODULES[model]) : [];
  // Before modules could be turned, a place was only [column, row].
  for (const model of Object.keys(MODULES)) { const at = saved?.at?.[model]; if (Array.isArray(at) && (at.length === 2 || at.length === 3) && at.every(Number.isInteger)) layout.at[model] = [at[0], at[1], [90, 180, 270].includes(at[2]) ? at[2] : 0]; }
  for (const name of ['shown', 'preview', 'off']) layout[name] = list(name);
  if (saved?.seen && typeof saved.seen === 'object') for (const key of ['standing', ...Object.keys(MODULES)]) if (key in saved.seen) layout.seen[key] = saved.seen[key];
  for (const model of layout.shown) layout.at[model] ||= [0, 0, 0];
  for (const model of Object.keys(layout.at)) if (!layout.shown.includes(model) && !allowed(layout, model, layout.at[model])) layout.at[model] = best(model, placesFor(layout, model), layout.at[model]);
  const before = structuredClone(layout.at), left = repair(layout);
  return { layout, repaired: [...layout.shown.filter(m => layout.at[m].some((n, i) => n !== before[m][i])), ...left] };
}
export function saveLayout(layout) { try { localStorage.setItem(STORE, JSON.stringify(layout)); return true; } catch { return false; } }

/* ---------- the picture ---------- */
// Every module is drawn upright and then turned as a whole, with its controls and lights, so a control
// keeps its number. Only text and key pictures are turned back, so that they stay readable.
const KNOBS = KNOB_PLACES.map(place => { const c = controlsOf('M003K').find(c => c.place === place); return [c.x, c.y]; });
const outside = moduleBody;
/** Turns what is drawn upright into its place. */
export const facing = (model, turn) => { const { w, h } = MODULES[model]; return { 0: '', 90: `translate(${h * 100} 0) rotate(90)`, 180: `translate(${w * 100} ${h * 100}) rotate(180)`, 270: `translate(0 ${w * 100}) rotate(270)` }[turn]; };
const still = (model, turn) => `<g transform="${facing(model, turn)}">${outside(model, turn)}${model === 'M032LE' ? controlsOf(model).map(c => flutes(c,0,turn)).join('') : ''}${model === 'M005S' ? controlsOf(model).map(c => `<g transform="translate(${c.x - 25} 82)">${faderCap(turn)}</g>`).join('') : ''}</g>`;
const caption = (x, y, text, color = '#e9e6ee', size = 13) => `<text x="${x}" y="${y}" text-anchor="middle" font-size="${size}" class="cap" fill="${color}">${esc(cutText(text, 7, 6))}</text>`;
function hits(model) {
  const hit = (index, shape) => `<g class="hit" data-c="${cid(model, index)}" tabindex="0" role="button">${shape('ring')}${shape('area')}</g>`;
  if (model === 'M4315') return range(15).map(i => { const [x, y] = KEY(i); return hit(i, c => `<rect class="${c}" x="${x - 3}" y="${y - 3}" width="59" height="59" rx="13"/>`); }).join('');
  if (model === 'M003K') return KNOBS.map(([x, y], i) => hit(i, c => `<circle class="${c}" cx="${x}" cy="${y}" r="31"/>`)).join('');
  if (model === 'M131E') return hit(0, c => `<circle class="${c}" cx="100" cy="100" r="86"/>`);
  if (model === 'M032LE') return controlsOf('M032LE').map(({ x: center }, i) => hit(i, c => `<rect class="${c}" x="${center - 74}" y="25" width="148" height="50" rx="10"/>`)).join('');
  return controlsOf(model).map(({ x }, i) => hit(i, c => `<rect class="${c}" x="${x - 28}" y="18" width="56" height="164" rx="12"/>`)).join('');
}
const TURNS = { 0: T('正的'), 90: T('向右轉了 90 度'), 180: T('倒過來'), 270: T('向左轉了 90 度') };
export const turnName = turn => TURNS[turn];
function hold(model, turn) {
  const { name } = MODULES[model], { w, h } = sizeOf(model, turn), x = w * 100 - 24, y = h * 100 - 24;
  return `<g class="hold" data-hold="${model}" tabindex="0" role="button" aria-label="${T('{0}，{1}。按 Enter 或方向鍵選新位置，按 R 轉方向，按 Delete 拿下來', name, TURNS[turn])}"><rect x="7" y="7" width="${w * 100 - 14}" height="${h * 100 - 14}" rx="17"/><text x="${w * 50}" y="${h * 50 + 6}">${name}</text></g><g class="takeoff" data-off="${model}" role="button" tabindex="0" aria-label="${T('把{0}拿下來', name)}"><circle cx="${x}" cy="24" r="15"/><g transform="translate(${x - 10} 14) scale(.83)">${ICONS.x}</g></g><g class="turner" data-turn="${model}" role="button" tabindex="0" aria-label="${T('把{0}轉方向', name)}"><circle cx="${x}" cy="${y}" r="15"/><g transform="translate(${x - 10} ${y - 10}) scale(.83)">${ICONS['rotate-cw']}</g></g>`;
}
// The state is written out and has a shape of its own, so that it does not depend on colour.
export const STATES = { on: ['✓', T('已接上')], preview: ['◌', T('只是預覽')], simulated: ['✓', T('模擬中')], unknown: ['?', T('無法確認')] };
const tag = state => { const [sign, text] = STATES[state], width = lettersWide(text) * 12.5 + 30; return `<g class="tag ${state}" transform="translate(12 1)"><g><rect width="${width}" height="21" rx="10.5"/><text x="${width / 2}" y="15.2">${sign} ${text}</text></g></g>`; };
/** The base with what is on it. `stateOf` names the state of a module; `arranging` swaps the controls for handles; `placing`: a module looks for a place. */
export function drawBase(layout, stateOf, arranging, placing, usb) {
  const [cols, rows] = grid(layout), [w, h] = [cols * 100, rows * 100];
  const rim = (d, rx, more) => `<rect x="${-d}" y="${-d}" width="${w + 2 * d}" height="${h + 2 * d}" rx="${rx}" ${more}/>`;
  const cells = range(cols * rows).map(i => `<rect class="cell" x="${(i % cols) * 100 + 8}" y="${Math.floor(i / cols) * 100 + 8}" width="84" height="84" rx="12"/>`).join('');
  return `<svg id="deck" class="${arranging ? 'arranging' : ''}" viewBox="-58 -38 ${w + 116} ${h + 78}" role="group" aria-label="${arranging ? T('排模組位置') : T('你的裝置')}">
${rim(10, 27, 'class="glow" filter="url(#f-glow)"')}${rim(10, 27, 'fill="url(#board)" filter="url(#f-shadow)"')}${rim(8, 25, 'class="rim"')}${rim(5, 23, 'fill="#060608"')}${cells}${usb?.light ? `<g class="strip" data-do="view:base-light" tabindex="0" role="button" aria-label="${T('底座燈光')}"><title>${T('底座燈光：點一下設定')}</title>${rim(10, 27, 'class="area"')}</g>` : ''}${baseHardware(layout.standing)}${basePorts(layout.standing, usb)}
${Object.keys(MODULES).filter(m => layout.shown.includes(m)).map(model => { const [x, y, turn] = layout.at[model], { w: mw, h: mh } = sizeOf(model, turn), state = stateOf(model); return `<g class="mod ${state}" id="m-${model}" data-model="${model}" transform="translate(${x * 100} ${y * 100})"><g class="body" transform="${facing(model, turn)}"><g class="art">${outside(model, turn)}<g class="under"></g>${coverGlass(model, turn)}<g class="over"></g></g>${arranging ? '' : hits(model)}</g>${state === 'preview' ? `<rect class="outline" x="5" y="5" width="${mw * 100 - 10}" height="${mh * 100 - 10}" rx="17"/>` : ''}${arranging ? hold(model, turn) : ''}${arranging || state === 'preview' || state === 'unknown' ? tag(state) : ''}</g>`; }).join('')}<g id="places"></g><g id="landing"></g>${placing ? `<rect id="placer" width="${w}" height="${h}" tabindex="0" role="application" aria-label="${T('幫{0}選位置。用方向鍵移動，按 R 轉方向，按 Enter 放下，按 Esc 取消', MODULES[placing].name)}"/>` : ''}</svg>`;
}
/** Lights up every place where the contacts meet, as a dot where the middle of the module goes. */
export const drawPlaces = (layout, model, turn) => placesFor(layout, model, turn).map(at => { const { w, h } = sizeOf(model, turn), taken = inTheWay(layout, model, at).length; return `<circle class="spot ${taken ? 'taken' : ''}" cx="${(at[0] + w / 2) * 100}" cy="${(at[1] + h / 2) * 100}" r="${taken ? 9 : 13}"/>`; }).join('');
/** Shows a module where it would land. */
export function drawLanding(layout, model, at) {
  const { w, h } = sizeOf(model, at[2]);
  return `<g class="${inTheWay(layout, model, at).length ? 'no' : ''}" transform="translate(${at[0] * 100} ${at[1] * 100})"><g opacity=".5">${still(model, at[2])}</g><rect x="4" y="4" width="${w * 100 - 8}" height="${h * 100 - 8}" rx="17"/></g>`;
}
/** A small, plain picture of an arrangement. The purple corner shows which way every module is turned. */
export function boardThumb(at, standing) {
  const [cols, rows] = grid({ standing });
  const parts = Object.keys(at).map(model => {
    const [x, y, turn] = at[model], { w, h } = MODULES[model];
    const controls = controlsOf(model).map(c => c.kind === 'key' ? `<rect x="${c.x - 24}" y="${c.y - 24}" width="48" height="48" rx="9"/>` : c.kind === 'fader' ? `<rect x="${c.x - 5}" y="26" width="10" height="148" rx="5"/><rect x="${c.x - 21}" y="84" width="42" height="30" rx="8"/>` : c.kind === 'roller' ? `<rect x="${c.x - c.w / 2}" y="${c.y - c.h / 2}" width="${c.w}" height="${c.h}" rx="9"/>` : `<circle cx="${c.x}" cy="${c.y}" r="${c.kind === 'dial' ? 74 : 26}"/>`).join('');
    return `<g transform="translate(${x * 100} ${y * 100})"><g transform="${facing(model, turn)}"><rect class="plate" x="5" y="5" width="${w * 100 - 10}" height="${h * 100 - 10}" rx="16"/><g class="parts">${controls}</g><path class="corner" d="M9 46V25A16 16 0 0 1 25 9H46"/></g></g>`;
  }).join('');
  return `<svg class="board" viewBox="-8 -8 ${cols * 100 + 16} ${rows * 100 + 16}" aria-hidden="true"><rect class="desk" x="-6" y="-6" width="${cols * 100 + 12}" height="${rows * 100 + 12}" rx="24"/>${parts}</svg>`;
}
/** What is wrong with the place where a module is held: the posts in the way, or where the contact would meet. `to`: where it goes instead. */
export function drawSeat(model, { state, seat, posts }, to) {
  const { w, h } = sizeOf(model, seat[2]), middle = ([x, y, turn]) => { const size = sizeOf(model, turn); return [(x + size.w / 2) * 100, (y + size.h / 2) * 100]; };
  const stuck = posts.map(([x, y]) => `<g class="post" transform="translate(${x * 100} ${y * 100})"><circle r="17"/><path d="M-7-7 7 7M7-7-7 7"/></g>`).join('');
  if (state === 'ok' || state === 'outside') return '';
  if (state === 'blocked') return stuck;
  const [x, y] = middle(seat), [u, v] = middle(to), far = Math.hypot(u - x, v - y);
  return `<rect class="dry" x="${seat[0] * 100 + 4}" y="${seat[1] * 100 + 4}" width="${w * 100 - 8}" height="${h * 100 - 8}" rx="17"/>${far > 20 ? `<path class="way" marker-end="url(#way-end)" d="M${x} ${y}L${u - (u - x) / far * 14} ${v - (v - y) / far * 14}"/>` : ''}`;
}
/** The base while an arrangement is put together: what is still open as outlines, and the next module where it goes. */
export function drawTarget(target, step, now, layout) {
  const outline = (model, cls) => { const { w, h } = sizeOf(model, target[model][2]); return `<g class="${cls}" transform="translate(${target[model][0] * 100} ${target[model][1] * 100})"><rect x="9" y="9" width="${w * 100 - 18}" height="${h * 100 - 18}" rx="15"/><text x="${w * 50}" y="${h * 50 + 6}">${MODULES[model].name}</text></g>`; };
  const open = Object.keys(target).filter(model => !layout.shown.includes(model) && model !== step.model).map(model => outline(model, 'later')).join('');
  if (step.do === 'done') return '';
  if (step.do === 'lift') { const [x, y, turn] = now[step.model], { w, h } = sizeOf(step.model, turn); return `${open}<g class="lift" transform="translate(${x * 100} ${y * 100})"><g opacity=".75">${still(step.model, turn)}</g><rect x="4" y="4" width="${w * 100 - 8}" height="${h * 100 - 8}" rx="17"/></g>`; }
  const { model, at } = step, { w, h } = sizeOf(model, at[2]), corner = { 0: [0, 0], 90: [w, 0], 180: [w, h], 270: [0, h] }[at[2]];
  return `${open}<g class="next" transform="translate(${at[0] * 100} ${at[1] * 100})"><g opacity=".8">${still(model, at[2])}</g><rect x="4" y="4" width="${w * 100 - 8}" height="${h * 100 - 8}" rx="17"/><circle class="corner-spot" cx="${corner[0] * 100 + (corner[0] ? -20 : 20)}" cy="${corner[1] * 100 + (corner[1] ? -20 : 20)}" r="17"/></g>`;
}
/** A small picture for a module that is not on the base. */
export const moduleThumb = (model, turn = 0) => { const { w, h } = sizeOf(model, turn), k = 26; return `<svg class="thumb" width="${w * k}" height="${h * k}" viewBox="0 0 ${w * 100} ${h * 100}" aria-hidden="true">${still(model, turn)}</svg>`; };

/** Redraws only what changes. `view`: { find, pc, turns, faders, pictureOf, lightOf, editing, turnOf, reading }. `lightOf` gives a colour or the rainbow, `reading` what the dial shows by itself. */
export function paint(root, view) {
  const put = (model, part, html) => { const e = root.querySelector(`#m-${model} .${part}`); if (e && e.drawn !== html) { e.innerHTML = html; e.drawn = html; } };
  const light = b => COLORS[b ? blockOf(b.action).color : 'white'], text = b => b ? b.label || blockOf(b.action).name : '';
  const spin = id => (view.turns[id] || 0) * 14;
  // `html` is drawn around 0, 0 and stays upright; x, y are on the upright module.
  const upright = (model, x, y, html) => `<g transform="translate(${x} ${y}) rotate(${-view.turnOf(model)})">${html}</g>`;
  put('M4315', 'under', range(15).map(i => { const [x, y] = KEY(i), id = cid('M4315', i); return upright('M4315', x + 26.5, y + 26.5, `<svg x="-26.5" y="-26.5" width="53" height="53" viewBox="0 0 72 72"><g class="key-screen">${view.reelOf?.(id, i) || face(view.find(id), view.pc, view.pictureOf(id), view.timerOf?.(id), view.shownOf?.(i))}</g></svg>`); }).join(''));
  put('M4315', 'over', view.editing ? range(15).filter(i => !view.find(cid('M4315', i)) && !view.shownOf?.(i)).map(i => { const [x, y] = KEY(i); return `<g class="addkey" transform="translate(${x + 17.5} ${y + 17.5}) scale(.75)">${ICONS.plus}</g>`; }).join('') : '');
  const dial = cid('M131E', 0), db = view.find(dial);
  put('M131E', 'under', `<circle cx="100" cy="100" r="51" fill="#111015"/>${view.reading ? upright('M131E', 100, 100, `<svg x="-51" y="-51" width="102" height="102"><g class="dial-screen">${view.dialLook ? `<svg width="100%" height="100%" viewBox="0 0 240 240">${view.dialLook}</svg>` : dialFace(view.reading)}</g></svg>`) : db ? upright('M131E', 100, 100, `<svg x="-51" y="-51" width="102" height="102" viewBox="0 0 72 72"><g class="dial-screen">${face(db, view.pc, view.pictureOf(dial), view.timerOf?.(dial))}${view.dialStep ? `<g transform="scale(.3)">${view.dialStep}</g>` : ''}</g></svg>`) : view.editing ? `<g class="addkey" transform="translate(82 82) scale(1.5)">${ICONS.plus}</g>` : ''}`);
  put('M131E', 'over', upright('M131E', 100, 100, `<rect x="-1.5" y="-82" width="3" height="8" rx="1.5" fill="#fff" opacity=".85" transform="rotate(${spin(dial)})"/>`));
  put('M003K', 'over', KNOBS.map(([x, y], i) => {
    const id = cid('M003K', i), b = view.find(id), lit = view.lightOf('M003K', i), turn = view.turnOf('M003K'), low = { 0: y, 90: x, 180: 200 - y, 270: 200 - x }[turn];
    const color = lit || light(b)[1];
    const spill = lit || b ? `<circle r="33" fill="none" stroke="${color}" stroke-width="5" filter="url(#hw-soft6)" opacity=".42"/>` : '';
    const led = `${spill}<g opacity="${lit || b ? 1 : .35}"><g transform="translate(-50 -50)" mask="url(#knobled)"><rect width="100" height="100" fill="${color}"/><circle cx="50" cy="50" r="30" fill="none" stroke="#fff" opacity="${color === '#000000' ? 0 : .55}" stroke-width="5" filter="url(#hw-soft1)"/></g></g>`;
    return upright('M003K', x, y, `${led}<line y1="-20" y2="-26" stroke="#fff" stroke-width="1.5" stroke-opacity=".75" stroke-linecap="round" transform="rotate(${spin(id)} 0 -7)"/>${caption(0, Math.min(45, 184 - low), text(b), light(b)[0])}`);
  }).join(''));
  put('M032LE', 'over', controlsOf('M032LE').map(c => {
    const id = cid('M032LE', c.index), phase = (((view.turns[id] || 0) * .2) % 1 + 1) % 1;
    return flutes(c, phase, view.turnOf('M032LE')) + upright('M032LE', c.x, c.y, caption(0, 5, text(view.find(id)), '#e9e6ee', view.turnOf('M032LE') % 180 ? 12 : 14));
  }).join(''));
  put('M005S', 'over', controlsOf('M005S').map(({ x }, i) => {
    const id = cid('M005S', i), b = view.find(id), lit = view.lightOf('M005S', i), y = 156 - 1.14 * (view.faders[id] ?? 50);
    // Below the track; the middle of it when it lies on its side, so that the text does not run over the next one.
    const [from, below] = { 0: [182, 4], 180: [14, 0] }[view.turnOf('M005S')] || [100, 39], words = upright('M005S', x, from, caption(0, below, text(b), light(b)[0], 12.5));
    return `<clipPath id="fc${i}"><rect x="${x - 30}" y="${y}" width="60" height="${200 - y}"/></clipPath><g clip-path="url(#fc${i})" opacity="${lit || b ? 1 : .35}"><g transform="translate(${x - 30} 0)" mask="url(#faderled)"><rect width="60" height="200" fill="${lit || light(b)[1]}"/></g></g><rect x="${x - 22}" y="${y - 11}" width="44" height="28" rx="10" fill="#000" opacity=".35"/><g transform="translate(${x - 25} ${y - 18.5})">${faderCap(view.turnOf('M005S'))}</g>${words}`;
  }).join(''));
}
