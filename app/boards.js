// Which ways there are to put modules on the base, what is wrong with a place, and how to get from
// one arrangement to another. Two things decide: the 12 posts of the base have to go into the holes
// under the module, and its contact has to meet one of the base. The first makes it sit, the second
// gives it power.
import { SPEC } from './device-svg.js';
import { placesOf, sizeOf } from './mount.js';

export const sizeOfBase = standing => standing ? [...SPEC.base.cells].reverse() : SPEC.base.cells;
const [WIDE] = SPEC.base.cells;
/** The posts, in cells, as the user sees them. */
export const postsOf = standing => {
  const { grid_origin_mm: [ox, oy], cell_pitch_mm: pitch } = SPEC.coordinate_system;
  return SPEC.base.alignment_posts_mm.map(([x, y]) => [Math.floor((x - ox) / pitch) + .5, Math.floor((y - oy) / pitch) + .5]).map(([x, y]) => standing ? [y, WIDE - x] : [x, y]);
};
export const sameSeat = (a, b) => !!a && !!b && a.every((n, i) => n === b[i]);
const covers = (model, [x, y, turn]) => { const { w, h } = sizeOf(model, turn); return { x, y, w, h }; };
export const overlaps = (a, at, b, bt) => { const p = covers(a, at), q = covers(b, bt); return p.x < q.x + q.w && q.x < p.x + p.w && p.y < q.y + q.h && q.y < p.y + p.h; };

/** How far from a cell a module may be and still slip onto the posts. */
const SLACK = .28;
/** Half as wide as a post, in cells. */
const POST = .15;
/**
 * What happens to a module at this place, which need not be on a cell:
 * `ok`; `dry`: sits but gets no power, with the nearest right place in `to`; `blocked`: the posts in
 * `posts` are in the way; `outside`: not fully on the base.
 */
export function checkSeat(model, [x, y, turn], standing) {
  const { w, h } = sizeOf(model, turn), [cols, rows] = sizeOfBase(standing), seat = [Math.round(x), Math.round(y), turn];
  const to = nearestRight(model, seat, standing);
  if (Math.abs(x - seat[0]) > SLACK || Math.abs(y - seat[1]) > SLACK) return { state: 'blocked', seat, to, posts: postsOf(standing).filter(([px, py]) => px > x - POST && px < x + w + POST && py > y - POST && py < y + h + POST) };
  if (seat[0] < 0 || seat[1] < 0 || seat[0] + w > cols || seat[1] + h > rows) return { state: 'outside', seat, to, posts: [] };
  return { state: placesOf(model, standing).some(p => sameSeat([p.x, p.y, p.turn], seat)) ? 'ok' : 'dry', seat, to, posts: [] };
}
/** The right place that takes the least: moving by a cell counts 1, a quarter turn 1.5. */
export function nearestRight(model, [x, y, turn], standing) {
  const cost = p => Math.abs(p.x - x) + Math.abs(p.y - y) + (p.turn === turn ? 0 : (p.turn - turn + 360) % 180 ? 1.5 : 2);
  const best = placesOf(model, standing).map(p => ({ at: [p.x, p.y, p.turn], cost: cost(p) })).sort((a, b) => a.cost - b.cost)[0];
  return best.at;
}
/** How to get from one place to another: cells to the right and down, and degrees clockwise. */
export const wayBetween = (from, to) => ({ right: to[0] - from[0], down: to[1] - from[1], turn: (to[2] - from[2] + 360) % 360 });

/**
 * Every arrangement of these modules in which all of them get power, as `{ model: [x, y, turn] }`
 * with what tells them apart. Modules that do not fit together give an empty list.
 */
