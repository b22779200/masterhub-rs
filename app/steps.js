// What is behind a sequence: reading, moving and unpacking its steps, and making steps out of a recording.
import { T } from './lang.js';
import { blockOf, describe, waitText } from './model.js';

// The same limits as hub-macros.
export const recordLimits = { sequenceSteps: 512, delayMs: 60000, totalDelayMs: 300000, rounds: 9999, nesting: 4 };
export const BUTTONS = { left: T('左鍵'), right: T('右鍵'), middle: T('中鍵'), back: T('側邊的上一頁鍵'), forward: T('側邊的下一頁鍵') };
export const totalDelay = steps => steps.reduce((sum, step) => sum + (step.delay_ms || 0), 0);
export const doesSomething = step => !!(step.action || step.input || step.snippet !== undefined);

/** How deep every step is inside repeated parts, or nothing if a beginning or an end is missing. */
export function levels(steps) {
  let depth = 0; const all = [];
  for (const step of steps) {
    if (step.repeat_end && --depth < 0) return null;
    all.push(depth);
    if (step.repeat !== undefined && ++depth > recordLimits.nesting) return null;
  }
  return depth ? null : all;
}
/** The end that belongs to the repeated part that begins at `i`. */
export function endOf(steps, i) {
  for (let at = i, depth = 0; at < steps.length; at++) { if (steps[at].repeat !== undefined) depth++; if (steps[at].repeat_end && --depth === 0) return at; }
  return i;
}
/** The steps with one of them in front of the one that is at `to` now. A repeated part moves as a whole. Nothing if it does not fit there. */
export function moved(steps, from, to) {
  const end = steps[from].repeat !== undefined ? endOf(steps, from) : from;
  if (to >= from && to <= end + 1) return null;
  const taken = steps.slice(from, end + 1), rest = [...steps.slice(0, from), ...steps.slice(end + 1)];
  rest.splice(to > end ? to - taken.length : to, 0, ...taken);
  return levels(rest) ? rest : null;
}
/** Removes one step. Of a repeated part only the repeating goes, what is in it stays. */
export function without(steps, i) {
  if (steps[i].repeat !== undefined) { const end = endOf(steps, i); return steps.filter((_, at) => at !== i && at !== end); }
  if (steps[i].repeat_end) return without(steps, steps.findIndex((step, at) => step.repeat !== undefined && endOf(steps, at) === i));
  return steps.filter((_, at) => at !== i);
}
/** The steps with the shared parts put in. */
export const unpack = (steps, parts = []) => steps.flatMap(step => step.snippet === undefined ? [step] : parts?.find(part => part.id === step.snippet)?.steps || []);
/** Every single action that belongs to what a key does. */
export const actionsIn = (action, parts) => action.steps ? unpack(action.steps, parts).map(step => step.action).filter(Boolean) : [action];

const where = at => at ? T('（{0}）', `${at[0]}, ${at[1]}`) : '';
export function stepText(step, config) {
  if (step.action) return describe(step.action, config);
  if (step.delay_ms !== undefined) return waitText(step.delay_ms);
  if (step.repeat !== undefined) return step.repeat ? T('下面這段做 {0} 次', step.repeat) : T('下面這段一直重複，到再按一次為止');
  if (step.repeat_end) return T('重複到這裡');
  if (step.snippet !== undefined) return T('片段「{0}」', config.snippets?.find(part => part.id === step.snippet)?.name || T('找不到了'));
  const [[kind, what]] = Object.entries(step.input);
  switch (kind) {
    case 'key_down': return T('按住 {0} 不放', what);
    case 'key_up': return T('放開 {0}', what);
    case 'click': return [, T('點一下滑鼠{0}{1}', BUTTONS[what.button], where(what.at)), T('點兩下滑鼠{0}{1}', BUTTONS[what.button], where(what.at)), T('點三下滑鼠{0}{1}', BUTTONS[what.button], where(what.at))][what.count];
    case 'button_down': return T('按住滑鼠{0}不放{1}', BUTTONS[what.button], where(what.at));
    case 'button_up': return T('放開滑鼠{0}{1}', BUTTONS[what.button], where(what.at));
    case 'move_to': return T('滑鼠移到{0}', where(what));
    default: return what > 0 ? T('滾輪往上滾 {0} 格', Math.abs(what)) : T('滾輪往下滾 {0} 格', Math.abs(what));
  }
}
export const stepIcon = step => step.delay_ms !== undefined ? 'timer' : step.repeat !== undefined || step.repeat_end ? 'repeat' : step.snippet !== undefined ? 'puzzle' : step.input.key_down || step.input.key_up ? 'keyboard' : 'mouse';

