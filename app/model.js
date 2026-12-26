// What the console knows about modules and actions, and the simulation for trying them.
// Nothing here talks to the engine: `simulate` only changes the object it is given.

import { T, Tk } from './lang.js';
import SPEC from './device-spec.json' with { type: 'json' };
export const MODULES = {
  M4315: { name: T('15 鍵螢幕'), control: T('按鍵'), count: SPEC.modules.M4315.controls.length, w: SPEC.modules.M4315.cells[0], h: SPEC.modules.M4315.cells[1] },
  M032LE: { name: T('雙滾輪'), control: T('滾輪'), count: SPEC.modules.M032LE.controls.length, w: SPEC.modules.M032LE.cells[0], h: SPEC.modules.M032LE.cells[1] },
  M003K: { name: T('三旋鈕'), control: T('旋鈕'), count: SPEC.modules.M003K.controls.length, w: SPEC.modules.M003K.cells[0], h: SPEC.modules.M003K.cells[1] },
  M131E: { name: T('螢幕旋鈕'), control: T('螢幕旋鈕'), count: SPEC.modules.M131E.controls.length, w: SPEC.modules.M131E.cells[0], h: SPEC.modules.M131E.cells[1] },
  M005S: { name: T('五推桿'), control: T('推桿'), count: SPEC.modules.M005S.controls.length, w: SPEC.modules.M005S.cells[0], h: SPEC.modules.M005S.cells[1] }
};
export const BASE = 'M0064';
export const HAS_SCREEN = ['M4315', 'M131E'];
export const cid = (model, index) => `${model}:${index}`;
// `M003K:1` is a control, `M003K:1:press` one movement of it.
export const parseCid = id => { const [model, index, way] = id.split(':'); return { model, index: Number(index), way }; };
// The movements that can do different things, as the engine calls them (`gesture`): increase is right or up.
const TURN = ['increase', 'decrease'], HOLD = ['hold_increase', 'hold_decrease'];
export const WAYS = {
  M4315: ['press', 'long_press', 'double_press'],
  M003K: [...TURN, 'press', 'long_press', 'double_press', ...HOLD],
  M131E: [...TURN, 'press', 'long_press', 'double_press', ...HOLD],
  M032LE: TURN
};
export const wayName = (model, way) => (model === 'M032LE'
  ? { increase: T('往上滾'), decrease: T('往下滾') }
  : model === 'M4315'
    ? { press: T('按一下'), long_press: T('長按'), double_press: T('連按兩下') }
    : { increase: T('右轉'), decrease: T('左轉'), press: T('按下'), long_press: T('長按'), double_press: T('連按兩下'), hold_increase: T('按住右轉'), hold_decrease: T('按住左轉') })[way];
/** The movements that one binding for the whole control stands for. The others are only what they are set to. */
const baseWays = model => WAYS[model].filter(way => way === 'press' || TURN.includes(way));
/** How many uses a knob can have, and which modules have such knobs. Pressing brings the next use. */
export const MAX_MODES = 4, HAS_MODES = ['M003K', 'M131E'];
/** How many uses this knob has. The same as `modes` in hub-flow. */
export const modesOf = (bindings, model, index) => 1 + Math.max(0, ...bindings.filter(b => b.model === model && b.control_index === index).map(b => b.mode || 0));
/** The bindings while every knob is in the use that `modeOf(model, index)` tells, as if it had no other. The same as `in_modes` in hub-flow. */
export const inModes = (bindings, modeOf) => bindings.some(b => b.mode) ? bindings.filter(b => !TURN.includes(b.gesture) || (b.mode || 0) === modeOf(b.model, b.control_index)).map(({ mode, ...b }) => b) : bindings;
/** The other way round: `edited` for those uses, and from `before` what the others do. */
export const outOfModes = (before, edited, modeOf) => [
  ...edited.map(b => TURN.includes(b.gesture) && modeOf(b.model, b.control_index) ? { ...b, mode: modeOf(b.model, b.control_index) } : b),
  ...before.filter(b => TURN.includes(b.gesture) && (b.mode || 0) !== modeOf(b.model, b.control_index))];
// Which knob on the picture answers to index 0, 1 and 2 of the three knobs, seen on the upright module.
// This is the only place that says so: the picture, the click areas and the names all follow it.
// The same as in the notes of cmh-sdk (experiment 0009): 0 left, 1 right, 2 the single knob. It also fits the first
// try here (2026-12-25), where only the two lower knobs were the other way round than drawn. Confirmed on hardware on 2026-12-26.
export const KNOB_PLACES = SPEC.modules.M003K.controls.map(control => control.place);
// What nobody has tried on real modules yet (as of 2026-12-25). Shown wherever the module is set up.
export const UNTRIED = {};
// The names hold for every direction a module can be turned to, so they do not say left or right.
export function controlName(id) {
  const { model, index } = parseCid(id);
  if (model === 'M131E') return T('螢幕旋鈕');
  return `${MODULES[model].control} ${index + 1}${model === 'M003K' && KNOB_PLACES[index] === 'top' ? T('（單獨那顆）') : ''}`;
}

