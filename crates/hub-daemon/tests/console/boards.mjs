// Checks the arrangements that the console offers. Run by tests/console.rs with a copy of app/ as the argument.
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';

globalThis.localStorage = { getItem: () => null, setItem: () => {} };
const from = file => import(pathToFileURL(`${process.argv[2]}/${file}`).href);
const { MODULES } = await from('model.js');
const { placesOf, sizeOf } = await from('mount.js');
const { contactFor } = await from('device-svg.js');
const b = await from('boards.js');
const MODELS = Object.keys(MODULES), TURNS = [0, 90, 180, 270], SIDES = [false, true];

// How many places hold a module, and in how many of them it gets power.
const EXPECTED = { M4315: [20, 11], M005S: [28, 14], M032LE: [36, 19], M003K: [60, 24], M131E: [60, 24] };
for (const standing of SIDES) {
  const [cols, rows] = b.sizeOfBase(standing);
  assert.equal(b.postsOf(standing).length, 12);
  assert.ok(b.postsOf(standing).every(([x, y]) => x > 0 && y > 0 && x < cols && y < rows && x % 1 === .5 && y % 1 === .5), 'every post is in the middle of a cell');
  for (const model of MODELS) {
    const count = { ok: 0, dry: 0 };
    for (const turn of TURNS) for (let x = -1; x <= cols; x++) for (let y = -1; y <= rows; y++) {
      const seat = b.checkSeat(model, [x, y, turn], standing);
      if (seat.state === 'outside') continue;
      count[seat.state]++;
      // The contacts are looked up in another way there.
      assert.equal(seat.state === 'ok', !!contactFor(model, [x, y, turn], standing), `${model} ${[x, y, turn]}`);
      assert.equal(b.checkSeat(model, seat.to, standing).state, 'ok', 'the advice is right');
      if (seat.state === 'ok') assert.deepEqual(seat.to, [x, y, turn]);
      else { const way = b.wayBetween(seat.seat, seat.to); assert.ok(way.right || way.down || way.turn); }
      // Half a cell further some post is always in the way.
      const half = b.checkSeat(model, [x + .5, y, turn], standing);
      assert.equal(half.state, 'blocked'); assert.ok(half.posts.length, `${model} ${[x, y, turn]} meets a post`);
    }
    assert.deepEqual([count.ok + count.dry, count.ok], EXPECTED[model], model);
  }
}

const right = (at, standing) => {
  const [cols, rows] = b.sizeOfBase(standing), used = new Set();
  for (const [model, [x, y, turn]] of Object.entries(at)) {
    assert.ok(contactFor(model, [x, y, turn], standing), 'every module gets power');
    const { w, h } = sizeOf(model, turn);
    for (let i = 0; i < w; i++) for (let j = 0; j < h; j++) { const cell = `${x + i},${y + j}`; assert.ok(!used.has(cell) && x + i < cols && y + j < rows, 'nothing overlaps'); used.add(cell); }
  }
  return used.size;
};
const four = ['M4315', 'M032LE', 'M003K', 'M131E'], three = ['M4315', 'M005S', 'M032LE'];
for (const standing of SIDES) {
  const all = b.boardsOf(four, standing);
  assert.equal(all.filter(one => one.full).length, 156); assert.equal(all.length, 156, 'four modules leave no gap');
  assert.equal(all.filter(one => one.full && one.upright).length, 8);
  assert.equal(new Set(all.map(one => b.boardKey(one.at))).size, all.length, 'none comes twice');
  for (const one of all) assert.equal(right(one.at, standing), 24);
}
const withFaders = SIDES.map(standing => b.boardsOf(['M4315', 'M005S', 'M032LE'], standing).filter(one => one.full));
assert.deepEqual(withFaders.map(list => [list.length, list.filter(one => one.upright).length]), [[21, 0], [21, 6]]);
for (const standing of SIDES) for (const one of b.boardsOf(three, standing)) right(one.at, standing);
assert.deepEqual(b.boardsOf(MODELS, false), [], 'five modules do not fit');
const groups = b.groupsThatFit(MODELS, false);
assert.ok(groups.length && groups.every(group => group.length === 4)); assert.deepEqual(b.groupsThatFit(four, true), [four]); assert.deepEqual(b.groupsThatFit([], false), []);

// The best is full and readable; what is there already comes before what has to be moved.
const now = { M4315: [0, 0, 0], M032LE: [0, 3, 0], M003K: [4, 0, 0], M131E: [4, 2, 0] };
const list = b.ranked(b.boardsOf(four, false), now);
assert.ok(list.slice(0, 8).every(one => one.full && one.upright) && !list[8].upright);
if (b.boardsOf(four, false).some(one => b.boardKey(one.at) === b.boardKey(now))) assert.equal(list[0].stays, 4);
assert.deepEqual(b.ranked(b.boardsOf(four, false)).map(one => b.boardKey(one.at)), b.ranked(b.boardsOf(four, false).reverse()).map(one => b.boardKey(one.at)), 'the order does not depend on chance');

// Following the steps always ends with everything right, whatever was there before.
let seed = 7; const random = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
const some = (models, standing) => { const all = b.boardsOf(models, standing); return all[random(all.length)].at; };
let longest = 0;
for (let round = 0; round < 1500; round++) {
  const standing = !!random(2), target = some(random(2) ? four : three, standing), start = random(3) ? some(random(2) ? four : ['M005S', 'M4315'], standing) : {}, seats = structuredClone(start);
  let steps = 0;
  for (;;) {
    const step = b.nextStep(target, seats); if (step.do === 'done') break;
    assert.ok(++steps < 12, 'it ends');
    if (step.do === 'lift') { assert.ok(seats[step.model]); delete seats[step.model]; continue; }
    assert.equal(step.do === 'move', !!seats[step.model]);
    for (const [other, at] of Object.entries(seats)) assert.ok(other === step.model || !b.overlaps(step.model, step.at, other, at), 'the place is free');
    seats[step.model] = step.at;
  }
  for (const model of Object.keys(target)) assert.deepEqual(seats[model], target[model]);
  longest = Math.max(longest, steps);
}
// A module that is connected but whose place is not known is asked for like one that is missing.
assert.equal(b.nextStep({ M4315: [0, 1, 0] }, { M4315: null }).do, 'put');

// The settings keep an arrangement as the engine sees it, and give it back lying and standing.
for (const standing of SIDES) for (const model of MODELS) for (const p of placesOf(model, standing)) {
  const at = { [model]: [p.x, p.y, p.turn] }, saved = b.toModules(at, standing);
  assert.deepEqual(b.fromModules(saved, standing), at);
  assert.ok(contactFor(model, b.fromModules(saved, !standing)[model], !standing), 'and it fits with the base the other way');
  assert.equal(saved[0].column >= 1 && saved[0].row >= 1, true);
}
console.log(`arrangements: ok, longest way ${longest} steps`);
