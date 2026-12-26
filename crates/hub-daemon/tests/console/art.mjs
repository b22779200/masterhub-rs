// Every style draws every icon, on every kind of key, with a name that can be read.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const { artOf, ARTS, COLORS } = await import(pathToFileURL(`${process.argv[2]}/deck.js`).href), { ACTIONS, UNKNOWN } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href);
const { ICONS } = await import(pathToFileURL(`${process.argv[2]}/icons.js`).href);
const styles = ARTS.filter(id => id !== 'plain'), icons = Object.keys(ICONS);
assert.ok([...Object.values(ACTIONS), UNKNOWN].every(b => ICONS[b.icon]), 'every action has an icon');
assert.equal(styles.length, 10); assert.ok(styles.every(id => /^[a-z]{1,16}$/.test(id)), 'the engine takes nothing else');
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
