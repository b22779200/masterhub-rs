// The style of the icons behind the values on the screens. The page draws every picture of it once and hands them to
// the engine (skins.rs), which then needs no page for the dial to move. What the page shows itself comes from the same
// drawings, with the number and the words as the engine has written them.
import { DIAL_SKINS, AI_MARKS, dialArt, valueBack, aiMark } from './dial-art.js';
import { MOTION, dialMotion, sceneBack, sceneLevel, sceneMove, sceneText } from './motion-art.js';
import { toBase64 } from './pictures.js';

/** Changes with the way things are drawn, so that the engine gets new ones. */
const VERSION = 1, SIDE = 240, ACROSS = 8;
const KINDS = ['volume', 'brightness', 'temperature', 'usage', 'quota', 'reset'];
export const MOVES = { increase: 'right', decrease: 'left', press: 'press', long_press: 'long', double_press: 'double', hold_increase: 'hold_right', hold_decrease: 'hold_left' };
export const MOVE_MS = 66, MOVE_FRAMES = 8, KEY_FRAMES = 12;
export const moves = style => Object.hasOwn(MOTION, style);
export const motionOf = style => MOTION[style];
export const AI_SERVICES = Object.keys(AI_MARKS);
const range = n => [...Array(n).keys()], canvasOf = (width, height) => Object.assign(document.createElement('canvas'), { width, height });

/** What is on a sheet: its pictures from the first to the last, as parts of an SVG. */
function partsOf(style, name) {
  const [what, kind, muted] = name.split(/-(.*?)(?:-(muted))?$/), frames = moves(style) ? MOTION[style].dialFrames : 1, uid = i => `${style}-${name}-${i}`;
  if (name === 'key') return [{ ...valueBack({ style, uid: uid(0) }), grid: 72 }];
  if (what === 'back') return range(frames).map(frame => sceneBack({ style, kind, frame, uid: uid(frame) }));
  if (what === 'level') return range(21).map(i => sceneLevel({ style, kind, value: i * 5, muted: !!muted, uid: uid(i) }));
  if (what === 'move') return range(MOVE_FRAMES).map(frame => sceneMove({ style, move: kind, frame, uid: uid(frame) }));
  return moves(style) ? range(frames).map(frame => dialMotion({ style, kind: name, frame, uid: uid(frame) })) : [dialArt({ style, kind: name, uid: uid(0) })];
}
const svgOf = (parts, across) => `<svg xmlns="http://www.w3.org/2000/svg" width="${across * SIDE}" height="${Math.ceil(parts.length / across) * SIDE}">${parts.map(({ defs, back, grid = SIDE }, i) => `<svg x="${i % across * SIDE}" y="${Math.floor(i / across) * SIDE}" width="${SIDE}" height="${SIDE}" viewBox="0 0 ${grid} ${grid}"><defs>${defs}</defs>${back}</svg>`).join('')}</svg>`;
async function drawn(svg) { const image = new Image(); image.src = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })); try { await image.decode(); const canvas = canvasOf(image.width, image.height); canvas.getContext('2d').drawImage(image, 0, 0); return canvas; } finally { URL.revokeObjectURL(image.src); } }
const fileOf = canvas => new Promise(done => canvas.toBlob(done, 'image/png'));
const sheetOf = (style, name) => { const parts = partsOf(style, name); return drawn(svgOf(parts, Math.min(ACROSS, parts.length))); };

/* ---------- the figures of the AI services ---------- */
/** `own`: a picture of the user, `null` for the usual one. */
async function figure(style, service, size, own) {
  const { src, opacity } = aiMark({ service, style, size }), canvas = canvasOf(SIDE, SIDE), pen = canvas.getContext('2d'); let image = own;
  if (!image) { image = new Image(); image.src = src; await image.decode(); }
  // A picture of the user can be as bright as it wants, so there is less of it.
  pen.globalAlpha = own ? Math.min(opacity, .24) : opacity; pen.drawImage(image, 0, 0, SIDE, SIDE); return canvas;
}