export function boardsOf(models, standing) {
  const [cols, rows] = sizeOfBase(standing), all = (1 << cols * rows) - 1, found = [];
  const options = models.map(model => placesOf(model, standing).map(p => {
    let mask = 0; for (let i = 0; i < p.w; i++) for (let j = 0; j < p.h; j++) mask |= 1 << (p.y + j) * cols + p.x + i;
    return { mask, at: [p.x, p.y, p.turn] };
  }));
  const go = (index, taken, seats) => {
    if (index === models.length) return found.push(describeBoard(Object.fromEntries(models.map((model, i) => [model, seats[i]])), taken === all));
    for (const { mask, at } of options[index]) if (!(mask & taken)) go(index + 1, taken | mask, [...seats, at]);
  };
  if (models.length) go(0, 0, []);
  return found;
}
function describeBoard(at, full) {
  const turns = Object.values(at).map(([, , turn]) => turn), same = new Set(turns).size === 1;
  return { at, full, upright: turns.every(turn => turn === 0), same, straight: turns.filter(turn => turn === 0).length };
}
export const boardKey = at => Object.keys(at).sort().map(model => `${model}:${at[model]}`).join(' ');
/** How many modules can stay where they are. `now`: the places now. */
export const staying = (at, now) => Object.keys(at).filter(model => sameSeat(at[model], now[model])).length;
/** The best first: a base without gaps, everything readable, one direction, and little to move. */
export function ranked(boards, now = {}) {
  const middle = ({ at }) => Object.values(at).reduce((sum, [x, y]) => sum + x + y, 0);
  const worth = b => (b.full ? 1000 : 0) + b.straight * 100 + (b.same ? 50 : 0) + staying(b.at, now) * 10;
  return boards.map(b => ({ ...b, worth: worth(b), stays: staying(b.at, now), order: middle(b) })).sort((a, b) => b.worth - a.worth || a.order - b.order || boardKey(a.at).localeCompare(boardKey(b.at)));
}
/** The largest groups of these modules that have an arrangement, when all of them together do not fit. */
export function groupsThatFit(models, standing) {
  for (let size = models.length; size > 0; size--) {
    const groups = pick(models, size).filter(group => cellsOf(group) <= WIDE * SPEC.base.cells[1] && boardsOf(group, standing).length);
    if (groups.length) return groups;
  }
  return [];
}
const pick = (list, size) => size === 0 ? [[]] : list.flatMap((one, i) => pick(list.slice(i + 1), size - 1).map(rest => [one, ...rest]));
export const cellsOf = models => models.reduce((sum, model) => { const { w, h } = sizeOf(model); return sum + w * h; }, 0);

/**
 * What to do next to get to `target`. `now`: where modules are, `null` for one whose place is not
 * known. `put` or `move` a module, `lift` one that is in the way, or `done`. Following it always ends:
 * every step puts one module right, or takes away one that is wrong.
 */
export function nextStep(target, now) {
  const right = model => sameSeat(now[model], target[model]);
  const open = Object.keys(target).filter(model => !right(model)).sort((a, b) => target[a][1] - target[b][1] || target[a][0] - target[b][0]);
  if (!open.length) return { do: 'done', right: Object.keys(target).length };
  const inTheWay = model => Object.keys(now).filter(other => other !== model && now[other] && !right(other) && overlaps(model, target[model], other, now[other]));
  const model = open.find(one => !inTheWay(one).length), count = { right: Object.keys(target).length - open.length };
  if (!model) return { do: 'lift', model: inTheWay(open[0])[0], ...count };
  return { do: now[model] ? 'move' : 'put', model, at: target[model], from: now[model] || null, ...count };
}

/* ---------- arrangements that the user has saved: kept as on a base that lies down, like the engine sees them ---------- */
export const MOST_BOARDS = 20;
const lie = (model, [x, y, turn]) => [WIDE - y - sizeOf(model, turn).h, x, (turn + 90) % 360];
const stand = (model, [x, y, turn]) => [y, WIDE - x - sizeOf(model, turn).w, (turn + 270) % 360];
/** For the settings: columns and rows from 1, as the engine reports them. */
export const toModules = (at, standing) => Object.keys(at).sort().map(model => { const [x, y, turn] = standing ? lie(model, at[model]) : at[model]; return { model, column: x + 1, row: y + 1, rotation_degrees: turn }; });
/** The way back, with the base lying down or standing. */
export const fromModules = (modules, standing) => Object.fromEntries(modules.map(({ model, column, row, rotation_degrees: turn }) => { const at = [column - 1, row - 1, turn]; return [model, standing ? stand(model, at) : at]; }));