/* ---------- ready-made steps ---------- */
const press = (...keys) => ({ action: { type: 'hotkey', keys } }), wait = ms => ({ delay_ms: ms }), endless = [{ repeat: 0 }, { repeat_end: {} }];
const again = (...steps) => [endless[0], ...steps, endless[1]];
/** `[id, icon, name, what it does, steps]`. All of them work without filling in anything. */
export const TEMPLATES = [
  ['copy-all', 'copy', T('整頁複製'), T('全選，再複製'), [press('Ctrl', 'A'), wait(100), press('Ctrl', 'C')]],
  ['carry', 'clipboard-paste', T('複製到另一個視窗'), T('複製選到的內容，切到上一個視窗貼上'), [press('Ctrl', 'C'), wait(200), press('Alt', 'Tab'), wait(500), press('Ctrl', 'V')]],
  ['send', 'type-text', T('貼上並送出'), T('貼上，再按 Enter'), [press('Ctrl', 'V'), wait(200), press('Enter')]],
  ['look', 'globe', T('存檔後看網頁'), T('存檔，切到上一個視窗，重新整理'), [press('Ctrl', 'S'), wait(300), press('Alt', 'Tab'), wait(500), press('F5')]],
  ['clicks', 'mouse', T('滑鼠連點'), T('在游標的位置每秒點五下，再按一次就停'), again({ input: { click: { button: 'left', count: 1 } } }, wait(200))],
  ['scroll', 'list-ordered', T('自動往下捲'), T('每兩秒捲一格，再按一次就停'), again({ input: { wheel: -1 } }, wait(2000))],
  ['refresh', 'repeat', T('定時重新整理'), T('每 30 秒按一次 F5，再按一次就停'), again(press('F5'), wait(30000))]
];

/* ---------- a recording ---------- */
const MODIFIERS = ['Ctrl', 'Alt', 'Shift', 'Win'];
const near = (a, b) => Math.abs(a.x - b.x) <= 6 && Math.abs(a.y - b.y) <= 6;
// A click ends after this time at the latest, a second one belongs to it that long, and turns of the wheel are one.
const CLICK = 600, AGAIN = 500, WHEEL = 400;
/** Leaves out the click or the key that has stopped the recording in this page. */
export function withoutStop(events, how) {
  const last = events.findLastIndex(e => e.down && (how === 'click' ? e.kind === 'button' && e.button === 'left' : e.kind === 'key' && ['Enter', 'Space'].includes(e.name)));
  return last < 0 ? events : events.slice(0, last);
}
/**
 * Makes steps out of what was heard. `exact`: every key and button goes down and up as it did. Otherwise they become
 * shortcuts and clicks. `waits`: "as" they were, "even" for a tenth of a second between all, or "none".
 */
