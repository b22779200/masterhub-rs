// One picture or film across all fifteen key screens: opens it, cuts it to size and turns it into the
// finished tiles that the engine plays. Everything happens in this page; only films that the browser cannot
// play go to the engine first, which has Windows make an MP4 of them.
import { T } from './lang.js';
import { openPicture, toBase64 } from './pictures.js';

// The keys as a picture sees them: 72 pixels each, and between them what the gaps of the panel hide.
const SIDE = 72, GAP = 12, TILES = 15;
/** Pictures a second that a film can have on the keys; the panel takes about 24. */
export const SPEEDS = [10, 15, 20], MAX_SECONDS = 30;
const canvasOf = (width, height) => Object.assign(document.createElement('canvas'), { width, height });
/** The size of the whole wall as the user sees it. `turns`: quarter turns that make a picture upright. */
export const wallSize = turns => { const long = 5 * SIDE + 4 * GAP, short = 3 * SIDE + 2 * GAP; return turns % 2 ? [short, long] : [long, short]; };
/** Which column and row of the wall each key shows, in the order of the keys. */
export const wallPlaces = turns => [...Array(TILES).keys()].map(i => { const c = i % 5, r = Math.floor(i / 5); return [[c, r], [r, 4 - c], [4 - c, 2 - r], [2 - r, c]][turns]; });
export const placeOf = ([c, r]) => [c * (SIDE + GAP), r * (SIDE + GAP), SIDE];

/* ---------- opening ---------- */
const until = (target, good, ms = 15000) => new Promise((done, fail) => { const timer = setTimeout(() => fail(Error('timeout')), ms); target.addEventListener(good, () => { clearTimeout(timer); done(); }, { once: true }); target.addEventListener('error', () => { clearTimeout(timer); fail(Error('unreadable')); }, { once: true }); });
async function playable(blob) {
  const video = Object.assign(document.createElement('video'), { muted: true, preload: 'auto', playsInline: true }), url = URL.createObjectURL(blob);
  const close = () => { video.removeAttribute('src'); video.load(); URL.revokeObjectURL(url); };
  try {
    const ready = until(video, 'loadeddata'); video.src = url; await ready;
    if (!video.videoWidth) throw Error('sound only');
    // Recordings can come without a length; the end is found by going there.
    if (!Number.isFinite(video.duration)) { const there = until(video, 'seeked'); video.currentTime = 1e7; await there; }
    const seconds = Number.isFinite(video.duration) ? video.duration : video.currentTime;
    if (!(seconds > 0)) throw Error('empty');
    return { video, seconds, close };
  } catch (error) { close(); throw error; }
}
const work = (width, height) => { const shrink = Math.min(1, 1024 / Math.max(width, height)); return canvasOf(Math.max(1, Math.round(width * shrink)), Math.max(1, Math.round(height * shrink))); };
const looks = image => ({ image, back: '#000000', whole: false, zoom: 1, x: 0, y: 0 });
async function fromVideo(blob) {
  const { video, seconds, close } = await playable(blob), cut = looks(work(video.videoWidth, video.videoHeight)), pen = cut.image.getContext('2d');
  const draw = () => pen.drawImage(video, 0, 0, cut.image.width, cut.image.height); draw();
  return { ...cut, seconds, close, draw, video,
    async at(time) { const goal = Math.min(time, Math.max(0, seconds - .02)); if (Math.abs(video.currentTime - goal) > .001) { const there = until(video, 'seeked'); video.currentTime = goal; await there; } draw(); } };
}
/** A GIF or WebP that moves. */
async function fromAnimation(file) {
  const type = file.type || (/\.webp$/i.test(file.name) ? 'image/webp' : 'image/gif'), decoder = new ImageDecoder({ data: await file.arrayBuffer(), type });
  await decoder.completed; await decoder.tracks.ready;
  const count = decoder.tracks.selectedTrack.frameCount, ends = []; let end = 0, cut = null, pen = null, shown = -1;
  const show = async i => { if (shown === i) return; const { image } = await decoder.decode({ frameIndex: i }); if (!cut) { cut = looks(work(image.displayWidth, image.displayHeight)); pen = cut.image.getContext('2d'); } pen.clearRect(0, 0, cut.image.width, cut.image.height); pen.drawImage(image, 0, 0, cut.image.width, cut.image.height); image.close(); shown = i; };
  for (let i = 0; i < count && end < 120; i++) { const { image } = await decoder.decode({ frameIndex: i }); end += Math.max(.02, (image.duration || 100000) / 1e6); ends.push(end); image.close(); }
  await show(0);
  return { ...cut, seconds: end, close: () => decoder.close(), at: time => show(Math.max(0, ends.findIndex(e => time < e - 1e-6))) };
}
const FILM = /\.(mp4|m4v|mov|wmv|asf|avi|mkv|webm|3gp|3g2|mpe?g|m2ts|mts|ts|vob|ogv)$/i;
/**
 * Opens a picture or film. `convert(file)` returns an MP4 of a film that the browser cannot play. Throws a sentence
 * for the user. The result can be moved and zoomed like a picture for a key; `at(seconds)` turns to another moment.
 */
