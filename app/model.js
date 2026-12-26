// What the console knows about modules and actions, and the simulation for trying them.
// Nothing here talks to the engine: `simulate` only changes the object it is given.

export const MODULES = {
  M4315: { name: '15 鍵螢幕', control: '按鍵', count: 15, w: 4, h: 3 },
  M032LE: { name: '雙滾輪', control: '滾輪', count: 2, w: 4, h: 1 },
  M003K: { name: '三旋鈕', control: '旋鈕', count: 3, w: 2, h: 2 },
  M131E: { name: '螢幕旋鈕', control: '螢幕旋鈕', count: 1, w: 2, h: 2 },
  M005S: { name: '五推桿', control: '推桿', count: 5, w: 4, h: 2 }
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
  ? { increase: '往上滾', decrease: '往下滾' }
  : model === 'M4315'
    ? { press: '按一下', long_press: '長按', double_press: '連按兩下' }
    : { increase: '右轉', decrease: '左轉', press: '按下', long_press: '長按', double_press: '連按兩下', hold_increase: '按住右轉', hold_decrease: '按住左轉' })[way];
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
export const KNOB_PLACES = ['lower-left', 'lower-right', 'top'];
// What nobody has tried on real modules yet (as of 2026-12-25). Shown wherever the module is set up.
export const UNTRIED = {};
// The names hold for every direction a module can be turned to, so they do not say left or right.
export function controlName(id) {
  const { model, index } = parseCid(id);
  if (model === 'M131E') return '螢幕旋鈕';
  return `${MODULES[model].control} ${index + 1}${model === 'M003K' && KNOB_PLACES[index] === 'top' ? '（單獨那顆）' : ''}`;
}

