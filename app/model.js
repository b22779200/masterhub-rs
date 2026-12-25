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
export const parseCid = id => { const [model, index] = id.split(':'); return { model, index: Number(index) }; };
// Which knob on the picture answers to index 0, 1 and 2 of the three knobs, seen on the upright module.
// This is the only place that says so: the picture, the click areas and the names all follow it.
// Corrected after two tries on hardware (2026-12-25) that agree: from left to right the knobs reported 2, 1, 0,
// and two knobs set to louder and quieter were the other way round than drawn. Not confirmed since the correction.
export const KNOB_PLACES = ['lower-right', 'top', 'lower-left'];
// What nobody has tried on real modules yet (as of 2026-12-25). Shown wherever the module is set up.
export const UNTRIED = {
  M131E: '螢幕旋鈕的旋轉、按壓、顏色圖和亮度，在真的裝置上已通過；圖片方向還沒確認。',
  M003K: '三顆旋鈕的位置已依實機結果更正，請再試一次確認。'
};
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
  ['streamlabs-toggle_source_mute', '某個聲音來源靜音', '來源靜音', 'mic-off', 'green', 'Streamlabs', () => service('streamlabs', 'toggle_source_mute', { source: '' }), true]
];
export const ACTIONS = Object.fromEntries(list.map(([id, name, short, icon, color, group, make, ask]) => [id, { id, name, short, icon: icon === 'music-stop' ? 'pause' : icon, color, group, make, ask: !!ask, app: SERVICES[id.split('-')[0]] }]));
export const OTHER = { launch_app: { id: 'launch_app', name: '打開程式', icon: 'app-window', color: 'blue' }, set_brightness: { id: 'set_brightness', name: '調整亮度', icon: 'sun', color: 'amber' } };
export const UNKNOWN = { id: 'other', name: '其他動作', icon: 'zap', color: 'white' };