/* ---------- handing them over ---------- */
const round = ({ x, y, maxWidth, size, anchor, fill }) => ({ x, y, most: maxWidth, size, anchor, fill });
function lookOf(style, stamp) {
  const { ink, soft, track, tones, ring, bar } = DIAL_SKINS[style], motion = MOTION[style];
  return { stamp, ink, soft, track, tones, light: ink === '#171a28', ring: { r: ring.r, width: ring.width, round: ring.cap === 'round', segments: ring.segments, gap: ring.gap }, bar: { segments: bar.segments, gap: bar.gap },
    motion: motion ? { key_delay: motion.keyDelay, dial_frames: motion.dialFrames, dial_delay: motion.dialDelay } : null,
    words: motion ? Object.fromEntries(KINDS.map(kind => [kind, range(21).map(i => { const { number, label } = sceneText({ style, kind, value: i * 5 }); return { number: round(number), label: round(label) }; })])) : {} };
}
const sheetNames = style => ['open', 'gauge', 'key', ...moves(style) ? [...KINDS.flatMap(kind => [`back-${kind}`, `level-${kind}`]), 'level-volume-muted', ...Object.values(MOVES).map(move => `move-${move}`)] : []];
let latest = '';
/** Gives the engine what it does not have of a style. `figures`: what the user has set for the services; `ownOf`: the picture of a name. Says whether the engine has it all. */
export async function dress(style, figures, ownOf, api) {
  if (!DIAL_SKINS[style]) { latest = ''; return false; }
  const stamp = `${VERSION}|${JSON.stringify(AI_SERVICES.map(service => figures?.[service] || ''))}`, mine = latest = `${style}|${stamp}`;
  const { stamp: there, sheets } = await api(`skins/${style}`), over = () => latest !== mine; if (there === stamp) return !over();
  const put = async (name, canvas) => api(`skins/${style}/${name}`, 'PUT', { png: toBase64(new Uint8Array(await (await fileOf(canvas)).arrayBuffer())) });
  const fresh = there?.split('|')[0] === String(VERSION);
  for (const name of sheetNames(style)) if (!fresh || !sheets.includes(name)) { if (over()) return false; await put(name, await sheetOf(style, name)); }
  for (const service of AI_SERVICES) {
    if (over()) return false;
    const chosen = figures?.[service], own = chosen && chosen !== 'none' ? ownOf(chosen) : null;
    for (const [name, size] of [['mark', SIDE], ['key', 72]]) await put(`${name}-${service}`, chosen === 'none' ? canvasOf(SIDE, SIDE) : await figure(style, service, size, own));
  }
  if (over()) return false;
  await api(`skins/${style}/look`, 'PUT', lookOf(style, stamp)); return !over();
}

/* ---------- what the page shows itself ---------- */
// One after the other in a row, for an animation of the style sheet that goes from step to step.
const strips = new Map();
/** The address of a sheet as a strip; '' until it is drawn, and `then` is told. */
export function strip(style, name, then) {
  const key = `${style}/${name}`;
  if (!strips.has(key)) {
    strips.set(key, '');
    const parts = partsOf(style, name);
    drawn(svgOf(parts, parts.length)).then(fileOf).then(file => { strips.set(key, URL.createObjectURL(file)); then(); }, () => strips.delete(key));
    // The ones of other styles are not needed any more.
    for (const [old, url] of strips) if (!old.startsWith(`${style}/`)) { if (url) URL.revokeObjectURL(url); strips.delete(old); }
  }
  return strips.get(key);
}
const inline = ({ defs, back }) => `<defs>${defs}</defs>${back}`;
/** One picture of a sheet as SVG, for where nothing moves. */
export const still = (style, name, at = 0) => inline(partsOf(style, name)[at]);
const reel = (url, frames, more = '') => `<image class="reel f${frames}" href="${url}" width="${frames * SIDE}" height="${SIDE}"${more}/>`;
/** The dial from back to front, 240 × 240. `words`: from the engine (`dial_words` in gauges.rs); `step`: what a movement brings and since when. */
export function dialLayers(style, { ground, scene, png }, step, quiet, then) {
  const frames = MOTION[style]?.dialFrames, back = frames && !quiet && strip(style, ground, then), level = scene && Math.floor((scene.level + 2) / 5);
  return `${back ? reel(back, frames, ` data-ms="${frames * MOTION[style].dialDelay}"`) : still(style, ground)}${scene ? inline(sceneLevel({ style, kind: scene.kind, value: level * 5, muted: scene.muted, uid: 'dial-level' })) : ''}${quiet ? '' : stepLayer(style, step, then)}<image href="data:image/png;base64,${png}" width="${SIDE}" height="${SIDE}"/>`;
}
export function stepLayer(style, step, then) {
  const url = step && moves(style) && strip(style, `move-${MOVES[step.way]}`, then);
  return url ? reel(url, MOVE_FRAMES, ` data-ms="${MOVE_FRAMES * MOVE_MS}" data-from="${step.from}"`) : '';
}
/** Lets what was drawn anew go on where it would be by now. */
export function rollOn(root) {
  for (const e of root.querySelectorAll('.reel:not([style])')) {
    const { ms, from } = e.dataset; e.style.animationDuration = `${ms}ms`;
    e.style.animationDelay = `${-Math.round(from ? performance.now() - from : performance.now() % ms)}ms`;
  }
}
/** A sample of the dial for a list: a level of the volume in this style. */
export const sample = (style, value = 60) => `<svg class="chip round" width="46" height="46" viewBox="0 0 240 240" aria-hidden="true">${moves(style) ? inline(sceneBack({ style, kind: 'volume', frame: 0, uid: `s-${style}` })) + inline(sceneLevel({ style, kind: 'volume', value, uid: `t-${style}` })) : still(style, 'gauge') + arc(style, value)}</svg>`;
function arc(style, value) {
  const { ring, track, tones } = DIAL_SKINS[style], at = turn => { const a = (turn - 135) * Math.PI / 180; return `${(120 + ring.r * Math.sin(a)).toFixed(1)} ${(120 - ring.r * Math.cos(a)).toFixed(1)}`; };
  const part = (to, color) => `<path d="M${at(0)}A${ring.r} ${ring.r} 0 ${to > 180 ? 1 : 0} 1 ${at(to)}" fill="none" stroke="${color}" stroke-width="${ring.width}" stroke-linecap="${ring.cap}"/>`;
  return part(270, track) + part(value * 2.7, tones.cyan);
}