const hotkey = (...keys) => ({ type: 'hotkey', keys });
const media = command => ({ type: 'media', command });
const audio = (target, op) => ({ type: 'audio', target, op });
const service = (plugin_id, action, payload = {}) => ({ type: 'external_plugin', plugin_id, action, payload });
export const SERVICES = { obs: 'OBS', discord: 'Discord', streamlabs: 'Streamlabs' };
// Names that have to match the other app: [field, question].
export const NAME_FIELDS = {
  'obs-set_program_scene': ['scene', 'OBS 裡的場景名稱'], 'obs-toggle_input_mute': ['input', 'OBS 裡的聲音來源名稱'],
  'streamlabs-switch_scene': ['scene', 'Streamlabs 裡的場景名稱'], 'streamlabs-toggle_source_mute': ['source', 'Streamlabs 裡的聲音來源名稱']
};
// `ask`: something has to be filled in before it can be saved.
const list = [
  ['play', '播放或暫停', '播放', 'play', 'green', '音樂', () => media('PlayPause')],
  ['next', '下一首', '下一首', 'skip-forward', 'green', '音樂', () => media('NextTrack')],
  ['prev', '上一首', '上一首', 'skip-back', 'green', '音樂', () => media('PrevTrack')],
  ['stop', '停止播放', '停止', 'music-stop', 'green', '音樂', () => media('Stop')],
  ['mute', '電腦靜音', '靜音', 'volume-x', 'cyan', '聲音', () => media('VolumeMute')],
  ['mic', '麥克風靜音', '麥克風', 'mic', 'red', '聲音', () => audio('DefaultInput', 'ToggleMute')],
  ['louder', '大聲一點', '大聲', 'volume-2', 'cyan', '聲音', () => audio('DefaultOutput', { StepPercent: 5 })],
  ['quieter', '小聲一點', '小聲', 'volume-1', 'cyan', '聲音', () => audio('DefaultOutput', { StepPercent: -5 })],
  ['volume', '調整指定的音量', '音量', 'volume-2', 'cyan', '聲音', () => audio('DefaultOutput', { SetPercent: 50 }), true],
  ['output', '換耳機或喇叭', '換聲音', 'headphones', 'cyan', '聲音', () => audio('DefaultOutput', { SwitchDefaultOutput: '' }), true],
  ['web', '打開網站', '網站', 'globe', 'blue', '電腦操作', () => ({ type: 'open_url', url: '' }), true],
  ['copy', '複製', '複製', 'copy', 'violet', '電腦操作', () => hotkey('Ctrl', 'C')],
  ['paste', '貼上', '貼上', 'clipboard-paste', 'violet', '電腦操作', () => hotkey('Ctrl', 'V')],
  ['undo', '復原上一步', '復原', 'undo-2', 'violet', '電腦操作', () => hotkey('Ctrl', 'Z')],
  ['shot', '螢幕截圖', '截圖', 'camera', 'violet', '電腦操作', () => hotkey('Win', 'Shift', 'S')],
  ['keyboard', '自己指定快捷鍵', '快捷鍵', 'keyboard', 'violet', '電腦操作', () => hotkey(), true],
  ['page', '換一整組按鍵', '換組', 'layers', 'amber', '更多', () => ({ type: 'switch_profile', profile_id: '' }), true],
  ['sequence', '一次做好幾件事', '連續動作', 'list-ordered', 'amber', '更多', null],
  ['obs-start_stream', '開始直播', '開始直播', 'radio', 'red', 'OBS 直播', () => service('obs', 'start_stream')],
  ['obs-stop_stream', '停止直播', '停止直播', 'radio', 'white', 'OBS 直播', () => service('obs', 'stop_stream')],
  ['obs-start_record', '開始錄影', '開始錄影', 'circle-dot', 'red', 'OBS 直播', () => service('obs', 'start_record')],
  ['obs-stop_record', '停止錄影', '停止錄影', 'circle-dot', 'white', 'OBS 直播', () => service('obs', 'stop_record')],
  ['obs-save_replay_buffer', '儲存剛才的重播', '存重播', 'history', 'pink', 'OBS 直播', () => service('obs', 'save_replay_buffer')],
  ['obs-set_program_scene', '換場景', '換場景', 'video', 'pink', 'OBS 直播', () => service('obs', 'set_program_scene', { scene: '' }), true],
  ['obs-toggle_input_mute', '某個聲音來源靜音', '來源靜音', 'mic-off', 'pink', 'OBS 直播', () => service('obs', 'toggle_input_mute', { input: '' }), true],
  ['discord-toggle_mute', 'Discord 麥克風靜音', 'DC 靜音', 'mic', 'blue', 'Discord 語音', () => service('discord', 'toggle_mute')],
  ['discord-toggle_deafen', 'Discord 拒聽', '拒聽', 'headphones', 'blue', 'Discord 語音', () => service('discord', 'toggle_deafen')],
  ['discord-toggle_voice_mode', '切換按鍵發話', '發話模式', 'message-square', 'blue', 'Discord 語音', () => service('discord', 'toggle_voice_mode')],
  ['streamlabs-switch_scene', '換場景', '換場景', 'video', 'green', 'Streamlabs', () => service('streamlabs', 'switch_scene', { scene: '' }), true],
  ['streamlabs-toggle_stream', '開始或停止直播', '直播', 'radio', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_stream')],
  ['streamlabs-toggle_record', '開始或停止錄影', '錄影', 'circle-dot', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_record')],
  ['streamlabs-toggle_source_mute', '某個聲音來源靜音', '來源靜音', 'mic-off', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_source_mute', { source: '' }), true],
  ['launch_app', '打開程式', '打開程式', 'app-window', 'blue', '電腦操作', () => ({ type: 'launch_app', program: '', args: [] }), true],
  ['set_brightness', '電腦螢幕亮度', '螢幕亮度', 'sun', 'amber', '電腦操作', () => ({ type: 'set_brightness', level: 50 }), true],
  ['brighter', '電腦螢幕亮一點', '亮一點', 'sun', 'amber', '電腦操作', () => ({ type: 'step_brightness', step: 10 })],
  ['dimmer', '電腦螢幕暗一點', '暗一點', 'sun', 'white', '電腦操作', () => ({ type: 'step_brightness', step: -10 })],
  ['type_text', '打出常用文字', '常用文字', 'keyboard', 'violet', '電腦操作', () => ({ type: 'type_text', text: '' }), true],
  ['timer', '倒數計時或番茄鐘', '計時器', 'history', 'amber', '更多', () => ({ type: 'timer', seconds: 1500, mode: 'pomodoro', flash_seconds: 6 }), true],
  ['stopwatch', '碼表', '碼表', 'timer', 'cyan', '更多', () => ({ type: 'timer', seconds: 5, mode: 'stopwatch', flash_seconds: 1 })],
  ['page-next', '下一頁', '下一頁', 'chevron-right', 'amber', '分頁', () => ({ type: 'key_page', go: 'next' })],
  ['page-prev', '上一頁', '上一頁', 'chevron-left', 'amber', '分頁', () => ({ type: 'key_page', go: 'previous' })],
  ['page-first', '回第一頁', '第一頁', 'chevrons-left', 'amber', '分頁', () => ({ type: 'key_page', go: 'first' })],
  ['swap-output', '喇叭和耳機來回換', '喇叭耳機', 'arrow-left-right', 'cyan', '聲音', () => audio('DefaultOutput', { SwapDefaultOutput: ['', ''] }), true],
  ['alternate', '兩個動作輪流做', '輪流', 'repeat', 'amber', '更多', () => ({ type: 'alternate', first: hotkey(), second: hotkey() }), true],
  ['screens-off', '關掉裝置的螢幕和燈', '關螢幕', 'moon', 'violet', '更多', () => ({ type: 'screens_off' })]
];
export const ACTIONS = Object.fromEntries(list.map(([id, name, short, icon, color, group, make, ask]) => [id, { id, name, short, icon: icon === 'music-stop' ? 'pause' : icon, color, group, make, ask: !!ask, app: SERVICES[id.split('-')[0]] }]));
export const UNKNOWN = { id: 'other', name: '其他動作', icon: 'zap', color: 'white' };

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
  return { open_url: ACTIONS.web, switch_profile: ACTIONS.page }[action.type] || ACTIONS[action.type] || UNKNOWN;
}
/** The name as the key shows it, empty if the user does not want it there. */
export const nameOn = binding => binding.hide_name ? '' : binding.label;
/** Everything that the drawn picture of a key depends on. The engine works out the same (`look_of` in pictures.rs). */
export const hasStyle = style => !!style && Object.values(style).some(Boolean);
export const lookOf = binding => { const name = [...nameOn(binding)].slice(0, 16).join(''), { icon = '', back = '', size = '', place = '' } = binding.style || {}; return `${binding.model === 'M131E' ? 'r1' : 1}${hasStyle(binding.style) ? `~${icon}~${back}~${size}~${place}` : ''}|${binding.picture && name ? binding.picture : blockOf(binding.action).id}|${name}`; };
/** The binding with the name and the picture of a control. The same as `Profile::face` in hub-flow. */
export const faceOf = (bindings, model, index) => [undefined, ...WAYS.M131E].map(way => bindings.find(b => b.model === model && b.control_index === index && (b.gesture ?? undefined) === way)).find(Boolean);
/** What an action for every movement does on one of them: a step follows the direction. The same as `Gesture::turned` in hub-flow. */
export function turnedAction(action, way) {
  if (action.type === 'step_brightness' && TURN.includes(way)) return { ...action, step: way === 'increase' ? Math.abs(action.step) : -Math.abs(action.step) };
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
/** What the screen dial can show by itself, as the engine calls it (`DialFace` in hub-flow). */
const FACES = [['clock', '時鐘'], ['volume', '目前音量'], ['now_playing', '正在播的歌名和封面'], ['temperatures', 'CPU 和 GPU 溫度'], ['cpu_temperature', 'CPU 溫度'], ['gpu_temperature', 'GPU 溫度'], ['cpu_load', 'CPU 使用率'], ['gpu_load', 'GPU 使用率'], ['memory', '記憶體用量'], ['download', '下載速度'], ['upload', '上傳速度'], ['date', '日期'], ['weather', '天氣'], ['claude', 'Claude Code 在做什麼'], ['codex', 'Codex 在做什麼'], ['claude_session', 'Claude 額度：5 小時剩餘'], ['claude_week', 'Claude 額度：本週剩餘'], ['claude_usage', 'Claude 額度：兩個一起'], ['claude_reset', 'Claude 額度：重置時間'], ['codex_session', 'Codex 額度：5 小時剩餘'], ['codex_week', 'Codex 額度：本週剩餘'], ['codex_usage', 'Codex 額度：兩個一起'], ['codex_reset', 'Codex 額度：重置時間'], ['antigravity_session', '反重力額度：5 小時剩餘'], ['antigravity_week', '反重力額度：本週剩餘'], ['antigravity_usage', '反重力額度：兩個一起'], ['antigravity_reset', '反重力額度：重置時間'], ['disk_free', '硬碟剩餘空間'], ['page_number', '第幾頁']];
/** What a single key can show: the same without those that have no room (`DialFace::fits_key`). */
/** Where most users are: name, latitude, longitude. Everything else is looked up. */
export const PLACES = [['基隆市', 25.13, 121.74], ['臺北市', 25.04, 121.56], ['新北市', 25.01, 121.46], ['桃園市', 24.99, 121.3], ['新竹市', 24.8, 120.97], ['新竹縣', 24.84, 121.01], ['苗栗縣', 24.56, 120.82], ['臺中市', 24.15, 120.67], ['彰化縣', 24.08, 120.54], ['南投縣', 23.91, 120.68], ['雲林縣', 23.71, 120.54], ['嘉義市', 23.48, 120.45], ['嘉義縣', 23.46, 120.25], ['臺南市', 22.99, 120.21], ['高雄市', 22.63, 120.3], ['屏東縣', 22.67, 120.49], ['宜蘭縣', 24.76, 121.75], ['花蓮縣', 23.99, 121.6], ['臺東縣', 22.76, 121.14], ['澎湖縣', 23.57, 119.58], ['金門縣', 24.43, 118.32], ['連江縣（馬祖）', 26.16, 119.95]].map(([name, latitude, longitude]) => ({ name, latitude, longitude }));
/** The same in groups, for choosing one of them. */
export const FACE_GROUPS = [['時間和天氣', ['clock', 'date', 'weather']], ['電腦狀態', ['cpu_temperature', 'gpu_temperature', 'temperatures', 'cpu_load', 'gpu_load', 'memory', 'disk_free', 'download', 'upload']], ['AI 狀態', ['claude', 'codex']], ['AI 額度', ['claude', 'codex', 'antigravity'].flatMap(name => ['session', 'week', 'usage', 'reset'].map(what => `${name}_${what}`))], ['聲音和其他', ['volume', 'now_playing', 'page_number']]];
export const DIAL_FACES = FACES.filter(([face]) => face !== 'page_number');
export const KEY_FACES = FACES.filter(([face]) => face !== 'temperatures' && face !== 'now_playing');
/** Bytes a second as gauges.rs writes them: thousands, or tenths of a million. */
export function speedReading(up, bytes) {
  const kilo = bytes === null || bytes < 999500, tenths = Math.floor((bytes + 50000) / 100000);
  return { word: `${up ? '上傳' : '下載'} ${kilo ? 'KB' : 'MB'}/s`, text: bytes === null ? '--' : kilo ? String(Math.floor((bytes + 500) / 1000)) : tenths < 1000 ? (tenths / 10).toFixed(1) : String(Math.floor((tenths + 5) / 10)), level: 0, color: 'cyan', ink: up ? 'amber' : 'cyan' };
}
const heat = degrees => degrees === null ? 'soft' : degrees >= 90 ? 'red' : degrees >= 80 ? 'amber' : 'green';
/** The picture of a number as the engine draws it (gauges.rs), for `dialFace` in deck.js. `level`: a number or null. */
export const levelReading = (word, level, muted = false) => ({ word: muted ? '靜音' : word, text: level === null ? '--' : `${level}%`, level: level ?? 0, color: muted ? 'red' : 'cyan' });
/** What is left, in percent or null: amber when that is little, red when it is nearly nothing. The same as `left` in gauges.rs. */
const leftReading = (left, unit) => ({ text: left === null ? '--' : `${left}${unit}`, level: left ?? 0, color: left !== null && left <= 10 ? 'red' : left !== null && left <= 30 ? 'amber' : 'cyan', ink: left !== null && left <= 10 ? 'red' : undefined });
/** `known`: { volume: { percent, muted }, readings, nowPlaying }, as the engine tells them. */
export function readingOf(face, { volume, readings, nowPlaying }, now = new Date()) {
  if (face === 'clock') return { day: `星期${'日一二三四五六'[now.getDay()]}`, time: `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`, date: `${now.getMonth() + 1}/${now.getDate()}` };
  if (face === 'date') return { text: `${now.getMonth() + 1}/${now.getDate()}`, word: `星期${'日一二三四五六'[now.getDay()]}`, bare: true };
  if (face === 'volume') return levelReading('音量', volume?.percent ?? null, !!volume?.muted);
  // Without a track the dial keeps the icon of its action.
  if (face === 'now_playing') return nowPlaying?.available ? { nowPlaying: true } : undefined;
  const get = name => readings?.[name] ?? null, degrees = name => ({ text: get(name) === null ? '--' : `${get(name)}°`, color: heat(get(name)) });
  if (face === 'download' || face === 'upload') return speedReading(face === 'upload', get(face));
  const account = face.match(/^(claude|codex|antigravity)_(session|week|usage|reset)$/);
  if (account) {
    const { usage } = readings || {}, name = { claude: 'Claude', codex: 'Codex', antigravity: '反重力' }[account[1]], of = which => leftReading(usage?.[which]?.left ?? null, '%');
    if (account[2] === 'reset') return { resetsAt: [['5 小時', 'session'], ['本週', 'week']].map(([word, which]) => ({ word, text: usage?.[which]?.resets ?? '--' })), word: name };
    if (account[2] === 'usage') return { both: [{ word: '5 小時', ...of('session') }, { word: '本週', ...of('week') }], word: name, resets: usage?.session?.resets };
    return { limit: true, word: name, below: account[2] === 'week' ? '本週剩餘' : '5 小時剩餘', ...of(account[2]), resets: usage?.[account[2]]?.resets };
  }
  if (face === 'disk_free') { const { free_gb = null, free_percent = null } = readings?.disk || {}; return { word: '硬碟剩餘 GB', ...leftReading(free_percent, ''), text: free_gb === null ? '--' : String(free_gb) }; }
  if (face === 'claude' || face === 'codex') {
    const { doing = 'closed', count = 0 } = readings?.agent || {}, [text, color] = { waiting: ['等您確認', 'amber'], busy: ['執行中', 'cyan'], done: ['已完成', 'green'], idle: ['閒置', 'soft'] }[doing] || ['沒在執行', 'soft'];
    return { word: face === 'claude' ? 'Claude' : 'Codex', text, level: 100, color, ink: color, calling: doing === 'waiting', note: count > 1 && ['waiting', 'busy', 'done'].includes(doing) ? `${count} 個對話` : '' };
  }
  if (face === 'weather') {
    const { weather } = readings || {};
    if (weather?.sky) return { word: weather.sky, text: `${weather.now}°`, note: `${weather.low}/${weather.high}°`, bare: true, tone: { 晴: 'amber', 毛毛雨: 'cyan', 下雨: 'cyan', 下雪: 'ink', 雷雨: 'red' }[weather.sky] };
    return { word: weather === 'no_place' ? '還沒選城市' : '天氣', text: '--', bare: true };
  }
  if (face === 'temperatures') return { two: [{ word: 'CPU', ...degrees('cpu_temperature') }, { word: 'GPU', ...degrees('gpu_temperature') }] };
  const word = { cpu_temperature: 'CPU 溫度', gpu_temperature: 'GPU 溫度', cpu_load: 'CPU 使用率', gpu_load: 'GPU 使用率', memory: '記憶體' }[face];
  return /_temperature$/.test(face) ? { word, level: get(face) ?? 0, ...degrees(face) } : levelReading(word, get(face));
}
/** A volume or a brightness goes where a fader is. The same as `slid` in hub-flow. */
export const slides = action => !!action && (action.type === 'audio' && action.op.SetPercent !== undefined || action.type === 'set_brightness');
/** The lights that can have a colour, including the base, knobs and faders. The same as `Light::all_exist` in hub-flow. */
export const HAS_LIGHTS = ['M0064', 'M003K', 'M005S'];
/** A knob or roller for the volume: right or up is louder, left or down is quieter, pressing mutes. */
export const volumeWays = model => baseWays(model).map(way => way === 'press' ? { gesture: way, label: '靜音', action: media('VolumeMute') } : { gesture: way, label: way === 'increase' ? '音量' : '小聲', action: audio('DefaultOutput', { StepPercent: way === 'increase' ? 5 : -5 }) });
/** The same for how bright the screens of the computer are. Pressing keeps what it does. */
export const brightnessWays = () => TURN.map(way => ({ gesture: way, label: way === 'increase' ? '亮度' : '暗一點', action: { type: 'step_brightness', step: way === 'increase' ? 10 : -10 } }));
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
    for (const name of ['lights', 'dial', 'marquee_speed', 'resting', 'back_to_first']) if (from[name] === undefined) delete p[name]; else p[name] = structuredClone(from[name]);
  }
}
export const pageName = page => !page ? '不存在的一組' : page.name === 'Default' ? '我的日常' : page.name;
const host = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; } };
function targetName(target) {
  if (target.NamedApp !== undefined) return target.NamedApp;
  if (target.NamedEndpoint !== undefined) return target.NamedEndpoint;
  return { DefaultOutput: '電腦', DefaultInput: '麥克風', ForegroundApp: '目前視窗的程式' }[target] || '聲音';
}
/** What the programs of this computer are called, by what starts them. The page fills it. */
export const programs = new Map();
export const programName = program => programs.get(program) || (/^shell:/i.test(program) ? '' : program.replace(/^.*[\\/]/, '').replace(/\.(exe|lnk)$/i, ''));
export const waitText = ms => ms < 1000 ? `等 ${ms} 毫秒` : `等 ${ms / 1000} 秒`;
/** One action in plain words. `model`: where it is, because a fader decides about the level itself. */
export function describe(action, config, model) {
  const block = blockOf(action);
  if (action.steps) return `連續做 ${action.steps.filter(step => step.action || step.input || step.snippet !== undefined).length} 件事${action.repeat === 0 ? '，一直重複到再按一次' : action.repeat > 1 ? `，重複 ${action.repeat} 次` : ''}`;
  if (model === 'M005S' && slides(action)) return `${action.type === 'audio' ? `${targetName(action.target)}音量` : '電腦螢幕亮度'}跟著推桿，推到哪裡就是多少`;
  switch (action.type) {
    case 'hotkey': return block.id === 'keyboard' ? `按 ${action.keys.join(' + ')}` : block.name;
    case 'audio': {
      const who = targetName(action.target), { op } = action;
      if (op === 'ToggleMute') return `${who}靜音或恢復`;
      if (op.SwapDefaultOutput) return `聲音在「${op.SwapDefaultOutput.map(name => name || '還沒選').join('」和「')}」之間換`;
      if (op.SwitchDefaultOutput !== undefined) return `聲音改從「${op.SwitchDefaultOutput}」出來`;
      return op.SetPercent !== undefined ? `${who}音量調到 ${op.SetPercent}%` : `${who}音量${op.StepPercent < 0 ? '調小' : '調大'} ${Math.abs(op.StepPercent)}%`;
    }
    case 'alternate': return `輪流：${describe(action.first, config, model)}；${describe(action.second, config, model)}`;
    case 'open_url': return `打開 ${host(action.url)}`;
    case 'switch_profile': return `換到「${pageName(config.profiles.find(p => p.id === action.profile_id))}」`;
    case 'launch_app': return action.program ? `打開 ${programName(action.program) || '選好的程式'}` : '打開程式';
    case 'set_brightness': return `電腦螢幕亮度調到 ${action.level}%`;
    case 'screens_off': return '關掉裝置的螢幕和燈，碰任何一顆就回來';
    case 'step_brightness': return `電腦螢幕${action.step < 0 ? '調暗' : '調亮'} ${Math.abs(action.step)}%`;
    case 'type_text': return action.text ? `打出「${[...action.text].slice(0, 18).join('')}${action.text.length > 18 ? '…' : ''}」` : '打出常用文字';
    case 'timer': {
      if (action.mode === 'stopwatch') return '碼表：按一下開始或暫停，長按歸零';
      const m = Math.floor((action.seconds || 0) / 60), s = (action.seconds || 0) % 60;
      const span = m > 0 && s === 0 ? `${m} 分鐘` : `${m} 分 ${s} 秒`;
      return `${action.mode === 'pomodoro' ? '番茄鐘' : '倒數計時'} ${span}（時間到閃燈）`;
    }
    case 'external_plugin': {
      const field = NAME_FIELDS[block.id]?.[0], app = SERVICES[action.plugin_id] || action.plugin_id;
      return `${app}：${block === UNKNOWN ? action.action : block.name.replace(/^Discord /, '')}${field ? `「${action.payload?.[field] || '還沒填'}」` : ''}`;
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
  if (action.type === 'timer') return action.mode === 'pomodoro' ? '番茄鐘' : `${Math.max(1, Math.round((action.seconds || 60) / 60))}分計時`;
  if (action.type === 'hotkey' && block.id === 'keyboard') return cut(action.keys.join('+'));
  const field = NAME_FIELDS[block.id]?.[0];
  return field && action.payload[field] ? cut(action.payload[field]) : block.short || block.name;
}

const KEY_NAMES = /^(L|R)?(CTRL|SHIFT|ALT|WIN)$|^(CONTROL|SUPER|META|ENTER|RETURN|ESC|ESCAPE|SPACE|TAB|BACKSPACE|DELETE|DEL|INSERT|INS|HOME|END|PAGEUP|PGUP|PAGEDOWN|PGDN|LEFT|UP|RIGHT|DOWN|PRINTSCREEN|PRTSC|MEDIA_(PLAY_PAUSE|NEXT|PREV|STOP)|VOLUME_(MUTE|DOWN|UP)|CAPSLOCK|NUM([0-9]|ADD|SUBTRACT|MULTIPLY|DIVIDE|DECIMAL)|[A-Z0-9;=,./`[\]\\'-]|F([1-9]|1[0-9]|2[0-4]))$/i;
/** Why an action cannot be saved yet, or an empty string. */
export function problem(action, config) {
  if (action.type === 'alternate') { const first = problem(action.first, config), second = problem(action.second, config); return first ? `第一次：${first}` : second ? `第二次：${second}` : ''; }
  if (action.type === 'open_url') {
    try { const { protocol, hostname } = new URL(action.url); if (/^https?:$/.test(protocol) && (hostname.includes('.') || hostname === 'localhost')) return ''; } catch { /* below */ }
    return '這不像網址。網址通常長得像 www.youtube.com';
  }
  if (action.type === 'hotkey') {
    if (!action.keys.length) return '還沒指定按鍵。可以按「直接按鍵盤」。';
    const bad = action.keys.find(key => !KEY_NAMES.test(key));
    return bad ? `不認得「${bad}」這個鍵。可以用英文字母、數字、F1 到 F24、Ctrl、Alt、Shift、Win、方向鍵和常用符號。` : '';
  }
  if (action.type === 'launch_app') return action.program.trim() ? '' : '請先選一個程式。';
  if (action.type === 'type_text') {
    if (!action.text?.trim()) return '請輸入要打出的常用文字。';
    if ([...action.text].length > 500) return '常用文字最多 500 個字。';
    return '';
  }
  if (action.type === 'timer') return action.seconds >= 5 && action.seconds <= 86400 ? '' : '計時時間請設在 5 秒到 24 小時之間。';
  if (action.type === 'switch_profile') return config.profiles.some(p => p.id === action.profile_id) ? '' : '請選一組要換過去的按鍵。';
  if (action.type === 'audio') {
    if (action.op.SwapDefaultOutput) { const [one, two] = action.op.SwapDefaultOutput; return !one || !two ? '請選兩個喇叭或耳機。' : one === two ? '兩個要選不一樣的。' : ''; }
    if (action.op.SwitchDefaultOutput === '') return '請選一個耳機或喇叭。';
    if (action.target.NamedApp !== undefined && (!action.target.NamedApp || /[\\/:*?"<>|]/.test(action.target.NamedApp))) return '請只填程式的檔名，例如 Spotify.exe，不要填完整路徑。';
  }
  const name = NAME_FIELDS[blockOf(action)?.id];
  return name && !String(action.payload[name[0]] || '').trim() ? `請填寫${name[1]}。` : '';
}

/* ---------- trying: a computer that exists only in this page ---------- */
export const newComputer = () => ({ volumes: { 電腦: 50, 麥克風: 50 }, muted: {}, playing: false, output: '', live: false, record: false, scene: '', note: '' });
/** Changes `pc` as the saved action would change the computer. `at`: where the fader stands. Returns what to tell, and the page to go to. */
export function simulate(action, pc, config, at) {
  if (at !== undefined && slides(action)) action = action.type === 'audio' ? { ...action, op: { SetPercent: at } } : { ...action, level: at };
  const say = text => { pc.note = text; return { text }; };
  switch (action.type) {
    case 'media':
      if (action.command === 'VolumeMute') { pc.muted['電腦'] = !pc.muted['電腦']; return { text: pc.muted['電腦'] ? '電腦靜音了' : '聲音回來了' }; }
      if (action.command === 'PlayPause') { pc.playing = !pc.playing; return { text: pc.playing ? '開始播放' : '音樂暫停' }; }
      if (action.command === 'Stop') { pc.playing = false; return { text: '停止播放' }; }
      return say(action.command === 'NextTrack' ? '會跳到下一首' : '會回到上一首');
    case 'audio': {
      const who = targetName(action.target), { op } = action;
      if (op.SwapDefaultOutput) { const [one, two] = op.SwapDefaultOutput; pc.output = pc.output === one ? two : one; return { text: `聲音改從「${pc.output}」出來` }; }
      if (op.SwitchDefaultOutput !== undefined) { pc.output = op.SwitchDefaultOutput; return { text: `聲音改從「${pc.output}」出來` }; }
      if (op === 'ToggleMute') { pc.muted[who] = !pc.muted[who]; pc.volumes[who] ??= 50; return { text: pc.muted[who] ? `${who}靜音了` : `${who}恢復了` }; }
      const now = pc.volumes[who] ?? 50;
      pc.volumes[who] = Math.max(0, Math.min(100, op.SetPercent ?? now + op.StepPercent));
      return { text: `${who}音量 ${pc.volumes[who]}%` };
    }
    case 'switch_profile': {
      const page = config.profiles.find(p => p.id === action.profile_id);
      return page ? { text: `整組按鍵換到「${pageName(page)}」`, page: page.id } : { text: '找不到要換過去的那一組', stop: true };
    }
    case 'key_page': {
      const pages = pagesOf(config, pc.page), now = pages.findIndex(p => p.id === pc.page), next = action.go === 'first' ? 0 : (now + (action.go === 'next' ? 1 : pages.length - 1)) % pages.length;
      return pages.length > 1 ? { text: `第 ${next + 1} 頁，共 ${pages.length} 頁`, page: pages[next].id } : { text: '這一組只有一頁' };
    }
    case 'external_plugin': {
      const { action: name, payload = {} } = action, app = SERVICES[action.plugin_id];
      if (name === 'start_stream' || name === 'stop_stream' || name === 'toggle_stream') { pc.live = name === 'toggle_stream' ? !pc.live : name === 'start_stream'; return { text: pc.live ? '開始直播' : '停止直播' }; }
      if (name === 'start_record' || name === 'stop_record' || name === 'toggle_record') { pc.record = name === 'toggle_record' ? !pc.record : name === 'start_record'; return { text: pc.record ? '開始錄影' : '停止錄影' }; }
      if (payload.scene) { pc.scene = payload.scene; return { text: `${app} 換到場景「${pc.scene}」` }; }
      return say(`會${app ? `請 ${describe(action, config).replace('：', ' ')}` : '執行外掛動作'}`);
    }
    case 'set_brightness': case 'step_brightness': {
      pc.volumes['螢幕亮度'] = Math.max(5, Math.min(100, action.level ?? (pc.volumes['螢幕亮度'] ?? 50) + action.step));
      return { text: `螢幕亮度 ${pc.volumes['螢幕亮度']}%` };
    }
    default: return say(`會${describe(action, config)}`);
  }
}

/* ---------- ready-made sets, made only of actions the engine can run ---------- */
const K = (id, label) => ({ label: label || ACTIONS[id].short, action: ACTIONS[id].make() });
const web = (label, url, icon) => ({ label, action: { type: 'open_url', url }, ...icon ? { style: { icon } } : {} });
const H = (label, icon, ...keys) => ({ label, action: hotkey(...keys), style: { icon } });
export const SETS = [
  { name: '日常', hint: '音樂、音量、截圖和常用網站', keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), K('copy'), K('paste'), K('undo'), web('YouTube', 'https://www.youtube.com'), web('Gmail', 'https://mail.google.com'), K('prev'), K('play'), K('next')] },
  { name: '直播', hint: '用 OBS 開播、錄影、存重播', keys: [K('obs-start_stream'), K('obs-stop_stream'), K('obs-start_record'), K('obs-stop_record'), K('obs-save_replay_buffer'), K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), K('prev'), K('play'), K('next')] },
  { name: '開會', hint: '麥克風、音量、行事曆和信箱', keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), web('行事曆', 'https://calendar.google.com'), web('信箱', 'https://mail.google.com'), K('copy'), K('paste'), { label: '換視窗', action: hotkey('Alt', 'Tab') }] },
  { name: '剪輯影片', hint: 'Premiere 和達文西共用的快速鍵：播放、入出點、標記', keys: [H('倒著播', 'rewind', 'J'), H('停', 'pause', 'K'), H('快轉', 'fast-forward', 'L'), H('入點', 'log-in', 'I'), H('出點', 'log-out', 'O'), H('上一格', 'skip-back', 'Left'), H('播放', 'play', 'Space'), H('下一格', 'step-forward', 'Right'), H('標記', 'flag', 'M'), H('刪除', 'trash-2', 'Delete'), H('復原', 'undo-2', 'Ctrl', 'Z'), H('重做', 'redo-2', 'Ctrl', 'Shift', 'Z'), K('copy'), K('paste'), H('存檔', 'save', 'Ctrl', 'S')] },
  { name: '寫程式', hint: 'VS Code 快速鍵，最後兩顆顯示 Claude 和 Codex 在做什麼', faces: [{ slot: 13, face: 'claude' }, { slot: 14, face: 'codex' }], keys: [H('找檔案', 'file-search', 'Ctrl', 'P'), H('全部指令', 'command', 'Ctrl', 'Shift', 'P'), H('全部搜尋', 'search', 'Ctrl', 'Shift', 'F'), H('終端機', 'square-terminal', 'Ctrl', '`'), H('存檔', 'save', 'Ctrl', 'S'), H('執行', 'bug', 'F5'), H('停止', 'square', 'Shift', 'F5'), H('下一步', 'step-forward', 'F10'), H('註解', 'hash', 'Ctrl', '/'), H('排整齊', 'align-left', 'Shift', 'Alt', 'F'), K('undo'), K('copy'), K('paste')] },
  { name: '簡報', hint: 'PowerPoint 快速鍵：換頁、黑畫面、雷射筆和碼表', keys: [H('上一張', 'arrow-left', 'PageUp'), H('下一張', 'arrow-right', 'PageDown'), H('從頭播', 'presentation', 'F5'), H('從這張播', 'circle-play', 'Shift', 'F5'), H('結束', 'x', 'Esc'), H('黑畫面', 'moon', 'B'), H('白畫面', 'sun', 'W'), H('雷射筆', 'pointer', 'Ctrl', 'L'), H('畫筆', 'pen-line', 'Ctrl', 'P'), H('清掉筆跡', 'eraser', 'E'), K('stopwatch'), K('mic'), K('mute'), K('quieter'), K('louder')] },
  { name: '看影片', hint: '播放、快轉、全螢幕、字幕和常用影音網站', keys: [H('倒退', 'rewind', 'Left'), K('play'), H('快轉', 'fast-forward', 'Right'), H('全螢幕', 'maximize', 'F'), H('離開全螢幕', 'minimize', 'Esc'), K('prev'), K('next'), H('字幕', 'captions', 'C'), K('dimmer'), K('brighter'), K('mute'), K('quieter'), K('louder'), web('YouTube', 'https://www.youtube.com', 'tv'), web('Netflix', 'https://www.netflix.com', 'film')] }
];
/** What a key that shows this value does when it is pressed, unless the user has chosen something: it opens where there is more about it. `orca`: what starts Orca, if it is installed. */
export function faceAction(face, orca) {
  if (/^(cpu|gpu)_|^(memory|download|upload)$/.test(face)) return { label: '工作管理員', action: hotkey('Ctrl', 'Shift', 'Esc') };
  if (/^(claude|codex|antigravity)/.test(face)) return orca ? { label: '打開 Orca', action: { type: 'launch_app', program: orca, args: [] } } : null;
  return { disk_free: { label: '檔案總管', action: hotkey('Win', 'E') }, volume: K('mute'), date: web('行事曆', 'https://calendar.google.com'), weather: web('氣象署', 'https://www.cwa.gov.tw/') }[face] || null;
}
/* ---------- quick panels: all 15 keys at once, some of which show a value ---------- */
const say = (label, text) => ({ label, action: { type: 'type_text', text } }), ORCA = 'orca';
const SOUND = [K('mute'), K('quieter'), K('louder')];
/** A cell is a value, a key, or the program Orca. */
export const PANELS = [
  { name: '開發', hint: 'AI 額度、AI 狀態、電腦使用率，和 VS Code 常用鍵', cells: ['claude_session', 'claude_week', 'codex_session', 'codex_week', 'clock', 'claude', 'codex', 'cpu_load', 'gpu_load', 'memory', H('終端機', 'square-terminal', 'Ctrl', '`'), H('全部搜尋', 'search', 'Ctrl', 'Shift', 'F'), H('執行', 'bug', 'F5'), H('存檔', 'save', 'Ctrl', 'S'), K('undo')] },
  { name: 'AI 工作台', hint: '三家 AI 的額度和狀態、打開 Orca、常用提示詞', cells: ['claude_session', 'claude_week', 'codex_session', 'codex_week', 'antigravity_usage', 'claude', 'codex', ORCA, K('mic'), K('shot'), say('先講計畫', '請先說明你打算怎麼做，等我同意再動手。'), say('檢查一遍', '請把剛才的修改從頭檢查一遍，列出問題和風險。'), say('講重點', '請用白話、簡短的繁體中文告訴我目前進度和下一步。'), K('copy'), K('paste')] },
  { name: '電腦監控', hint: '溫度、使用率、網速、硬碟和天氣', cells: ['cpu_temperature', 'cpu_load', 'gpu_temperature', 'gpu_load', 'memory', 'download', 'upload', 'disk_free', 'clock', 'weather', H('工作管理員', 'monitor', 'Ctrl', 'Shift', 'Esc'), K('shot'), ...SOUND] },
  { name: '上班', hint: '日期、天氣、行事曆、信箱、番茄鐘和開會用的鍵', cells: ['date', 'clock', 'weather', web('行事曆', 'https://calendar.google.com', 'calendar'), web('信箱', 'https://mail.google.com', 'mail'), K('copy'), K('paste'), K('shot'), H('換視窗', 'app-window', 'Alt', 'Tab'), H('顯示桌面', 'monitor', 'Win', 'D'), K('timer', '番茄鐘'), K('mic'), ...SOUND] },
  { name: '遊戲', hint: '溫度、使用率、聲音、截圖、音樂和碼表', cells: ['cpu_temperature', 'gpu_temperature', 'cpu_load', 'gpu_load', 'clock', K('mic'), ...SOUND, K('swap-output'), K('shot'), K('prev'), K('play'), K('next'), K('stopwatch')] },
  { name: '資訊看板', hint: '15 顆全部拿來看：時間、天氣、電腦和 AI 額度', cells: ['clock', 'date', 'weather', 'volume', 'disk_free', 'cpu_temperature', 'cpu_load', 'gpu_temperature', 'gpu_load', 'memory', 'claude_session', 'claude_week', 'codex_session', 'codex_week', 'antigravity_usage'] }
];
/** The keys and the values of a quick panel, as a page has them. */
export function panelKeys({ cells }, orca) {
  const key = cell => cell === ORCA ? { label: '打開 Orca', style: { icon: 'bot' }, action: { type: 'launch_app', program: orca || '', args: [] } } : typeof cell === 'string' ? faceAction(cell, orca) : cell;
  return { bindings: cells.flatMap((cell, control_index) => { const own = key(cell); return own ? [{ model: 'M4315', control_index, ...structuredClone(own), awaiting_import_consent: false }] : []; }), key_faces: cells.flatMap((cell, slot) => typeof cell === 'string' && cell !== ORCA ? [{ slot, face: cell }] : []) };
}
export const faceName = face => FACES.find(([kind]) => kind === face)?.[1] || '';
export const MOST_PANELS = 30;
export const setBindings = set => set.keys.map((key, control_index) => ({ model: 'M4315', control_index, ...structuredClone(key), awaiting_import_consent: false }));