/** The block that an action of a saved profile belongs to. */
export function blockOf(action) {
  if (!action) return null;
  if (action.steps) return ACTIONS.sequence;
  if (action.type === 'external_plugin') return ACTIONS[`${action.plugin_id}-${action.action}`] || UNKNOWN;
  if (action.type === 'media') return ACTIONS[{ PlayPause: 'play', NextTrack: 'next', PrevTrack: 'prev', Stop: 'stop', VolumeMute: 'mute' }[action.command]] || UNKNOWN;
  if (action.type === 'audio' && action.op.SwitchDefaultOutput !== undefined) return ACTIONS.output;
  if (action.type === 'audio' || action.type === 'hotkey') {
    const same = JSON.stringify(action.type === 'audio' ? [action.target, action.op] : action.keys);
    const simple = (action.type === 'audio' ? ['mic', 'louder', 'quieter'] : ['copy', 'paste', 'undo', 'shot']).map(id => ACTIONS[id]);
    return simple.find(({ make }) => { const a = make(); return JSON.stringify(a.type === 'audio' ? [a.target, a.op] : a.keys) === same; }) || ACTIONS[action.type === 'audio' ? 'volume' : 'keyboard'];
  }
  return { open_url: ACTIONS.web, switch_profile: ACTIONS.page }[action.type] || OTHER[action.type] || UNKNOWN;
}
/** Everything that the usual picture of a key depends on. The engine works out the same (`look_of` in pictures.rs). */
export const lookOf = binding => `1|${blockOf(binding.action).id}|${[...binding.label].slice(0, 16).join('')}`;
export const pageName = page => !page ? '不存在的一組' : page.name === 'Default' ? '我的日常' : page.name;
const host = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; } };
function targetName(target) {
  if (target.NamedApp !== undefined) return target.NamedApp;
  if (target.NamedEndpoint !== undefined) return target.NamedEndpoint;
  return { DefaultOutput: '電腦', DefaultInput: '麥克風', ForegroundApp: '目前視窗的程式' }[target] || '聲音';
}
export const waitText = ms => ms < 1000 ? `等 ${ms} 毫秒` : `等 ${ms / 1000} 秒`;
/** One action in plain words. */
export function describe(action, config) {
  const block = blockOf(action);
  if (action.steps) return `連續做 ${action.steps.filter(step => step.action).length} 件事`;
  switch (action.type) {
    case 'hotkey': return block.id === 'keyboard' ? `按 ${action.keys.join(' + ')}` : block.name;
    case 'audio': {
      const who = targetName(action.target), { op } = action;
      if (op === 'ToggleMute') return `${who}靜音或恢復`;
      if (op.SwitchDefaultOutput !== undefined) return `聲音改從「${op.SwitchDefaultOutput}」出來`;
      return op.SetPercent !== undefined ? `${who}音量調到 ${op.SetPercent}%` : `${who}音量${op.StepPercent < 0 ? '調小' : '調大'} ${Math.abs(op.StepPercent)}%`;
    }
    case 'open_url': return `打開 ${host(action.url)}`;
    case 'switch_profile': return `換到「${pageName(config.profiles.find(p => p.id === action.profile_id))}」`;
    case 'launch_app': return `打開程式 ${action.program}`;
    case 'set_brightness': return `亮度設成 ${action.level}%（引擎還不會真的調整）`;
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
  if (action.type === 'hotkey' && block.id === 'keyboard') return cut(action.keys.join('+'));
  const field = NAME_FIELDS[block.id]?.[0];
  return field && action.payload[field] ? cut(action.payload[field]) : block.short || block.name;
}

const KEY_NAMES = /^(L|R)?(CTRL|SHIFT|ALT|WIN)$|^(CONTROL|SUPER|META|ENTER|RETURN|ESC|ESCAPE|SPACE|TAB|BACKSPACE|DELETE|DEL|INSERT|INS|HOME|END|PAGEUP|PGUP|PAGEDOWN|PGDN|LEFT|UP|RIGHT|DOWN|PRINTSCREEN|PRTSC|MEDIA_(PLAY_PAUSE|NEXT|PREV|STOP)|VOLUME_(MUTE|DOWN|UP)|[A-Z0-9]|F([1-9]|1[0-9]|2[0-4]))$/i;
/** Why an action cannot be saved yet, or an empty string. */
export function problem(action, config) {
  if (action.type === 'open_url') {
    try { const { protocol, hostname } = new URL(action.url); if (/^https?:$/.test(protocol) && (hostname.includes('.') || hostname === 'localhost')) return ''; } catch { /* below */ }
    return '這不像網址。網址通常長得像 www.youtube.com';
  }
  if (action.type === 'hotkey') {
    if (!action.keys.length) return '還沒指定按鍵。可以按「直接按鍵盤」。';
    const bad = action.keys.find(key => !KEY_NAMES.test(key));
    return bad ? `不認得「${bad}」這個鍵。可以用英文字母、數字、F1 到 F24、Ctrl、Alt、Shift、Win 和方向鍵。` : '';
  }
  if (action.type === 'switch_profile') return config.profiles.some(p => p.id === action.profile_id) ? '' : '請選一組要換過去的按鍵。';
  if (action.type === 'audio') {
    if (action.op.SwitchDefaultOutput === '') return '請選一個耳機或喇叭。';
    if (action.target.NamedApp !== undefined && (!action.target.NamedApp || /[\\/:*?"<>|]/.test(action.target.NamedApp))) return '請只填程式的檔名，例如 Spotify.exe，不要填完整路徑。';
  }
  const name = NAME_FIELDS[blockOf(action)?.id];
  return name && !String(action.payload[name[0]] || '').trim() ? `請填寫${name[1]}。` : '';
}

/* ---------- trying: a computer that exists only in this page ---------- */
export const newComputer = () => ({ volumes: { 電腦: 50, 麥克風: 50 }, muted: {}, playing: false, output: '', live: false, record: false, scene: '', note: '' });
/** Changes `pc` as the saved action would change the computer. Returns what to tell, and the page to go to. */
export function simulate(action, pc, config) {
  const say = text => { pc.note = text; return { text }; };
  switch (action.type) {
    case 'media':
      if (action.command === 'VolumeMute') { pc.muted['電腦'] = !pc.muted['電腦']; return { text: pc.muted['電腦'] ? '電腦靜音了' : '聲音回來了' }; }
      if (action.command === 'PlayPause') { pc.playing = !pc.playing; return { text: pc.playing ? '開始播放' : '音樂暫停' }; }
      if (action.command === 'Stop') { pc.playing = false; return { text: '停止播放' }; }
      return say(action.command === 'NextTrack' ? '會跳到下一首' : '會回到上一首');
    case 'audio': {
      const who = targetName(action.target), { op } = action;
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
    case 'external_plugin': {
      const { action: name, payload = {} } = action, app = SERVICES[action.plugin_id];
      if (name === 'start_stream' || name === 'stop_stream' || name === 'toggle_stream') { pc.live = name === 'toggle_stream' ? !pc.live : name === 'start_stream'; return { text: pc.live ? '開始直播' : '停止直播' }; }
      if (name === 'start_record' || name === 'stop_record' || name === 'toggle_record') { pc.record = name === 'toggle_record' ? !pc.record : name === 'start_record'; return { text: pc.record ? '開始錄影' : '停止錄影' }; }
      if (payload.scene) { pc.scene = payload.scene; return { text: `${app} 換到場景「${pc.scene}」` }; }
      return say(`會${app ? `請 ${describe(action, config).replace('：', ' ')}` : '執行外掛動作'}`);
    }
    case 'set_brightness': return say('亮度動作還不能用，不會有變化');
    default: return say(`會${describe(action, config)}`);
  }
}

/* ---------- ready-made sets, made only of actions the engine can run ---------- */
const K = (id, label) => ({ label: label || ACTIONS[id].short, action: ACTIONS[id].make() });
const web = (label, url) => ({ label, action: { type: 'open_url', url } });
export const SETS = [
  { name: '日常', hint: '音樂、音量、截圖和常用網站', keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), K('copy'), K('paste'), K('undo'), web('YouTube', 'https://www.youtube.com'), web('Gmail', 'https://mail.google.com'), K('prev'), K('play'), K('next')] },
  { name: '直播', hint: '用 OBS 開播、錄影、存重播', keys: [K('obs-start_stream'), K('obs-stop_stream'), K('obs-start_record'), K('obs-stop_record'), K('obs-save_replay_buffer'), K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), K('prev'), K('play'), K('next')] },
  { name: '開會', hint: '麥克風、音量、行事曆和信箱', keys: [K('mic'), K('mute'), K('quieter'), K('louder'), K('shot'), web('行事曆', 'https://calendar.google.com'), web('信箱', 'https://mail.google.com'), K('copy'), K('paste'), { label: '換視窗', action: hotkey('Alt', 'Tab') }] }
];
export const setBindings = set => set.keys.map((key, control_index) => ({ model: 'M4315', control_index, ...structuredClone(key), awaiting_import_consent: false }));
