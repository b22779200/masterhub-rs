// Prints bindings with what the console thinks their picture depends on. Run by tests/console.rs.
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';
const { ACTIONS, UNKNOWN, SETS, WAYS, PANELS, lookOf, movedFace, panelKeys, setBindings } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href);
const step = { type: 'media', command: 'PlayPause' }, actions = [
  ...Object.values(ACTIONS).map(a => a.make ? a.make() : { name: 'x', steps: [{ action: step }], awaiting_import_consent: false }),
  { type: 'launch_app', program: 'a.exe', args: [] }, { type: 'set_brightness', level: 5 }, { type: 'step_brightness', step: 3 }, { type: 'step_brightness', step: -3 }, { type: 'external_plugin', plugin_id: 'obs', action: 'nothing', payload: {} },
  { type: 'hotkey', keys: ['ctrl', 'c'] }, { type: 'hotkey', keys: ['Ctrl', 'C', 'V'] },
  ...['DefaultOutput', 'DefaultInput', 'ForegroundApp', { NamedApp: 'a.exe' }].flatMap(target => ['ToggleMute', { StepPercent: 5 }, { StepPercent: -5 }, { StepPercent: 6 }, { SetPercent: 5 }].map(op => ({ type: 'audio', target, op })))
];
const own = '0123456789abcdef0123456789abcdef', key = { model: 'M4315', control_index: 0, label: '歌', action: step };
const bindings = [{ ...key, model: 'M131E' }, { ...key, model: 'M131E', picture: own }, { ...key, model: 'M131E', picture: own, hide_name: true }, { ...key, picture: own }, { ...key, hide_name: true }, { ...key, picture: own, hide_name: true }, { ...key, picture: own, label: '' },
  ...[{ icon: 'save' }, { back: 'b3261e' }, { size: 'large' }, { size: 'small', place: 'top' }, { icon: 'bot', back: '000000', size: 'large', place: 'only' }, {}].flatMap(style => [{ ...key, style }, { ...key, model: 'M131E', picture: own, style }]),
  ...SETS.flatMap(setBindings), ...PANELS.flatMap(p => panelKeys(p).bindings), ...actions.map((action, i) => ({ model: 'M4315', control_index: 0, label: ['', '播放', 'a|b', '一二三四五六七八九十一二三四五六七八', '👍👍'][i % 5], action }))];
