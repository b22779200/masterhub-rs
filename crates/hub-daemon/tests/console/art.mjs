// Every style draws every icon, on every kind of key, with a name that can be read.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const { artOf, ARTS, COLORS } = await import(pathToFileURL(`${process.argv[2]}/deck.js`).href), { ACTIONS, UNKNOWN } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href);
const { ICONS } = await import(pathToFileURL(`${process.argv[2]}/icons.js`).href);
const styles = ARTS.filter(id => id !== 'plain'), icons = Object.keys(ICONS);
assert.ok([...Object.values(ACTIONS), UNKNOWN].every(b => ICONS[b.icon]), 'every action has an icon');
assert.equal(styles.length, 20); assert.ok(styles.every(id => /^[a-z]{1,16}$/.test(id)), 'the engine takes nothing else');
let count = 0;
for (const style of styles) for (const model of ['M4315', 'M131E']) for (const [label, place] of [['', ''], ['名', ''], ['名', 'top'], ['名', 'only']]) for (const back of [undefined, '000000', 'ffffff']) {
  const seen = new Set();
  for (const icon of icons) {
    const { svg, text } = artOf({ model, style: { place, back } }, icon, Object.keys(COLORS)[count++ % 8], label, false, style);
    assert.ok(!/undefined|NaN|<(script|image|filter|foreignObject)|@[A-Z]/.test(svg), `${style} ${icon}`);
    const names = [...svg.matchAll(/ id="([^"]+)"/g)].map(m => m[1]); assert.equal(new Set(names).size, names.length);
    for (const [, name] of svg.matchAll(/url\(#([^)]+)\)/g)) assert.ok(names.includes(name), `${style} ${icon}: ${name}`);
    if (label) assert.ok(/^#[0-9a-f]{6}$/i.test(text.fill) && text.y > 8 && text.y < 72 && text.maxWidth > 30, style);
    seen.add(svg.replace(/k\d+-/g, '').replace(/#[0-9a-f]{6}/gi, ''));
  }
  if (place !== 'only') assert.equal(seen.size, icons.length, `${style}: two icons look the same`);
}
// A clip on the svg itself lets the art run over the neighbouring keys.
const read = name => readFileSync(`${process.argv[2]}/${name}`, 'utf8'), css = read('app.css');
for (const name of ['key-screen', 'dial-screen']) { assert.ok(!read('deck.js').includes(`<svg class="${name}"`), name); assert.match(css, new RegExp(`\\.${name}\\{clip-path:[^}]+ view-box\\}`)); }
console.log(`${count} keys drawn`);

const { DIAL_SKINS, dialArt, valueBack, AI_MARKS, aiMark } = await import(pathToFileURL(`${process.argv[2]}/dial-art.js`).href);
assert.deepEqual(Object.keys(DIAL_SKINS).sort(), [...styles].sort());
assert.deepEqual(Object.keys(AI_MARKS).sort(), ['antigravity','claude','codex']);
for (const mark of Object.values(AI_MARKS)) {
  assert.match(mark, /^(?:<path [^>]+\/>)+$/);
  assert.match(mark, /currentColor/);
}
function check(part, uid) {
  assert.ok(part.back && typeof part.defs === 'string');
  const svg = part.defs + part.back;
  assert.doesNotMatch(svg, /undefined|NaN|<(?!\/?(?:path|rect|circle|ellipse|polygon|polyline|line|g|clipPath|mask|linearGradient|radialGradient|stop)\b)|href|\bon\w+=|url\((?!#)/i);
  const ids = [...svg.matchAll(/\bid="([^"]+)"/g)].map(m=>m[1]);
  assert.equal(new Set(ids).size, ids.length);
  assert.ok(ids.every(id=>id.startsWith(uid)));
  for (const [,id] of svg.matchAll(/url\(#([^)]+)\)/g)) assert.ok(ids.includes(id));
}
for (const style of ARTS) {
  const uid = 'test-'+style;
  if (style !== 'plain') {
    const {ink,soft,track,tones,ring,bar} = DIAL_SKINS[style];
    for (const color of [ink,soft,track,tones.cyan,tones.red,tones.green,tones.amber]) assert.match(color,/^#[0-9a-f]{6}$/i);
    assert.equal(new Set(Object.values(tones)).size,4);
    assert.ok(ring.r>0 && ring.width>0 && ring.r+ring.width/2<=118 && ['round','butt'].includes(ring.cap));
    assert.ok(bar.height>0 && bar.radius>=0 && bar.radius<=bar.height/2);
    for (const [spec,span] of [[ring,270],[bar,188]]) {
      assert.ok(Number.isInteger(spec.segments) && spec.segments>=0 && spec.gap>=0 && spec.segments*spec.gap<span);
    }
    for (const kind of ['gauge','open']) check(dialArt({style,kind,uid}),uid);
    check(valueBack({style,uid}),uid);
  }
  for (const service of Object.keys(AI_MARKS)) for (const size of [72,240]) check(aiMark({service,style,size,uid}),uid);
}
console.log('20 dial skins and 126 AI overlays checked');
