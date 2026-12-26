// Where a module can sit on the base, and how it can be turned.
// The contact pads and the shapes come from src/placement.rs of cmh-sdk 0.1.1 (MIT OR Apache-2.0,
// used here under MIT, see THIRD_PARTY_NOTICES.md). Every list of places is worked out from them.
import { MODULES } from './model.js';

import { SPEC } from './device-svg.js';
const PADS = SPEC.contacts.map(p => [p.column, p.row, p.side]);
const [COLUMNS, ROWS] = SPEC.base.cells;
const CONTACT = Object.fromEntries(Object.entries(SPEC.modules).map(([model, m]) => [model, m.contact_side]));
const CLOCKWISE = { bottom: 'left', left: 'top', top: 'right', right: 'bottom' };

/** Every place on a base that lies down. `x` and `y` count cells from 0, `turn` is clockwise, seen on the base. */
function lyingPlaces(model) {
  let { w, h } = MODULES[model], side = CONTACT[model], [cx, cy] = [w - 1, h - 1];
  const places = [];
  for (let turn = 0; turn < 360; turn += 90) {
    for (const [column, row, padSide] of PADS) {
      const x = column - 1 - cx, y = row - 1 - cy;
      // A module may hang over the edge in reality; the console offers only what is fully on the base.
      if (padSide === side && x >= 0 && y >= 0 && x + w <= COLUMNS && y + h <= ROWS) places.push({ x, y, w, h, turn });
    }
    // A quarter turn clockwise carries the cell (x, y) to (h - 1 - y, x).
    [cx, cy] = [h - 1 - cy, cx]; [w, h] = [h, w]; side = CLOCKWISE[side];
  }
  return places;
}
/** The same place when the base stands: it is turned a quarter counterclockwise, with everything on it. */
const stand = ({ x, y, w, h, turn }) => ({ x: y, y: COLUMNS - x - w, w: h, h: w, turn: (turn + 270) % 360 });
const inOrder = (a, b) => a.turn - b.turn || a.y - b.y || a.x - b.x;
const all = Object.fromEntries(Object.keys(CONTACT).map(model => { const lying = lyingPlaces(model); return [model, [lying.sort(inOrder), lying.map(stand).sort(inOrder)]]; }));

/** Every place of a module as the user sees it, with the base lying down or standing. */
export const placesOf = (model, standing) => all[model][standing ? 1 : 0];
/** The ways a module can be turned, as the user sees them. */
export const turnsOf = (model, standing) => [...new Set(placesOf(model, standing).map(place => place.turn))];
/** The size of a module that is turned. */
export const sizeOf = (model, turn = 0) => { const { w, h } = MODULES[model]; return turn % 180 ? { w: h, h: w } : { w, h }; };
/** The way that is up on the module, as the user sees it. */
export const upOf = turn => ({ 0: [0, -1], 90: [1, 0], 180: [0, 1], 270: [-1, 0] })[turn];
const middle = (model, [x, y, turn]) => { const { w, h } = sizeOf(model, turn); return [x + w / 2, y + h / 2]; };
/** How far the middle of a module moves between two places. */
export const distance = (model, a, b) => { const [ax, ay] = middle(model, a), [bx, by] = middle(model, b); return Math.hypot(ax - bx, ay - by); };
/** The next place in a direction, for the arrow keys: along the direction first, then to the side. */
export function stepFrom(model, standing, [x, y, turn], [wx, wy]) {
  const ahead = placesOf(model, standing).filter(p => p.turn === turn).map(p => ({ at: [p.x, p.y, turn], along: (p.x - x) * wx + (p.y - y) * wy, aside: Math.abs((p.x - x) * wy) + Math.abs((p.y - y) * wx) })).filter(p => p.along > 0);
  return ahead.sort((a, b) => a.along + 2 * a.aside - b.along - 2 * b.aside)[0]?.at || [x, y, turn];
}
