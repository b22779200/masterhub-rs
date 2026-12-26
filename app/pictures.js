// Pictures for the keys that have a screen: the usual picture of an action drawn into pixels, and the
// user's own pictures cut to size. Everything happens in this page; the engine keeps the result.
import { FONT, T } from './lang.js';
import { ICONS } from './icons.js';
import { blockOf, nameOn } from './model.js';
import { COLORS, nameLayout, backTones, iconPlace, shadeOf, artOf, reelOf, currentArt } from './deck.js';

export const toBase64 = bytes => { let text = ''; for (const byte of bytes) text += String.fromCharCode(byte); return btoa(text); };
const canvasOf = (width, height = width) => Object.assign(document.createElement('canvas'), { width, height });
export async function pngOf(canvas) { const blob = await new Promise(done => canvas.toBlob(done, 'image/png')); return toBase64(new Uint8Array(await blob.arrayBuffer())); }

/* ---------- the usual picture, the same as `face` in deck.js ---------- */
const shapes = new Map();
/** The parts of an icon with their top and bottom, which the colours run between. */
function partsOf(name) {
  if (shapes.has(name)) return shapes.get(name);
  const box = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); box.setAttribute('class', 'measure'); box.innerHTML = ICONS[name]; document.body.append(box);
  const parts = [...box.children].map(e => {
    const n = key => Number(e.getAttribute(key) || 0), path = new Path2D(), { y, height } = e.getBBox(), kind = e.tagName;
    if (kind === 'path') path.addPath(new Path2D(e.getAttribute('d')));
    if (kind === 'rect') path.roundRect(n('x'), n('y'), n('width'), n('height'), n('rx'));
    if (kind === 'circle') path.arc(n('cx'), n('cy'), n('r'), 0, 7);
    if (kind === 'line') { path.moveTo(n('x1'), n('y1')); path.lineTo(n('x2'), n('y2')); }
    return { path, top: y, bottom: y + height, filled: kind === 'rect' || kind === 'circle' || kind === 'path' && /z$/i.test(e.getAttribute('d')), first: kind === 'rect' };
  }).sort((a, b) => b.first - a.first);
  box.remove(); shapes.set(name, parts); return parts;
}
// The screen of the dial is round: what is drawn on it is smaller, so that the edge cuts nothing off.
const isRound = binding => binding.model === 'M131E';
const shrink = pen => { pen.translate(7.2, 7.2); pen.scale(.8, .8); };
/** What a control without a picture of its own shows, in the size of its screen: 72 × 72 pixels, 240 × 240 on the dial. */
export async function drawFace(binding, label = nameOn(binding), art = currentArt()) {
  if (art === 'plain') return drawPlain(binding, label);
  const side = isRound(binding) ? 240 : 72, canvas = canvasOf(side), pen = canvas.getContext('2d', { alpha: false }), { style } = binding, block = blockOf(binding.action);
  const { svg, text } = artOf(binding, ICONS[style?.icon] ? style.icon : block.icon, block.color, label, false, art), image = new Image();
  image.src = `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}" viewBox="0 0 72 72">${svg}</svg>`)}`; await image.decode();
  pen.drawImage(image, 0, 0, side, side);
  if (label) {
    const { size, lines } = nameLayout(label, style, text); pen.scale(side / 72, side / 72);
    Object.assign(pen, { font: `700 ${size}px ${FONT}`, textAlign: 'center', fillStyle: text.fill }); for (const { text: line, y } of lines) pen.fillText(line, 36, y);
  }
  return canvas;
}
/** The same for a key in a style that moves: all of its pictures, side by side. */
export async function drawReel(binding, label = nameOn(binding), art = currentArt()) {
  const { style } = binding, block = blockOf(binding.action), { svgs, text } = reelOf(binding, ICONS[style?.icon] ? style.icon : block.icon, block.color, label, art), canvas = canvasOf(72 * svgs.length, 72), pen = canvas.getContext('2d', { alpha: false }), image = new Image();
  image.src = `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${canvas.width}" height="72">${svgs.map((svg, i) => `<svg x="${i * 72}" width="72" height="72" viewBox="0 0 72 72">${svg}</svg>`).join('')}</svg>`)}`; await image.decode();
  pen.drawImage(image, 0, 0);
  if (label) {
    const { size, lines } = nameLayout(label, style, text); Object.assign(pen, { font: `700 ${size}px ${FONT}`, textAlign: 'center', fillStyle: text.fill });
    for (const i of svgs.keys()) for (const { text: line, y } of lines) pen.fillText(line, i * 72 + 36, y);
  }
  return canvas;
}
function drawPlain(binding, label) {
  const round = isRound(binding), side = round ? 240 : 72, k = side / 72;
  const block = blockOf(binding.action), { style } = binding, icon = ICONS[style?.icon] ? style.icon : block.icon, [light, main, dark, back] = COLORS[style?.back ? 'white' : block.color], [upper, lower] = style?.back ? backTones(style.back) : [back, '#0f0e13'], at = iconPlace(label, style), canvas = canvasOf(side), pen = canvas.getContext('2d', { alpha: false }), glyph = canvasOf(side), ink = glyph.getContext('2d');
  const run = (context, top, bottom, stops) => { const fill = context.createLinearGradient(0, top, 0, bottom); for (const [at, tone] of stops) fill.addColorStop(at, tone); return fill; };
  pen.scale(k, k); ink.scale(k, k); if (round) shrink(ink);
  pen.fillStyle = run(pen, 0, 72, [[0, upper], [1, lower]]); pen.fillRect(0, 0, 72, 72);
  if (at) { ink.translate(at[0], at[1]); ink.scale(at[2], at[2]); }
  Object.assign(ink, { strokeStyle: light, lineWidth: 2, lineCap: 'round', lineJoin: 'round' });
  if (at) for (const { path, top, bottom, filled } of partsOf(icon)) { if (filled) { ink.fillStyle = run(ink, top, bottom, [[0, light], [.45, main], [1, dark]]); ink.fill(path); } ink.stroke(path); }
  pen.save(); Object.assign(pen, { shadowColor: '#000000bf', shadowBlur: 3.2 * k, shadowOffsetY: 1.5 * k }); pen.drawImage(glyph, 0, 0, 72, 72); pen.restore();
  writeName(pen, label, round, style);
  return canvas;
}
function writeName(pen, label, round, style) {
  if (label) {
    pen.save(); if (round) shrink(pen);
    const { size, lines } = nameLayout(label, style);
    Object.assign(pen, { font: `600 ${size}px ${FONT}`, textAlign: 'center', lineJoin: 'round', lineWidth: 2.4, strokeStyle: '#0009', fillStyle: '#fff' });
    for (const { text, y } of lines) { pen.strokeText(text, 36, y); pen.fillText(text, 36, y); } pen.restore();
  }
}
/** Writes the name over a picture of the user, on a shade so that it can be read on any colour. The same as `face` in deck.js. */
export function nameOver(canvas, label, round, style) {
  if (!label) return canvas;
  const pen = canvas.getContext('2d'), [top, height, stops] = shadeOf(style), shade = pen.createLinearGradient(0, top, 0, top + height); for (const [at, dark] of stops) shade.addColorStop(at, `rgba(0,0,0,${dark})`);
  pen.save(); pen.scale(canvas.width / 72, canvas.width / 72); pen.fillStyle = shade; pen.fillRect(0, top, 72, height); writeName(pen, label, round, style); pen.restore();
  return canvas;
}
/** A kept picture with the name on it, in the size of the screen. The kept one stays as it is. */
export function drawNamed(picture, binding) { const round = isRound(binding), side = round ? 240 : 72, canvas = canvasOf(side);
  // Without see-through parts even the busiest picture stays below what the engine takes.
  canvas.getContext('2d', { alpha: false }).drawImage(picture, 0, 0, side, side); return nameOver(canvas, binding.label, round, binding.style); }

