// Checks where the console lets modules sit. Run by tests/console.rs with a copy of app/ as the argument.
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';

const saved = new Map();
globalThis.localStorage = { getItem: key => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };
const from = file => import(pathToFileURL(`${process.argv[2]}/${file}`).href);
const { MODULES, KNOB_PLACES, controlName } = await from('model.js');
const { placesOf, turnsOf, sizeOf, stepFrom, upOf } = await from('mount.js');
const deck = await from('deck.js');
const geometry = await from('device-svg.js');
const { SPEC, contactFor, compareContacts, contactOverlay, moduleBody, basePorts } = geometry;
assert.equal(SPEC.contacts.length, 27);
assert.equal(new Set(SPEC.contacts.map(p => p.id)).size, 27);
assert.equal(new Set(SPEC.contacts.map(p => p.sdk_mount_path.join('.'))).size, 27);
assert.ok(SPEC.contacts.every(p => p.logical_confirmed && !p.physical_coordinates_confirmed));
assert.ok(SPEC.usb_ports.every(p => !p.confirmed));
assert.ok(!SPEC.base.standing_rotation_confirmed && !SPEC.base.usb_host_port_confirmed);
for (const model of Object.keys(MODULES)) {
  for (const p of placesOf(model, false)) {
    const layout = { ...deck.defaultLayout(), shown: [model], at: { [model]: [p.x,p.y,p.turn] } };
    const actual = structuredClone(layout.at), pad = contactFor(model, actual[model]);
    assert.ok(pad, `${model} ${actual[model]} resolves to a contact`);
    // Rotate the physical back contact around the centre of its module, independently of SDK cells.
    const { dimensions_mm: [width, height], back_contact: { center_mm: [bx, by], pins } } = SPEC.modules[model];
    assert.equal(pins, 4);
    const { grid_origin_mm: [ox, oy], cell_pitch_mm: pitch } = SPEC.coordinate_system;
    let dx = bx - width / 2, dy = by - height / 2;
    for (let angle = 0; angle < p.turn; angle += 90) [dx, dy] = [-dy, dx];
    const x = ox + (p.x + p.w / 2) * pitch + dx, y = oy + (p.y + p.h / 2) * pitch + dy;
    const error = Math.hypot(x - pad.center_mm[0], y - pad.center_mm[1]);
    assert.ok(error <= 3, model + ' ' + actual[model] + ' ' + pad.id + ' error in mm: ' + error);
    assert.equal(compareContacts(layout, actual)[0].status, 'match');
    deck.turnBase(layout);
    assert.equal(contactFor(model, layout.at[model], true).id, pad.id, 'standing preserves physical pad identity');
    assert.equal(compareContacts(layout, actual)[0].status, 'match', 'engine cells remain in canonical frame');
    assert.equal((contactOverlay(layout).match(/data-pad=/g) || []).length, 27);
    assert.ok(contactOverlay(layout).includes(`data-pad="${pad.id}" data-occupant="${model}"`));
    assert.equal(compareContacts(layout, {})[0].status, 'unavailable');
    assert.equal(compareContacts(layout, { [model]: [99,99,0] })[0].status, 'invalid');
    const another = placesOf(model, false).find(q => contactFor(model, [q.x,q.y,q.turn]).id !== pad.id);
    assert.equal(compareContacts(layout, { [model]: [another.x,another.y,another.turn] })[0].status, 'mismatch');
  }
  assert.equal(SPEC.modules[model].corner.position, 'top-left');
  for (const turn of [0, 90, 180, 270]) {
    const thumb = deck.moduleThumb(model, turn);
    assert.equal((thumb.match(/class="corner-insert"/g) || []).length, 1);
    assert.ok(thumb.includes('url(#hw-purple)'));
  }
  assert.ok(!/<image|\.webp|device\//.test(moduleBody(model)), 'module enclosure is vector-only');
}
assert.deepEqual(SPEC.usb_ports.map(p => [p.center_mm, p.estimated_label]),
  [[[24, 0], 'DP'], [[38, 0], null], [[0, 102.5], 'DP'], [[0, 88.5], null]]);
assert.equal((basePorts(false).match(/>DP<\/text>/g) || []).length, 2);
assert.equal(SPEC.base.auxiliary_contact.pins, 12);
assert.equal(SPEC.base.alignment_posts_mm.length, 12);
for (const standing of [false, true]) {
  const layout = deck.defaultLayout(standing);
  assert.ok(!geometry.contactsPanel(layout, {}, false).includes('data-pad='));
  const html = geometry.contactsPanel(layout, {}, true);
  const boxes = [...html.matchAll(/data-pad="(P\d+)"[^>]+translate\((\d+) (\d+)\)/g)];
  assert.equal(boxes.length, 27);
  for (const [, id, x, y] of boxes) {
    for (const [, other, u, v] of boxes) {
      if (id !== other) assert.ok(Math.abs(x-u) > 40 || Math.abs(y-v) > 30, id + ' overlaps ' + other);
    }
  }
}
assert.ok(basePorts(true).includes('rotate(-90)'), 'ports rotate with the physical base');
const MODELS = Object.keys(MODULES), TURNS = [0, 90, 180, 270], nobody = new Set();

/* The places that were given as the expected answer, base lying down, "column row" from 1. */
const square = { 0: '11 13 23 31 32 33 43 51 52 53', 90: '11 13 23 31 33 43 51 53', 180: '', 270: '31 32 33 51 52 53' };
const EXPECTED = {
  M003K: square, M131E: square,
  M4315: { 0: '11 12 22 31 32', 90: '11 21 31 41', 180: '', 270: '21 41' },
  M005S: { 0: '11 12 13 23 31 32 33', 90: '11 21 31 41 51', 180: '', 270: '31 51' },
  M032LE: { 0: '11 12 13 14 31 32 33 34', 90: '11 21 31 41 51 61', 180: '12 14 24 32 34', 270: '' }
};
const list = (model, standing, turn) => placesOf(model, standing).filter(p => p.turn === turn).map(p => `${p.x + 1}${p.y + 1}`).sort().join(' ');
const cellsOf = (x, y, w, h) => Array.from({ length: w * h }, (_, i) => [x + (i % w), y + Math.floor(i / w)]);
for (const model of MODELS) for (const turn of TURNS) {
  assert.equal(list(model, false, turn), EXPECTED[model][turn], `${model} ${turn} lying`);
  // Standing: every single cell (c, r) of the footprint becomes (r, 7 - c); the corner follows from all of them.
  const { w, h } = sizeOf(model, turn);
  const standing = EXPECTED[model][turn].split(' ').filter(Boolean).map(at => {
    const cells = cellsOf(Number(at[0]), Number(at[1]), w, h).map(([c, r]) => [r, 7 - c]);
    return `${Math.min(...cells.map(c => c[0]))}${Math.min(...cells.map(c => c[1]))}`;
  }).sort().join(' ');
  assert.equal(list(model, true, (turn + 270) % 360), standing, `${model} ${turn} standing`);
}

/* An arrangement is sound when all modules are on places from the list and none overlap. */
function sound(layout) {
  const taken = new Set();
  for (const model of layout.shown) {
    const at = layout.at[model], { w, h } = sizeOf(model, at[2]);
    assert.ok(deck.allowed(layout, model, at), `${model} at ${at}`);
    for (const cell of cellsOf(at[0], at[1], w, h)) { assert.ok(!taken.has(`${cell}`), `${model} overlaps at ${cell}`); taken.add(`${cell}`); }
  }
}
const random = (seed => () => (seed = (seed * 16807) % 2147483647) / 2147483647)(7), pick = items => items[Math.floor(random() * items.length)];
for (const standing of [false, true]) {
  const layout = deck.defaultLayout(standing), connected = new Set(['M4315', 'M032LE', 'M003K', 'M131E']);
  assert.deepEqual(deck.settle(layout, connected).noRoom, []); sound(layout);
  assert.deepEqual(layout.at, deck.defaultLayout(standing).at, 'the default arrangement is used as it is');
  // Turning the base loses nothing, and turning it back restores everything.
  const before = structuredClone(layout); deck.turnBase(layout); sound(layout); deck.turnBase(layout); assert.deepEqual(layout, before);
}
/* Arrow keys reach every place. */
for (const model of MODELS) for (const standing of [false, true]) for (const turn of turnsOf(model, standing)) {
  const places = placesOf(model, standing).filter(p => p.turn === turn), seen = new Set(), next = [[places[0].x, places[0].y, turn]];
  while (next.length) { const at = next.pop(); if (seen.has(`${at}`)) continue; seen.add(`${at}`); for (const way of [[0, 1], [0, -1], [1, 0], [-1, 0]]) next.push(stepFrom(model, standing, at, way)); }
  assert.equal(seen.size, places.length, `${model} ${turn} ${standing}`);
}
/* Any mix of putting, exchanging, turning, taking off and turning the base stays sound. */
for (let round = 0; round < 300; round++) {
  const layout = deck.defaultLayout(random() < .5);
  for (let step = 0; step < 25; step++) {
    const model = pick(MODELS), roll = random();
    if (roll < .6) {
      const at = pick(deck.placesFor(layout, model)), others = layout.shown.filter(m => m !== model), { moved, off } = deck.exchange(layout, model, at, nobody);
      assert.deepEqual(layout.at[model], at); for (const m of others) assert.ok(layout.shown.includes(m) !== off.includes(m) && !(moved.includes(m) && off.includes(m)));
    } else if (roll < .85 && layout.shown.includes(model)) {
      const old = layout.at[model], at = deck.turned(layout, model, old);
      if (at) { assert.notEqual(at[2], old[2]); assert.ok(turnsOf(model, layout.standing).includes(at[2])); layout.at[model] = at; }
      else assert.ok(deck.placesFor(layout, model).every(p => p[2] === old[2] || deck.inTheWay(layout, model, p).length), 'says no only when nothing fits');
    } else if (roll < .93) deck.takeOffBase(layout, model, nobody); else deck.turnBase(layout);
    sound(layout);
  }
}
{ // In place when that fits, otherwise the nearest place.
  const layout = { ...deck.defaultLayout(), at: { M003K: [4, 0, 0], M4315: [0, 1, 0] }, shown: ['M003K'] };
  assert.deepEqual(deck.turned(layout, 'M003K', [4, 0, 0]), [4, 0, 90]);
  assert.deepEqual(deck.turned(layout, 'M003K', [4, 0, 90]), [4, 0, 270], '180 does not fit and is skipped');
  assert.deepEqual(deck.turned(layout, 'M003K', [2, 1, 0]), [2, 0, 90], 'no contact there, so it moves one cell');
  layout.shown = ['M4315']; assert.deepEqual(deck.turned(layout, 'M4315', [1, 1, 0]), [1, 0, 90]);
}

/* Arrangements saved before modules could be turned: every place that fitted the grid was allowed. */
const STORE = 'masterhub.layout.v1';
let old = 0, moved = 0, slowest = 0;
for (let round = 0; round < 3000; round++) {
  const standing = random() < .5, [cols, rows] = standing ? [4, 6] : [6, 4], at = {}, shown = [], taken = new Set();
  for (const model of [...MODELS].sort(() => random() - .5)) {
    const { w, h } = MODULES[model], spots = cellsOf(0, 0, Math.max(0, cols - w + 1), Math.max(0, rows - h + 1)).filter(([x, y]) => cellsOf(x, y, w, h).every(c => !taken.has(`${c}`)));
    if (!spots.length) continue;
    at[model] = pick(spots); shown.push(model); cellsOf(...at[model], w, h).forEach(c => taken.add(`${c}`));
  }
  saved.set(STORE, JSON.stringify({ standing, at, shown, preview: [shown[0]], off: MODELS.filter(m => !shown.includes(m)) }));
  const start = performance.now(), { layout, repaired } = deck.loadLayout(); slowest = Math.max(slowest, performance.now() - start);
  sound(layout); assert.equal(layout.standing, standing); assert.deepEqual([...layout.shown].sort(), [...shown].sort(), `all modules stay on the base: ${saved.get(STORE)}`);
  old++; if (repaired.length) moved++; else for (const m of shown) assert.deepEqual(layout.at[m], [...at[m], 0]);
  deck.saveLayout(layout); assert.deepEqual(deck.loadLayout(), { layout, repaired: [] }, 'a repaired arrangement is left alone');
}
for (const broken of ['', '{', 'null', '[]', '{"at":5,"shown":7}', '{"standing":true,"shown":["M4315","M4315","nope"],"at":{"M4315":[99,-7,13],"M005S":["a"]}}', '{"shown":["M003K"],"at":{"M003K":[0,0,180]},"preview":null}']) {
  saved.set(STORE, broken); const { layout } = deck.loadLayout(); sound(layout); for (const m of Object.keys(layout.at)) assert.ok(deck.allowed(layout, m, layout.at[m]), broken);
}

/* The controls turn with the module and keep their numbers. */
const point = (transform, x, y) => {
  for (const [, kind, a, b] of [...transform.matchAll(/(translate|rotate)\(([-\d.]+) ?([-\d.]*)\)/g)].reverse()) {
    if (kind === 'translate') { x += Number(a); y += Number(b); continue; }
    const angle = Number(a) * Math.PI / 180; [x, y] = [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];
  }
  return [Math.round(x), Math.round(y)];
};
function centres(model, turn, standing) {
  const layout = { ...deck.defaultLayout(standing), shown: [model] }; layout.at[model] = deck.placesFor(layout, model, turn)[0];
  const html = deck.drawBase(layout, () => 'on', false, null), body = html.match(/class="body" transform="([^"]*)"/)[1];
  return [...html.matchAll(/data-c="([^"]+)".*?class="area" ([^>]*)\/>/g)].map(([, id, shape]) => {
    const n = Object.fromEntries([...shape.matchAll(/(\w+)="([-\d.]+)"/g)].map(([, k, v]) => [k, Number(v)]));
    return [id, ...point(body, n.cx ?? n.x + n.width / 2, n.cy ?? n.y + n.height / 2)];
  });
}
for (const model of MODELS) for (const standing of [false, true]) for (const turn of turnsOf(model, standing)) {
  const found = centres(model, turn, standing), { w, h } = sizeOf(model, turn), { w: W, h: H } = MODULES[model], upright = centres(model, 0, false);
  assert.deepEqual(found.map(f => f[0]), Array.from({ length: MODULES[model].count }, (_, i) => `${model}:${i}`));
  found.forEach(([, x, y], i) => {
    assert.ok(x > 0 && y > 0 && x < w * 100 && y < h * 100, `${model} ${turn} ${i} is inside`);
    const [, ux, uy] = upright[i], want = { 0: [ux, uy], 90: [H * 100 - uy, ux], 180: [W * 100 - ux, H * 100 - uy], 270: [uy, W * 100 - ux] }[turn];
    assert.ok(Math.hypot(x - want[0], y - want[1]) < 2, `${model} ${turn} ${i}: ${x},${y} instead of ${want}`);
  });
}
const single = turn => centres('M003K', turn, turn === 180).find(c => c[0] === `M003K:${KNOB_PLACES.indexOf('top')}`).slice(1);
assert.ok(single(0)[1] < 100, 'the single knob is at the top'); assert.ok(single(90)[0] > 100); assert.ok(single(180)[1] > 100); assert.ok(single(270)[0] < 100);
// One list says which knob has which index. The picture, the click areas and the names follow it, and
// the second argument is a copy of the console in which that list is the other way round.
assert.deepEqual(KNOB_PLACES, ['lower-left', 'lower-right', 'top']);
const other = { model: await import(pathToFileURL(`${process.argv[3]}/model.js`).href), deck: await import(pathToFileURL(`${process.argv[3]}/deck.js`).href) };
assert.deepEqual(other.model.KNOB_PLACES, [...KNOB_PLACES].reverse());
for (const [console, places, name] of [[deck, KNOB_PLACES, controlName], [other.deck, other.model.KNOB_PLACES, other.model.controlName]]) {
  const layout = { ...console.defaultLayout(), shown: ['M003K'] }, html = console.drawBase(layout, () => 'on', false, null);
  const drawn = [...html.matchAll(/data-c="M003K:(\d)".*?cx="([\d.]+)" cy="([\d.]+)"/g)].map(([, i, x, y]) => [Number(i), Number(y) < 100 ? 'top' : Number(x) < 100 ? 'lower-left' : 'lower-right']);
  assert.deepEqual(drawn, places.map((place, i) => [i, place]));
  places.forEach((place, i) => assert.equal(name(`M003K:${i}`), `旋鈕 ${i + 1}${place === 'top' ? '（單獨那顆）' : ''}`));
}
for (const turn of TURNS) { const [x, y] = point(`rotate(${turn})`, 0, -1); assert.deepEqual(upOf(turn).map(n => n + 0), [x + 0, y + 0]); }
assert.ok(MODELS.every(m => !/[左右上下]/.test(controlName(`${m}:0`) + controlName(`${m}:1`))), 'names hold in every direction');
/* The engine says where the modules sit: the arrangement follows, until the user moves something and the module does not. */
{
  const all = new Set(['M4315', 'M032LE', 'M003K', 'M131E']), real = { M4315: [0, 0, 0], M032LE: [0, 3, 0], M003K: [4, 2, 0], M131E: [4, 0, 90] };
  const layout = deck.defaultLayout(); deck.settle(layout, all);
  assert.deepEqual(deck.followBase(layout, {}, undefined, all), { moved: [], outside: [], changed: false });
  assert.deepEqual(deck.followBase(layout, real, false, all).outside, []); deck.settle(layout, all);
  for (const model of all) assert.deepEqual(layout.at[model], real[model]);
  assert.deepEqual([...layout.shown].sort(), [...all].sort());
  assert.equal(deck.followBase(layout, real, false, all).changed, false);
  // The user's own change stays, also in the next visit.
  deck.takeOffBase(layout, 'M131E', all); deck.saveLayout(layout);
  const again = deck.loadLayout().layout; assert.equal(deck.followBase(again, real, false, all).changed, false); assert.ok(!again.shown.includes('M131E'));
  // Really moved: it is back. What it lands on makes room.
  const swapped = { ...real, M003K: [4, 0, 0], M131E: [4, 2, 0] };
  assert.deepEqual(deck.followBase(again, swapped, false, all).moved.sort(), ['M003K', 'M131E']); deck.settle(again, all);
  for (const model of all) assert.deepEqual(again.at[model], swapped[model]);
  // Standing up turns everything; a module that moves then lands where it is seen.
  assert.ok(deck.followBase(again, swapped, true, all).changed); assert.ok(again.standing);
  const direct = { ...deck.defaultLayout(true) }; deck.followBase(direct, swapped, true, all); assert.deepEqual(direct.at.M131E, again.at.M131E); assert.deepEqual(direct.at.M4315, again.at.M4315);
  assert.ok(deck.followBase(again, swapped, false, all).changed); for (const model of all) assert.deepEqual(again.at[model], swapped[model]);
  // Over the edge: the nearest place on the base. A module that was away is looked at anew.
  assert.deepEqual(deck.followBase(again, { ...swapped, M032LE: [-1, 3, 0] }, false, all).outside, ['M032LE']); assert.ok(deck.allowed(again, 'M032LE', again.at.M032LE));
  deck.followBase(again, {}, false, new Set(['M4315'])); assert.ok(!('M003K' in again.seen));
}
console.log(`places ok; ${old} old arrangements, ${moved} repaired, slowest ${slowest.toFixed(1)} ms`);