/* Knobs: one binding for every movement of older versions becomes one for each, and the control keeps its name and picture. */
{
  const { bindingOf, editControl, faceOf, volumeWays, labelFor } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href), config = { profiles: [] };
  const step = n => ({ type: 'audio', target: 'DefaultOutput', op: { StepPercent: n } }), play = { type: 'media', command: 'PlayPause' };
  const old = () => [{ model: 'M131E', control_index: 0, label: '我的', action: step(-5), awaiting_import_consent: true, picture: own }], id = way => `M131E:0:${way}`;
  let list = old();
  assert.deepEqual(['increase', 'decrease', 'press'].map(w => bindingOf(list, id(w), config).action.op.StepPercent), [5, -5, -5]); assert.deepEqual(list, old(), 'looking changes nothing');
  editControl(list, id('press'), config, all => { bindingOf(all, id('press'), config).action = play; });
  assert.deepEqual(list.map(b => [b.gesture, b.action.op?.StepPercent ?? 'play', b.awaiting_import_consent]), [['increase', 5, true], ['decrease', -5, true], ['press', 'play', true]]);
  assert.deepEqual(list.map(b => b.picture), [own, undefined, undefined]); assert.equal(faceOf(list, 'M131E', 0).label, '我的');
  // The one with the name and the picture is cleared, and set again.
  const clear = way => editControl(list, id(way), config, all => all.splice(all.indexOf(bindingOf(all, id(way), config)), 1));
  clear('increase'); assert.deepEqual([faceOf(list, 'M131E', 0).gesture, faceOf(list, 'M131E', 0).label, faceOf(list, 'M131E', 0).picture], ['decrease', '我的', own]);
  editControl(list, id('increase'), config, all => all.push({ model: 'M131E', control_index: 0, gesture: 'increase', label: labelFor(play, config), action: play, awaiting_import_consent: false }));
  assert.equal(list.filter(b => b.picture).length, 1); assert.equal(faceOf(list, 'M131E', 0).label, '我的'); assert.equal(faceOf(list, 'M131E', 0).gesture, 'increase');
  clear('increase'); clear('decrease'); clear('press'); assert.deepEqual(list, []);
  assert.deepEqual(volumeWays('M032LE').map(b => b.action.op.StepPercent), [5, -5]); assert.equal(volumeWays('M003K').length, 3);
  // Keys are not split.
  list = [{ ...key }]; editControl(list, 'M4315:0', config, () => {}); assert.deepEqual(list, [key]);
}
/* Several uses of one knob: each is seen and edited as if it were the only one. */
{
  const { modesOf, inModes, outOfModes, bindingOf } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href);
  const b = (gesture, label, mode) => ({ model: 'M003K', control_index: 1, gesture, label, action: step, ...mode ? { mode } : {} }), all = [b('increase', '甲'), b('press', '按'), b('increase', '乙', 1), b('decrease', '丙', 1)];
  assert.equal(modesOf(all, 'M003K', 1), 2); assert.equal(modesOf(all, 'M003K', 0), 1);
  const second = inModes(all, () => 1); assert.deepEqual(second, [b('press', '按'), b('increase', '乙'), b('decrease', '丙')]);
  const edited = second.map(x => ({ ...x, label: `${x.label}！` })), whole = outOfModes(all, edited, () => 1);
  assert.deepEqual(inModes(whole, () => 1), edited); assert.deepEqual(inModes(whole, () => 0).map(x => x.label), ['按！', '甲']);
  assert.equal(bindingOf([{ ...key, model: 'M003K' }], 'M003K:0:hold_increase', {}), undefined);
}
/* What the dial shows for a moment. The first list is what older versions made. */
const dial = (action, more) => ({ model: 'M131E', control_index: 0, label: '我的', action, awaiting_import_consent: false, ...more }), louder = ACTIONS.louder.make(), quieter = ACTIONS.quieter.make();
const dialWays = ['increase', 'decrease', 'press', 'hold_increase', 'hold_decrease'];
const pages = [[], [dial(louder)], [dial(quieter)], [dial(step)], [dial(louder), dial(step, { gesture: 'press' })], [dial(louder, { gesture: 'increase' }), dial(quieter, { gesture: 'decrease', label: '小' }), dial(step, { gesture: 'press', moved_picture: own })],
  [dial(quieter, { gesture: 'decrease', hide_name: true, picture: own, style: { icon: 'save' } }), dial(step, { gesture: 'press', moved_picture: own, label: '按' })], [{ ...key, model: 'M003K' }]]
  .map(bindings => [bindings, dialWays.map(way => { const face = movedFace(bindings, way); return face ? lookOf(face) : null; })]);
assert.deepEqual(pages[5][1], ['r2-twokey|louder|大聲', 'r2-twokey|quieter|小', `r2-twokey|${own}|我的`, null, null]);
/* Numbers on the dial, faders and brightness. */
{
  const { movedLevel, readingOf, describe, labelFor, slides, simulate, newComputer, brightnessWays, problem } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href), config = { profiles: [] };
  const all = dialWays.map(way => movedLevel([dial(louder)], way)); assert.deepEqual(all, ['volume', 'volume', 'volume', null, null]);
  assert.equal(movedLevel([dial(step, { gesture: 'press' })], 'press'), null); assert.equal(movedLevel([dial(louder, { gesture: 'increase', moved_picture: own })], 'increase'), null);
  assert.equal(movedLevel(brightnessWays().map(way => ({ model: 'M131E', control_index: 0, ...way })), 'decrease'), 'brightness');
  assert.deepEqual(readingOf('clock', {}, new Date(2026, 11, 26, 9, 5)), { day: '星期六', time: '09:05', date: '12/26' });
  assert.deepEqual(readingOf('gpu_load', {}), { word: 'GPU 使用率', text: '--', level: 0, color: 'cyan' }); assert.equal(readingOf('cpu_temperature', { readings: { cpu_temperature: 91 } }).color, 'red');
  const game = { type: 'audio', target: { NamedApp: 'game.exe' }, op: { SetPercent: 50 } }, pc = newComputer();
  assert.ok(slides(game) && !slides(louder)); assert.equal(describe(game, config, 'M005S'), 'game.exe音量跟著推桿，推到哪裡就是多少'); assert.equal(labelFor(game, config), 'game');
  assert.equal(simulate(game, pc, config, 72).text, 'game.exe音量 72%'); assert.equal(simulate({ type: 'set_brightness', level: 50 }, pc, config, 0).text, '螢幕亮度 5%');
  assert.ok(problem(ACTIONS.launch_app.make(), config)); assert.equal(labelFor({ type: 'launch_app', program: 'D:\\a\\Game.exe', args: [] }, config), 'Game');
}
console.log(JSON.stringify({ pages, blocks: [...Object.values(ACTIONS), UNKNOWN].map(b => [b.id, b.short || b.name]), bindings: bindings.map(b => [b, lookOf(b)]) }));
