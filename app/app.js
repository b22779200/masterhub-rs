// Transport boundary: a Tauri shell can replace this adapter without changing the UI.
const API_BASE = location.protocol === 'file:' ? 'http://127.0.0.1:17890' : '';
// A string is sent as it is: it holds JSON that the service has to see unchanged.
const api = async (path, method = 'GET', body) => {
  const response = await fetch(`${API_BASE}/api/${path}`, { method, headers: body === undefined ? {} : { 'Content-Type': 'application/json' }, body: body === undefined || typeof body === 'string' ? body : JSON.stringify(body) });
  const result = await response.json();
  if (!response.ok) throw Object.assign(new Error(response.status === 409 ? '設定已更新，請按「重新連線」再試一次。' : response.status === 422 ? '此動作尚待允許，請先確認匯入的設定。' : '無法完成操作，請確認背景服務仍在執行。'), { detail: result.error });
  return result;
};
const $ = id => document.getElementById(id);
const paths = {
  play: '<path d="m7 4 12 8-12 8Z"/><path d="M3 5v14"/>', next: '<path d="m5 4 12 8-12 8ZM20 4v16"/>', mute: '<path d="M10 4 5 8H2v8h3l5 4ZM16 8l6 8m0-8-6 8"/>', volume: '<path d="M10 4 5 8H2v8h3l5 4ZM15 8a6 6 0 0 1 0 8m4-12a11 11 0 0 1 0 16"/>', keyboard: '<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M5 9h2m3 0h2m3 0h2m2 0h1M5 13h2m3 0h2m3 0h4M7 16h10"/>', web: '<circle cx="12" cy="12" r="10"/><ellipse cx="12" cy="12" rx="4" ry="10"/><path d="M2 12h20"/>', page: '<rect x="3" y="3" width="14" height="14" rx="2"/><path d="M7 21h12a2 2 0 0 0 2-2V7M7 8h6m-6 4h4"/>', empty: '<path d="M12 5v14M5 12h14"/>'
};
const icon = name => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name] || paths.empty}</svg>`;
paths.obs = '<rect x="2" y="5" width="14" height="14" rx="3"/><path d="m16 10 6-4v12l-6-4M6 10h6m-6 4h4"/>';
paths.output = '<path d="M4 14v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="14" width="4" height="6" rx="1.5"/><rect x="17" y="14" width="4" height="6" rx="1.5"/>';
paths.discord = '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3m-4 0h8"/>';
paths.streamlabs = '<circle cx="12" cy="12" r="2.5"/><path d="M8 8a5.7 5.7 0 0 0 0 8m8-8a5.7 5.7 0 0 1 0 8M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14"/>';
// Keys that act in another app: the id of the app, its heading, and [action, label, payload].
const services = [
  ['obs', 'OBS 直播控制', [
    ['set_program_scene', '切換場景', { scene: '我的場景' }],
    ['start_stream', '開始直播', {}], ['stop_stream', '停止直播', {}],
    ['start_record', '開始錄影', {}], ['stop_record', '停止錄影', {}],
    ['save_replay_buffer', '儲存重播', {}], ['toggle_input_mute', '來源靜音／取消', { input: '麥克風' }]
  ]],
  ['discord', 'Discord 語音控制', [
    ['toggle_mute', '麥克風靜音／取消', {}], ['toggle_deafen', '拒聽／取消', {}],
    ['toggle_voice_mode', '切換語音模式', {}]
  ]],
  ['streamlabs', 'Streamlabs 控制', [
    ['switch_scene', '切換場景', { scene: '我的場景' }],
    ['toggle_stream', '開始／停止直播', {}], ['toggle_record', '開始／停止錄影', {}],
    ['toggle_source_mute', '來源靜音／取消', { source: '麥克風' }]
  ]]
].map(([app, heading, list]) => ({ app, heading, actions: list.map(([name, label, payload]) => ({ id: `${app}-${name}`, label, action: () => ({ type: 'external_plugin', plugin_id: app, action: name, payload: { ...payload } }) })) }));
// Names that have to match the other app: [field, label].
const nameFields = {
  'obs-set_program_scene': ['scene', 'OBS 裡的場景名稱'], 'obs-toggle_input_mute': ['input', 'OBS 裡的聲音來源名稱'],
  'streamlabs-switch_scene': ['scene', 'Streamlabs 裡的場景名稱'], 'streamlabs-toggle_source_mute': ['source', 'Streamlabs 裡的聲音來源名稱']
};
const iconName = id => services.find(service => id.startsWith(`${service.app}-`))?.app || id;
const actions = [
  { id: 'play', label: '播放／暫停', action: () => ({ type: 'media', command: 'PlayPause' }) },
  { id: 'next', label: '下一首', action: () => ({ type: 'media', command: 'NextTrack' }) },
  { id: 'keyboard', label: '快捷鍵', action: () => ({ type: 'hotkey', keys: ['Ctrl', 'Shift', 'M'] }) },
  { id: 'web', label: '開啟網頁', action: () => ({ type: 'open_url', url: 'https://example.com' }) },
  { id: 'page', label: '切換設定頁', action: () => ({ type: 'switch_profile', profile_id: config.active_profile_id }) },
  { id: 'mute', label: '靜音', heading: '音量與音訊', action: () => ({ type: 'media', command: 'VolumeMute' }) },
  { id: 'volume', label: '調整音量', action: () => ({ type: 'audio', target: 'DefaultOutput', op: { StepPercent: 5 } }) },
  { id: 'output', label: '一鍵切換預設輸出（耳機／喇叭）', action: () => {
    const device = audioDevices.outputs.find(item => !item.ambiguous);
    if (!device) { status('找不到可以切換的喇叭或耳機。請接上裝置，再按「重新連線」。', true); return null; }
    return { type: 'audio', target: 'DefaultOutput', op: { SwitchDefaultOutput: device.name } };
  } }
];
const modules = [
  ['M4315', '15 鍵面板', 15, 'keypad', '按鍵'], ['M003K', '3 旋鈕', 3, 'knobs', '旋鈕'],
  ['M032LE', '雙滾輪', 2, 'rollers', '滾輪'], ['M131E', '螢幕旋鈕', 1, 'screen', '旋鈕'],
  ['M005S', '5 推桿', 5, 'faders', '推桿'], ['M0064', '連接底座', 0, 'base', '']
];
actions.push(...services.flatMap(service => service.actions));
let config, selected = { model: 'M4315', index: 0 }, connected = false, busy = false, native = false;
let trayPaused = false;
let audioDevices = { outputs: [], inputs: [], all: [], failed: false };
const secrets = [['obs', 'password'], ['discord', 'token'], ['streamlabs', 'token']];
// Session-only previews: bounded to 32 keys, never written into shared profiles.
const iconPreviews = new Map();
// Shown only when there is more than one screen of a model to choose from.
let screens = [], chosenScreen = '';
const previewId = () => JSON.stringify([config?.active_profile_id, selected.model, selected.index]);
const profile = () => config.profiles.find(p => p.id === config.active_profile_id);
const binding = () => profile()?.bindings.find(b => b.model === selected.model && b.control_index === selected.index);
function actionId(b) {
  if (!b || !b.action.type) return '';
  if (b.action.type === 'external_plugin' && services.some(service => service.app === b.action.plugin_id)) return `${b.action.plugin_id}-${b.action.action}`;
  if (b.action.type === 'media') return ({ PlayPause: 'play', NextTrack: 'next', VolumeMute: 'mute' })[b.action.command] || '';
  if (b.action.type === 'audio' && b.action.op.SwitchDefaultOutput !== undefined) return 'output';
  return ({ audio: 'volume', hotkey: 'keyboard', open_url: 'web', switch_profile: 'page' })[b.action.type] || '';
}
// In a plain list the heading is missing, and two apps have a scene.
const stepLabel = item => { const app = { obs: 'OBS', discord: 'Discord', streamlabs: 'Streamlabs' }[iconName(item.id)]; return app ? `${app}：${item.label}` : item.label; };
function status(text, error = false) { $('save-status').textContent = text; $('save-status').classList.toggle('error', error); }
function renderProfiles() {
  $('profiles').replaceChildren();
  for (const p of config.profiles) { const option = document.createElement('option'); option.value = p.id; option.textContent = p.name === 'Default' ? '我的日常' : p.name; $('profiles').append(option); }
  const add = document.createElement('option'); add.value = ''; add.textContent = '＋ 新增設定頁'; $('profiles').append(add);
  $('profiles').value = config.active_profile_id;
  $('match-process').value = profile().match_process || '';
}
function lock(value) {
  busy = value;
  document.querySelectorAll('aside button, aside input, aside select, #profiles, .profile-rules button, .profile-rules input, .settings-tools button, .settings-tools input, .settings-tools textarea').forEach(el => { el.disabled = value || !connected || el.dataset.boundary === 'true'; });
  $('test').disabled = value || !connected || native;
  $('preview').disabled = value || !connected;
  $('tray-toggle').disabled = value || !connected;
  for (const [app, secret] of secrets) $(`${app}-${secret}`).disabled = value || !connected || $(`${app}-clear`).checked;
  $('test-foreground').disabled = $('leave-foreground').disabled = value || !connected || native;
}
function draw() {
  const canvas = $('modules'); canvas.replaceChildren();
  for (const [model, name, count, cls, controlName] of modules) {
    const section = document.createElement('div'); section.className = `module ${cls}`;
    const head = document.createElement('div'); head.className = 'module-head';
    const title = document.createElement('span'); title.textContent = name;
    const code = document.createElement('strong'); code.textContent = model;
    head.append(title, code); section.append(head);
    const controls = document.createElement('div'); controls.className = 'controls';
    for (let index = 0; index < count; index++) {
      const button = document.createElement('button'); button.className = 'control';
      button.dataset.model = model; button.dataset.index = index;
      const current = config && profile().bindings.find(b => b.model === model && b.control_index === index);
      button.setAttribute('aria-label', `${name} ${controlName} ${index + 1}${current ? `，${current.label}` : '，尚未設定'}`);
      const isSelected = selected.model === model && selected.index === index;
      button.classList.toggle('selected', isSelected); button.setAttribute('aria-pressed', String(isSelected));
      if (cls === 'keypad' || cls === 'screen') {
        const picture = iconPreviews.get(JSON.stringify([config?.active_profile_id, model, index]));
        if (picture) {
          const image = document.createElement('canvas'); image.width = picture.width; image.height = picture.height;
          image.setAttribute('role', 'img'); image.setAttribute('aria-label', `按鍵圖示，${picture.frame_count} 幀，顯示第一幀`);
          const bytes = Uint8ClampedArray.from(atob(picture.rgba_base64), c => c.charCodeAt(0));
          image.getContext('2d').putImageData(new ImageData(bytes, picture.width, picture.height), 0, 0); button.append(image);
        } else button.innerHTML = icon(iconName(actionId(current)));
        const text = document.createElement('small'); text.textContent = current?.label || '新增動作'; button.append(text);
      }
      const number = document.createElement('span'); number.className = 'number'; number.textContent = index + 1; button.append(number);
      button.onclick = () => {
        if (busy) return;
        selected = { model, index }; draw(); renderActions();
        $('selection').textContent = `${name} · ${controlName} ${index + 1}`;
      };
      controls.append(button);
    }
    if (!count) controls.innerHTML = '<span class="base-lights" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i></span>';
    section.append(controls); canvas.append(section);
  }
}
function renderActions() {
  $('actions').replaceChildren(); $('details').replaceChildren();
  const current = config && binding(), id = actionId(current);
  const mode = document.createElement('label'); mode.textContent = '按一下要做幾件事？';
  const select = document.createElement('select');
  for (const [value, text] of [['single', '單一動作'], ['sequence', '多動作（一鍵連發）']]) {
    const option = document.createElement('option'); option.value = value; option.textContent = text; select.append(option);
  }
  const sequence = current && Array.isArray(current.action.steps);
  select.value = sequence ? 'sequence' : 'single'; select.disabled = !connected || busy;
  select.onchange = () => saveBinding(current?.label || '一鍵連發', select.value === 'sequence'
    ? { name: '一鍵連發', steps: current ? [{ action: current.action }] : [], awaiting_import_consent: false }
    : current.action.steps.find(s => s.action)?.action || actions[0].action());
  mode.append(select); $('details').append(mode);
  if (current?.awaiting_import_consent || current?.action.awaiting_import_consent) {
    const consent = document.createElement('button'); consent.textContent = '我已檢查內容，允許執行';
    consent.onclick = () => { const next = structuredClone(current.action); if (next.steps) next.awaiting_import_consent = false; saveBinding(current.label, next); };
    $('details').append(consent);
  }
  for (const item of actions) {
    const service = services.find(service => service.actions[0] === item);
    if (service || item.heading) { const heading = document.createElement('h3'); heading.className = 'service-heading'; heading.textContent = item.heading || service.heading; $('actions').append(heading); }
    const button = document.createElement('button'); button.className = 'action'; button.innerHTML = icon(iconName(item.id));
    const label = document.createElement('span'); label.textContent = item.label; button.append(label);
    button.classList.toggle('chosen', id === item.id); button.setAttribute('aria-pressed', String(id === item.id));
    button.disabled = !connected || busy; button.onclick = () => { const action = item.action(); if (!action) return; if (item.id === 'volume' && selected.model === 'M005S') action.op = { SetPercent: 50 }; if (sequence) { const next = structuredClone(current.action); next.steps.push({ action }); saveBinding(current.label, next); } else saveBinding(item.label, action); }; $('actions').append(button);
  }
  if (sequence) {
    const hint = document.createElement('p'); hint.textContent = '點上方按鈕加入動作，再加入等待。由上往下執行，每次修改都會儲存。'; $('details').append(hint);
    recorderPanel(current);
    current.action.steps.forEach((step, index) => {
      const row = document.createElement('fieldset'), legend = document.createElement('legend'); legend.textContent = `第 ${index + 1} 步`; row.append(legend);
      const update = replacement => { const next = structuredClone(current.action); next.steps[index] = replacement; saveBinding(current.label, next); };
      if ('delay_ms' in step) {
        const label = document.createElement('label'); label.textContent = '等待多久（毫秒）';
        const input = document.createElement('input'); input.type = 'number'; input.min = 0; input.max = 60000; input.value = step.delay_ms;
        input.onchange = () => { const ms = Number(input.value); if (!Number.isInteger(ms) || ms < 0 || ms > 60000) return status('等待時間請填 0 到 60000 毫秒。', true); update({ delay_ms: ms }); }; label.append(input); row.append(label);
      } else {
        const label = document.createElement('label'); label.textContent = '要做的事'; const choice = document.createElement('select');
        const id = actionId({ action: step.action }), existing = actions.some(item => item.id === id) ? id : '';
        if (!existing) { const option = document.createElement('option'); option.value = ''; option.textContent = '保留目前動作'; choice.append(option); }
        for (const item of actions) { const option = document.createElement('option'); option.value = item.id; option.textContent = stepLabel(item); choice.append(option); }
        choice.value = existing; choice.onchange = () => { const action = actions.find(a => a.id === choice.value)?.action(); if (action) update({ action }); else choice.value = existing; }; label.append(choice); row.append(label);
        actionFields(step.action, action => update({ action }), row);
      }
      for (const [text, offset] of [['上移', -1], ['下移', 1], ['移除', 0]]) {
        const button = document.createElement('button'); button.textContent = text; button.disabled = offset !== 0 && (index + offset < 0 || index + offset >= current.action.steps.length);
        button.dataset.boundary = String(button.disabled);
        button.onclick = () => { const next = structuredClone(current.action); if (!offset) next.steps.splice(index, 1); else [next.steps[index], next.steps[index + offset]] = [next.steps[index + offset], next.steps[index]]; saveBinding(current.label, next); }; row.append(button);
      }
      $('details').append(row);
    });
    const delay = document.createElement('button'); delay.textContent = '＋ 加入等待'; delay.onclick = () => { const next = structuredClone(current.action); next.steps.push({ delay_ms: 500 }); saveBinding(current.label, next); }; $('details').append(delay);
  } else if (current) actionFields(current.action, next => saveBinding(current.label, next), $('details'));
  if (['M4315', 'M131E'].includes(selected.model)) {
    const upload = document.createElement('div'); upload.className = 'icon-upload';
    const file = document.createElement('input'); file.type = 'file'; file.accept = 'image/png,image/gif'; file.hidden = true;
    const choose = document.createElement('button'); choose.textContent = '上傳按鍵圖示（PNG / GIF 預覽）'; choose.disabled = busy || !connected;
    choose.onclick = () => file.click(); file.onchange = () => uploadIcon(file.files[0]);
    const hint = document.createElement('small'), picture = iconPreviews.get(previewId());
    hint.textContent = picture ? `共 ${picture.frame_count} 幀 · 顯示第一幀 · 本次開啟期間保留` : '最多 64 KB、256 × 256；只在這台電腦處理，預覽於本次開啟期間保留。';
    upload.append(choose, file, hint);
    if (picture) {
      const options = screens.filter(screen => screen.model === selected.model);
      if (options.length > 1) {
        const which = make('select');
        which.append(make('option', { value: '', textContent: '請選擇' }), ...options.map((screen, number) => make('option', { value: screen.logical_id, textContent: `第 ${number + 1} 個 ${screen.model}` })));
        which.value = options.some(screen => screen.logical_id === chosenScreen) ? chosenScreen : '';
        which.disabled = busy || !connected; which.onchange = () => { chosenScreen = which.value; };
        upload.append(make('label', { textContent: '要用哪一個螢幕？' }, which));
      }
      upload.append(make('button', { textContent: '套用到硬體螢幕', onclick: applyIcon, disabled: busy || !connected }));
      upload.append(make('small', { textContent: native ? '實機螢幕顯示尚未經過驗證，圖示可能不會出現。重新接上裝置後，請再套用一次。' : '虛擬體驗只模擬傳送，不會寫入任何裝置。' }));
    }
    $('details').append(upload);
  }
}
function actionFields(action, save, container) {
  const id = actionId({ action });
  if (nameFields[id]) {
    const [field, text] = nameFields[id];
    const label = document.createElement('label'); label.textContent = text;
    const input = document.createElement('input'); input.value = action.payload[field] || ''; input.maxLength = 256;
    input.onchange = () => { if (!input.value.trim()) return status(`請填寫${text}。`, true); const next = structuredClone(action); next.payload[field] = input.value.trim(); save(next); };
    label.append(input); container.append(label); return;
  }
  if (id === 'volume' || id === 'output') return audioFields(action, save, container);
  if (!['keyboard', 'web', 'page'].includes(id)) return;
  const label = document.createElement('label'); let input;
  label.textContent = ({ keyboard: '組合鍵（以 + 分隔）', web: '網頁網址', page: '要切換到哪一頁？' })[id];
  if (id === 'page') {
    input = document.createElement('select');
    for (const p of config.profiles) { const option = document.createElement('option'); option.value = p.id; option.textContent = p.name; input.append(option); }
    input.value = action.profile_id;
  } else {
    input = document.createElement('input'); input.type = id === 'web' ? 'url' : 'text';
    input.value = id === 'keyboard' ? action.keys.join(' + ') : action.url;
  }
  input.onchange = () => {
    const next = structuredClone(action);
    if (id === 'keyboard') { next.keys = input.value.split('+').map(k => k.trim()).filter(Boolean); if (!next.keys.length) return status('請輸入至少一個按鍵。', true); }
    if (id === 'web') { try { if (!['http:', 'https:'].includes(new URL(input.value).protocol)) throw new Error(); } catch { return status('請輸入以 https:// 或 http:// 開頭的網址。', true); } next.url = input.value; }
    if (id === 'page') next.profile_id = input.value;
    save(next);
  };
  label.append(input); container.append(label);
}
const make = (tag, properties = {}, ...children) => { const element = Object.assign(document.createElement(tag), properties); element.append(...children); return element; };
// A device is found by its name, so two with the same name cannot be told apart.
function markAmbiguous(devices, all) {
  const same = name => all.filter(other => other.name.trim().toLowerCase() === name.trim().toLowerCase()).length;
  return devices.map(device => ({ name: device.name, ambiguous: same(device.name) > 1 }));
}
async function refreshAudio() {
  try {
    const { outputs, inputs } = await api('audio/endpoints');
    audioDevices = { outputs: markAmbiguous(outputs, outputs), inputs: markAmbiguous(inputs, inputs), all: [...outputs, ...inputs], failed: false };
  } catch { audioDevices = { outputs: [], inputs: [], all: [], failed: true }; }
}
// Devices as choices; a saved one that is not plugged in stays visible.
function deviceOptions(select, groups, saved, value) {
  let found = saved === undefined;
  for (const [title, devices] of groups) {
    if (!devices.length) continue;
    const group = make('optgroup', { label: title });
    for (const { name, ambiguous } of devices) {
      group.append(make('option', { value: value(name), textContent: ambiguous ? `${name}（有同名裝置，請先在 Windows 改名）` : name, disabled: ambiguous }));
      found ||= name === saved;
    }
    select.append(group);
  }
  if (!found) select.append(make('option', { value: value(saved), textContent: `${saved}（目前沒有接上）` }));
}
function audioFields(action, save, container) {
  const field = (text, input) => { container.append(make('label', { textContent: text }, input)); return input; };
  const change = edit => { const next = structuredClone(action); edit(next); save(next); };
  if (action.op.SwitchDefaultOutput !== undefined) {
    const saved = action.op.SwitchDefaultOutput, select = field('按一下，聲音就改從哪裡出來？', make('select'));
    deviceOptions(select, [['這台電腦的喇叭與耳機', audioDevices.outputs]], saved, name => name);
    select.value = saved;
    select.onchange = () => change(next => { next.op = { SwitchDefaultOutput: select.value }; });
    container.append(make('p', { textContent: '選好就會儲存。一顆按鍵固定換到一個裝置；想在耳機與喇叭之間來回，請用兩顆按鍵各選一個。' }));
  } else {
    const { target, op } = action, app = target.NamedApp, endpoint = target.NamedEndpoint;
    const select = field('要調整哪個聲音？', make('select'));
    for (const [value, text] of [['DefaultOutput', '預設輸出（喇叭或耳機）'], ['DefaultInput', '預設麥克風'], ['ForegroundApp', '目前使用中視窗的 App'], ['app', '指定 App 名稱…']]) select.append(make('option', { value, textContent: text }));
    const named = devices => markAmbiguous(devices, audioDevices.all);
    deviceOptions(select, [['這台電腦的喇叭與耳機', named(audioDevices.outputs)], ['這台電腦的麥克風', named(audioDevices.inputs)]], endpoint, name => `device:${name}`);
    const current = app !== undefined ? 'app' : endpoint !== undefined ? `device:${endpoint}` : target;
    const input = make('input', { value: app || '', placeholder: '例如 Spotify.exe', maxLength: 128 });
    const appLabel = make('label', { textContent: 'App 的檔名', hidden: app === undefined }, input);
    container.append(appLabel);
    select.value = current;
    select.onchange = () => {
      appLabel.hidden = select.value !== 'app';
      // Nothing to save until the app has a name.
      if (select.value === 'app') { status('請填寫 App 的檔名，填好就會儲存。'); return input.focus(); }
      change(next => { next.target = select.value.startsWith('device:') ? { NamedEndpoint: select.value.slice(7) } : select.value; });
    };
    input.onchange = () => {
      const name = input.value.trim();
      if (!name || /[\\/:*?"<>|]/.test(name)) return status('請只填 App 的檔名，例如 Spotify.exe，不要填完整路徑。', true);
      change(next => { next.target = { NamedApp: name }; });
    };
    const kind = op === 'ToggleMute' ? 'mute' : op.SetPercent !== undefined ? 'set' : 'step';
    const how = field('怎麼調整？', make('select'));
    for (const [value, text] of [['step', '調大或調小'], ['set', '直接調到固定音量'], ['mute', '靜音／取消靜音']]) how.append(make('option', { value, textContent: text }));
    how.value = kind;
    how.onchange = () => change(next => { next.op = { step: { StepPercent: 5 }, set: { SetPercent: 50 }, mute: 'ToggleMute' }[how.value]; });
    if (kind !== 'mute') {
      const min = kind === 'set' ? 0 : -100;
      const amount = field(kind === 'set' ? '音量（0–100）' : '每次調整多少？（負數是調小，-100–100）', make('input', { type: 'number', min, max: 100, value: op.SetPercent ?? op.StepPercent }));
      amount.onchange = () => {
        const n = Number(amount.value);
        if (!amount.value || !Number.isInteger(n) || n < min || n > 100) return status('請輸入有效的音量數值。', true);
        change(next => { next.op = kind === 'set' ? { SetPercent: n } : { StepPercent: n }; });
      };
    }
  }
  if (audioDevices.failed) container.append(make('p', { textContent: '暫時讀不到這台電腦的音訊裝置，已儲存的設定不受影響。' }));
  container.append(make('button', { textContent: '重新整理裝置清單', onclick: async () => {
    if (busy || !connected) return;
    lock(true); await refreshAudio(); lock(false); renderActions();
    status(audioDevices.failed ? '暫時讀不到音訊裝置，請稍後再試。' : '裝置清單已更新。', audioDevices.failed);
  } }));
}
// The same limits as hub-macros.
const recordLimits = { steps: 256, sequenceSteps: 512, delayMs: 60000, totalDelayMs: 300000 };
const totalDelay = steps => steps.reduce((sum, step) => sum + (step.delay_ms || 0), 0);
// Browser key codes and the names that hub-win32 can press.
const keyNames = { Enter: 'Enter', NumpadEnter: 'Enter', Escape: 'Esc', Space: 'Space', Tab: 'Tab', Backspace: 'Backspace', Delete: 'Delete', Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', ArrowLeft: 'Left', ArrowUp: 'Up', ArrowRight: 'Right', ArrowDown: 'Down' };
const isModifier = ({ key, code }) => /^(Control|Shift|Alt|Meta|OS)(Left|Right)$/.test(code) || ['Control', 'Shift', 'Alt', 'AltGraph', 'Meta'].includes(key);
const heldModifiers = event => [['ctrlKey', 'Ctrl'], ['altKey', 'Alt'], ['shiftKey', 'Shift'], ['metaKey', 'Win']].filter(([flag]) => event[flag]).map(([, name]) => name);
function keyName({ key, code }) {
  // Windows goes by the letter of the layout. An input method hides it, so then by position.
  if (/^[a-z]$/i.test(key)) return key.toUpperCase();
  // Keys that a program sends, MasterHub's own included, can come without a position.
  const id = code || (key === ' ' ? 'Space' : /^[0-9]$/.test(key) ? `Digit${key}` : key);
  return id.match(/^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[0-9]|2[0-4])))$/)?.slice(1).find(Boolean) || keyNames[id];
}
function recorderPanel(current) {
  const steps = current.action.steps, panel = make('section', { className: 'recorder' });
  panel.setAttribute('aria-label', '按鍵錄製');
  const show = make('p', { className: 'recorder-keys' }), note = make('p');
  note.setAttribute('role', 'status');
  const start = make('button', { textContent: '開始錄製' }), stop = make('button', { textContent: '停止錄製並儲存', hidden: true }), cancel = make('button', { textContent: '放棄這次錄製', hidden: true });
  note.textContent = '按「開始錄製」後，直接在鍵盤上照順序按一遍；按了什麼、中間停多久都會記下來。';
  const listeners = new AbortController();
  let recorded = [], last = null, pending = null, keys = 0;
  const finish = (save, reason = '') => {
    listeners.abort(); lock(false);
    if (!save || !keys) { renderActions(); return status(save ? `${reason}沒有錄到按鍵，設定沒有變更。` : '已放棄這次錄製，設定沒有變更。'); }
    const next = structuredClone(current.action); next.steps.push(...recorded);
    return saveBinding(current.label, next).then(() => { if (reason && !$('save-status').classList.contains('error')) status(`${reason}已儲存前面錄到的 ${keys} 個按鍵。`); });
  };
  const add = (names, time) => {
    const wait = last === null ? 0 : Math.min(Math.round(time - last), recordLimits.delayMs), added = wait > 0 ? [{ delay_ms: wait }] : [];
    added.push({ action: { type: 'hotkey', keys: names } });
    if (totalDelay(steps) + totalDelay(recorded) + wait > recordLimits.totalDelayMs) return finish(true, '等待時間合計已滿五分鐘，錄製自動停止。');
    if (steps.length + recorded.length + added.length > recordLimits.sequenceSteps) return finish(true, '步驟已滿，錄製自動停止。');
    recorded.push(...added); last = time; keys++;
    show.textContent = recorded.slice(-9).map(step => step.action ? step.action.keys.join(' + ') : `等 ${step.delay_ms} 毫秒`).join(' → ');
    note.textContent = `已錄到 ${keys} 個按鍵。`;
    if (keys >= recordLimits.steps) finish(true, `已錄滿 ${recordLimits.steps} 個按鍵，錄製自動停止。`);
  };
  // Runs before the page and the browser see the key.
  const take = event => { event.preventDefault(); event.stopImmediatePropagation(); };
  const down = event => {
    take(event);
    if (event.repeat) return;
    if (isModifier(event)) { pending = heldModifiers(event); return; }
    pending = null;
    const name = keyName(event);
    if (!name) { note.textContent = '這個鍵目前不能用在巨集，已略過。可以用英文字母、數字列、F1–F24、方向鍵與常用編輯鍵。'; return; }
    add([...heldModifiers(event), name], event.timeStamp);
  };
  // A modifier that was pressed and released by itself is a key of its own.
  const up = event => { take(event); if (isModifier(event) && pending?.length) { const names = pending; pending = null; add(names, event.timeStamp); } };
  start.onclick = () => {
    if (busy || !connected) return;
    if (steps.length >= recordLimits.sequenceSteps) return status('步驟已滿，請先移除一些再錄製。', true);
    // Keeps every other control and save still until the recording ends.
    lock(true);
    start.hidden = true; stop.hidden = cancel.hidden = false; stop.disabled = cancel.disabled = false; stop.focus();
    panel.classList.add('recording'); note.textContent = '錄製中，請開始按鍵。'; status('正在錄製按鍵…');
    const options = { capture: true, signal: listeners.signal };
    addEventListener('keydown', down, options); addEventListener('keyup', up, options); addEventListener('keypress', take, options);
    addEventListener('blur', () => finish(true, '已離開這個視窗，錄製自動停止。'), { signal: listeners.signal });
    addEventListener('beforeunload', event => event.preventDefault(), { signal: listeners.signal });
  };
  stop.onclick = () => finish(true); cancel.onclick = () => finish(false);
  start.disabled = busy || !connected;
  panel.append(make('h3', { textContent: '按鍵錄製' }), note, show, start, stop, cancel, make('small', { textContent: `${steps.length ? '錄到的步驟會接在現有步驟後面。' : ''}錄製時按鍵不會觸發這個網頁的功能；切換到別的視窗就會自動停止並儲存。Ctrl+W、Ctrl+T、Ctrl+N、Alt+Tab、Windows 鍵等由瀏覽器或 Windows 先收走，請不要在錄製時按，改用「快捷鍵」動作輸入。請不要錄密碼。` }));
  $('details').append(panel);
}
async function saveBinding(label, action) {
  if (busy || !connected) return;
  if (action.steps && (action.steps.length > recordLimits.sequenceSteps || totalDelay(action.steps) > recordLimits.totalDelayMs)) return status('步驟太多或等待超過五分鐘，請減少後再試。', true);
  lock(true); status('正在儲存…');
  const next = structuredClone(config), p = next.profiles.find(p => p.id === next.active_profile_id);
  p.bindings = p.bindings.filter(b => b.model !== selected.model || b.control_index !== selected.index);
  p.bindings.push({ model: selected.model, control_index: selected.index, label, action, awaiting_import_consent: false });
  try { config = await api('config', 'PUT', next); status('已自動儲存 ✓'); }
  catch (error) { status(error.message, true); }
  finally { lock(false); draw(); renderActions(); }
}
async function connect() {
  if (busy) return;
  connected = false; lock(true);
  try {
    const [health, data, devices] = await Promise.all([api('health'), api('config'), api('devices')]);
    config = data; native = health.mode === 'native'; connected = true;
    $('connection').textContent = native ? '已連接 · 實機探索' : '已連接 · 虛擬體驗'; $('signal').classList.add('online');
    $('kit-note').textContent = `${devices.devices.length} 個模組 · ${native ? '實機探索' : '虛擬體驗'}`;
    $('preview').checked = health.dispatch_mode === 'editing_preview';
    renderProfiles();
    await refreshTray();
    await refreshAudio();
    await refreshIntegrations();
    await refreshAutostart();
    $('result').textContent = native ? '已開啟實機控制。請按實體按鍵操作；OBS、Discord 與 Streamlabs 按鍵需先在上方保存連線設定。' : '虛擬體驗只模擬動作，不會改動電腦。';
    status(health.official_software.official_running ? '偵測到官方軟體同時執行。' : '設定已載入，選個動作開始吧。');
  } catch { $('connection').textContent = '尚未連接'; $('signal').classList.remove('online'); status('請啟動 hub-daemon --serve，再按「重新連線」。', true); }
  finally { lock(false); draw(); renderActions(); }
}
$('reload').onclick = connect;
async function refreshTray() {
  const { summary, device_discovery_available } = await api('tray/state'); trayPaused = summary.paused;
  $('tray-modules').textContent = device_discovery_available ? `已連接 ${summary.modules_detected} 個模組` : '暫時無法確認模組，仍可暫停控制';
  $('tray-official').textContent = summary.official_software_running ? '官方軟體也在執行，按鍵可能重複反應' : '官方軟體未執行，可安心控制';
  $('tray-toggle').textContent = trayPaused ? '恢復控制' : '暫停控制';
  $('tray-toggle').setAttribute('aria-pressed', String(trayPaused));
  $('tray-toggle').disabled = busy || !connected || summary.is_shutting_down;
  return summary;
}
setInterval(() => {
  if (connected && !busy && !document.hidden) refreshTray().catch(() => {
    $('tray-modules').textContent = '狀態暫時無法更新，請重新連線';
    $('tray-toggle').disabled = true;
  });
}, 10000);
$('tray-toggle').onclick = async () => {
  if (busy || !connected) return; lock(true);
  try { await api('tray/command', 'POST', { command: trayPaused ? 'resume' : 'pause' }); await refreshTray(); status(trayPaused ? '控制已暫停，所有按鍵已放開。' : '控制已恢復。'); }
  catch (error) { status(error.message, true); } finally { lock(false); }
};
async function uploadIcon(file) {
  if (!file || busy || !connected) return;
  if (file.size > 65536) return status('圖片太大，請選擇 64 KB 以內的 PNG 或 GIF。', true);
  const key = previewId(); lock(true); status('正在準備圖示…');
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = ''; for (const byte of bytes) binary += String.fromCharCode(byte);
    const data_base64 = btoa(binary), picture = await api('display/preview', 'POST', { data_base64, width: 72, height: 72 });
    picture.data_base64 = data_base64;
    iconPreviews.delete(key); if (iconPreviews.size >= 32) iconPreviews.delete(iconPreviews.keys().next().value);
    iconPreviews.set(key, picture); status(`圖示已準備好，共 ${picture.frame_count} 幀，顯示第一幀。`);
  } catch { status('無法讀取圖片，請選擇 64 KB 以內、256 × 256 以內的 PNG 或 GIF。', true); }
  finally { lock(false); draw(); renderActions(); }
}
// The part of a report that the engine needs for itself; a screen has to accept more than that.
const reportHeaderBytes = 13;
async function applyIcon() {
  const picture = iconPreviews.get(previewId()), { model, index } = selected;
  if (!picture || busy || !connected) return;
  lock(true); status('正在同步到硬體螢幕…');
  let text, failed = false;
  try {
    // Asked again each time: a module can be moved or replaced while the page is open.
    const { devices } = await api('devices');
    screens = devices.filter(device => device.model === model && device.capabilities.output_report_bytes > reportHeaderBytes);
    const device = screens.length > 1 ? screens.find(screen => screen.logical_id === chosenScreen) : screens[0];
    if (!device) { failed = true; text = screens.length ? `找到 ${screens.length} 個 ${model} 螢幕，請先選擇要用哪一個，再按一次。` : `找不到 ${model} 的螢幕，請確認已接上後再試。`; }
    else {
      const result = await api('display/apply', 'POST', { logical_id: device.logical_id, model, slot_index: index, width: picture.width, height: picture.height, data_base64: picture.data_base64 });
      text = result.status === 'synced' ? `已同步 ${result.frames} 幀至${native ? '' : '虛擬'}螢幕（送出 ${result.chunks_sent} 個封包）` : '畫面未變，命中快取略過重傳';
      text += native && result.status === 'synced' ? '。請看一下積木，確認圖示有顯示。' : '。';
      if (picture.frame_count > 1) text += '動畫目前只會顯示第一幀。';
    }
  } catch (error) { failed = true; text = error.detail || error.message; }
  finally { lock(false); renderActions(); status(text, failed); }
}
$('profiles').onchange = async () => {
  lock(true); const next = structuredClone(config); next.active_profile_id = $('profiles').value; next.manual_profile_selection = true;
  if (!next.active_profile_id) {
    let number = next.profiles.length + 1;
    while (next.profiles.some(p => p.id === `page-${number}`)) number++;
    next.active_profile_id = `page-${number}`;
    next.profiles.push({ id: next.active_profile_id, name: `設定頁 ${number}`, match_process: null, bindings: [] });
  }
  try { config = await api('config', 'PUT', next); renderProfiles(); status('已切換並儲存 ✓'); } catch (error) { $('profiles').value = config.active_profile_id; status(error.message, true); }
  finally { lock(false); draw(); renderActions(); }
};
$('preview').onchange = async () => {
  const enabled = $('preview').checked; lock(true);
  try { await api('mode', 'POST', { mode: enabled ? 'editing_preview' : 'active' }); status(enabled ? '編輯保護已開啟' : '動作已啟用'); }
  catch (error) { $('preview').checked = !enabled; status(error.message, true); } finally { lock(false); }
};
$('test').onclick = async () => {
  if (!binding()) return status('先為這個控制鈕選一個動作。', true);
  lock(true);
  const kind = selected.model === 'M005S' ? 'move' : selected.model === 'M032LE' ? 'rotate' : 'press';
  try {
    const result = await api('simulate/event', 'POST', { model: selected.model, control_index: selected.index, kind, value: kind === 'move' ? 50 : 1 });
    if (result.active_profile_id !== config.active_profile_id) { config = await api('config'); renderProfiles(); draw(); renderActions(); }
    const control = document.querySelector(`.control[data-model="${selected.model}"][data-index="${selected.index}"]`);
    control?.classList.add('lit'); setTimeout(() => control?.classList.remove('lit'), 900);
    $('result').textContent = result.paused ? '控制已暫停，按鍵不會執行動作。' : result.preview ? '已收到！編輯保護中，僅亮燈預覽。按鍵已安全釋放。' : `${[...result.outcomes, ...(result.steps || []).map(s => ({ summary: `第 ${s.index + 1} 步：${s.summary}` }))].map(o => o.summary.startsWith('switched profile to ') ? `已切換到「${profile().name}」` : o.summary).join('\n') || '此控制鈕尚未設定動作'}。按鍵已安全釋放。`;
  } catch (error) { $('result').textContent = error.message; } finally { lock(false); }
};
async function saveRule(value) {
  if (busy || !connected) return;
  const name = value.trim();
  if (name && !/^[^\\/:*?"<>|]+\.exe$/i.test(name)) return status('請輸入應用程式檔名，例如 obs64.exe。', true);
  lock(true); const next = structuredClone(config); next.profiles.find(p => p.id === next.active_profile_id).match_process = name || null;
  try { config = await api('config', 'PUT', next); renderProfiles(); status('應用程式綁定已儲存 ✓'); } catch (error) { status(error.message, true); } finally { lock(false); }
}
$('match-process').onchange = () => saveRule($('match-process').value);
$('use-obs').onclick = () => saveRule('obs64.exe');
$('use-chrome').onclick = () => saveRule('chrome.exe');
$('clear-rule').onclick = () => saveRule('');
async function foreground(process_name) {
  lock(true);
  try { await api('simulate/foreground', 'POST', { process_name }); config = await api('config'); renderProfiles(); draw(); renderActions(); $('foreground-result').textContent = `目前使用「${profile().name === 'Default' ? '我的日常' : profile().name}」`; }
  catch (error) { $('foreground-result').textContent = error.message; } finally { lock(false); }
}
$('test-foreground').onclick = () => foreground($('foreground-process').value || $('match-process').value);
$('leave-foreground').onclick = () => foreground(null);
let importReviewId = null;
let importGeneration = 0;
let importSaving = false;
function clearImportReview() {
  importReviewId = null;
  $('import-review').hidden = true;
  $('import-risks').replaceChildren();
}
$('import-open').onclick = () => {
  if (busy || !connected) return;
  clearImportReview(); $('import-file').value = '';
  $('import-status').textContent = '尚未選擇設定檔。';
  $('import-dialog').showModal();
};
$('import-close').onclick = () => $('import-dialog').close();
$('import-dialog').addEventListener('cancel', event => { if (importSaving) event.preventDefault(); });
$('import-dialog').addEventListener('close', () => { importGeneration++; clearImportReview(); });
$('import-file').onchange = async () => {
  const generation = ++importGeneration;
  clearImportReview();
  const file = $('import-file').files[0];
  if (!file) return;
  if (file.size > 262144) { $('import-status').textContent = '設定檔太大，請選擇小於 256 KB 的檔案。'; return; }
  $('import-status').textContent = '正在檢查每顆按鍵…';
  try {
    const data = JSON.parse((await file.text()).replace(/^\uFEFF/, ''));
    const review = await api('profiles/import/inspect', 'POST', data);
    if (generation !== importGeneration || !$('import-dialog').open) return;
    importReviewId = review.review_id;
    const report = review.report;
    $('import-summary').textContent = `${report.safe_everyday_count} 顆安全按鍵可直接使用；${report.requires_consent_items.length} 顆涉及開啟外部程式或控制其他軟體，需要您確認。`;
    for (const item of report.requires_consent_items) {
      const row = document.createElement('li');
      row.textContent = `「${item.profile_name}」${item.position.zh_tw}「${item.label}」：` + item.risks.map(risk => `${risk.step ? `第 ${risk.step} 步：` : ''}${risk.action.zh_tw}${risk.target ? `（${risk.target}）` : ''}`).join('；');
      $('import-risks').append(row);
    }
    $('import-ignored').textContent = report.ignored_items.length ? `${report.ignored_items.length} 顆重複或無法使用的按鍵會略過。` : '';
    $('import-status').textContent = '檢查完成，請在十分鐘內選擇匯入方式。';
    $('import-review').hidden = false;
  } catch { if (generation === importGeneration) $('import-status').textContent = '無法檢查設定檔，請確認是本程式支援的設定檔後重新選擇。'; }
};
async function commitImport(decision) {
  if (!importReviewId || importSaving || busy || !connected) return;
  const review_id = importReviewId;
  importSaving = true; lock(true);
  for (const id of ['import-safe', 'import-all', 'import-file', 'import-close']) $(id).disabled = true;
  $('import-status').textContent = '正在加入設定頁…';
  try {
    const result = await api('profiles/import/commit', 'POST', { review_id, decision, conflict_policy: 'rename_on_conflict' });
    config = result.config; renderProfiles(); draw(); renderActions();
    $('sharing-status').textContent = `已加入 ${result.profiles.length} 個設定頁，略過 ${result.skipped_count} 顆需確認的按鍵。原設定頁已保留，可從「目前設定頁」切換。`;
    $('import-dialog').close();
  } catch {
    clearImportReview();
    $('import-status').textContent = '未能完成匯入。請重新選擇檔案檢查，再試一次。';
  } finally {
    importSaving = false; lock(false);
    for (const id of ['import-safe', 'import-all', 'import-file', 'import-close']) $(id).disabled = false;
  }
}
$('import-safe').onclick = () => commitImport('safe_only');
$('import-all').onclick = () => commitImport('approve_all');
function download(data, name) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
  const link = document.createElement('a'); link.href = url; link.download = name;
  document.body.append(link); link.click(); link.remove(); setTimeout(() => URL.revokeObjectURL(url), 1000);
}
$('export-clean').onclick = async () => {
  if (busy || !connected) return;
  lock(true);
  try {
    const result = await api('config/export');
    download(result.config, 'masterhub-clean.json');
    $('sharing-status').textContent = `已匯出乾淨設定檔，自動清理 ${result.cleaned_count} 處私密欄位。分享前請再確認檔案內容。`;
  } catch { $('sharing-status').textContent = '無法產生乾淨設定檔，請重新連線後再試。'; }
  finally { lock(false); }
};
const connectionTexts = {
  obs: { ready: '已連接 OBS，可以使用直播按鍵。', connecting: '正在連接 OBS…', disconnected: '尚未連接 OBS。', auth_failed: '密碼不符，請重新填入 OBS 顯示的密碼。' },
  discord: { ready: '已連接 Discord，可以使用語音按鍵。', connecting: '正在連接 Discord…', disconnected: '尚未連接 Discord。', auth_failed: '' },
  streamlabs: { ready: '已連接 Streamlabs，可以使用直播按鍵。', connecting: '正在連接 Streamlabs…', disconnected: '尚未連接 Streamlabs。', auth_failed: '' }
};
let connectionTimer;
// `checks` is how often to look again while something is still connecting.
async function refreshIntegrations(checks = 5) {
  clearTimeout(connectionTimer);
  try {
    const result = await api('integrations/status');
    if (document.activeElement !== $('obs-port')) $('obs-port').value = result.obs.port;
    if (document.activeElement !== $('discord-id') && result.discord.application_id) $('discord-id').value = result.discord.application_id;
    for (const [app, secret] of secrets) {
      const { state, last_error, token_configured, enabled } = result[app], noun = secret === 'password' ? '密碼' : '權杖';
      $(`${app}-vault`).textContent = token_configured ? '已保存於 Windows 憑證保管庫' : app === 'streamlabs' ? '沒有保存權杖，本機連線通常不需要' : `尚未保存${noun}`;
      const text = enabled === false ? '目前沒有開啟這項連線。' : app === 'discord' && !token_configured ? '還沒有權杖，所以不會連接 Discord。' : connectionTexts[app][state] ?? '請重新查看連線狀態。';
      $(`${app}-status`).textContent = [text, last_error].filter(Boolean).join(' ');
    }
    if (checks > 0 && secrets.some(([app]) => result[app].state === 'connecting')) connectionTimer = setTimeout(() => { if (connected) refreshIntegrations(checks - 1); }, 1500);
  } catch { for (const [app] of secrets) $(`${app}-vault`).textContent = '無法讀取憑證保管庫，請確認 Windows 權限。'; }
}
async function saveConnection(app, body, failed) {
  lock(true); $(`${app}-status`).textContent = '正在保存…';
  try {
    await api(`integrations/${app}/config`, 'PUT', body);
    $(`${app}-clear`).checked = false;
    await refreshIntegrations();
  } catch (error) { $(`${app}-status`).textContent = error.detail || failed; }
  finally { lock(false); }
}
$('obs-refresh').onclick = () => refreshIntegrations();
for (const [app, secret] of secrets) {
  const input = $(`${app}-${secret}`), clear = $(`${app}-clear`), form = $(`${app}-form`);
  clear.onchange = () => { if (clear.checked) input.value = ''; input.disabled = clear.checked || busy || !connected; };
  form.onsubmit = async event => {
    event.preventDefault();
    if (busy || !connected || !form.reportValidity()) return;
    const body = { [`clear_${secret}`]: clear.checked };
    if (app === 'obs') body.port = Number($('obs-port').value);
    if (app === 'discord') body.application_id = $('discord-id').value.trim();
    if (input.value && !clear.checked) body[secret] = input.value;
    input.value = '';
    await saveConnection(app, body, '未能完成保存，請確認設定內容與憑證保管庫權限後再試。');
    delete body[secret];
  };
}
for (const app of ['discord', 'streamlabs']) $(`${app}-off`).onclick = () => { if (!busy && connected) saveConnection(app, { enabled: false }, '未能停止連線，請重新連線後再試。'); };
// Shows what Windows has, which can differ from what was asked for.
function showAutostart(state) {
  const input = $('autostart');
  input.checked = state === 'enabled';
  // `lock` leaves a control with a boundary switched off.
  input.dataset.boundary = String(state === 'unsupported' || state === 'unknown');
  $('autostart-status').textContent = ({
    enabled: '已開啟。下次登入時會在背景啟動，不需要保留任何視窗；要結束時，請用右下角的系統匣圖示。',
    disabled: '目前關閉，需要時再自己開啟程式。',
    outdated: '程式更新過，或程式與設定檔換過位置，之前的設定已經不適用。請重新開啟一次；不想使用的話，開啟後再關閉。',
    unsupported: '這台電腦不支援開機自動啟動。'
  })[state] || '暫時無法確認目前狀態，請按「重新連線」再試。';
}
async function refreshAutostart() {
  try { showAutostart((await api('autostart/status')).status); }
  catch (error) { showAutostart('unknown'); if (error.detail) $('autostart-status').textContent = error.detail; }
}
$('autostart').onchange = async () => {
  const enabled = $('autostart').checked;
  if (busy || !connected) { $('autostart').checked = !enabled; return; }
  lock(true); $('autostart-status').textContent = '正在儲存…';
  try { showAutostart((await api('autostart', 'PUT', { enabled })).status); }
  catch (error) {
    await refreshAutostart();
    $('autostart-status').textContent = `沒有變更成功。${error.detail || '請確認程式仍在執行，再試一次。'}`;
  } finally { lock(false); }
};
const permissionTexts = {
  network: '使用網路：可以把資料傳出去或下載內容', launch_process: '啟動程式：可以執行這台電腦上的其他程式',
  read_files: '讀取檔案：可以看到這台電腦上的檔案內容', write_files: '寫入檔案：可以新增、修改或刪除檔案'
};
function clearPluginReport() { $('plugin-report').replaceChildren(); $('plugin-status').textContent = ''; }
$('plugin-manifest').oninput = clearPluginReport;
$('plugin-inspect').onclick = async () => {
  if (busy || !connected) return;
  clearPluginReport();
  const text = $('plugin-manifest').value.replace(/^\uFEFF/, '').trim();
  if (!text) { $('plugin-status').textContent = '請先貼上外掛清單。'; return; }
  if (new TextEncoder().encode(text).length > 65536) { $('plugin-status').textContent = '外掛清單太大，上限為 64 KB。'; return; }
  lock(true); $('plugin-status').textContent = '正在檢查…';
  try {
    const plugin = await api('plugins/inspect', 'POST', text);
    $('plugin-status').textContent = plugin.high_risk ? '這是高風險外掛。只有認識並信任作者時才考慮使用。' : '這個外掛沒有要求敏感權限，但仍要確認來源可信。';
    // Everything from the manifest is untrusted, so it is only ever added as text.
    for (const line of [
      `名稱：${plugin.name}（版本 ${plugin.version}）`, `提供 ${plugin.action_count} 個動作`,
      ...plugin.permissions.map(permission => `要求權限－${permissionTexts[permission] || permission}`),
      ...(plugin.permissions.length ? [] : ['沒有要求任何權限']),
      ...(plugin.requires_user_approval ? ['使用前需要您同意一次；外掛不能替自己同意'] : []),
      '以上是作者自己的說明，不保證外掛實際的行為'
    ]) $('plugin-report').append(make('li', { textContent: line }));
  } catch (error) { $('plugin-status').textContent = `未通過檢查。${error.detail || '請確認程式仍在執行，再試一次。'}`; }
  finally { lock(false); }
};
$('diagnostics').onclick = async () => {
  if (busy || !connected) return;
  lock(true);
  try { download(await api('diagnostics/bundle'), 'masterhub-diagnostics.json'); $('diagnostics-status').textContent = '報告已下載，可以附在問題回報裡。'; }
  catch { $('diagnostics-status').textContent = '無法產生報告，請按「重新連線」後再試。'; }
  finally { lock(false); }
};
draw(); renderActions(); connect();
