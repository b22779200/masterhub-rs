// The song on the screen dial. The engine sends the very pictures that it draws for the dial, and how far it is
// with them, so that title, cover and speed are the same here.
const canvas = Object.assign(document.createElement('canvas'), { width: 240, height: 240 }), pen = canvas.getContext('2d');
let song = null, wanted = '', drawn = -1;
const pictureOf = text => createImageBitmap(new Blob([Uint8Array.from(atob(text), c => c.charCodeAt(0))], { type: 'image/png' }));

/** Fetches the pictures when the track or the speed is another one. `fetchFace(speed)` asks the engine. */
export async function followSong(key, speed, fetchFace) {
  const want = `${key}/${speed}`; if (!key || want === wanted) return;
  wanted = want;
  try {
    const face = await fetchFace(speed), arrived = performance.now(), [whole, strip] = await Promise.all([pictureOf(face.whole), pictureOf(face.strip)]);
    if (wanted !== want) return;
    song = { ...face, whole, strip, begun: arrived - face.at_ms }; drawn = -1; play();
    // The track changed on the way; the next look asks again.
    if (face.key !== key) wanted = '';
  } catch { if (wanted === want) wanted = ''; }
}
function play() {
  if (!song || document.hidden || !canvas.isConnected) return;
  const frame = Math.floor((performance.now() - song.begun) / song.delay_ms) % song.frames; if (frame === drawn) return;
  const [left, top, right, bottom] = song.title, width = right - left, height = bottom - top;
  if (drawn < 0) pen.drawImage(song.whole, 0, 0);
  pen.drawImage(song.strip, 0, frame * height, width, height, left, top, width, height); drawn = frame;
}
setInterval(play, 40);
/** Puts the picture where the drawing of the dial left room for it. */
export function placeSong(root) { const place = root.querySelector('[data-song]:empty'); if (place) { place.append(canvas); play(); } }