const hotkey = (...keys) => ({ type: 'hotkey', keys });
const media = command => ({ type: 'media', command });
const audio = (target, op) => ({ type: 'audio', target, op });
const service = (plugin_id, action, payload = {}) => ({ type: 'external_plugin', plugin_id, action, payload });
export const SERVICES = { obs: 'OBS', discord: 'Discord', streamlabs: 'Streamlabs' };
// Names that have to match the other app: [field, question].
export const NAME_FIELDS = {
  'obs-set_program_scene': ['scene', T('OBS 裡的場景名稱')], 'obs-toggle_input_mute': ['input', T('OBS 裡的聲音來源名稱')],
  'streamlabs-switch_scene': ['scene', T('Streamlabs 裡的場景名稱')], 'streamlabs-toggle_source_mute': ['source', T('Streamlabs 裡的聲音來源名稱')]
};
// `ask`: something has to be filled in before it can be saved.
const list = [
  ['play', T('播放或暫停'), Tk('播放'), 'play', 'green', T('音樂'), () => media('PlayPause')],
  ['next', T('下一首'), Tk('下一首'), 'skip-forward', 'green', T('音樂'), () => media('NextTrack')],
  ['prev', T('上一首'), Tk('上一首'), 'skip-back', 'green', T('音樂'), () => media('PrevTrack')],
  ['stop', T('停止播放'), Tk('停止'), 'media-stop', 'green', T('音樂'), () => media('Stop')],
  ['mute', T('電腦靜音'), Tk('靜音'), 'volume-x', 'cyan', T('聲音'), () => media('VolumeMute')],
  ['mic', T('麥克風靜音'), Tk('麥克風'), 'mic', 'red', T('聲音'), () => audio('DefaultInput', 'ToggleMute')],
  ['louder', T('大聲一點'), Tk('大聲'), 'volume-2', 'cyan', T('聲音'), () => audio('DefaultOutput', { StepPercent: 5 })],
  ['quieter', T('小聲一點'), Tk('小聲'), 'volume-1', 'cyan', T('聲音'), () => audio('DefaultOutput', { StepPercent: -5 })],
  ['volume', T('調整指定的音量'), Tk('音量'), 'volume-set', 'cyan', T('聲音'), () => audio('DefaultOutput', { SetPercent: 50 }), true],
  ['output', T('換耳機或喇叭'), Tk('換聲音'), 'output-switch', 'cyan', T('聲音'), () => audio('DefaultOutput', { SwitchDefaultOutput: '' }), true],
  ['web', T('打開網站'), Tk('網站'), 'globe', 'blue', T('電腦操作'), () => ({ type: 'open_url', url: '' }), true],
  ['copy', T('複製'), Tk('複製'), 'copy', 'violet', T('電腦操作'), () => hotkey('Ctrl', 'C')],
  ['paste', T('貼上'), Tk('貼上'), 'clipboard-paste', 'violet', T('電腦操作'), () => hotkey('Ctrl', 'V')],
  ['undo', T('復原上一步'), Tk('復原'), 'undo-2', 'violet', T('電腦操作'), () => hotkey('Ctrl', 'Z')],
  ['shot', T('螢幕截圖'), Tk('截圖'), 'camera', 'violet', T('電腦操作'), () => hotkey('Win', 'Shift', 'S')],
  ['keyboard', T('自己指定快捷鍵'), Tk('快捷鍵'), 'keyboard', 'violet', T('電腦操作'), () => hotkey(), true],
  ['page', T('換一整組按鍵'), Tk('換組'), 'key-set', 'amber', T('更多'), () => ({ type: 'switch_profile', profile_id: '' }), true],
  ['sequence', T('錄製動作'), Tk('連續動作'), 'macro-play', 'amber', T('更多'), null],
  ['obs-start_stream', T('開始直播'), Tk('開始直播'), 'stream-start', 'red', T('OBS 直播'), () => service('obs', 'start_stream')],
  ['obs-stop_stream', T('停止直播'), Tk('停止直播'), 'stream-stop', 'white', T('OBS 直播'), () => service('obs', 'stop_stream')],
  ['obs-start_record', T('開始錄影'), Tk('開始錄影'), 'record-start', 'red', T('OBS 直播'), () => service('obs', 'start_record')],
  ['obs-stop_record', T('停止錄影'), Tk('停止錄影'), 'record-stop', 'white', T('OBS 直播'), () => service('obs', 'stop_record')],
  ['obs-save_replay_buffer', T('儲存剛才的重播'), Tk('存重播'), 'replay-save', 'pink', T('OBS 直播'), () => service('obs', 'save_replay_buffer')],
  ['obs-set_program_scene', T('換場景'), Tk('換場景'), 'scene-switch', 'pink', T('OBS 直播'), () => service('obs', 'set_program_scene', { scene: '' }), true],
  ['obs-toggle_input_mute', T('某個聲音來源靜音'), Tk('來源靜音'), 'source-mute', 'pink', T('OBS 直播'), () => service('obs', 'toggle_input_mute', { input: '' }), true],
  ['discord-toggle_mute', T('Discord 麥克風靜音'), Tk('DC 靜音'), 'mic', 'blue', T('Discord 語音'), () => service('discord', 'toggle_mute')],
  ['discord-toggle_deafen', T('Discord 拒聽'), Tk('拒聽'), 'headphones-off', 'blue', T('Discord 語音'), () => service('discord', 'toggle_deafen')],
  ['discord-toggle_voice_mode', T('切換按鍵發話'), Tk('發話模式'), 'push-to-talk', 'blue', T('Discord 語音'), () => service('discord', 'toggle_voice_mode')],
  ['streamlabs-switch_scene', T('換場景'), Tk('換場景'), 'scene-switch', 'green', 'Streamlabs', () => service('streamlabs', 'switch_scene', { scene: '' }), true],
  ['streamlabs-toggle_stream', T('開始或停止直播'), Tk('直播'), 'stream-start', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_stream')],
  ['streamlabs-toggle_record', T('開始或停止錄影'), Tk('錄影'), 'record-start', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_record')],
  ['streamlabs-toggle_source_mute', T('某個聲音來源靜音'), Tk('來源靜音'), 'source-mute', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_source_mute', { source: '' }), true],
  ['launch_app', T('打開程式'), Tk('打開程式'), 'app-window', 'blue', T('電腦操作'), () => ({ type: 'launch_app', program: '', args: [] }), true],
  ['set_brightness', T('電腦螢幕亮度'), Tk('螢幕亮度'), 'brightness-set', 'amber', T('電腦操作'), () => ({ type: 'set_brightness', level: 50 }), true],
  ['brighter', T('電腦螢幕亮一點'), Tk('亮一點'), 'brightness-up', 'amber', T('電腦操作'), () => ({ type: 'step_brightness', step: 10 })],
  ['dimmer', T('電腦螢幕暗一點'), Tk('暗一點'), 'brightness-down', 'white', T('電腦操作'), () => ({ type: 'step_brightness', step: -10 })],
  ['type_text', T('打出常用文字'), Tk('常用文字'), 'type-text', 'violet', T('電腦操作'), () => ({ type: 'type_text', text: '' }), true],
  ['timer', T('倒數計時或番茄鐘'), Tk('計時器'), 'pomodoro', 'amber', T('更多'), () => ({ type: 'timer', seconds: 1500, mode: 'pomodoro', flash_seconds: 6 }), true],
  ['stopwatch', T('碼表'), Tk('碼表'), 'timer', 'cyan', T('更多'), () => ({ type: 'timer', seconds: 5, mode: 'stopwatch', flash_seconds: 1 })],
  ['page-next', T('下一頁'), Tk('下一頁'), 'page-next', 'amber', T('分頁'), () => ({ type: 'key_page', go: 'next' })],
  ['page-prev', T('上一頁'), Tk('上一頁'), 'page-prev', 'amber', T('分頁'), () => ({ type: 'key_page', go: 'previous' })],
  ['page-first', T('回第一頁'), Tk('第一頁'), 'page-first', 'amber', T('分頁'), () => ({ type: 'key_page', go: 'first' })],
  ['swap-output', T('喇叭和耳機來回換'), Tk('喇叭耳機'), 'speaker-headphones', 'cyan', T('聲音'), () => audio('DefaultOutput', { SwapDefaultOutput: ['', ''] }), true],
  ['alternate', T('兩個動作輪流做'), Tk('輪流'), 'alternate', 'amber', T('更多'), () => ({ type: 'alternate', first: hotkey(), second: hotkey() }), true],
  ['screens-off', T('關掉裝置的螢幕和燈'), Tk('關螢幕'), 'device-screens-off', 'violet', T('更多'), () => ({ type: 'screens_off' })],
  ['dial-next', T('螢幕旋鈕換下一個畫面'), Tk('下個畫面'), 'dial-next', 'cyan', T('更多'), () => ({ type: 'dial_page', go: 'next' })],
  ['dial-prev', T('螢幕旋鈕換上一個畫面'), Tk('上個畫面'), 'dial-prev', 'cyan', T('更多'), () => ({ type: 'dial_page', go: 'previous' })]
];
export const ACTIONS = Object.fromEntries(list.map(([id, name, short, icon, color, group, make, ask]) => [id, { id, name, short, icon, color, group, make, ask: !!ask, app: SERVICES[id.split('-')[0]] }]));
export const UNKNOWN = { id: 'other', name: T('其他動作'), icon: 'zap', color: 'white' };

/** The block that an action of a saved profile belongs to. */
export function blockOf(action) {
  if (!action) return null;
  if (action.steps) return ACTIONS.sequence;
  if (action.type === 'timer' && action.mode === 'stopwatch') return ACTIONS.stopwatch;
  if (action.type === 'external_plugin') return ACTIONS[`${action.plugin_id}-${action.action}`] || UNKNOWN;
  if (action.type === 'media') return ACTIONS[{ PlayPause: 'play', NextTrack: 'next', PrevTrack: 'prev', Stop: 'stop', VolumeMute: 'mute' }[action.command]] || UNKNOWN;
  if (action.type === 'audio' && action.op.SwitchDefaultOutput !== undefined) return ACTIONS.output;
  if (action.type === 'audio' && action.op.SwapDefaultOutput) return ACTIONS['swap-output'];
  if (action.type === 'audio' || action.type === 'hotkey') {
    const same = JSON.stringify(action.type === 'audio' ? [action.target, action.op] : action.keys);
    const simple = (action.type === 'audio' ? ['mic', 'louder', 'quieter'] : ['copy', 'paste', 'undo', 'shot']).map(id => ACTIONS[id]);
    return simple.find(({ make }) => { const a = make(); return JSON.stringify(a.type === 'audio' ? [a.target, a.op] : a.keys) === same; }) || ACTIONS[action.type === 'audio' ? 'volume' : 'keyboard'];
  }
  if (action.type === 'step_brightness') return action.step < 0 ? ACTIONS.dimmer : ACTIONS.brighter;
  if (action.type === 'key_page') return ACTIONS[{ next: 'page-next', previous: 'page-prev', first: 'page-first' }[action.go]] || UNKNOWN;
  if (action.type === 'screens_off') return ACTIONS['screens-off'];
  if (action.type === 'dial_page') return ACTIONS[action.go === 'previous' ? 'dial-prev' : 'dial-next'];
  return { open_url: ACTIONS.web, switch_profile: ACTIONS.page }[action.type] || ACTIONS[action.type] || UNKNOWN;
}
/** The name as the key shows it, empty if the user does not want it there. */
export const nameOn = binding => binding.hide_name ? '' : binding.label;
/** The style of the icons when nothing else was chosen. */
export const USUAL_ART = 'twokey';
/** Everything that the drawn picture of a key depends on. The engine works out the same (`look_of` in pictures.rs). */
export const hasStyle = style => !!style && Object.values(style).some(Boolean);
export const lookOf = (binding, art) => { const name = [...nameOn(binding)].slice(0, 16).join(''), { icon = '', back = '', size = '', place = '' } = binding.style || {}; return `${binding.model === 'M131E' ? 'r2' : 2}${art === 'plain' ? '' : `-${art || USUAL_ART}`}${hasStyle(binding.style) ? `~${icon}~${back}~${size}~${place}` : ''}|${binding.picture && name ? binding.picture : blockOf(binding.action).id}|${name}`; };
/** The binding with the name and the picture of a control. The same as `Profile::face` in hub-flow. */
export const faceOf = (bindings, model, index) => [undefined, ...WAYS.M131E].map(way => bindings.find(b => b.model === model && b.control_index === index && (b.gesture ?? undefined) === way)).find(Boolean);
/** What an action for every movement does on one of them: a step follows the direction. The same as `Gesture::turned` in hub-flow. */
export function turnedAction(action, way) {
  if (action.type === 'step_brightness' && TURN.includes(way)) return { ...action, step: way === 'increase' ? Math.abs(action.step) : -Math.abs(action.step) };
  if (action.type === 'dial_page' && TURN.includes(way)) return { ...action, go: way === 'increase' ? 'next' : 'previous' };
  const step = action.type === 'audio' && action.op.StepPercent;
  return step && TURN.includes(way) ? { ...action, op: { StepPercent: way === 'increase' ? Math.abs(step) : -Math.abs(step) } } : structuredClone(action);
}
// One binding for every movement, as older versions made it, seen as the one for `way`. The first keeps the name and the picture.
function forWay(all, way, config) {
  const action = turnedAction(all.action, way), first = way === TURN[0], b = { ...all, gesture: way, action, label: first ? all.label : labelFor(action, config) };
  if (!first) { delete b.picture; delete b.hide_name; }
  return b;
}
/** What a control shows, or what one movement of it does. */
export function bindingOf(bindings, id, config) {
  const { model, index, way } = parseCid(id); if (!way) return faceOf(bindings, model, index);
  const own = gesture => bindings.find(b => b.model === model && b.control_index === index && (b.gesture ?? undefined) === gesture), all = own(undefined);
  if (WAYS[model] && !baseWays(model).includes(way)) return own(way);
  if (model === 'M4315' && way === 'press') return own('press') || all;
  return own(way) || all && forWay(all, way, config);
}
/** Changes the bindings of one control; one for every movement becomes one for each first. The name and the picture stay with the control. */
export function editControl(bindings, id, config, edit) {
  const { model, index } = parseCid(id), mine = b => b.model === model && b.control_index === index, all = WAYS[model] && model !== 'M4315' && bindings.find(b => mine(b) && !b.gesture);
  if (all) {
    const own = baseWays(model).filter(way => !bindings.some(b => mine(b) && b.gesture === way)).map(way => forWay(all, way, config));
    bindings.splice(bindings.indexOf(all), 1, ...own);
  }
  const face = faceOf(bindings, model, index), was = face && structuredClone(face); edit(bindings);
  const now = faceOf(bindings, model, index); if (!was || !now || now.gesture === was.gesture) return;
  for (const b of bindings.filter(mine)) { delete b.picture; delete b.hide_name; delete b.style; }
  if (was.picture) now.picture = was.picture; if (was.hide_name) now.hide_name = true; if (was.style) now.style = was.style;
  if (was.label !== labelFor(was.action, config)) now.label = was.label;
}
/** What the screen dial shows for a moment after a movement, as if it were a control of its own; undefined if there is nothing to tell. The same as `moved_face` in pictures.rs. */
export function movedFace(bindings, way) {
  const own = gesture => bindings.find(b => b.model === 'M131E' && (b.gesture ?? undefined) === gesture), face = faceOf(bindings, 'M131E', 0), mine = own(way), all = own(undefined); if (!face) return undefined;
  // What it brings is already the answer.
  if ((mine || all)?.action.type === 'dial_page') return undefined;
  let shown = mine && { ...mine };
  if (!mine) { if (!all || HOLD.includes(way)) return undefined; shown = { ...all, action: turnedAction(all.action, way) }; if (blockOf(shown.action) === blockOf(all.action)) return undefined; }
  // The name of the whole dial says nothing about one movement.
  if (!mine || mine === face) { const block = blockOf(shown.action); shown.label = block.short || block.name; }
  delete shown.picture; delete shown.hide_name; delete shown.style; if (shown.moved_picture) shown.picture = shown.moved_picture; if (face.hide_name) shown.hide_name = true;
  return shown;
}
/** Which number the screen dial shows while this movement changes it: `volume`, `brightness` or null. The same as `level_of` in pictures.rs. */
export function movedLevel(bindings, way) {
  const own = gesture => bindings.find(b => b.model === 'M131E' && (b.gesture ?? undefined) === gesture), mine = own(way), { action } = mine || !HOLD.includes(way) && own(undefined) || {};
  if (!action || mine?.moved_picture) return null;
  return action.type === 'audio' && (action.op.SetPercent !== undefined || action.op.StepPercent !== undefined) ? 'volume' : /_brightness$/.test(action.type) ? 'brightness' : null;
}
/** What the screen dial shows by itself, one after the other: `[{ face, account }]`. The same as `Profile::dial_pages` in hub-flow. */
export const dialPages = p => p?.dial ? [{ face: p.dial, account: p.dial_account }, ...p.dial_more || []] : [];
export const MAX_DIAL_PAGES = 10, DIAL_FIELDS = ['dial', 'dial_account', 'dial_more', 'dial_seconds', 'marquee_speed'];
export function setDialPages(p, pages) {
  const [first, ...more] = pages; for (const name of ['dial', 'dial_account', 'dial_more']) delete p[name];
  if (first) { p.dial = first.face; if (first.account !== undefined) p.dial_account = first.account; }
  if (more.length) p.dial_more = more.map(({ face, account }) => account === undefined ? { face } : { face, account }); else delete p.dial_seconds;
}
/** Which of them it is while trying. `turned`: where somebody turned to and when. */
export function dialAt(p, turned = { from: 0, since: Date.now() }) {
  const count = dialPages(p).length || 1; return (turned.from + (p?.dial_seconds ? Math.floor((Date.now() - turned.since) / 1000 / p.dial_seconds) : 0)) % count;
}
/** The service of a face that shows an account, and whether it shows all of them. */
export const accountOf = face => /^(claude|codex|antigravity)_(session|week|usage|reset)$/.exec(face)?.[1];
export const comparedOf = face => /^(claude|codex)_compare_(session|week)$/.exec(face)?.[1];
/** One for each account of a service, in this order. The same as `HUES` in gauges.rs. */
export const HUES = ['#ff9f43', '#4aa8ff', '#ff6fb5', '#a98bff', '#3fce78', '#e8d44d'];
/** What the screen dial can show by itself, as the engine calls it (`DialFace` in hub-flow). */
const FACES = [['clock', T('時鐘')], ['volume', T('目前音量')], ['now_playing', T('正在播的歌名和封面')], ['temperatures', T('CPU 和 GPU 溫度')], ['cpu_temperature', T('CPU 溫度')], ['gpu_temperature', T('GPU 溫度')], ['cpu_load', T('CPU 使用率')], ['gpu_load', T('GPU 使用率')], ['memory', T('記憶體用量')], ['download', T('下載速度')], ['upload', T('上傳速度')], ['date', T('日期')], ['weather', T('天氣')], ['claude', T('Claude Code 在做什麼')], ['codex', T('Codex 在做什麼')], ['claude_session', T('Claude 額度：5 小時剩餘')], ['claude_week', T('Claude 額度：本週剩餘')], ['claude_usage', T('Claude 額度：兩個一起')], ['claude_reset', T('Claude 額度：重置倒數')], ['codex_session', T('Codex 額度：5 小時剩餘')], ['codex_week', T('Codex 額度：本週剩餘')], ['codex_usage', T('Codex 額度：兩個一起')], ['codex_reset', T('Codex 額度：重置倒數')], ['claude_compare_session', T('Claude 額度：各帳號 5 小時')], ['claude_compare_week', T('Claude 額度：各帳號本週')], ['codex_compare_session', T('Codex 額度：各帳號 5 小時')], ['codex_compare_week', T('Codex 額度：各帳號本週')], ['antigravity_session', T('反重力額度：5 小時剩餘')], ['antigravity_week', T('反重力額度：本週剩餘')], ['antigravity_usage', T('反重力額度：兩個一起')], ['antigravity_reset', T('反重力額度：重置倒數')], ['disk_free', T('硬碟剩餘空間')], ['page_number', T('第幾頁')]];
/** What a single key can show: the same without those that have no room (`DialFace::fits_key`). */
/** Where most users are: name, latitude, longitude. Everything else is looked up. */
export const PLACES = [[T('基隆市'), 25.13, 121.74], [T('臺北市'), 25.04, 121.56], [T('新北市'), 25.01, 121.46], [T('桃園市'), 24.99, 121.3], [T('新竹市'), 24.8, 120.97], [T('新竹縣'), 24.84, 121.01], [T('苗栗縣'), 24.56, 120.82], [T('臺中市'), 24.15, 120.67], [T('彰化縣'), 24.08, 120.54], [T('南投縣'), 23.91, 120.68], [T('雲林縣'), 23.71, 120.54], [T('嘉義市'), 23.48, 120.45], [T('嘉義縣'), 23.46, 120.25], [T('臺南市'), 22.99, 120.21], [T('高雄市'), 22.63, 120.3], [T('屏東縣'), 22.67, 120.49], [T('宜蘭縣'), 24.76, 121.75], [T('花蓮縣'), 23.99, 121.6], [T('臺東縣'), 22.76, 121.14], [T('澎湖縣'), 23.57, 119.58], [T('金門縣'), 24.43, 118.32], [T('連江縣（馬祖）'), 26.16, 119.95]].map(([name, latitude, longitude]) => ({ name, latitude, longitude }));
/** The same in groups, for choosing one of them. */
export const FACE_GROUPS = [[T('時間和天氣'), ['clock', 'date', 'weather']], [T('電腦狀態'), ['cpu_temperature', 'gpu_temperature', 'temperatures', 'cpu_load', 'gpu_load', 'memory', 'disk_free', 'download', 'upload']], [T('AI 狀態'), ['claude', 'codex']], [T('AI 額度'), ['claude', 'codex', 'antigravity'].flatMap(name => ['session', 'week', 'usage', 'reset', ...name === 'antigravity' ? [] : ['compare_session', 'compare_week']].map(what => `${name}_${what}`))], [T('聲音和其他'), ['volume', 'now_playing', 'page_number']]];
export const DIAL_FACES = FACES.filter(([face]) => face !== 'page_number');
export const KEY_FACES = FACES.filter(([face]) => face !== 'temperatures' && face !== 'now_playing');
/** Bytes a second as gauges.rs writes them: thousands, or tenths of a million. */
export function speedReading(up, bytes) {
  const kilo = bytes === null || bytes < 999500, tenths = Math.floor((bytes + 50000) / 100000);
  return { word: up ? kilo ? T('上傳 KB/s') : T('上傳 MB/s') : kilo ? T('下載 KB/s') : T('下載 MB/s'), text: bytes === null ? '--' : kilo ? String(Math.floor((bytes + 500) / 1000)) : tenths < 1000 ? (tenths / 10).toFixed(1) : String(Math.floor((tenths + 5) / 10)), level: 0, color: 'cyan', ink: up ? 'amber' : 'cyan' };
}
const heat = degrees => degrees === null ? 'soft' : degrees >= 90 ? 'red' : degrees >= 80 ? 'amber' : 'green';
/** The picture of a number as the engine draws it (gauges.rs), for `dialFace` in deck.js. `level`: a number or null. */
export const levelReading = (word, level, muted = false) => ({ word: muted ? T('靜音') : word, text: level === null ? '--' : `${level}%`, level: level ?? 0, color: muted ? 'red' : 'cyan' });
/** What is left, in percent or null: amber when that is little, red when it is nearly nothing. The same as `left` in gauges.rs. */
const leftReading = (left, unit) => ({ text: left === null ? '--' : `${left}${unit}`, level: left ?? 0, color: left !== null && left <= 10 ? 'red' : left !== null && left <= 30 ? 'amber' : 'cyan', ink: left !== null && left <= 10 ? 'red' : undefined });
const WEEKDAYS = [T('星期日'), T('星期一'), T('星期二'), T('星期三'), T('星期四'), T('星期五'), T('星期六')];
/** `known`: { volume: { percent, muted }, readings, nowPlaying }, as the engine tells them. */
export function readingOf(face, { volume, readings, nowPlaying }, now = new Date()) {
  if (face === 'clock') return { day: WEEKDAYS[now.getDay()], time: `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`, date: `${now.getMonth() + 1}/${now.getDate()}` };
  if (face === 'date') return { text: `${now.getMonth() + 1}/${now.getDate()}`, word: WEEKDAYS[now.getDay()], bare: true };
  if (face === 'volume') return levelReading(T('音量'), volume?.percent ?? null, !!volume?.muted);
  // Without a track the dial keeps the icon of its action.
  if (face === 'now_playing') return nowPlaying?.available ? { nowPlaying: true } : undefined;
  const get = name => readings?.[name] ?? null, degrees = name => ({ text: get(name) === null ? '--' : `${get(name)}°`, color: heat(get(name)) });
  if (face === 'download' || face === 'upload') return speedReading(face === 'upload', get(face));
  const account = face.match(/^(claude|codex|antigravity)_(session|week|usage|reset)$/);
  if (account) {
    const { usage, account: whose } = readings || {}, name = whose?.name || { claude: 'Claude', codex: 'Codex', antigravity: T('反重力') }[account[1]], hue = whose && HUES[whose.at % HUES.length], of = which => leftReading(usage?.[which]?.left ?? null, '%');
    if (account[2] === 'reset') return { resetsAt: [[T('5 小時'), 'session'], [T('本週'), 'week']].map(([word, which]) => ({ word, text: usage?.[which]?.resets ?? '--' })), word: name, hue };
    if (account[2] === 'usage') return { both: [{ word: T('5 小時'), ...of('session') }, { word: T('本週'), ...of('week') }], word: name, hue, resets: usage?.session?.resets };
    return { limit: true, word: name, hue, below: account[2] === 'week' ? T('本週剩餘') : T('5 小時剩餘'), ...of(account[2]), resets: usage?.[account[2]]?.resets };
  }
  const compared = comparedOf(face);
  if (compared) return { all: (readings?.compare || []).map(({ name, at, left }) => ({ word: name, hue: HUES[at % HUES.length], ...leftReading(left, '%') })), word: compared === 'claude' ? 'Claude' : 'Codex', below: /week$/.test(face) ? T('本週剩餘') : T('5 小時剩餘') };
  if (face === 'disk_free') { const { free_gb = null, free_percent = null } = readings?.disk || {}; return { word: T('硬碟剩餘 GB'), ...leftReading(free_percent, ''), text: free_gb === null ? '--' : String(free_gb) }; }
  if (face === 'claude' || face === 'codex') {
    const { doing = 'closed', count = 0 } = readings?.agent || {}, [text, color] = { waiting: [T('等您確認'), 'amber'], busy: [T('執行中'), 'cyan'], done: [T('已完成'), 'green'], idle: [T('閒置'), 'soft'] }[doing] || [T('沒在執行'), 'soft'];
    return { word: face === 'claude' ? 'Claude' : 'Codex', text, level: 100, color, ink: color, calling: doing === 'waiting', note: count > 1 && ['waiting', 'busy', 'done'].includes(doing) ? T('{0} 個對話', count) : '' };
  }
  if (face === 'weather') {
    const { weather } = readings || {};
    if (weather?.sky) return { word: weather.sky, text: `${weather.now}°`, note: `${weather.low}/${weather.high}°`, bare: true, tone: { 晴: 'amber', 毛毛雨: 'cyan', 下雨: 'cyan', 下雪: 'ink', 雷雨: 'red' }[weather.sky] };
    return { word: weather === 'no_place' ? T('還沒選城市') : T('天氣'), text: '--', bare: true };
  }
  if (face === 'temperatures') return { two: [{ word: 'CPU', ...degrees('cpu_temperature') }, { word: 'GPU', ...degrees('gpu_temperature') }] };
  const word = { cpu_temperature: T('CPU 溫度'), gpu_temperature: T('GPU 溫度'), cpu_load: T('CPU 使用率'), gpu_load: T('GPU 使用率'), memory: T('記憶體') }[face];
  return /_temperature$/.test(face) ? { word, level: get(face) ?? 0, ...degrees(face) } : levelReading(word, get(face));
}
/** A volume or a brightness goes where a fader is. The same as `slid` in hub-flow. */
export const slides = action => !!action && (action.type === 'audio' && action.op.SetPercent !== undefined || action.type === 'set_brightness');
/** The lights that can have a colour, including the base, knobs and faders. The same as `Light::all_exist` in hub-flow. */
export const HAS_LIGHTS = ['M0064', 'M003K', 'M005S'];
/** A knob or roller that brings the next and the previous thing on the screen dial. */
export const dialWays = () => TURN.map(way => ({ gesture: way, label: way === 'increase' ? Tk('換畫面') : Tk('上個畫面'), action: { type: 'dial_page', go: way === 'increase' ? 'next' : 'previous' } }));
/** A knob or roller for the volume: right or up is louder, left or down is quieter, pressing mutes. */
export const volumeWays = model => baseWays(model).map(way => way === 'press' ? { gesture: way, label: Tk('靜音'), action: media('VolumeMute') } : { gesture: way, label: way === 'increase' ? Tk('音量') : Tk('小聲'), action: audio('DefaultOutput', { StepPercent: way === 'increase' ? 5 : -5 }) });
/** The same for how bright the screens of the computer are. Pressing keeps what it does. */
export const brightnessWays = () => TURN.map(way => ({ gesture: way, label: way === 'increase' ? Tk('亮度') : Tk('暗一點'), action: { type: 'step_brightness', step: way === 'increase' ? 10 : -10 } }));
/** The first page of the set that a page belongs to, and all pages of it. The same as `set_of` and `pages_of` in hub-flow. */
export const setOf = (config, id) => config.profiles.find(p => p.id === id)?.page_of || id;
export const pagesOf = (config, id) => { const set = setOf(config, id); return [...config.profiles.filter(p => p.id === set), ...config.profiles.filter(p => p.page_of === set)]; };
export const setsOf = config => config.profiles.filter(p => !p.page_of);
export const MAX_PAGES = 10;
/** Everything but the keys with a screen is the same on all pages of a set: the others follow this one. */
export function sharePages(config, id) {
  const from = config.profiles.find(p => p.id === id), rest = from?.bindings.filter(b => b.model !== 'M4315');
  for (const p of pagesOf(config, id)) if (p !== from) {
    p.bindings = [...p.bindings.filter(b => b.model === 'M4315'), ...structuredClone(rest)];
    for (const name of ['lights', ...DIAL_FIELDS, 'resting', 'back_to_first']) if (from[name] === undefined) delete p[name]; else p[name] = structuredClone(from[name]);
  }
}
export const pageName = page => !page ? T('不存在的一組') : page.name === 'Default' ? T('我的日常') : page.name;
const host = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; } };
function targetName(target) {
  if (target.NamedApp !== undefined) return target.NamedApp;
  if (target.NamedEndpoint !== undefined) return target.NamedEndpoint;
  return { DefaultOutput: T('電腦'), DefaultInput: T('麥克風'), ForegroundApp: T('目前視窗的程式') }[target] || T('聲音');
}
/** What the programs of this computer are called, by what starts them. The page fills it. */
export const programs = new Map();
export const programName = program => programs.get(program) || (/^shell:/i.test(program) ? '' : program.replace(/^.*[\\/]/, '').replace(/\.(exe|lnk)$/i, ''));
export const waitText = ms => ms < 1000 ? T('等 {0} 毫秒', ms) : T('等 {0} 秒', ms / 1000);
/** One action in plain words. `model`: where it is, because a fader decides about the level itself. */
export function describe(action, config, model) {
  const block = blockOf(action);
  if (action.steps) return T('連續做 {0} 件事{1}', action.steps.filter(step => step.action || step.input || step.snippet !== undefined).length, action.repeat === 0 ? T('，一直重複到再按一次') : action.repeat > 1 ? T('，重複 {0} 次', action.repeat) : '');
  if (model === 'M005S' && slides(action)) return T('{0}跟著推桿，推到哪裡就是多少', action.type === 'audio' ? T('{0}音量', targetName(action.target)) : T('電腦螢幕亮度'));
  switch (action.type) {
    case 'hotkey': return block.id === 'keyboard' ? T('按 {0}', action.keys.join(' + ')) : block.name;
    case 'audio': {
      const who = targetName(action.target), { op } = action;
      if (op === 'ToggleMute') return T('{0}靜音或恢復', who);
      if (op.SwapDefaultOutput) return T('聲音在「{0}」之間換', op.SwapDefaultOutput.map(name => name || T('還沒選')).join(T('」和「')));
      if (op.SwitchDefaultOutput !== undefined) return T('聲音改從「{0}」出來', op.SwitchDefaultOutput);
      return op.SetPercent !== undefined ? T('{0}音量調到 {1}%', who, op.SetPercent) : op.StepPercent < 0 ? T('{0}音量調小 {1}%', who, Math.abs(op.StepPercent)) : T('{0}音量調大 {1}%', who, Math.abs(op.StepPercent));
    }
    case 'alternate': return T('輪流：{0}；{1}', describe(action.first, config, model), describe(action.second, config, model));
    case 'open_url': return T('打開 {0}', host(action.url));
    case 'switch_profile': return T('換到「{0}」', pageName(config.profiles.find(p => p.id === action.profile_id)));
    case 'launch_app': return action.program ? T('打開 {0}', programName(action.program) || T('選好的程式')) : T('打開程式');
    case 'set_brightness': return T('電腦螢幕亮度調到 {0}%', action.level);
    case 'dial_page': return { next: T('螢幕旋鈕換到下一個畫面'), previous: T('螢幕旋鈕換到上一個畫面') }[action.go] || T('螢幕旋鈕回到第一個畫面');
    case 'screens_off': return T('關掉裝置的螢幕和燈，碰任何一顆就回來');
    case 'step_brightness': return action.step < 0 ? T('電腦螢幕調暗 {0}%', Math.abs(action.step)) : T('電腦螢幕調亮 {0}%', Math.abs(action.step));
    case 'type_text': return action.text ? T('打出「{0}{1}」', [...action.text].slice(0, 18).join(''), action.text.length > 18 ? '…' : '') : T('打出常用文字');
    case 'timer': {
      if (action.mode === 'stopwatch') return T('碼表：按一下開始或暫停，長按歸零');
      const m = Math.floor((action.seconds || 0) / 60), s = (action.seconds || 0) % 60;
      const span = m > 0 && s === 0 ? T('{0} 分鐘', m) : T('{0} 分 {1} 秒', m, s);
      return T('{0} {1}（時間到閃燈）', action.mode === 'pomodoro' ? T('番茄鐘') : T('倒數計時'), span);
    }
    case 'external_plugin': {
      const field = NAME_FIELDS[block.id]?.[0], app = SERVICES[action.plugin_id] || action.plugin_id;
      return `${app}${T('：')}${block === UNKNOWN ? action.action : block.name.replace(/^Discord /, '')}${field ? T('「{0}」', action.payload?.[field] || T('還沒填')) : ''}`;
    }
    default: return block.name;
  }
}
/** A short name for the key itself. */
export function labelFor(action, config) {
  const block = blockOf(action), cut = text => [...String(text)].slice(0, 12).join('');
  if (action.type === 'open_url') return cut(host(action.url).split('.').slice(-3)[0]);
  if (action.type === 'switch_profile') return cut(pageName(config.profiles.find(p => p.id === action.profile_id)));
  if (action.type === 'audio' && action.op.SwitchDefaultOutput) return cut(action.op.SwitchDefaultOutput);
  if (action.type === 'audio' && action.op.SetPercent !== undefined && action.target !== 'DefaultOutput') return cut(targetName(action.target).replace(/\.exe$/i, ''));
  if (action.type === 'launch_app') return cut(programName(action.program) || block.short);
  if (action.type === 'type_text') return cut(action.text?.trim() || block.short);
  if (action.type === 'timer' && action.mode === 'stopwatch') return block.short;
  if (action.type === 'timer') return action.mode === 'pomodoro' ? Tk('番茄鐘') : Tk('{0}分計時', Math.max(1, Math.round((action.seconds || 60) / 60)));
  if (action.type === 'hotkey' && block.id === 'keyboard') return cut(action.keys.join('+'));
  const field = NAME_FIELDS[block.id]?.[0];
  return field && action.payload[field] ? cut(action.payload[field]) : block.short || block.name;
}

const KEY_NAMES = /^(L|R)?(CTRL|SHIFT|ALT|WIN)$|^(CONTROL|SUPER|META|ENTER|RETURN|ESC|ESCAPE|SPACE|TAB|BACKSPACE|DELETE|DEL|INSERT|INS|HOME|END|PAGEUP|PGUP|PAGEDOWN|PGDN|LEFT|UP|RIGHT|DOWN|PRINTSCREEN|PRTSC|MEDIA_(PLAY_PAUSE|NEXT|PREV|STOP)|VOLUME_(MUTE|DOWN|UP)|CAPSLOCK|NUM([0-9]|ADD|SUBTRACT|MULTIPLY|DIVIDE|DECIMAL)|[A-Z0-9;=,./`[\]\\'-]|F([1-9]|1[0-9]|2[0-4]))$/i;
/** Why an action cannot be saved yet, or an empty string. */
export function problem(action, config) {
  if (action.type === 'alternate') { const first = problem(action.first, config), second = problem(action.second, config); return first ? T('第一次：{0}', first) : second ? T('第二次：{0}', second) : ''; }
  if (action.type === 'open_url') {
    try { const { protocol, hostname } = new URL(action.url); if (/^https?:$/.test(protocol) && (hostname.includes('.') || hostname === 'localhost')) return ''; } catch { /* below */ }
    return T('這不像網址。網址通常長得像 www.youtube.com');
  }
  if (action.type === 'hotkey') {
    if (!action.keys.length) return T('還沒指定按鍵。可以按「直接按鍵盤」。');
    const bad = action.keys.find(key => !KEY_NAMES.test(key));
    return bad ? T('不認得「{0}」這個鍵。可以用英文字母、數字、F1 到 F24、Ctrl、Alt、Shift、Win、方向鍵和常用符號。', bad) : '';
  }
  if (action.type === 'launch_app') return action.program.trim() ? '' : T('請先選一個程式。');
  if (action.type === 'type_text') {
    if (!action.text?.trim()) return T('請輸入要打出的常用文字。');
    if ([...action.text].length > 500) return T('常用文字最多 500 個字。');
    return '';
  }
  if (action.type === 'timer') return action.seconds >= 5 && action.seconds <= 86400 ? '' : T('計時時間請設在 5 秒到 24 小時之間。');
  if (action.type === 'switch_profile') return config.profiles.some(p => p.id === action.profile_id) ? '' : T('請選一組要換過去的按鍵。');
  if (action.type === 'audio') {
    if (action.op.SwapDefaultOutput) { const [one, two] = action.op.SwapDefaultOutput; return !one || !two ? T('請選兩個喇叭或耳機。') : one === two ? T('兩個要選不一樣的。') : ''; }
    if (action.op.SwitchDefaultOutput === '') return T('請選一個耳機或喇叭。');
    if (action.target.NamedApp !== undefined && (!action.target.NamedApp || /[\\/:*?"<>|]/.test(action.target.NamedApp))) return T('請只填程式的檔名，例如 Spotify.exe，不要填完整路徑。');
  }
  const name = NAME_FIELDS[blockOf(action)?.id];
  return name && !String(action.payload[name[0]] || '').trim() ? T('請填寫{0}。', name[1]) : '';
}

/* ---------- trying: a computer that exists only in this page ---------- */
export const newComputer = () => ({ volumes: { [T('電腦')]: 50, [T('麥克風')]: 50 }, muted: {}, playing: false, output: '', live: false, record: false, scene: '', note: '' });
/** Changes `pc` as the saved action would change the computer. `at`: where the fader stands. Returns what to tell, and the page to go to. */
export function simulate(action, pc, config, at) {
  if (at !== undefined && slides(action)) action = action.type === 'audio' ? { ...action, op: { SetPercent: at } } : { ...action, level: at };
  const say = text => { pc.note = text; return { text }; };
  switch (action.type) {
    case 'media':
      if (action.command === 'VolumeMute') { pc.muted[T('電腦')] = !pc.muted[T('電腦')]; return { text: pc.muted[T('電腦')] ? T('電腦靜音了') : T('聲音回來了') }; }
      if (action.command === 'PlayPause') { pc.playing = !pc.playing; return { text: pc.playing ? T('開始播放') : T('音樂暫停') }; }
      if (action.command === 'Stop') { pc.playing = false; return { text: T('停止播放') }; }
      return say(action.command === 'NextTrack' ? T('會跳到下一首') : T('會回到上一首'));
    case 'audio': {
      const who = targetName(action.target), { op } = action;
      if (op.SwapDefaultOutput) { const [one, two] = op.SwapDefaultOutput; pc.output = pc.output === one ? two : one; return { text: T('聲音改從「{0}」出來', pc.output) }; }
      if (op.SwitchDefaultOutput !== undefined) { pc.output = op.SwitchDefaultOutput; return { text: T('聲音改從「{0}」出來', pc.output) }; }
      if (op === 'ToggleMute') { pc.muted[who] = !pc.muted[who]; pc.volumes[who] ??= 50; return { text: pc.muted[who] ? T('{0}靜音了', who) : T('{0}恢復了', who) }; }
      const now = pc.volumes[who] ?? 50;
      pc.volumes[who] = Math.max(0, Math.min(100, op.SetPercent ?? now + op.StepPercent));
      return { text: T('{0}音量 {1}%', who, pc.volumes[who]) };
    }
    case 'switch_profile': {
      const page = config.profiles.find(p => p.id === action.profile_id);
      return page ? { text: T('整組按鍵換到「{0}」', pageName(page)), page: page.id } : { text: T('找不到要換過去的那一組'), stop: true };
    }
    case 'dial_page': {
      const page = config.profiles.find(p => p.id === pc.page) || config.profiles.find(p => p.id === config.active_profile_id), count = dialPages(page).length, now = dialAt(page, pc.dial);
      if (count < 2) return { text: T('螢幕旋鈕平常只顯示一個畫面，請先多加幾個') };
      const next = action.go === 'first' ? 0 : (now + (action.go === 'next' ? 1 : count - 1)) % count; pc.dial = { from: next, since: Date.now() };
      return { text: T('螢幕旋鈕：第 {0} 個畫面，共 {1} 個', next + 1, count) };
    }
    case 'key_page': {
      const pages = pagesOf(config, pc.page), now = pages.findIndex(p => p.id === pc.page), next = action.go === 'first' ? 0 : (now + (action.go === 'next' ? 1 : pages.length - 1)) % pages.length;
      return pages.length > 1 ? { text: T('第 {0} 頁，共 {1} 頁', next + 1, pages.length), page: pages[next].id } : { text: T('這一組只有一頁') };
    }
    case 'external_plugin': {
      const { action: name, payload = {} } = action, app = SERVICES[action.plugin_id];
      if (name === 'start_stream' || name === 'stop_stream' || name === 'toggle_stream') { pc.live = name === 'toggle_stream' ? !pc.live : name === 'start_stream'; return { text: pc.live ? T('開始直播') : T('停止直播') }; }
      if (name === 'start_record' || name === 'stop_record' || name === 'toggle_record') { pc.record = name === 'toggle_record' ? !pc.record : name === 'start_record'; return { text: pc.record ? T('開始錄影') : T('停止錄影') }; }
      if (payload.scene) { pc.scene = payload.scene; return { text: T('{0} 換到場景「{1}」', app, pc.scene) }; }
      return say(T('會{0}', app ? T('請 {0}', describe(action, config).replace(T('：'), ' ')) : T('執行外掛動作')));
    }
    case 'set_brightness': case 'step_brightness': {
      pc.volumes[T('螢幕亮度')] = Math.max(5, Math.min(100, action.level ?? (pc.volumes[T('螢幕亮度')] ?? 50) + action.step));
      return { text: T('螢幕亮度 {0}%', pc.volumes[T('螢幕亮度')]) };
    }
    default: return say(T('會{0}', describe(action, config)));
  }
}

/* ---------- ready-made sets, made only of actions the engine can run ---------- */
const K = (id, label) => ({ label: label || ACTIONS[id].short, action: ACTIONS[id].make() });
const web = (label, url, icon) => ({ label, action: { type: 'open_url', url }, ...icon ? { style: { icon } } : {} });
const H = (label, icon, ...keys) => ({ label, action: hotkey(...keys), style: { icon } });
export const SETS = [
  { name: Tk('日常'), hint: T('音樂、音量、截圖和常用網站'), keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), K('copy'), K('paste'), K('undo'), web('YouTube', 'https://www.youtube.com'), web('Gmail', 'https://mail.google.com'), K('prev'), K('play'), K('next')] },
  { name: Tk('開會'), hint: T('麥克風、音量、行事曆和信箱'), keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), web(Tk('行事曆'), 'https://calendar.google.com'), web(Tk('信箱'), 'https://mail.google.com'), K('copy'), K('paste'), { label: Tk('換視窗'), action: hotkey('Alt', 'Tab') }] },
  { name: Tk('剪輯影片'), hint: T('Premiere 和達文西共用的快速鍵：播放、入出點、標記'), keys: [H(Tk('倒著播'), 'rewind', 'J'), H(Tk('停'), 'pause', 'K'), H(Tk('快轉'), 'fast-forward', 'L'), H(Tk('入點'), 'log-in', 'I'), H(Tk('出點'), 'log-out', 'O'), H(Tk('上一格'), 'skip-back', 'Left'), H(Tk('播放'), 'play', 'Space'), H(Tk('下一格'), 'step-forward', 'Right'), H(Tk('標記'), 'flag', 'M'), H(Tk('刪除'), 'trash-2', 'Delete'), H(Tk('復原'), 'undo-2', 'Ctrl', 'Z'), H(Tk('重做'), 'redo-2', 'Ctrl', 'Shift', 'Z'), K('copy'), K('paste'), H(Tk('存檔'), 'save', 'Ctrl', 'S')] },
  { name: Tk('寫程式'), hint: T('VS Code 快速鍵，最後兩顆顯示 Claude 和 Codex 在做什麼'), faces: [{ slot: 13, face: 'claude' }, { slot: 14, face: 'codex' }], keys: [H(Tk('找檔案'), 'file-search', 'Ctrl', 'P'), H(Tk('全部指令'), 'command', 'Ctrl', 'Shift', 'P'), H(Tk('全部搜尋'), 'search', 'Ctrl', 'Shift', 'F'), H(Tk('終端機'), 'square-terminal', 'Ctrl', '`'), H(Tk('存檔'), 'save', 'Ctrl', 'S'), H(Tk('執行'), 'bug', 'F5'), H(Tk('停止'), 'square', 'Shift', 'F5'), H(Tk('下一步'), 'step-forward', 'F10'), H(Tk('註解'), 'hash', 'Ctrl', '/'), H(Tk('排整齊'), 'align-left', 'Shift', 'Alt', 'F'), K('undo'), K('copy'), K('paste')] },
  { name: Tk('簡報'), hint: T('PowerPoint 快速鍵：換頁、黑畫面、雷射筆和碼表'), keys: [H(Tk('上一張'), 'arrow-left', 'PageUp'), H(Tk('下一張'), 'arrow-right', 'PageDown'), H(Tk('從頭播'), 'presentation', 'F5'), H(Tk('從這張播'), 'circle-play', 'Shift', 'F5'), H(Tk('結束'), 'x', 'Esc'), H(Tk('黑畫面'), 'moon', 'B'), H(Tk('白畫面'), 'sun', 'W'), H(Tk('雷射筆'), 'pointer', 'Ctrl', 'L'), H(Tk('畫筆'), 'pen-line', 'Ctrl', 'P'), H(Tk('清掉筆跡'), 'eraser', 'E'), K('stopwatch'), K('mic'), K('mute'), K('quieter'), K('louder')] },
  { name: Tk('看影片'), hint: T('播放、快轉、全螢幕、字幕和常用影音網站'), keys: [H(Tk('倒退'), 'rewind', 'Left'), K('play'), H(Tk('快轉'), 'fast-forward', 'Right'), H(Tk('全螢幕'), 'maximize', 'F'), H(Tk('離開全螢幕'), 'minimize', 'Esc'), K('prev'), K('next'), H(Tk('字幕'), 'captions', 'C'), K('dimmer'), K('brighter'), K('mute'), K('quieter'), K('louder'), web('YouTube', 'https://www.youtube.com', 'tv'), web('Netflix', 'https://www.netflix.com', 'film')] }
];
/** What a key that shows this value does when it is pressed, unless the user has chosen something: it opens where there is more about it. */
export function faceAction(face) {
  if (/^(cpu|gpu)_|^(memory|download|upload)$/.test(face)) return { label: Tk('工作管理員'), action: hotkey('Ctrl', 'Shift', 'Esc') };
  if (face.startsWith('claude')) return web(Tk('Claude 用量'), 'https://claude.ai/settings/usage');
  if (face.startsWith('codex')) return web(Tk('Codex 用量'), 'https://chatgpt.com/settings/usage?tab=overview');
  return { disk_free: { label: Tk('檔案總管'), action: hotkey('Win', 'E') }, volume: K('mute'), date: web(Tk('行事曆'), 'https://calendar.google.com'), weather: web(Tk('氣象署'), 'https://www.cwa.gov.tw/') }[face] || null;
}
/* ---------- quick panels: all 15 keys at once, some of which show a value ---------- */
const say = (label, text) => ({ label, action: { type: 'type_text', text } });
const SOUND = [K('mute'), K('quieter'), K('louder')];
/** A cell is a value or a key. */
export const PANELS = [
  { id: 'code', name: Tk('開發'), hint: T('AI 額度、AI 狀態、電腦使用率，和 VS Code 常用鍵'), cells: ['claude_session', 'claude_week', 'codex_session', 'codex_week', 'clock', 'claude', 'codex', 'cpu_load', 'gpu_load', 'memory', H(Tk('終端機'), 'square-terminal', 'Ctrl', '`'), H(Tk('全部搜尋'), 'search', 'Ctrl', 'Shift', 'F'), H(Tk('執行'), 'bug', 'F5'), H(Tk('存檔'), 'save', 'Ctrl', 'S'), K('undo')] },
  { name: Tk('AI 工作台'), hint: T('三家 AI 的額度和狀態、常用提示詞'), cells: ['claude_session', 'claude_week', 'codex_session', 'codex_week', 'antigravity_usage', 'claude', 'codex', web('Claude', 'https://claude.ai', 'bot'), K('mic'), K('shot'), say(Tk('先講計畫'), T('請先說明你打算怎麼做，等我同意再動手。')), say(Tk('檢查一遍'), T('請把剛才的修改從頭檢查一遍，列出問題和風險。')), say(Tk('講重點'), T('請用白話、簡短的繁體中文告訴我目前進度和下一步。')), K('copy'), K('paste')] },
  { name: Tk('電腦監控'), hint: T('溫度、使用率、網速、硬碟和天氣'), cells: ['cpu_temperature', 'cpu_load', 'gpu_temperature', 'gpu_load', 'memory', 'download', 'upload', 'disk_free', 'clock', 'weather', H(Tk('工作管理員'), 'monitor', 'Ctrl', 'Shift', 'Esc'), K('shot'), ...SOUND] },
  { id: 'work', name: Tk('上班'), hint: T('日期、天氣、行事曆、信箱、番茄鐘和開會用的鍵'), cells: ['date', 'clock', 'weather', web(Tk('行事曆'), 'https://calendar.google.com', 'calendar'), web(Tk('信箱'), 'https://mail.google.com', 'mail'), K('copy'), K('paste'), K('shot'), H(Tk('換視窗'), 'app-window', 'Alt', 'Tab'), H(Tk('顯示桌面'), 'monitor', 'Win', 'D'), K('timer', Tk('番茄鐘')), K('mic'), ...SOUND] },
  { id: 'game', name: Tk('遊戲'), hint: T('溫度、使用率、聲音、截圖、音樂和碼表'), cells: ['cpu_temperature', 'gpu_temperature', 'cpu_load', 'gpu_load', 'clock', K('mic'), ...SOUND, K('swap-output'), K('shot'), K('prev'), K('play'), K('next'), K('stopwatch')] },
  { id: 'live', name: Tk('直播'), hint: T('用 OBS 開播、錄影、存重播，還有聲音、音樂和碼表'), cells: [K('obs-start_stream'), K('obs-stop_stream'), K('obs-start_record'), K('obs-stop_record'), K('obs-save_replay_buffer'), K('mic'), ...SOUND, K('stopwatch'), K('shot'), K('prev'), K('play'), K('next'), 'clock'] },
  { name: Tk('資訊看板'), hint: T('15 顆全部拿來看：時間、天氣、電腦和 AI 額度'), cells: ['clock', 'date', 'weather', 'volume', 'disk_free', 'cpu_temperature', 'cpu_load', 'gpu_temperature', 'gpu_load', 'memory', 'claude_session', 'claude_week', 'codex_session', 'codex_week', 'antigravity_usage'] }
];
/** The keys and the values of a quick panel, as a page has them. */
export function panelKeys({ cells }) {
  const key = cell => typeof cell === 'string' ? faceAction(cell) : cell;
  return { bindings: cells.flatMap((cell, control_index) => { const own = key(cell); return own ? [{ model: 'M4315', control_index, ...structuredClone(own), awaiting_import_consent: false }] : []; }), key_faces: cells.flatMap((cell, slot) => typeof cell === 'string' ? [{ slot, face: cell }] : []) };
}
export const faceName = face => FACES.find(([kind]) => kind === face)?.[1] || '';
export const MOST_PANELS = 30;
export const setBindings = set => set.keys.map((key, control_index) => ({ model: 'M4315', control_index, ...structuredClone(key), awaiting_import_consent: false }));