export async function openWall(file, turns, convert) {
  const finish = (opened, more) => { const [w, h] = wallSize(turns); return Object.assign(opened, { name: file.name, turns, wide: w / h, start: 0, speed: 15, close: opened.close || (() => {}) }, more); };
  if (file.type.startsWith('video/') || FILM.test(file.name)) {
    try { return finish(await fromVideo(file)); } catch { /* perhaps Windows can */ }
    const mp4 = await convert(file);
    try { return finish(await fromVideo(mp4), { converted: true }); } catch { throw Error(T('影片轉好了，但瀏覽器還是播不了。請先用別的程式轉成 MP4（H.264）再試。')); }
  }
  const still = await openPicture(file);
  if (still.moves && 'ImageDecoder' in window) { try { return finish(await fromAnimation(file)); } catch { /* the first picture is better than none */ } }
  return finish(still, { seconds: 0, stuck: still.moves });
}

/* ---------- the tiles ---------- */
const jpegOf = async (canvas, quality) => new Uint8Array(await (await new Promise(done => canvas.toBlob(done, 'image/jpeg', quality))).arrayBuffer());
/** Cuts the finished wall into the tiles of the keys, turned as the panel is mounted, each below `most` bytes. */
export async function tilesOf(wall, turns, most) {
  return Promise.all(wallPlaces(turns).map(async place => {
    const [x, y] = placeOf(place), tile = canvasOf(SIDE, SIDE), pen = tile.getContext('2d', { alpha: false });
    pen.translate(SIDE / 2, SIDE / 2); pen.rotate(turns * Math.PI / 2); pen.drawImage(wall, x, y, SIDE, SIDE, -SIDE / 2, -SIDE / 2, SIDE, SIDE);
    let jpeg; for (const quality of [.86, .74, .6, .45, .3, .15]) { jpeg = await jpegOf(tile, quality); if (jpeg.length <= most) break; }
    return jpeg;
  }));
}
/** How long each frame stays, in whole milliseconds as the engine counts them, and how many a film gives. */
export const delayOf = film => film.seconds ? Math.round(1000 / film.speed) : 60000;
export const framesOf = film => film.seconds ? Math.max(1, Math.round(Math.min(film.seconds - film.start, MAX_SECONDS) * 1000 / delayOf(film))) : 1;
/** Makes all tiles and hands them over in portions as Base64. `draw(canvas)` paints the cut picture; `go()` says whether to go on. */
export async function makeWall(film, { draw, send, progress, go }) {
  const frames = framesOf(film), wall = canvasOf(...wallSize(film.turns)), most = Math.min(12000, Math.floor(31 * 1048576 / frames / TILES)); let some = [], size = 0;
  for (let i = 0; i < frames; i++) {
    if (!go()) return false;
    if (film.at) await film.at(film.start + i * delayOf(film) / 1000);
    draw(wall);
    for (const jpeg of await tilesOf(wall, film.turns, most)) {
      const text = toBase64(jpeg); if (size + text.length > 200000) { await send(some); some = []; size = 0; }
      some.push(text); size += text.length + 3;
    }
    progress(i + 1, frames);
  }
  if (some.length) await send(some);
  return go();
}
/** Puts the tiles of a finished wall together again, as the user sees it. */
export async function coverOf({ turns, tiles }) {
  const wall = canvasOf(...wallSize(turns)), pen = wall.getContext('2d'), places = wallPlaces(turns);
  await Promise.all(tiles.map(async (text, i) => {
    const image = await createImageBitmap(new Blob([Uint8Array.from(atob(text), c => c.charCodeAt(0))], { type: 'image/jpeg' })), [x, y] = placeOf(places[i]);
    pen.save(); pen.translate(x + SIDE / 2, y + SIDE / 2); pen.rotate(-turns * Math.PI / 2); pen.drawImage(image, -SIDE / 2, -SIDE / 2); pen.restore(); image.close();
  }));
  return wall;
}