/* ---------- the user's own picture ---------- */
export const MAX_FILE_MB = 20;
const WORK = 1024, DARK = '#17161b', LIGHT = '#f4f2f7';
const has = (bytes, text, at = 0, end = at + 1) => { const wanted = [...text].map(c => c.charCodeAt(0)); for (let i = at; i < Math.min(end, bytes.length - wanted.length + 1); i++) if (wanted.every((code, n) => bytes[i + n] === code)) return true; return false; };
/** What kind of file it really is, whatever it is called. */
function kindOf(bytes) {
  if (has(bytes, '\x89PNG')) return { name: 'PNG', moves: has(bytes, 'acTL', 8, 4096) };
  if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) return { name: 'JPG' };
  if (has(bytes, 'GIF8')) { let frames = 0; for (let i = 0; i < bytes.length - 3 && frames < 2; i++) if (bytes[i] === 0x21 && bytes[i + 1] === 0xf9 && bytes[i + 2] === 4) frames++; return { name: 'GIF', moves: frames > 1 }; }
  if (has(bytes, 'RIFF') && has(bytes, 'WEBP', 8)) return { name: 'WebP', moves: has(bytes, 'ANIM', 12, 64) };
  if (has(bytes, 'BM')) return { name: 'BMP' };
  return null;
}
/** Reads a picture and returns how it is cut at first. Throws a sentence for the user. */
export async function openPicture(file) {
  if (file.size > MAX_FILE_MB * 1048576) throw Error(T('這張圖有 {0} MB，太大了。請選 {1} MB 以內的圖。', Math.ceil(file.size / 1048576), MAX_FILE_MB));
  const kind = kindOf(new Uint8Array(await file.arrayBuffer()));
  if (!kind) throw Error(T('這不是可以用的圖片。請選 PNG、JPG、WebP、GIF 或 BMP。'));
  let bitmap;
  try { bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' }); } catch { throw Error(T('這張圖打不開，可能壞掉了，或尺寸大到瀏覽器讀不了。請換一張。')); }
  const shrink = Math.min(1, WORK / Math.max(bitmap.width, bitmap.height)), image = canvasOf(Math.max(1, Math.round(bitmap.width * shrink)), Math.max(1, Math.round(bitmap.height * shrink)));
  const pen = image.getContext('2d'); pen.imageSmoothingQuality = 'high'; pen.drawImage(bitmap, 0, 0, image.width, image.height); bitmap.close();
  // See-through parts get a background that the visible ones stand out from.
  const small = canvasOf(64), ink = small.getContext('2d', { willReadFrequently: true }); ink.drawImage(image, 0, 0, 64, 64);
  const { data } = ink.getImageData(0, 0, 64, 64); let light = 0, seen = 0, holes = false;
  for (let i = 0; i < data.length; i += 4) { if (data[i + 3] < 250) holes = true; light += (data[i] * .3 + data[i + 1] * .59 + data[i + 2] * .11) * data[i + 3]; seen += data[i + 3]; }
  return { image, kind: kind.name, moves: !!kind.moves, holes, back: holes && seen && light / seen < 110 ? LIGHT : DARK, whole: false, zoom: 1, x: 0, y: 0 };
}
// `wide`: how much wider than high the place for the picture is, 1 for the screen of a key.
const fitted = (cut, side) => { const { width, height } = cut.image, scale = (cut.whole ? Math.min : Math.max)(side / width, side / (cut.wide || 1) / height) * cut.zoom; return [width * scale, height * scale]; };
/** Moves by parts of the place, and never so far that an edge comes in without need. */
export function moveCut(cut, dx, dy) {
  const [w, high] = fitted(cut, 1), h = high * (cut.wide || 1), limit = size => Math.abs(size - 1) / 2;
  cut.x = Math.max(-limit(w), Math.min(limit(w), cut.x + dx)); cut.y = Math.max(-limit(h), Math.min(limit(h), cut.y + dy));
}
export function zoomCut(cut, zoom) { const next = Math.max(1, Math.min(5, zoom)), by = next / cut.zoom; cut.zoom = next; cut.x *= by; cut.y *= by; moveCut(cut, 0, 0); }
/** Draws the cut picture over the whole of a canvas. */
export function drawCut(canvas, cut) {
  const side = canvas.width, tall = canvas.height, pen = canvas.getContext('2d', { alpha: false }), [w, h] = fitted(cut, side);
  pen.fillStyle = cut.back; pen.fillRect(0, 0, side, tall);
  // Halved until it is close, because one big step leaves out pixels.
  let from = cut.image;
  while (from.width > 2 * w && from.height > 2 * h) { const half = canvasOf(Math.ceil(from.width / 2), Math.ceil(from.height / 2)), ink = half.getContext('2d'); ink.imageSmoothingQuality = 'high'; ink.drawImage(from, 0, 0, half.width, half.height); from = half; }
  pen.imageSmoothingQuality = 'high'; pen.drawImage(from, (side - w) / 2 + cut.x * side, (tall - h) / 2 + cut.y * tall, w, h);
  return canvas;
}
export const cutTo = (cut, side) => drawCut(canvasOf(side), cut);
export async function canvasFrom(base64) {
  const bitmap = await createImageBitmap(new Blob([Uint8Array.from(atob(base64), c => c.charCodeAt(0))], { type: 'image/png' })), canvas = canvasOf(bitmap.width, bitmap.height);
  canvas.getContext('2d').drawImage(bitmap, 0, 0); bitmap.close(); return canvas;
}