export function arrange(events, { exact = false, waits = 'as' } = {}) {
  const steps = []; let last = null;
  const put = (at, step) => {
    const ms = last === null || waits === 'none' ? 0 : waits === 'even' ? 100 : Math.min(Math.round(Math.max(0, at - last) / 10) * 10, recordLimits.delayMs);
    if (ms) steps.push({ delay_ms: ms });
    steps.push(step); last = at;
  };
  const input = (at, kind, what) => put(at, { input: { [kind]: what } }), at = e => [e.x, e.y];
  const wheel = e => {
    const before = steps.at(-1)?.input?.wheel;
    if (before && Math.sign(before) === Math.sign(e.notches) && e.at - last < WHEEL && Math.abs(before + e.notches) <= 100) { steps.at(-1).input.wheel += e.notches; last = e.at; } else input(e.at, 'wheel', e.notches);
  };
  if (exact) {
    // What never comes up again belongs to stopping the recording.
    const same = (a, b) => a.kind === b.kind && a.name === b.name && a.button === b.button;
    events.forEach((e, i) => {
      if (e.kind === 'wheel') return wheel(e);
      const whole = e.down ? events.slice(i + 1).some(o => same(o, e) && !o.down) : events.slice(0, i).some(o => same(o, e) && o.down);
      if (!whole) return;
      if (e.kind === 'key') input(e.at, e.down ? 'key_down' : 'key_up', e.name); else input(e.at, e.down ? 'button_down' : 'button_up', { button: e.button, at: at(e) });
    });
    return steps;
  }
  const held = new Map(), down = new Map(), really = new Set(); let click = null;
  // A modifier that is held while the mouse does something has to stay down.
  const hold = time => { for (const [name, key] of held) if (!key.real) { key.real = true; input(time, 'key_down', name); } };
  const press = () => { for (const [button, e] of down) { really.add(button); input(e.at, 'button_down', { button, at: at(e) }); } down.clear(); };
  const waiting = () => MODIFIERS.filter(name => held.get(name)?.real === false);
  for (const e of events) {
    if (e.kind === 'key') {
      if (MODIFIERS.includes(e.name)) {
        if (e.down) { held.set(e.name, { used: false, real: false }); continue; }
        const key = held.get(e.name), names = waiting().filter(name => !held.get(name).used); held.delete(e.name);
        if (key?.real) { press(); input(e.at, 'key_up', e.name); } else if (key && !key.used) { press(); for (const name of names) if (held.has(name)) held.get(name).used = true; put(e.at, { action: { type: 'hotkey', keys: names } }); }
      } else if (e.down) {
        press(); const names = waiting(); for (const name of names) held.get(name).used = true;
        put(e.at, { action: { type: 'hotkey', keys: [...names, e.name] } });
      }
    } else if (e.kind === 'wheel') { press(); hold(e.at); wheel(e); }
    else if (e.down) { press(); hold(e.at); down.set(e.button, e); }
    else {
      const begun = down.get(e.button);
      if (!begun) { if (really.delete(e.button)) input(e.at, 'button_up', { button: e.button, at: at(e) }); continue; }
      if (!near(begun, e) || e.at - begun.at > CLICK) { press(); really.delete(e.button); input(e.at, 'button_up', { button: e.button, at: at(e) }); continue; }
      down.delete(e.button);
      if (click && steps.at(-1) === click.step && click.e.button === e.button && near(click.e, begun) && begun.at - click.e.at < AGAIN && click.step.input.click.count < 3) { click.step.input.click.count++; click.e = begun; last = begun.at; continue; }
      input(begun.at, 'click', { button: e.button, count: 1, at: at(begun) }); click = { step: steps.at(-1), e: begun };
    }
  }
  const end = events.at(-1)?.at;
  for (const button of really) input(end, 'button_up', { button });
  for (const [name, key] of held) if (key.real) input(end, 'key_up', name);
  return steps;
}
/** As many of the first new steps as still fit behind the others. */
export function fitting(before, steps) {
  let n = 0, wait = totalDelay(before);
  while (n < steps.length && before.length + n < recordLimits.sequenceSteps && (wait += steps[n].delay_ms || 0) <= recordLimits.totalDelayMs) n++;
  return steps.slice(0, n);
}
