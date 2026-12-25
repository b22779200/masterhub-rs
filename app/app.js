// Transport boundary: a Tauri shell can replace this adapter without changing the UI.
const API_BASE = location.protocol === 'file:' ? 'http://127.0.0.1:17890' : '';
const api = async (path, method = 'GET', body) => {
  const response = await fetch(`${API_BASE}/api/${path}`, { method, headers: body === undefined ? {} : { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = await response.json();
  if (!response.ok) throw new Error(response.status === 409 ? '設定已更新，請按「重新連線」再試一次。' : response.status === 422 ? '此動作尚待允許，請先確認匯入的設定。' : '無法完成操作，請確認背景服務仍在執行。');
  return result;
};
const $ = id => document.getElementById(id);
const paths = {
  play: '<path d="m7 4 12 8-12 8Z"/><path d="M3 5v14"/>', next: '<path d="m5 4 12 8-12 8ZM20 4v16"/>', mute: '<path d="M10 4 5 8H2v8h3l5 4ZM16 8l6 8m0-8-6 8"/>', volume: '<path d="M10 4 5 8H2v8h3l5 4ZM15 8a6 6 0 0 1 0 8m4-12a11 11 0 0 1 0 16"/>', keyboard: '<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M5 9h2m3 0h2m3 0h2m2 0h1M5 13h2m3 0h2m3 0h4M7 16h10"/>', web: '<circle cx="12" cy="12" r="10"/><ellipse cx="12" cy="12" rx="4" ry="10"/><path d="M2 12h20"/>', page: '<rect x="3" y="3" width="14" height="14" rx="2"/><path d="M7 21h12a2 2 0 0 0 2-2V7M7 8h6m-6 4h4"/>', empty: '<path d="M12 5v14M5 12h14"/>'
};
const icon = name => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name] || paths.empty}</svg>`;
const actions = [
  { id: 'play', label: '播放／暫停', action: () => ({ type: 'media', command: 'PlayPause' }) },
  { id: 'next', label: '下一首', action: () => ({ type: 'media', command: 'NextTrack' }) },
  { id: 'mute', label: '靜音', action: () => ({ type: 'media', command: 'VolumeMute' }) },
  { id: 'volume', label: '調整音量', action: () => ({ type: 'audio', target: 'DefaultOutput', op: { StepPercent: 5 } }) },
  { id: 'keyboard', label: '快捷鍵', action: () => ({ type: 'hotkey', keys: ['Ctrl', 'Shift', 'M'] }) },
  { id: 'web', label: '開啟網頁', action: () => ({ type: 'open_url', url: 'https://example.com' }) },
  { id: 'page', label: '切換設定頁', action: () => ({ type: 'switch_profile', profile_id: config.active_profile_id }) }
];
const modules = [
  ['M4315', '15 鍵面板', 15, 'keypad', '按鍵'], ['M003K', '3 旋鈕', 3, 'knobs', '旋鈕'],
  ['M032LE', '雙滾輪', 2, 'rollers', '滾輪'], ['M131E', '螢幕旋鈕', 1, 'screen', '旋鈕'],
  ['M005S', '5 推桿', 5, 'faders', '推桿'], ['M0064', '連接底座', 0, 'base', '']
];
let config, selected = { model: 'M4315', index: 0 }, connected = false, busy = false, native = false;
const profile = () => config.profiles.find(p => p.id === config.active_profile_id);
const binding = () => profile()?.bindings.find(b => b.model === selected.model && b.control_index === selected.index);
function actionId(b) {
  if (!b) return '';
  if (b.action.type === 'media') return ({ PlayPause: 'play', NextTrack: 'next', VolumeMute: 'mute' })[b.action.command] || '';
  return ({ audio: 'volume', hotkey: 'keyboard', open_url: 'web', switch_profile: 'page' })[b.action.type] || '';
}
function status(text, error = false) { $('save-status').textContent = text; $('save-status').classList.toggle('error', error); }
function renderProfiles() {
  $('profiles').replaceChildren();
  for (const p of config.profiles) { const option = document.createElement('option'); option.value = p.id; option.textContent = p.name === 'Default' ? '我的日常' : p.name; $('profiles').append(option); }
  const add = document.createElement('option'); add.value = ''; add.textContent = '＋ 新增設定頁'; $('profiles').append(add);
  $('profiles').value = config.active_profile_id;
}
function lock(value) {
  busy = value;
  document.querySelectorAll('aside button, aside input, aside select, #profiles').forEach(el => { el.disabled = value || !connected; });
  $('test').disabled = value || !connected || native;
  $('preview').disabled = value || !connected;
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
        button.innerHTML = icon(actionId(current));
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
  for (const item of actions) {
    const button = document.createElement('button'); button.className = 'action'; button.innerHTML = icon(item.id);
    const label = document.createElement('span'); label.textContent = item.label; button.append(label);
    button.classList.toggle('chosen', id === item.id); button.setAttribute('aria-pressed', String(id === item.id));
    button.disabled = !connected || busy; button.onclick = () => { const action = item.action(); if (action.type === 'audio' && selected.model === 'M005S') action.op = { SetPercent: 50 }; saveBinding(item.label, action); }; $('actions').append(button);
  }
  if (current && ['keyboard', 'web', 'page', 'volume'].includes(id)) {
    const label = document.createElement('label'); let input;
    label.textContent = ({ keyboard: '組合鍵（以 + 分隔）', web: '網頁網址', page: '要切換到哪一頁？', volume: selected.model === 'M005S' ? '音量百分比（0–100）' : '每次增加音量（-100–100）' })[id];
    if (id === 'page') {
      input = document.createElement('select');
      for (const p of config.profiles) { const option = document.createElement('option'); option.value = p.id; option.textContent = p.name; input.append(option); }
      input.value = current.action.profile_id;
    } else {
      input = document.createElement('input');
      input.type = id === 'volume' ? 'number' : id === 'web' ? 'url' : 'text';
      input.value = id === 'keyboard' ? current.action.keys.join(' + ') : id === 'web' ? current.action.url : current.action.op.SetPercent ?? current.action.op.StepPercent;
    }
    input.onchange = () => {
      const next = structuredClone(current.action);
      if (id === 'keyboard') { next.keys = input.value.split('+').map(k => k.trim()).filter(Boolean); if (!next.keys.length) return status('請輸入至少一個按鍵。', true); }
      if (id === 'web') { try { if (!['http:', 'https:'].includes(new URL(input.value).protocol)) throw new Error(); } catch { return status('請輸入以 https:// 或 http:// 開頭的網址。', true); } next.url = input.value; }
      if (id === 'page') next.profile_id = input.value;
      if (id === 'volume') { const n = Number(input.value), fader = selected.model === 'M005S'; if (!Number.isInteger(n) || n < (fader ? 0 : -100) || n > 100) return status('請輸入有效的音量數值。', true); next.op = fader ? { SetPercent: n } : { StepPercent: n }; }
      saveBinding(current.label, next);
    };
    label.append(input); $('details').append(label);
  }
}
async function saveBinding(label, action) {
  if (busy || !connected) return;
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
    $('result').textContent = native ? '已開啟實機探索；此初版尚未接入實體事件。請以虛擬模式體驗動作測試。' : '虛擬體驗只模擬動作，不會改動電腦。';
    status(health.official_software.official_running ? '偵測到官方軟體同時執行。' : '設定已載入，選個動作開始吧。');
  } catch { $('connection').textContent = '尚未連接'; $('signal').classList.remove('online'); status('請啟動 hub-daemon --serve，再按「重新連線」。', true); }
  finally { lock(false); draw(); renderActions(); }
}
$('reload').onclick = connect;
$('profiles').onchange = async () => {
  lock(true); const next = structuredClone(config); next.active_profile_id = $('profiles').value;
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
    if (result.active_profile_id !== config.active_profile_id) { config = await api('config'); $('profiles').value = config.active_profile_id; draw(); renderActions(); }
    const control = document.querySelector(`.control[data-model="${selected.model}"][data-index="${selected.index}"]`);
    control?.classList.add('lit'); setTimeout(() => control?.classList.remove('lit'), 900);
    $('result').textContent = result.preview ? '已收到！編輯保護中，僅亮燈預覽。按鍵已安全釋放。' : `${result.outcomes.map(o => o.summary.startsWith('switched profile to ') ? `已切換到「${profile().name}」` : o.summary).join('、') || '此控制鈕尚未設定動作'}。按鍵已安全釋放。`;
  } catch (error) { $('result').textContent = error.message; } finally { lock(false); }
};
draw(); renderActions(); connect();
