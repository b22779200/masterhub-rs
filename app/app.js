import { MODULES, BASE, HAS_SCREEN, UNTRIED, ACTIONS, NAME_FIELDS, SERVICES, SETS, PANELS, panelKeys, faceAction, faceName, MOST_PANELS, WAYS, HAS_LIGHTS, wayName, cid, parseCid, bindingOf, faceOf, editControl, inModes, outOfModes, modesOf, MAX_MODES, HAS_MODES, movedFace, movedLevel, volumeWays, brightnessWays, DIAL_FACES, KEY_FACES, FACE_GROUPS, PLACES, setOf, pagesOf, setsOf, sharePages, MAX_PAGES, readingOf, levelReading, slides, programs, controlName, blockOf, nameOn, lookOf, hasStyle, pageName, describe, labelFor, problem, waitText, newComputer, simulate, setBindings } from './model.js';
import { esc, icon, face, definitions, chip, blockChip, miniDeck, moduleThumb, drawBase, paint, dialFace, grid, STATES, turnName, defaultLayout, loadLayout, saveLayout, inTheWay, freePlace, nearestPlace, turned, drawPlaces, drawLanding, takeOffBase, putOnBase, exchange, settle, turnBase, followBase } from './deck.js';
import { ICONS } from './icons.js';
import { sizeOf, stepFrom, upOf } from './mount.js';
import { MAX_FILE_MB, drawFace, drawNamed, nameOver, pngOf, openPicture, moveCut, zoomCut, drawCut, cutTo, canvasFrom } from './pictures.js';
import { SPEEDS, MAX_SECONDS, wallSize, wallPlaces, placeOf, openWall, delayOf, framesOf, makeWall, coverOf } from './wall.js';
import { followSong, placeSong } from './song.js';
import { recordLimits, BUTTONS, totalDelay, doesSomething, levels, endOf, moved, without, unpack, actionsIn, stepText, stepIcon, withoutStop, arrange, fitting } from './steps.js';

// Transport boundary: a Tauri shell can replace this adapter without changing the UI.
const API_BASE = location.protocol === 'file:' ? 'http://127.0.0.1:17890' : '';
// A string is sent as it is: it holds JSON that the service has to see unchanged.
const api = async (path, method = 'GET', body) => {
  let response;
  try { response = await fetch(`${API_BASE}/api/${path}`, { method, headers: body === undefined ? {} : { 'Content-Type': 'application/json' }, body: body === undefined || typeof body === 'string' ? body : JSON.stringify(body) }); }
  catch { engineDown(); throw Object.assign(new Error('連不到背景引擎。'), { offline: true }); }
  const result = await response.json();
  if (!response.ok) throw Object.assign(new Error('引擎沒有接受這次的操作。'), { detail: result.error, status: response.status });
  return result;
};
const $ = id => document.getElementById(id);
const make = (tag, properties = {}, ...children) => { const element = Object.assign(document.createElement(tag), properties); element.append(...children); return element; };
const clamp = (n, min, max) => Math.max(min, Math.min(max, n));

/* ---------- state ---------- */
// `config` is what the page shows; `confirmed` is what the engine last said it saved.
let config = null, confirmed = null, native = false, connected = false, busy = false, version = '';
let devices = [], devicesKnown = false, detected = null, trayPaused = false, protectedMode = false, recording = false;
// `places`: where the engine says the modules sit, by model; empty while it does not know.
let places = {}, standing;
let { layout, repaired } = loadLayout(), layoutBefore = null, layoutStored = true;
const ui = { adv: false, mode: 'edit', view: 'home', sel: null, way: null, moment: false, picking: false, pending: null, step: null, swap: null, query: '', module: null, placing: null, ask: null, tryPage: null, part: null, after: null, clearing: null, trial: null, naming: null, side: 'do' };
let audioDevices = { outputs: [], inputs: [], all: [], failed: false }, integrations = null;
let pc = newComputer(), turns = {}, faders = {}, log = [];
// The user's own pictures by name, `null` while one is missing, and `cut` for the one that is being cut.
const images = new Map();
let cut = null, activity = { events: [], volume: null, panels: [] };
let liveState = { muted: false, volume_percent: null, temperature_c: null, timers: [], flashing: false, now_playing: null };

// The walls: what the engine has and the first picture of each, the picture or film that is being prepared, and how far that is.
let wall = null, film = null, making = null; const covers = new Map();
// How bright the screens are, and what can be opened or makes a sound on this computer. `null` until somebody needs it.
/** Where the weather is asked for; `undefined` until somebody needs it. `found`: what a search has found. */
let weather, found = null, elsewhere = false;
let bright = null, apps = null, loud = [];

const trying = () => ui.mode === 'try';
const pageId = () => trying() ? ui.tryPage : config.active_profile_id;
const rawPage = () => config?.profiles.find(p => p.id === pageId());
/** The page with every knob in the use that it has now, which is what is shown and edited. */
const page = () => { const p = rawPage(); return p && { ...p, bindings: inModes(p.bindings, usesOn(p)) }; };
/* The use that a knob with several is in, by set of keys; the engine tells it. */
let uses = {}, useClicks = 0, usePosts = 0;
const useKey = (pageId, model, index) => `${setOf(config, pageId)}|${cid(model, index)}`;
const usesOn = p => (model, index) => { const mode = (trying() ? pc.uses ??= {} : uses)[useKey(p.id, model, index)] || 0; return mode < modesOf(p.bindings, model, index) ? mode : 0; };
const several = id => { const { model, index } = parseCid(id); return modesOf(rawPage()?.bindings || [], model, index) > 1; };
const find = id => page() && bindingOf(page().bindings, id, config);
// `ui.sel` is the control that is being set, `ui.way` the movement of it, `null` for keys and faders.
const acting = () => ui.way ? `${ui.sel}:${ui.way}` : ui.sel;
const pageOf = next => next.profiles.find(p => p.id === next.active_profile_id);
/** Whose picture is being looked at: the one of the control, or the one that a movement of the dial shows for a moment. */
const pictured = () => ui.moment && parseCid(ui.sel).model === 'M131E' ? acting() : ui.sel;
const faceFor = id => { const { way } = parseCid(id); return way && !(way === 'press' && several(id)) ? page() && movedFace(page().bindings, way) || find(id) : find(cid(parseCid(id).model, parseCid(id).index)); };
const lightOf = (model, zone) => page()?.lights?.find(l => l.model === model && l.zone === zone);
const hexOf = light => light && `#${light.color.map(n => n.toString(16).padStart(2, '0')).join('')}`;
const manyColours = light => ['cycling', 'rainbow', 'by_temperature', 'by_volume'].includes(light?.effect);
/** What the dial shows by itself now, in the form of `readingOf`; undefined while it shows a picture. */
function dialReading() {
  const p = page(); if (!p) return undefined;
  if (flash?.id === 'M131E:0') { if (flash.reading) return flash.reading; if (flash.way === 'press' && several(flash.id) || movedFace(p.bindings, flash.way)) return undefined; }
  const reading = p.dial && readingOf(p.dial, trying() ? { volume: { percent: pc.volumes['電腦'], muted: pc.muted['電腦'] }, readings: activity.readings, nowPlaying: liveState.now_playing } : { ...activity, nowPlaying: liveState.now_playing });
  return reading?.calling ? { ...reading, lit: callLit } : reading;
}
// While an agent waits for the user its key and the dial change to and back, as on the device (`CALL` in pictures.rs).
let callLit = false;
setInterval(() => { const calls = config && !document.hidden && (dialReading()?.calling || page()?.key_faces?.some(f => values.has(`${f.face}!`))); if (calls || callLit) { callLit = !!calls && !callLit; paintDeck(); } }, 700);
/* What keys show instead of their picture. The engine draws it; `values` has the name of the latest picture of each. */
const values = new Map(), valueData = new Map();
let valueCount = 0;
const resting = () => !trying() && (ui.view === 'rest' || !!activity.resting);
/** For `face` in deck.js: undefined for a key with its usual picture. */
function shownOf(slot) {
  const p = page(), rests = resting() && p?.resting, one = (rests ? rests.faces : p?.key_faces)?.find(f => f.slot === slot);
  return one ? callLit && values.get(`${one.face}!`) || values.get(valueName(one.face)) || 'dark' : rests ? 'dark' : undefined;
}
/** What to ask the engine for: the number of the page is known here. */
const valueName = face => { if (face !== 'page_number') return face; const pages = pagesOf(config, pageId()); return `page_number:${pages.findIndex(p => p.id === pageId()) + 1}:${pages.length}`; };
async function loadValues(choices = false) {
  const p = page(), wanted = [...new Set([...p?.key_faces || [], ...resting() && p?.resting?.faces || [], ...choices ? choiceFaces() : []].map(f => valueName(f.face)))].sort(); if (!wanted.length) return;
  // The engine draws 15 at a time.
  const parts = []; for (let i = 0; i < wanted.length; i += 15) parts.push(wanted.slice(i, i + 15));
  const faces = Object.assign({}, ...await Promise.all(parts.map(part => api(`key-faces/${part.join(',')}`))));
  for (const face of wanted) if (!faces[`${face}!`] && values.has(`${face}!`)) { images.delete(values.get(`${face}!`)); values.delete(`${face}!`); valueData.delete(`${face}!`); }
  await Promise.all(Object.entries(faces).map(async ([face, png]) => {
    if (valueData.get(face) === png) return;
    const image = await createImageBitmap(new Blob([Uint8Array.from(atob(png), c => c.charCodeAt(0))], { type: 'image/png' })), name = `value:${face}:${++valueCount}`;
    valueData.set(face, png); images.set(name, image); images.delete(values.get(face)); values.set(face, name);
  }));
}
/** The faces of a page with one of them changed; `face` is empty for the usual picture. */
const withFace = (faces, slot, face) => [...(faces || []).filter(f => f.slot !== slot), ...face ? [{ slot, face }] : []].sort((a, b) => a.slot - b.slot);
/** Changes the binding with this id, if there is one. */
const editBinding = (next, id, edit, bindings = pageOf(next).bindings) => { if (parseCid(id).way) return editControl(bindings, id, next, all => { const b = bindingOf(all, id, next); if (b) edit(b); }); const b = bindingOf(bindings, id, next); if (b) edit(b); };
const awaiting = b => !!(b?.awaiting_import_consent || b?.action.awaiting_import_consent);
// What was found last; a failed look does not mean that nothing is connected.
const connectedModels = () => detected || new Set();
const stateOf = model => layout.preview.includes(model) && !connectedModels().has(model) ? 'preview' : !devicesKnown ? 'unknown' : !connectedModels().has(model) ? 'preview' : devices.some(d => d.model === model && d.simulated) ? 'simulated' : 'on';
const stateText = model => !devicesKnown ? '無法確認' : connectedModels().has(model) ? STATES[stateOf(model)][1] : '還沒接上';
const pictureOf = id => { if (cut?.id === id && cut.page === pageId()) return 'cut'; const name = faceFor(id)?.picture; return images.get(name) ? name : ''; };

function toast(text) { $('toast').textContent = text; $('toast').classList.add('on'); clearTimeout(toast.timer); toast.timer = setTimeout(() => $('toast').classList.remove('on'), 3600); }
function status(text, error = false, saved = false) {
  $('save-status').innerHTML = saved ? icon('check', 16) : ''; $('save-status').append(text); $('save-status').title = text;
  $('save-status').classList.toggle('error', error); if (error) toast(text);
}

/* ---------- saving: shown at once, sent one at a time, reported as saved only after the engine says so ---------- */
const undoStack = [];
let dirty = false, manualPage = false, sending = null, saveTimer = 0, typingKey = null;
const snapshot = () => ({ profiles: structuredClone(config.profiles), active: config.active_profile_id, turned: structuredClone(config.picture_turns), parts: structuredClone(config.snippets), panels: structuredClone(config.panels) });
const wholeText = () => JSON.stringify([config.profiles, config.active_profile_id, config.picture_turns, config.snippets, config.panels]);
/** Edits the configuration. `typing`: repeated edits with the same key are one step for undo. */
function change(edit, { typing = null, select = false, delay = 0, always = false, raw = false } = {}) {
  if (!connected || recording || trying() && !always) return false;
  const before = snapshot(), was = wholeText();
  // An edit is for the use that each knob has now, and knows of no other.
  const views = raw ? [] : config.profiles.filter(p => p.bindings.some(b => b.mode)).map(p => {
    const now = new Map(p.bindings.map(b => [cid(b.model, b.control_index), usesOn(p)(b.model, b.control_index)])), of = (model, index) => now.get(cid(model, index)) || 0, all = p.bindings;
    p.bindings = structuredClone(inModes(all, of)); return { p, of, all, text: JSON.stringify(p.bindings) };
  });
  edit(config);
  for (const { p, of, all, text } of views) p.bindings = JSON.stringify(p.bindings) === text ? all : outOfModes(all, p.bindings, of);
  if (page()) sharePages(config, config.active_profile_id);
  if (wholeText() === was) return true;
  if (!typing || typing !== typingKey) { undoStack.push(before); if (undoStack.length > 50) undoStack.shift(); }
  typingKey = typing; if (select) manualPage = true;
  queueSave(delay); refresh();
  return true;
}
function queueSave(delay = 0) { dirty = true; status('正在存…'); clearTimeout(saveTimer); saveTimer = setTimeout(flush, delay); $('undo').disabled = !undoStack.length; }
function flush() { clearTimeout(saveTimer); return sending ||= send().finally(() => { sending = null; }); }
let saves = 0;
async function send() {
  while (dirty) {
    dirty = false;
    const next = structuredClone(config); if (manualPage) next.manual_profile_selection = true;
    manualPage = false;
    try {
      // First, so that a key changes its picture once and not twice.
      await quietly(sendFaces(next.profiles));
      confirmed = await api('config', 'PUT', next);
      config.revision = confirmed.revision; saves += 1;
      if (!dirty) { config = structuredClone(confirmed); status('已自動存好', false, true); }
    } catch (error) {
      dirty = false; undoStack.length = 0; typingKey = null;
      if (error.status === 409) { try { confirmed = await api('config'); } catch { /* the engine is gone; keep what was confirmed */ } }
      config = structuredClone(confirmed); ui.pending = null; ui.step = null;
      status(error.status === 409 ? '別的地方剛改過設定，已載入最新的。剛才那一步沒有存，請再做一次。' : `剛才那一步沒有存成功，已回到之前的設定。${error.offline ? error.message : ''}`, true);
      refresh(); renderPanel();
    }
  }
  $('undo').disabled = !undoStack.length; showSent(); setTimeout(pollActivity, 350);
}
/** Everything that was changed has reached the engine, or was taken back. */
const settled = async () => { while (dirty || sending) await flush(); };
function undo() {
  if (!undoStack.length || trying() || recording || !connected) return;
  cut = null; const before = undoStack.pop(), active = config.active_profile_id;
  config.profiles = before.profiles;
  if (before.turned) config.picture_turns = before.turned; else delete config.picture_turns;
  if (before.parts) config.snippets = before.parts; else delete config.snippets;
  if (before.panels) config.panels = before.panels; else delete config.panels;
  if (!config.profiles.some(p => p.id === active)) { config.active_profile_id = before.active; manualPage = true; }
  typingKey = null; ui.pending = null; ui.step = null; ui.picking = false;
  queueSave(); refresh(); renderPanel(); toast('已復原');
}
addEventListener('beforeunload', event => { if (dirty || sending || recording || cut?.busy || making) event.preventDefault(); });

/* ---------- key bindings ---------- */
function bind(id, action, label) {
  const { model, index: control_index, way } = parseCid(id);
  return change(next => editControl(pageOf(next).bindings, id, next, bindings => {
    const old = bindingOf(bindings, id, next), binding = { model, control_index, label: label ?? labelFor(action, next), action, awaiting_import_consent: false };
    if (way && !(model === 'M4315' && way === 'press')) binding.gesture = way;
    if (old?.picture) binding.picture = old.picture;
    if (old?.moved_picture) binding.moved_picture = old.moved_picture;
    if (old?.hide_name) binding.hide_name = true;
    if (old?.style) binding.style = old.style;
    if (old) bindings[bindings.indexOf(old)] = binding; else bindings.push(binding);
  }));
}
/** Changes the action of a control that is already set; whether it still needs permission stays as it was. */
function editAction(id, action) {
  return change(next => editBinding(next, id, binding => {
    if (!action.steps && !binding.action.steps && binding.label === labelFor(binding.action, next)) binding.label = labelFor(action, next);
    binding.action = action;
  }));
}
/** Sets a whole knob or roller up for the volume, or for how bright the screens of the computer are. The picture stays, and so do movements that this says nothing about. */
function bindWhole(id, what = 'volume') {
  const { model, index: control_index } = parseCid(id), mine = b => b.model === model && b.control_index === control_index, volume = what === 'volume';
  change(next => {
    const p = pageOf(next); editControl(p.bindings, id, next, () => {});
    const { picture, hide_name, style } = bindingOf(p.bindings, id, next) || {}, ways = (volume ? volumeWays : brightnessWays)(model).filter(way => way.gesture !== 'press' || !several(id)).map(way => ({ model, control_index, ...way, awaiting_import_consent: false }));
    const kept = p.bindings.filter(b => mine(b) && !ways.some(way => way.gesture === b.gesture)); for (const b of kept) { delete b.picture; delete b.hide_name; delete b.style; }
    if (style) ways[0].style = style; if (picture) ways[0].picture = picture; if (hide_name) ways[0].hide_name = true;
    for (const b of ways) { const own = p.bindings.find(o => mine(o) && o.gesture === b.gesture)?.moved_picture; if (own) b.moved_picture = own; }
    p.bindings = [...p.bindings.filter(b => !mine(b)), ...ways, ...kept];
  });
  Object.assign(ui, { pending: null, picking: false, step: null }); renderPanel(true);
  const [up, down] = model === 'M032LE' ? ['往上滾', '往下滾'] : ['右轉', '左轉']; toast(volume ? `設好了：${up}變大聲，${down}變小聲${model === 'M032LE' || several(id) ? '' : '，按下靜音'}` : `設好了：${up}螢幕變亮，${down}螢幕變暗`);
}
/** Sets what a fader is for. A program still has to be named. */
function bindFader(what) {
  const action = what === 'light' ? ACTIONS.set_brightness.make() : { ...ACTIONS.volume.make(), target: { out: 'DefaultOutput', in: 'DefaultInput', app: { NamedApp: '' } }[what] };
  if (what === 'app') { Object.assign(ui, { pending: { block: ACTIONS.volume, action, adding: false }, picking: false, step: null }); renderPanel(true); return $('dynamic').querySelector('[data-field=app]')?.focus(); }
  accept(action, false); toast('設好了，推到哪裡就是多少');
}
const sequenceOf = action => ({ name: '一鍵連發', steps: action ? [{ action }] : [], awaiting_import_consent: false });
function choose(block) {
  const current = find(acting()), adding = ui.step === 'add';
  if (block.id === 'sequence') { bind(acting(), sequenceOf(current && !current.action.steps ? current.action : null), current?.label || '連續動作'); ui.picking = false; return renderPanel(); }
  const fader = parseCid(ui.sel).model === 'M005S' && !adding && !current?.action.steps;
  if (fader && ['louder', 'quieter'].includes(block.id)) return bindFader('out');
  if (fader && ['set_brightness', 'brighter', 'dimmer'].includes(block.id)) return bindFader('light');
  const action = block.make();
  if (block.ask) {
    if (block.id === 'volume' && parseCid(ui.sel).model !== 'M005S') action.op = { StepPercent: ui.way === 'decrease' ? -5 : 5 };
    if (block.id === 'launch_app') quietly(loadApps());
    if (block.id === 'output') action.op.SwitchDefaultOutput = audioDevices.outputs.find(d => !d.ambiguous)?.name || '';
    if (block.id === 'swap-output') action.op.SwapDefaultOutput = [0, 1].map(i => audioDevices.outputs.filter(d => !d.ambiguous)[i]?.name || '');
    if (block.id === 'alternate' && current && !current.action.steps && current.action.type !== 'alternate') action.first = structuredClone(current.action);
    if (block.id === 'page') action.profile_id = config.profiles.find(p => p.id !== config.active_profile_id)?.id || '';
    ui.pending = { block, action, adding }; renderPanel(true); $('dynamic').querySelector('input,select')?.focus(); return;
  }
  accept(action, adding);
}
function accept(action, adding) {
  const { swap } = ui;
  ui.pending = null; ui.picking = false; ui.step = null; ui.swap = null;
  if (adding) { if (swap === null) { addSteps({ action }); ui.step = null; renderPanel(); } else editSteps(steps => { steps[swap] = { action }; }); }
  else {
    const targetId = acting(), picId = pictured();
    bind(targetId, action);
    renderPanel(true);
    if (action.type === 'launch_app' && action.program && HAS_SCREEN.includes(parseCid(targetId).model) && !faceFor(picId)?.picture) {
      quietly(applyAppIcon(picId, action.program, true));
    }
  }
}

/* ---------- the deck ---------- */
let lastDeck = '', lastSpare = '';
function buildDeck() {
  if (drag?.started) return;
  const placing = ui.view === 'module' && !trying() && ui.placing, html = drawBase(layout, stateOf, ui.view === 'arrange' && !trying(), placing);
  if (html !== lastDeck) {
    const { hold, c, turn: turner } = document.activeElement?.dataset || {}, placer = document.activeElement?.id === 'placer';
    $('deckbox').innerHTML = html; lastDeck = html;
    if (placer) $('placer')?.focus(); else if (hold || c || turner) $('deckbox').querySelector(hold ? `[data-hold="${hold}"]` : c ? `[data-c="${c}"]` : `[data-turn="${turner}"]`)?.focus();
  }
  const aside = Object.keys(MODULES).filter(m => !layout.shown.includes(m)), here = m => connectedModels().has(m);
  const group = (title, list, cls) => list.length ? `<div class="spares ${cls}"><h3>${title}</h3>${list.map(m => `<button class="spare" data-do="module:${m}" data-spare="${m}" aria-label="${MODULES[m].name}，${stateText(m)}。按下後選位置，或直接拖到底座上">${moduleThumb(m)}<span><b>${MODULES[m].name}</b><small>${stateText(m)}</small></span></button>`).join('')}</div>` : '';
  const spare = !config ? '' : group('沒接上，可以拖上來預覽', aside.filter(m => !here(m)), 'missing') + group('沒排在底座上', aside.filter(here), 'waiting');
  if (spare !== lastSpare) { const focus = document.activeElement?.dataset?.spare; $('spare').innerHTML = spare; lastSpare = spare; if (focus) $('spare').querySelector(`[data-spare="${focus}"]`)?.focus(); }
  renderAsk(); if (placing) showPlace();
}
function paintDeck() {
  if (!config) return;
  // While the dial shows for a moment what a movement did, so does the picture of it.
  const now = id => flash?.id === id ? `${id}:${flash.way}` : id;
  paint($('deckbox'), { find: id => faceFor(now(id)), pc: trying() ? pc : null, turns, faders, pictureOf: id => pictureOf(now(id)), timerOf: id => { const { model, index } = parseCid(id); return !trying() && liveState.timers?.find(t => t.model === model && t.control_index === index) || null; }, lightOf: (model, zone) => { const light = lightOf(model, zone); return manyColours(light) ? 'url(#g-rainbow)' : hexOf(light); }, shownOf, reading: dialReading(), editing: !trying(), turnOf: model => layout.at[model]?.[2] ?? 0 });
  fillPictures($('deckbox')); placeSong($('deckbox'));
  if (page()?.dial === 'now_playing') followSong(liveState.now_playing?.key, page().marquee_speed || 'normal', speed => api(`media/now-playing/face/${speed}`));
  for (const hit of document.querySelectorAll('.hit')) {
    const id = hit.dataset.c, { model, index } = parseCid(id), b = find(id), ways = WAYS[model], does = !b ? '還沒設定' : ways ? `${b.label}，${ways.map(way => { const own = find(`${id}:${way}`); return `${wayName(b.model, way)}${own ? describe(own.action, config) : '還沒設定'}`; }).join('，')}` : `${b.label}，${describe(b.action, config, b.model)}`, face = id === 'M131E:0' ? DIAL_FACES.find(([face]) => face === page().dial) : model === 'M4315' && KEY_FACES.find(([face]) => page().key_faces?.some(f => f.slot === index && f.face === face));
    const muteAlert = liveState.muted && (b?.action?.type === 'media' && b.action.command === 'VolumeMute' || b?.action?.type === 'audio' && b.action.op === 'ToggleMute' && b.action.target === 'DefaultOutput');
    const timerAlert = b?.action?.type === 'timer' && liveState.timers?.some(t => t.model === model && t.control_index === index && t.phase === 'flashing');
    hit.classList.toggle('failed', !trying() && activity.events.some(e => !e.ok && e.model === model && e.control_index === index && e.ago_ms < 2500 && e.text !== '目前不執行動作'));
    hit.classList.toggle('alert-active', !trying() && !!(muteAlert || timerAlert));
    hit.classList.toggle('sel', !trying() && ui.sel === id && ui.view === 'control');
    hit.setAttribute('aria-label', `${trying() ? '試' : '改'} ${controlName(id)}，現在是：${face ? `平常顯示${face[1]}，` : ''}${does}`);
  }
}
function fillPictures(root) {
  for (const place of root.querySelectorAll('[data-picture]:empty')) {
    const picture = images.get(place.dataset.picture), { width, height } = picture, canvas = make('canvas', { width, height });
    canvas.getContext('2d').drawImage(picture, 0, 0); place.append(canvas);
  }
}

/* ---------- frame ---------- */
const TOOLS = [['page', 'app-window', '這組按鍵'], ['arrange', 'layout-grid', '排模組位置'], ['sets', 'layers', '快速面板'], ['wall', 'video', '十五屏拼圖牆'], ['rest', 'timer', '待機畫面'], ['base-light', 'sun', '底座燈光'], ['bright', 'sun', '螢幕亮度和方向'], ['links', 'cable', '連線服務'], ['share', 'download', '分享與備份'], ['computer', 'settings', '電腦與引擎'], ['plugin', 'shield', '檢查外掛清單'], ['later', 'timer', '還不能用的功能'], ['about', 'check', '關於']];
const HOMES = [['which', 'hand', '按鍵和旋鈕', '點圖上的任何一顆，選它要做的事'], ['select:M131E:0', 'timer', '螢幕旋鈕顯示什麼', '時鐘、音量、正在播的歌、溫度，或你的圖片'], ['base-light', 'sun', '底座燈光', '設定底座燈光顏色，或跟著溫度、音量自動變色'], ['page', 'app-window', '這組按鍵', '改名字、分頁、刪除，或打開某個程式就自動換過來'], ['sets', 'layers', '快速面板', '開發、AI、監控、上班、遊戲，15 顆一次排好；也能存自己的'], ['wall', 'video', '十五屏拼圖牆', '圖片或影片拼滿 15 個按鍵螢幕，可以好幾面輪流'], ['rest', 'timer', '待機畫面', '停手一會兒，按鍵就改成顯示溫度、使用率、網速或時間'], ['bright', 'sun', '螢幕亮度和方向', '按鍵、旋鈕和電腦的螢幕，太久沒用自動變暗'], ['arrange', 'layout-grid', '排模組位置', '讓圖上的位置和你桌上的一樣']];
function refresh() {
  $('app').className = `${ui.adv ? 'adv' : 'easy'} ${ui.mode} ${connected ? '' : 'down'} ${recording ? 'recording' : ''} ${layout.standing ? 'standing' : ''}`;
  const modeButton = (mode, name, text) => `<button data-do="mode:${mode}" aria-pressed="${ui.mode === mode}" ${connected ? '' : 'disabled'}>${icon(name, 19)}${text}</button>`;
  $('modes').innerHTML = modeButton('edit', 'pen-line', '改設定') + modeButton('try', 'hand', '試按看看');
  for (const button of document.querySelectorAll('.lvl button')) button.setAttribute('aria-pressed', String(button.dataset.do === `level:${ui.adv ? 'adv' : 'easy'}`));
  $('undo').disabled = !undoStack.length || trying() || !connected;
  $('say').textContent = !config ? '' : trying() ? `直接按、轉、推。只在這個畫面裡模擬，不會動到你的電腦${ui.tryPage === config.active_profile_id ? '' : `（現在換到「${pageName(page())}」這組）`}` : ui.view === 'arrange' ? '拖著模組換位置，放到亮點上。拖出底座就是拿下來' : ui.view === 'module' && ui.placing ? `點一個亮點，放下${MODULES[ui.placing].name}` : '點一顆就能改；拖按鍵到另一顆就互換，拖模組的邊框可以換位置';
  $('signal').classList.toggle('ok', connected);
  const count = Object.keys(MODULES).filter(m => connectedModels().has(m)).length;
  $('connection').textContent = !connected ? '引擎沒開' : !devicesKnown ? '無法確認模組' : native ? `${count} 個模組已接上` : `虛擬體驗，模擬 ${count} 個模組`;
  const alerts = [];
  if (connected && !devicesKnown) alerts.push('暫時偵測不到模組的狀態，不代表沒有接上。會自動再試，已存好的設定不受影響。');
  if (connected && trayPaused) alerts.push('控制暫停中，真的按下按鍵不會有反應。');
  if (connected && protectedMode) alerts.push('編輯保護開著，真的按下按鍵不會執行動作。可以在「進階 → 電腦與引擎」關掉。');
  if (connected && refresh.official) alerts.push('官方軟體也在執行，按鍵可能會重複反應。');
  $('alert').textContent = alerts.join(' '); $('alert').hidden = !alerts.length;
  const none = connected && devicesKnown && !count && !layout.shown.length && !ui.placing && ui.view !== 'arrange';
  $('notice').hidden = connected && !none;
  const notice = !connected ? (refresh.started ? '<h2>背景引擎沒有在執行</h2><p>按鍵現在不會有反應，你存好的設定都還在。請重新打開 MasterHub，這裡會自己接上。</p><button class="main" data-do="reconnect">重新連線</button>' : '<h2>正在連接…</h2>') : '<h2>還沒找到你的模組</h2><p>把底座的 USB 線接上電腦，模組壓到底。這裡會自己更新。</p><button class="main" data-do="view:arrange">先放模組上來預覽</button>';
  if ($('notice').drawn !== notice) { $('notice').innerHTML = notice; $('notice').drawn = notice; }
  if (config) { renderPages(); buildDeck(); paintDeck(); }
}
function renderPages() {
  const list = $('profiles'), current = document.activeElement === list ? list.value : null;
  list.replaceChildren(...setsOf(config).map(p => make('option', { value: p.id, textContent: pageName(p) })), make('option', { value: '', textContent: '＋ 新增一組' }));
  list.value = setOf(config, pageId()); list.disabled = !connected || trying() || recording; if (current !== null) list.focus();
  const nav = ([view, name, text]) => `<button class="nav" data-do="view:${view}" ${ui.view === view && !trying() ? 'aria-current="true"' : ''}>${icon(name, 19)}${text}</button>`;
  const put = (id, html) => { if ($(id).drawn !== html) { const focus = document.activeElement?.closest(`#${id}`) && document.activeElement.dataset.do; $(id).innerHTML = html; $(id).drawn = html; if (focus) [...$(id).querySelectorAll('[data-do]')].find(e => e.dataset.do === focus)?.focus(); } };
  put('side-pages', `<h3>按鍵組</h3>${setsOf(config).map(p => `<button class="pg" data-do="page:${esc(p.id)}" ${p.id === setOf(config, pageId()) ? 'aria-current="true"' : ''}>${miniDeck(p.bindings)}<span><b>${esc(pageName(p))}</b><small>${p.match_process ? `打開 ${esc(p.match_process)} 時` : '自己選'}</small></span></button>`).join('')}<button class="nav" data-do="page:">${icon('plus', 19)}新增一組</button>`);
  const pages = pagesOf(config, pageId());
  $('leaves').hidden = ui.view === 'arrange' && !trying();
  if (ui.clearing && ui.clearing.page !== pageId()) ui.clearing = null;
  if (ui.clearing && !trying()) put('leaves', `<span class="ask" role="alert">${ui.clearing.set ? `刪除「${esc(pageName(pages[0]))}」整組${pages.length > 1 ? `，共 ${pages.length} 頁` : ''}？` : `清空${pages.length > 1 ? `第 ${pages.findIndex(p => p.id === pageId()) + 1} 頁` : '這一頁'}的 15 顆鍵？${pages.length > 1 ? '換頁用的鍵也會清掉。' : ''}`}</span><button class="danger" data-do="${ui.clearing.set ? 'setyes' : 'clearyes'}">${ui.clearing.set ? '刪除' : '清空'}</button><button data-do="clearno">不要</button>`);
  else put('leaves', `${pages.length > 1 ? pages.map((p, i) => `<button data-do="leaf:${esc(p.id)}" aria-label="第 ${i + 1} 頁" ${p.id === pageId() ? 'aria-current="page"' : ''}>${i + 1}</button>`).join('') : ''}${!trying() && pages.length < MAX_PAGES ? `<button class="more" data-do="leafadd">${icon('plus', 16)}加一頁</button>` : ''}${trying() ? '' : `<button class="more" data-do="clear">${icon('eraser', 16)}清空這一頁</button>${pages[0].id !== pageId() ? `<button class="more" data-do="leafdrop">${icon('trash-2', 16)}刪除這一頁</button>` : ''}${setsOf(config).length > 1 ? `<button class="more" data-do="setdrop">${icon('trash-2', 16)}刪除這一組</button>` : ''}`}`);
  const models = connectedModels();
  put('side-modules', [BASE, ...Object.keys(MODULES)].map(m => `<li><i class="dot ${devicesKnown && models.has(m) ? 'ok' : ''}"></i>${MODULES[m]?.name || '底座'}<span>${m}　${stateText(m)}</span></li>`).join(''));
  put('side-tools', TOOLS.map(nav).join(''));
}

/* ---------- the panel ---------- */
const untried = model => UNTRIED[model] ? `<p class="tip">${UNTRIED[model]}</p>` : '';
const head = (title, text = '', back = 'view:home') => `<header>${back && !ui.adv ? `<button class="back" data-do="${back}">${icon('arrow-left', 18)}返回</button>` : ''}<h2 tabindex="-1">${title}</h2>${text ? `<p>${text}</p>` : ''}</header>`;
// A field that is taken away can still report a change; `drawing` tells that it is from an older panel.
let drawing = 0;
/** Draws the part of the panel that depends on the settings. `top`: start from the top again. */
function renderPanel(top = false) {
  if (!config || recording) return;
  drawing++;
  const tool = !trying() && $('tools').querySelector(`[data-view="${ui.view}"]`);
  $('tools').hidden = !tool; $('dynamic').hidden = !!tool;
  for (const section of $('tools').querySelectorAll('[data-view]')) section.hidden = section !== tool;
  if (tool) { if (ui.view === 'page') renderPageTool(); if (ui.view === 'computer') renderTest(); $('dynamic').replaceChildren(); }
  else {
    const active = document.activeElement, focus = active?.closest('#dynamic') && (active.dataset.do ? `[data-do="${CSS.escape(active.dataset.do)}"]` : active.dataset.field ? `[data-field="${active.dataset.field}"]` : '');
    const scroll = $('panel').scrollTop, box = $('dynamic');
    if (trying()) renderTry(box); else ({ control: renderControl, which: renderWhich, sets: renderSets, empty: renderEmpty, arrange: renderArrange, module: renderModule, wall: renderWall, rest: renderRest, bright: renderBright, 'base-light': renderBaseLight }[ui.view] || renderHome)(box);
    fillPictures(box); $('panel').scrollTop = scroll;
    if (focus) box.querySelector(focus)?.focus({ preventScroll: true });
  }
  if (top) $('panel').scrollTop = 0;
}
function renderHome(box) {
  box.innerHTML = head('想改什麼？', '點左邊圖上的任何一顆，就能直接改它。', '') + `<div class="homes">${HOMES.map(([view, name, title, text]) => `<button class="big" data-do="${view.includes(':') ? view : `view:${view}`}"><span class="pic">${icon(name, 30)}</span><span><b>${title}</b><small>${text}</small></span></button>`).join('')}</div>`;
}
const pickButtons = models => models.map(m => `<h3>${MODULES[m].name}</h3><div class="row-buttons">${[...Array(MODULES[m].count).keys()].map(i => { const id = cid(m, i); return `<button data-do="select:${id}">${esc(find(id)?.label || controlName(id))}</button>`; }).join('')}</div>`).join('');
function renderWhich(box) { box.innerHTML = head('點圖上的任何一顆', '按鍵、旋鈕、滾輪都可以。也可以從下面挑。') + pickButtons(Object.keys(MODULES).filter(m => connectedModels().has(m) || layout.shown.includes(m))); }
const ownPicture = b => images.get(b?.picture) ? b.picture : '';
const shownIn = faces => slot => { const one = faces?.find(f => f.slot === slot); return one ? values.get(valueName(one.face)) || 'dark' : undefined; };
/** The values that can be chosen in the panel now, or that the quick panels there show. */
const choiceFaces = () => trying() ? [] : ui.view === 'control' && (ui.side === 'face' && ui.sel?.startsWith('M4315') || ui.sel === 'M131E:0') ? KEY_FACES.map(([face]) => ({ face })) : ui.view !== 'sets' ? [] : ui.trial ? ui.trial.key_faces : [...PANELS.flatMap(p => panelKeys(p).key_faces), ...(config.panels || []).flatMap(p => p.key_faces || [])];
/** What starts Orca on this computer, or undefined. */
const orcaProgram = async () => { await quietly(loadApps()); return apps?.find(app => app.name.trim().toLowerCase() === 'orca')?.program; };
function renderSets(box) {
  if (ui.trial) return renderTrial(box);
  const row = (go, name, hint, bindings, faces) => `<button class="set" data-do="${go}">${miniDeck(bindings, shownIn(faces), ownPicture)}<span><b>${esc(name)}</b><small>${esc(hint)}</small></span></button>`, mine = config.panels || [];
  box.innerHTML = head('快速面板', '15 顆鍵一次排好。點一個先看清楚，不會馬上換掉；旋鈕、滾輪和推桿都不變。') + PANELS.map((p, i) => { const { bindings, key_faces } = panelKeys(p); return row(`panel:${i}`, p.name, p.hint, bindings, key_faces); }).join('') +
    `<div class="block"><h3>我的面板</h3>${mine.map(p => row(`mine:${p.id}`, p.name, '你自己存的', p.bindings, p.key_faces)).join('')}<p>${isBlank() ? '這一頁是空的，排好之後就能存成自己的面板。' : '把現在這一頁的 15 顆鍵存起來，之後在任何一頁都能一鍵套用。'}</p>${isBlank() ? '' : `<label class="field">取個名字<input id="panel-name" maxlength="40" value="${esc(ui.naming ?? pageName(page()))}" autocomplete="off"></label><div class="row-buttons"><button class="main" data-do="panelsave">${icon('bookmark', 18)}存成我的面板</button></div>`}</div>
    <div class="block"><h3>其他現成的</h3>${SETS.map((set, i) => row(`set:${i}`, set.name, set.hint, setBindings(set), set.faces)).join('')}</div><p class="tip">直播那一組要先連上 OBS 才有作用。<button data-do="links">去連線</button></p>`;
}
/** Everything that a panel would put on the keys, before anything is changed. */
function renderTrial(box) {
  const { name, hint, id, bindings, key_faces } = ui.trial, own = id && config.panels?.some(p => p.id === id), pages = pagesOf(config, pageId()), full = pages.length >= MAX_PAGES;
  const keys = [...Array(15).keys()].map(i => { const face = key_faces.find(f => f.slot === i)?.face, b = bindings.find(b => b.control_index === i && !b.gesture), wrong = b && problem(b.action, config); return `<li><b>${esc(face ? faceName(face) : b?.label || '空的')}</b><span>${face ? '一直顯示。' : ''}${b ? `按下去：${wrong ? '還要自己選' : esc(describe(b.action, config, 'M4315'))}` : face ? '按下去沒有動作' : ''}</span></li>`; });
  const open = bindings.filter(b => problem(b.action, config)).map(b => b.label);
  box.innerHTML = `<header><button class="back" data-do="trialback">${icon('arrow-left', 18)}看別的</button><h2 tabindex="-1">${esc(name)}</h2><p>${esc(hint)}。現在只是預覽，還沒有換掉任何按鍵。</p></header><div class="trial">${miniDeck(bindings, shownIn(key_faces), ownPicture)}</div>
    <div class="row-buttons"><button class="main" data-do="trialover">蓋掉這一頁</button><button data-do="trialadd" ${full ? 'disabled' : ''}>加成新的一頁</button></div><p class="soft">${full ? `一組最多 ${MAX_PAGES} 頁，已經滿了。` : `加成新的一頁：現在的按鍵都留著。換頁時，按住右下角的鍵是下一頁，按住左下角的鍵是上一頁。`}</p>
    ${open.length ? `<p class="tip">套用後，還要點這幾顆選一下才能用：${esc(open.join('、'))}。</p>` : ''}<h3>15 顆鍵各做什麼</h3><ol class="keys">${keys.join('')}</ol>
    ${own ? `<div class="block"><label class="field">面板的名字<input id="panel-name" maxlength="40" value="${esc(ui.naming ?? name)}" autocomplete="off"></label><div class="row-buttons"><button data-do="panelname:${id}">改名字</button><button class="danger" data-do="paneldrop:${id}">刪掉這個面板</button></div></div>` : ''}`;
}
/** Brings the values in the panel up to date without drawing it again, which would disturb whoever uses it. */
async function freshChoices() {
  if (!config || !connected || document.hidden || !choiceFaces().length) return;
  await loadValues(true); let bare = false;
  for (const place of $('dynamic').querySelectorAll('[data-picture^="value:"]')) { const name = values.get(place.dataset.picture.split(':').slice(1, -1).join(':')); if (name && name !== place.dataset.picture) { place.dataset.picture = name; place.replaceChildren(); } }
  for (const button of $('dynamic').querySelectorAll('.looks button')) bare ||= !button.querySelector('foreignObject,g');
  fillPictures($('dynamic')); if (bare && !freshChoices.again) { freshChoices.again = true; renderPanel(); freshChoices.again = false; }
}
setInterval(() => quietly(freshChoices()), 4000);
async function tryOn(trial) { ui.trial = trial; ui.naming = null; renderPanel(true); await quietly(loadImages()); await quietly(loadValues(true)); if (ui.trial === trial && ui.view === 'sets') renderPanel(); }
/** Puts a key that leads to another page here: on its own if there is room, otherwise for holding it down. */
function wayTo(p, slot, go) {
  const mine = p.bindings.filter(b => b.model === 'M4315' && b.control_index === slot), { short, make: action } = ACTIONS[go === 'next' ? 'page-next' : 'page-prev'];
  if (mine.some(b => b.action.type === 'key_page' && b.action.go === go)) return;
  const taken = mine.length || p.key_faces?.some(f => f.slot === slot); if (mine.some(b => b.gesture === 'long_press')) return;
  p.bindings.push({ model: 'M4315', control_index: slot, ...taken ? { gesture: 'long_press' } : {}, label: short, action: action(), awaiting_import_consent: false });
}
async function putPanel(adds) {
  const { trial } = ui, at = config.active_profile_id; await trial.ready; if (ui.trial !== trial || at !== config.active_profile_id) return;
  const { name, bindings, key_faces } = trial, pages = pagesOf(config, config.active_profile_id), set = setOf(config, config.active_profile_id); if (adds && pages.length >= MAX_PAGES) return;
  const fill = p => { p.bindings = [...p.bindings.filter(b => b.model !== 'M4315'), ...structuredClone(bindings)]; if (key_faces.length) p.key_faces = structuredClone(key_faces); else delete p.key_faces; };
  let number = pages.length + 1; while (config.profiles.some(p => p.id === `${set}-${number}`)) number++;
  change(next => {
    if (!adds) return fill(pageOf(next));
    const last = next.profiles.find(p => p.id === pages.at(-1).id), added = { id: `${set}-${number}`, name: `${pageName(pages[0])} ${pages.length + 1}`, match_process: null, bindings: [], page_of: set };
    fill(added); wayTo(added, 10, 'previous'); wayTo(added, 14, 'next'); wayTo(last, 14, 'next'); next.profiles.push(added); sharePages(next, next.active_profile_id); next.active_profile_id = added.id;
  }, { raw: true, select: adds });
  ui.trial = null; ui.sel = null; goTo(ui.adv ? 'sets' : 'home'); quietly(loadImages()); refreshValues(); toast(adds ? `「${name}」加成第 ${pages.length + 1} 頁了，按「復原」可以拿掉` : `這一頁換成「${name}」了，按「復原」可以改回來`);
}
function savePanel() {
  const name = $('panel-name').value.trim(), p = pageOf(config), old = config.panels?.find(one => one.name === name); if (!name) return toast('先取個名字');
  if (!old && (config.panels?.length || 0) >= MOST_PANELS) return toast(`最多存 ${MOST_PANELS} 個，請先刪掉不用的`);
  // The parts of a sequence are put in, so that the panel stays whole when the library changes.
  const bindings = structuredClone(p.bindings.filter(b => b.model === 'M4315')); for (const b of bindings) if (b.action.steps) b.action.steps = unpack(b.action.steps, config.snippets);
  const panel = { id: old?.id || `panel-${Date.now().toString(36)}`, name, bindings, ...p.key_faces ? { key_faces: structuredClone(p.key_faces) } : {} };
  change(next => { next.panels = [...(next.panels || []).filter(one => one.id !== panel.id), panel]; }, { raw: true }); ui.naming = null; renderPanel(); toast(old ? `「${name}」更新成現在這一頁了` : `存成「${name}」了，在任何一頁都能套用`);
}
/** Whether no key with a screen has anything on the page that is shown. */
const isBlank = () => { const p = rawPage(); return !p?.key_faces?.length && !p?.bindings.some(b => b.model === 'M4315'); };
function clearKeys() {
  if (ui.clearing?.page !== config.active_profile_id || ui.clearing.set) return refresh();
  closeCut(); ui.clearing = null; ui.sel = null; ui.pending = null; ui.picking = false; ui.step = null;
  change(next => { const p = pageOf(next); p.bindings = p.bindings.filter(b => b.model !== 'M4315'); delete p.key_faces; }, { raw: true });
  goTo('empty'); toast('15 顆都清空了，按「復原」可以拿回來');
}
function renderEmpty(box) {
  const big = (go, name, title, text) => `<button class="big" data-do="${go}"><span class="pic">${icon(name, 30)}</span><span><b>${title}</b><small>${text}</small></span></button>`;
  box.innerHTML = head(isBlank() ? '這一頁是空的，要怎麼排？' : '重新排這一頁', '旋鈕、滾輪、推桿和燈光都沒有動。') + `<div class="homes">${big('select:M4315:0', 'hand', '自己排', '從左上角第一顆開始，點哪顆改哪顆')}${big('view:sets', 'layers', '套用快速面板', '15 顆一次排好，套用前可以先看')}${pagesOf(config, pageId()).length > 1 ? big('leafkeys', 'chevrons-left', '放回換頁用的鍵', '左下角是上一頁，右下角是下一頁') : ''}</div>`;
}
const turnButton = (model, cls = '') => `<button class="${cls}" data-do="rotate:${model}">${icon('rotate-cw', 16)}轉方向</button>`;
function renderModule(box) {
  const m = ui.module, { name } = MODULES[m], turn = (ui.placing ? place : layout.at[m])?.[2] ?? 0, { w, h } = sizeOf(m, turn), here = connectedModels().has(m), on = layout.shown.includes(m), room = freePlace(layout, m);
  box.innerHTML = head(name, `${stateText(m)}${on ? here ? '，已排在底座上。' : '，正在底座上預覽。' : '，還沒排在底座上。'}`) +
    (ui.placing ? `<div class="block"><h3>選一個位置</h3><p>亮點是接口對得上的位置。點一下，或用方向鍵移動、按 Enter 放下。它要佔 ${w} × ${h} 格。</p>${room ? '' : `<p class="tip warn">現在沒有接得上的空位。點想放的位置，就能和那裡的模組交換。</p>`}<p id="place-note" role="status">${placeNote()}</p><div class="row-buttons">${room ? '<button class="main" data-do="room">放到空位</button>' : ''}${turnButton(m)}${on ? '<button data-do="cancel">不移動了</button>' : ''}</div></div>`
      : `<p class="soft">方向：${turnName(turn)}</p><div class="row-buttons"><button data-do="place:${m}">換位置</button>${turnButton(m)}<button data-do="off:${m}">拿下來</button></div>`) +
    untried(m) + (native && here && HAS_SCREEN.includes(m) ? '<p class="soft">MasterHub 接手後，裝置的螢幕會先變黑，這是正常的。</p>' : '') +
    `<div class="block"><h3>${here ? '設定這個模組' : '沒接上也能先設定、試按'}</h3>${pickButtons([m]).replace(/<h3>.*?<\/h3>/, '')}</div>` +
    (HAS_SCREEN.includes(m) ? turnBox(m) : '') +
    (here || !devicesKnown ? '' : `<div class="block"><h3>怎麼接上？</h3><ul class="bullets"><li>把${name}放到底座的空位，壓到底。</li><li>看看模組有沒有亮燈，這裡會自己更新。</li><li>還是沒反應，就把底座的 USB 線拔掉再接一次。</li></ul></div>`);
}
const knowsPlaces = () => Object.keys(places).length > 0;
function renderArrange(box) {
  const off = Object.keys(MODULES).filter(m => !layout.shown.includes(m)), on = Object.keys(MODULES).filter(m => layout.shown.includes(m)), row = (m, buttons) => `<li class="${layout.shown.includes(m) ? 'tall' : ''}"><span><b>${MODULES[m].name}</b><small>${layout.shown.includes(m) ? `${STATES[stateOf(m)][1]}，${turnName(layout.at[m][2])}` : stateText(m)}</small></span><span class="gap"></span>${buttons}</li>`;
  box.innerHTML = head('排模組位置', knowsPlaces() ? '接上的模組會自動照實際的位置和方向擺好，移動後幾秒內就會更新，不用自己排。沒接上的也可以放上來預覽。' : '讓圖上的位置和你桌上的一樣。沒接上的也可以放上來預覽。按鍵的設定不會跟著變。') +
    `<h3>底座怎麼放？</h3><div class="seg" role="group"><button data-do="base:lying" aria-pressed="${!layout.standing}">橫放</button><button data-do="base:standing" aria-pressed="${layout.standing}">直放</button></div>
    <div class="block"><h3>在底座上</h3><ul class="plain">${on.map(m => row(m, `<button class="line" data-do="place:${m}">換位置</button>${turnButton(m, 'line')}<button class="line" data-do="off:${m}">拿下來</button>`)).join('') || '<li>底座是空的。</li>'}</ul></div>
    ${off.length ? `<div class="block"><h3>不在底座上</h3><ul class="plain">${off.map(m => row(m, `<button class="line" data-do="put:${m}">放上去</button>`)).join('')}</ul></div>` : ''}
    <div class="row-buttons"><button class="main" data-do="view:home">完成</button><button data-do="layout:back" ${layoutBefore && JSON.stringify(layoutBefore) !== JSON.stringify(layout) ? '' : 'disabled'}>取消這次調整</button><button data-do="layout:default">${knowsPlaces() ? '照實際位置重排' : '回到預設'}</button></div>
    <p class="tip ${layoutStored ? '' : 'warn'}">${layoutStored ? knowsPlaces() ? '如果和桌上不一樣，可以自己拖；下次真的移動那個模組時，會再照實際位置擺。' : '現在讀不到模組在底座的哪裡，所以由你來排。位置只記在這個瀏覽器裡，不會寫進設定檔或裝置。' : '這個瀏覽器不讓網頁記東西，關掉視窗後位置會回到預設。'}</p><p class="soft">模組只能放在接口對得上的位置，也只轉得到裝得上的方向。接口位置是照別人量的資料推算的，和你的底座不一樣時，以真的為準。底座改成直放時，模組會跟著一起轉。</p>`;
}

const needs = block => block?.app && integrations?.[block.app.toLowerCase()]?.state !== 'ready' ? `要先連上 ${block.app}` : '';
function tiles(current) {
  const step = ui.step === 'add', all = Object.values(ACTIONS).filter(b => b.id === 'sequence' ? ui.adv && !step : b.id !== 'alternate' || !step);
  const tile = b => `<button class="tile" data-do="choose:${b.id}" ${step ? '' : `draggable="true" data-drag="${b.id}"`} data-find="${b.name}${b.group}${b.app || ''}" aria-pressed="${!step && blockOf(current?.action) === b}">${blockChip(b, 42)}<span>${b.name}${needs(b) ? `<small>${needs(b)}</small>` : ''}</span></button>`;
  return [...new Set(all.map(b => b.group))].map(g => { const list = all.filter(b => b.group === g), grid = `<div class="tiles">${list.map(tile).join('')}</div>`; return list[0].app ? `<details class="group"><summary>${g}</summary>${grid}</details>` : `<div class="group"><h3>${g}</h3>${grid}</div>`; }).join('');
}
function filterTiles() {
  const q = ui.query.trim().toLowerCase(); let shown = 0;
  for (const group of $('dynamic').querySelectorAll('.group')) {
    let any = false; for (const tile of group.querySelectorAll('.tile')) { tile.hidden = !tile.dataset.find.toLowerCase().includes(q); any ||= !tile.hidden; }
    group.hidden = !any; shown += any; if (group.tagName === 'DETAILS' && q) group.open = true;
  }
  $('none').hidden = shown > 0;
}
const picker = (current, title) => `<div class="block"><h3>${title}</h3><label class="find">${icon('search', 18)}<input id="find" data-field="find" placeholder="找動作，例如：音樂" value="${esc(ui.query)}" aria-label="找動作"></label>${tiles(current)}<p id="none" hidden>找不到這個動作。換個說法試試，例如「音樂」或「截圖」。</p></div>`;

/** What a fader is for, as the first question. */
function faderChoice(b) {
  const { action } = ui.pending || b || {}, app = action?.target?.NamedApp, now = !slides(action) ? '' : action.type === 'set_brightness' ? 'light' : app !== undefined ? 'app' : { DefaultOutput: 'out', DefaultInput: 'in' }[action.target] || '';
  return `<h3 id="fader-title">這根推桿管什麼？</h3><div class="tiles faces" role="group" aria-labelledby="fader-title">${[['out', '電腦的聲音'], ['in', '麥克風'], ['app', app ? esc(app) : '某一個程式的聲音'], ['light', '電腦螢幕亮度']].map(([what, text]) => `<button class="tile" data-do="fader:${what}" aria-pressed="${now === what}">${text}</button>`).join('')}</div><p class="soft">推到哪裡就是多少：推到一半是 50%，推到頂是 100%。五根可以各管一個程式。${b && !slides(b.action) ? '現在這個動作和位置無關，推一次只做一次。' : ''}</p>`;
}
/** What the dial shows while nobody moves it. */
function dialChoice(face) {
  const now = page().dial || (face?.picture || cut?.id === 'M131E:0' ? 'own' : 'icon'), degrees = /temperature/.test(now), graphics = /^gpu|temperatures/.test(now);
  const speed = page().marquee_speed || 'normal';
  const marqueeBox = now === 'now_playing'
    ? `<h3 id="marquee-title">長歌名跑馬燈速度</h3><div class="seg" role="group" aria-labelledby="marquee-title">${[['slow', '慢速'], ['normal', '適中'], ['fast', '快速'], ['off', '不捲動']].map(([val, text]) => `<button data-do="marquee:${val}" aria-pressed="${speed === val}">${text}</button>`).join('')}</div><p class="soft">左邊的圖和旋鈕上的畫面同步。沒有在播歌時，會顯示動作的圖示。</p>`
    : '';
  return `<h3 id="dial-title">平常顯示什麼？</h3><div class="tiles faces" role="group" aria-labelledby="dial-title">${[['icon', '動作的圖示'], ['own', '自己的圖片']].map(([kind, text]) => `<button class="tile" data-do="dial:${kind}" aria-pressed="${now === kind}">${text}</button>`).join('')}</div>${faceTiles('dial', now, DIAL_FACES)}${marqueeBox}
  <p class="soft">轉動時會直接顯示目前音量，例如 45%；停手 1.5 秒就回到平常的樣子。${degrees ? ' 溫度大約兩秒更新一次，80 度以上變橘色，90 度以上變紅色。' : ''}${graphics ? ' 顯示卡目前只讀得到 NVIDIA 的。' : ''}${degrees || graphics ? ' 讀不到的會顯示「--」。' : ''}</p>${now === 'weather' ? weatherBox() : ''}${config.profiles.length > 1 ? '<div class="row-buttons"><button data-do="dialall">每一組按鍵都這樣顯示</button></div>' : ''}`;
}
/** Everything that can be shown, as it would look. `go`: what a tile does. */
function faceTiles(go, now, faces) {
  const plain = { temperatures: 'monitor', now_playing: 'music' }, look = face => { const picture = values.get(valueName(face)); return `<svg width="64" height="64" viewBox="0 0 72 72" aria-hidden="true"><rect width="72" height="72" fill="#111015"/>${plain[face] ? `<g transform="translate(18 18) scale(1.5)" fill="none" stroke="#b4b0bd" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICONS[plain[face]]}</g>` : picture ? `<foreignObject width="72" height="72" data-picture="${esc(picture)}"></foreignObject>` : ''}</svg>`; };
  return FACE_GROUPS.map(([title, group]) => { const some = group.filter(face => faces.some(([kind]) => kind === face)); return some.length ? `<h4>${title}</h4><div class="looks" role="group" aria-label="${title}">${some.map(face => `<button data-do="${go}:${face}" aria-pressed="${face === now}">${look(face)}<span>${faceName(face).replace('額度：', ' ').replace(' Code 在做什麼', ' 狀態').replace(' 在做什麼', ' 狀態')}</span></button>`).join('')}</div>` : ''; }).join('');
}
const valueOf = id => { const { model, index } = parseCid(id); return model === 'M4315' && page().key_faces?.find(f => f.slot === index)?.face || ''; };
/** The two things that a key with a screen has: what it shows, and what it does. */
function keySides(id) {
  const now = valueOf(id), press = find(`${id}:press`) || find(id), side = (which, picture, title, text) => `<button data-do="side:${which}" aria-pressed="${ui.side === which}">${picture}<span><b>${title}</b><small>${esc(text)}</small></span></button>`, blank = `<span class="blank">${icon('plus', 18)}</span>`;
  const shown = now ? values.get(valueName(now)) : '';
  return `<div class="sides" role="group" aria-label="要設定什麼">${side('face', shown ? `<svg class="chip" width="42" height="42" viewBox="0 0 72 72" aria-hidden="true"><foreignObject width="72" height="72" data-picture="${esc(shown)}"></foreignObject></svg>` : find(id) && !now ? chip(find(id), 42, null, pictureOf(id)) : blank, '平常顯示什麼', now ? faceName(now) : find(id) ? find(id).picture ? '自己的圖片' : '動作的圖示' : '還沒設定')}${side('do', press ? blockChip(blockOf(press.action), 42) : blank, '按一下做什麼', press ? describe(press.action, config, 'M4315') : '還沒設定')}</div>`;
}
/** What a key with a screen shows: the picture of its action, or a value of this computer. */
function keyChoice(id) {
  const now = valueOf(id), b = find(id);
  return `<div class="block"><h3>平常顯示什麼？</h3><button class="now" data-do="face:" aria-pressed="${!now}">${b ? chip(b, 42, null, pictureOf(id)) : `<span class="blank">${icon('image', 20)}</span>`}<span><b>動作的圖示或自己的圖片</b><small>${now ? '不顯示數值，換回圖示' : b ? '現在用的是這個，圖片在下面改' : '先選「按一下做什麼」，就會有圖示'}</small></span></button>${faceTiles('face', now, KEY_FACES)}<p class="soft">數值會一直顯示在這顆鍵上，按下去還是做原本設定的事。讀不到的會顯示「--」；AI 額度大約五分鐘更新一次。</p>${now === 'weather' ? weatherBox() : ''}</div>`;
}
/** Which place the weather is for. Nothing is asked from the internet before there is one. */
function weatherBox() {
  if (weather === undefined) { quietly(loadWeather()); return '<div class="card"><h3>哪裡的天氣？</h3><p>正在讀…</p></div>'; }
  const own = weather && !PLACES.some(p => p.name === weather.name), search = elsewhere || own;
  return `<div class="card"><h3>哪裡的天氣？</h3><label class="field">地點<select id="weather-place"><option value="">不查天氣</option>${PLACES.map(({ name }) => `<option ${!search && weather?.name === name ? 'selected' : ''}>${name}</option>`).join('')}<option value="other" ${search ? 'selected' : ''}>其他地方…</option></select></label>${search ? `${own ? `<p>現在是：<b>${esc(weather.name)}</b></p>` : ''}<div class="find-place"><label class="field">城市名稱<input id="weather-name" data-field="weather-name" maxlength="60" placeholder="例如：東京、Osaka"></label><button data-do="weatherfind">查詢</button></div>${found ? found.length ? `<div class="tiles faces">${found.map((p, i) => `<button class="tile" data-do="weatherpick:${i}">${esc(p.name)}<small>${esc(p.area)}</small></button>`).join('')}</div>` : '<p>找不到，換英文名稱再試一次。</p>' : ''}` : ''}<p class="soft">選了地點才會連網：有畫面在顯示天氣時，大約每 20 分鐘問一次，只送出那個地點的大約座標。資料來源：Open-Meteo.com（CC BY 4.0）。</p></div>`;
}
async function loadWeather() { weather = (await api('weather')).place; renderPanel(); }
async function setWeather(place) {
  try { weather = (await api('weather', 'PUT', { place })).place; elsewhere = false; found = null; toast(place ? `天氣改成「${place.name}」了，幾秒後就會顯示` : '不查天氣了'); } catch (error) { toast(error.detail || error.message); }
  renderPanel(); setTimeout(() => { pollActivity(); refreshValues(); }, 2500);
}
document.addEventListener('change', event => {
  if (event.target.id !== 'weather-place') return;
  const { value } = event.target; found = null; elsewhere = value === 'other';
  if (elsewhere) renderPanel(); else setWeather(PLACES.find(p => p.name === value) || null);
});
document.addEventListener('keydown', event => { if (event.target.id === 'weather-name' && event.key === 'Enter') { event.preventDefault(); DO.weatherfind(); } });
/** For pictures that stand askew on the real thing: how they are turned before they are sent. */
const pictureTurn = model => config.picture_turns?.find(t => t.model === model)?.turns ?? null;
function turnBox(model) {
  const own = pictureTurn(model), now = own ?? activity.panels.find(p => p.model === model)?.turns ?? 0, choices = [['auto', '自動'], [0, '不轉'], [1, '90 度'], [2, '180 度'], [3, '270 度']];
  return `<div class="card"><h3>${model === 'M4315' ? '15 鍵螢幕' : '螢幕旋鈕'}的圖歪了？</h3><p class="soft">平常會照模組裝的方向自動轉正。實際看到的圖還是歪的，才需要按這裡；只改裝置上的圖，左邊的預覽一直是正的。</p><div class="row-buttons"><button class="main" data-do="picturn:${model}:${(now + 1) % 4}">${icon('rotate-cw', 16)}圖片轉 90 度</button>${own === null ? '' : `<button data-do="picturn:${model}:auto">回到自動</button>`}</div>${ui.adv ? `<div class="seg" role="group" aria-label="圖片轉幾度">${choices.map(([n, text]) => `<button data-do="picturn:${model}:${n}" aria-pressed="${(own ?? 'auto') === n}">${text}</button>`).join('')}</div>` : ''}<p>現在：${own === null ? '自動' : '自己設定'}，轉了 ${now * 90} 度</p></div>`;
}
/** A useful start: the time in the middle, the processor on the left, the graphics card on the right. */
const restFaces = () => [[0, 'cpu_temperature'], [2, 'clock'], [4, 'gpu_temperature'], [5, 'cpu_load'], [7, 'memory'], [9, 'gpu_load'], [10, 'download'], [12, 'volume'], [14, 'upload']].map(([slot, face]) => ({ slot, face }));
const refreshValues = () => loadValues().then(paintDeck).catch(() => {});
/** What all keys show while nobody uses them. */
function renderRest(box) {
  const { resting: rest } = page(), times = [[10, '10 秒'], [30, '30 秒'], [60, '1 分鐘'], [300, '5 分鐘'], [1800, '30 分鐘']], now = rest?.seconds ?? 30;
  const pick = i => { const own = rest.faces.find(f => f.slot === i)?.face || ''; return `<label class="field">第 ${i + 1} 顆<select data-rest="${i}"><option value="">不顯示</option>${KEY_FACES.map(([face, text]) => `<option value="${face}" ${face === own ? 'selected' : ''}>${text}</option>`).join('')}</select></label>`; };
  box.innerHTML = head('待機畫面', `「${esc(pageName(page()))}」這組按鍵停手一會兒，15 個螢幕就改成顯示你選的數值。`) + `<label class="check"><input id="rest-on" type="checkbox" ${rest ? 'checked' : ''}>使用待機畫面</label>` + (rest ? `
    <label class="field">多久沒按就出現？<select id="rest-after">${[...times, ...times.some(([n]) => n === now) ? [] : [[now, `${now} 秒`]]].map(([n, words]) => `<option value="${n}" ${n === now ? 'selected' : ''}>${words}</option>`).join('')}</select></label>
    <h3>每一顆顯示什麼？</h3><p class="soft">左邊的圖就是待機時的樣子。</p><div class="rest-keys">${[...Array(15).keys()].map(pick).join('')}</div>${rest.faces.some(f => f.face === 'weather') ? weatherBox() : ''}
    <div class="row-buttons"><button data-do="restfill">幫我排好</button>${config.profiles.length > 1 ? '<button data-do="restall">每一組按鍵都這樣</button>' : ''}</div>` : '') +
    '<ul class="bullets soft"><li>第一下按鍵只會叫回平常的畫面，再按一次才執行動作。旋鈕和滾輪不受影響。</li><li>拼圖牆正在播時，先播拼圖牆。</li><li>顯示卡目前只讀得到 NVIDIA 的；讀不到的會顯示「--」。</li></ul>';
  const edit = fn => { change(next => fn(pageOf(next))); renderPanel(); refreshValues(); };
  $('rest-on').onchange = event => edit(p => { if (event.target.checked) p.resting = { seconds: 30, faces: restFaces() }; else delete p.resting; });
  if ($('rest-after')) $('rest-after').onchange = event => edit(p => { p.resting.seconds = Number(event.target.value); });
  for (const select of box.querySelectorAll('[data-rest]')) select.onchange = () => edit(p => { p.resting.faces = withFace(p.resting.faces, Number(select.dataset.rest), select.value); });
}
const movedChip = way => movedLevel(page().bindings, way) ? `<svg class="chip" width="44" height="44" viewBox="0 0 240 240" aria-hidden="true">${dialFace(movedLevel(page().bindings, way) === 'volume' ? levelReading('音量', activity.volume?.percent ?? 45) : levelReading('亮度', bright?.computer?.[0] ?? 50))}</svg>` : chip(faceFor(`M131E:0:${way}`), 44, null, pictureOf(`M131E:0:${way}`));

/** The uses of a knob: pressing it brings the next one. */
function useChoice(id) {
  const { model, index } = parseCid(id), p = rawPage(), count = modesOf(p.bindings, model, index), now = usesOn(p)(model, index), nameOf = mode => faceOf(inModes(p.bindings, () => mode).filter(b => WAYS.M032LE.includes(b.gesture)), model, index)?.label || '還沒設定';
  if (count === 1 && !faceOf(p.bindings, model, index)) return '';
  return `<h3 id="uses-title">這顆旋鈕的用途</h3>${count > 1 ? `<div class="ways" id="uses" role="group" aria-labelledby="uses-title">${[...Array(count).keys()].map(mode => `<button data-do="use:${mode}" aria-pressed="${mode === now}"><b>第 ${mode + 1} 種</b><small>${esc(nameOf(mode))}</small></button>`).join('')}</div><p class="soft">按一下旋鈕就換下一種${model === 'M131E' ? '，旋鈕的螢幕會顯示現在是哪一種' : ''}。左轉、右轉每種用途分開設定，其他動作共用。</p>` : '<p class="soft">可以讓同一顆旋鈕有好幾種用途，按一下就換下一種，例如音量、亮度輪流用。</p>'}<div class="row-buttons">${count < MAX_MODES ? `<button data-do="useadd">${icon('plus', 16)}加一種用途</button>` : ''}${count > 1 ? `<button class="danger" data-do="usedrop">刪除第 ${now + 1} 種</button>` : ''}</div>`;
}
/** Brings one use of a knob, here and on the device. */
async function showUse(id, mode) {
  const { model, index } = parseCid(id); (trying() ? pc.uses ??= {} : uses)[useKey(pageId(), model, index)] = mode; useClicks++; refresh(); renderPanel();
  if (trying()) return;
  usePosts++; try { await settled(); await api('knob-mode', 'POST', { model, control_index: index, mode }); } catch { /* the next activity tells which one it is */ } finally { usePosts--; useClicks++; }
}
/** The uses that were chosen by pressing the real knobs. */
function followUses(act) {
  let changed = false;
  for (const { model, control_index, mode } of act.knob_modes || []) {
    const id = cid(model, control_index), key = useKey(act.active_profile_id, model, control_index);
    if ((uses[key] || 0) === mode || ui.sel === id && (ui.pending || ui.picking || cut || document.activeElement?.closest('#panel') && document.activeElement.matches('input,select,textarea'))) continue;
    uses[key] = mode; changed = true;
  }
  if (changed) { refresh(); if (ui.view === 'control' && HAS_MODES.includes(parseCid(ui.sel).model)) renderPanel(); }
}
const USES = [() => volumeWays('M003K').slice(0, 2), brightnessWays, () => ['next', 'prev'].map((name, i) => ({ gesture: WAYS.M032LE[i], label: i ? '上一首' : '切歌', action: ACTIONS[name].make() }))];

function renderControl(box) {
  const id = ui.sel, { model } = parseCid(id), face = find(id), b = find(acting()), sequence = b && Array.isArray(b.action.steps), block = blockOf(b?.action);
  const ways = WAYS[model], way = ways && wayName(model, ui.way), showing = model === 'M4315' && ui.side === 'face';
  box.innerHTML = `<header>${ui.adv ? '' : `<button class="back" data-do="view:home">${icon('arrow-left', 18)}返回</button>`}<div class="idrow">${face ? chip(face, 76, null, pictureOf(id)) : `<span class="blank">${icon('plus', 26)}</span>`}<div><h2 tabindex="-1">${controlName(id)}</h2><p id="does">${way ? `${way}：` : ''}${b ? esc(describe(b.action, config, model)) : '還沒設定'}</p>${ui.adv ? `<p class="soft">${MODULES[model].name}　${model}　第 ${parseCid(id).index + 1} 個</p>` : ''}</div></div>${b ? `<button class="line wide" data-do="once">${icon('hand', 18)}在畫面上試一次${way ? `「${way}」` : ''}</button>` : ''}${b || clip?.model === model || !isEmpty(contentOf(page(), id)) ? `<div class="row-buttons">${isEmpty(contentOf(page(), id)) ? '' : `<button data-do="copykey">${icon('copy', 16)}複製這顆</button>`}${clip?.model === model ? `<button data-do="pastekey">${icon('clipboard-paste', 16)}貼上${clip.bindings[0] ? `「${esc(clip.bindings[0].label)}」` : ''}</button>` : ''}</div>` : ''}</header>
  ${awaiting(b) ? `<div class="tip warn">這是匯入的設定，還沒允許執行。請先看清楚它會做什麼。<div class="row-buttons"><button class="main" data-do="allow">我已檢查內容，允許執行</button></div></div>` : ''}
  ${devicesKnown && !connectedModels().has(model) ? '<p class="tip">這個模組還沒接上，現在只是預覽。設定會照樣存起來，接上就能用。</p>' : ''}${model === 'M005S' ? faderChoice(b) : ''}${model === 'M131E' ? dialChoice(face) : ''}${model === 'M4315' ? keySides(id) + (showing ? keyChoice(id) : '') : ''}${HAS_MODES.includes(model) ? useChoice(id) : ''}${ways && !showing ? `<h3 id="ways-title">哪個動作？</h3><div class="ways" role="group" aria-labelledby="ways-title">${ways.map(w => { const next = w === 'press' && several(id), own = !next && find(`${id}:${w}`); return `<button data-do="way:${w}" aria-pressed="${ui.way === w}">${model === 'M131E' && own ? movedChip(w) : ''}<b>${wayName(model, w)}</b><small>${own ? esc(own.action.steps ? '連續動作' : blockOf(own.action).name) : next ? '換下一種用途' : '還沒設定'}</small></button>`; }).join('')}</div>${model === 'M4315' ? '<p class="soft">只設「按一下」時按下立刻執行、零延遲；加設「長按」或「連按兩下」才會自動區分。</p>' : `<button class="line wide" data-do="whole:volume">${icon('volume-2', 18)}${model === 'M032LE' ? '整顆用來調音量（上大、下小）' : several(id) ? '這種用途用來調音量（右大、左小）' : '整顆用來調音量（右大、左小、按下靜音）'}</button><button class="line wide" data-do="whole:light">${icon('sun', 18)}${several(id) ? '這種用途' : '整顆'}用來調電腦螢幕亮度</button>`}` : ''}${untried(model)}<div id="lights"></div><div id="editor"></div>`;
  if (HAS_LIGHTS.includes(model) && !ui.pending) renderLight($('lights'), id);
  const editor = $('editor');
  const nameBox = face ? `<div class="block"><label class="field">${ways && model !== 'M4315' ? '整顆顯示的名字' : '顯示的名字'}<input id="label" data-field="label" maxlength="40" value="${esc(face.label)}" autocomplete="off"></label>${HAS_SCREEN.includes(model) ? `<label class="check"><input id="show-name" type="checkbox"${face.hide_name ? '' : ' checked'}>${model === 'M131E' ? '在圖上顯示名字' : '在按鍵的圖上顯示名字'}</label>` : ''}<p class="soft">${HAS_SCREEN.includes(model) ? `預設圖示和自己的圖片都適用，會自動更新到${MODULES[model].name}。名字太長時只會顯示前面幾個字。` : '名字會存起來，只顯示在這個畫面。'}</p></div>` : '';
  if (showing) { if (face && !valueOf(id)) { editor.innerHTML = nameBox; renderPicture(editor, face, id, null); } return; }
  if (ui.way === 'press' && several(id)) { editor.innerHTML = '<p class="tip">這顆旋鈕有好幾種用途，所以按一下就是換下一種。想讓按下做別的事，可以改用「長按」或「連按兩下」，或把用途刪到剩一種。</p>'; $('panel').querySelector('[data-do="once"]')?.remove(); return; }
  if (ui.pending) {
    const { block: chosen, adding } = ui.pending;
    editor.innerHTML = `<div class="block"><button class="back" data-do="unpend">${icon('arrow-left', 18)}換別的動作</button><div class="now">${blockChip(chosen, 42)}<span><b>${chosen.name}</b><small>還差一步，按「用這個」才會${adding ? ui.swap === null ? '加進去' : '換掉這一步' : b ? '換掉原本的設定' : '存起來'}</small></span></div><div id="fields"></div><p class="err" id="field-error" role="alert"></p><button class="main wide" data-do="accept">用這個</button></div>`;
    actionFields(() => ui.pending.action, (next, redraw) => { ui.pending.action = next; $('field-error').textContent = ''; if (redraw) renderPanel(); }, $('fields')); return;
  }
  if (!b || ui.picking || ui.step === 'add') {
    editor.innerHTML = (b ? `<button class="line wide" data-do="unpick">${icon('arrow-left', 18)}不換了</button>` : '') + picker(b, ui.step === 'add' ? ui.swap === null ? '接著要做什麼？' : `第 ${ui.swap + 1} 步要換成什麼？` : model === 'M4315' ? '按一下，要做什麼？' : way ? `${way}的時候，要做什麼？` : '動它的時候，要做什麼？') + (ui.step === 'add' ? '' : '<p class="soft">也可以把方塊直接拖到左邊的按鍵上。</p>');
    if (ui.query) filterTiles(); return;
  }
  editor.innerHTML = `<div class="block"><h3>${way ? `${way}要做的事` : '要做的事'}</h3><button class="now" data-do="repick">${blockChip(block, 42)}<span><b>${sequence ? '一次做好幾件事' : esc(block.name)}</b>${needs(block) ? `<small>${needs(block)}</small>` : ''}</span><em>換一個</em></button>${needs(block) ? `<p class="tip">還沒連上 ${block.app}，按了不會有作用。<button data-do="links">去連線</button></p>` : ''}<div id="fields"></div><p class="err" id="field-error" role="alert"></p></div>${model === 'M4315' ? '<button class="line wide" data-do="side:face">改這顆的圖示、圖片和名字</button>' : nameBox}`;
  if (!sequence) actionFields(() => find(acting()).action, (next, redraw) => {
    const wrong = problem(next, config); $('field-error').textContent = wrong; if (wrong) return;
    editAction(acting(), next); if (redraw) renderPanel(); else touchHeader();
  }, $('fields'));
  else if (ui.adv) renderSteps($('fields'));
  else $('fields').innerHTML = `<p>${b.action.steps.slice(0, 12).map(s => esc(stepText(s, config))).join(' → ') + (b.action.steps.length > 12 ? ` …共 ${b.action.steps.length} 步` : '') || '還沒有步驟'}</p><button class="line wide" data-do="level:adv">到進階改步驟</button>`;
  if (HAS_SCREEN.includes(model) && model !== 'M4315') renderPicture(editor, ui.moment && way ? faceFor(acting()) : face, pictured(), way);
  editor.append(make('div', { className: 'row-buttons' }, Object.assign(make('button', { className: 'danger', textContent: way ? `清空「${way}」` : '清空這顆' }), { onclick: () => { change(next => editControl(pageOf(next).bindings, acting(), next, all => all.splice(all.indexOf(bindingOf(all, acting(), next)), 1))); ui.picking = false; renderPanel(); toast('清空了，按「復原」可以拿回來'); } })));
}
/** After typing: the header follows without rebuilding what the user is typing in. */
function touchHeader() {
  const b = find(acting()), face = find(ui.sel); if (!b || !$('does')) return;
  $('does').textContent = `${ui.way ? `${wayName(b.model, ui.way)}：` : ''}${describe(b.action, config, b.model)}`;
  const old = $('dynamic').querySelector('.idrow .chip'); if (old) { old.outerHTML = chip(face, 76, null, pictureOf(ui.sel)); fillPictures($('dynamic')); }
  if ($('label') && document.activeElement !== $('label')) $('label').value = b.label;
  showCut();
}
/** The big picture while it is being cut, with the name as the key will show it. */
function showCut() { if ($('cut') && cut) nameOver(drawCut($('cut'), cut), nameOn(faceFor(cut.id) || { label: '' }), parseCid(cut.id).model === 'M131E', faceFor(cut.id)?.style); }

/* ---------- what an action needs to know ---------- */
/** `get` returns the action as it is now; `set(next, redraw)` takes a changed copy. */
function actionFields(get, set, box) {
  const action = get(), { id } = blockOf(action), mine = drawing, edit = (fn, redraw = false) => { if (mine !== drawing) return; const next = structuredClone(get()); fn(next); set(next, redraw); };
  const field = (text, input, name) => { input.dataset.field = name; box.append(make('label', { className: 'field', textContent: text }, input)); return input; };
  if (id === 'alternate') {
    for (const [part, text] of [['first', '第一次按'], ['second', '第二次按']]) {
      const own = make('div', { className: 'turn-part' }), select = make('select'), now = blockOf(action[part]);
      select.append(...Object.values(ACTIONS).filter(b => b.make && b.id !== 'alternate').map(b => make('option', { value: b.id, textContent: b.app ? `${b.app}：${b.name}` : b.name }))); select.value = now.id; select.dataset.field = `turn-${part}`;
      select.onchange = () => edit(next => { next[part] = ACTIONS[select.value].make(); }, true);
      own.append(make('label', { className: 'field', textContent: `${text}，做什麼？` }, select)); box.append(own);
      actionFields(() => get()[part], (next, redraw) => edit(whole => { whole[part] = next; }, redraw), own);
    }
    box.append(make('p', { className: 'soft', textContent: '按一次做第一件，再按一次做第二件，然後從頭來。沒做成功的會再試同一件。' }));
  } else if (NAME_FIELDS[id]) {
    const [name, text] = NAME_FIELDS[id], input = field(text, make('input', { value: action.payload[name] || '', maxLength: 256, autocomplete: 'off' }), name);
    input.onchange = () => edit(next => { next.payload[name] = input.value.trim(); });
    box.append(make('p', { className: 'soft', textContent: '要和那個程式裡的名稱一模一樣。' }));
  } else if (action.type === 'open_url') {
    const input = field('網址', make('input', { value: action.url, placeholder: '例如 www.youtube.com', inputMode: 'url', autocomplete: 'off' }), 'url');
    input.onchange = () => { const text = input.value.trim(), url = text && !/^[a-z][a-z0-9+.-]*:/i.test(text) ? `https://${text}` : text; input.value = url; edit(next => { next.url = url; }); };
  } else if (action.type === 'switch_profile') {
    const others = setsOf(config).filter(p => p.id !== setOf(config, config.active_profile_id) || p.id === action.profile_id);
    const select = field('要換到哪一組？', make('select'), 'page');
    if (!others.some(p => p.id === action.profile_id)) select.append(make('option', { value: action.profile_id, textContent: others.length ? '請選擇' : '目前只有這一組，請先新增' }));
    select.append(...others.map(p => make('option', { value: p.id, textContent: pageName(p) }))); select.value = action.profile_id;
    select.onchange = () => edit(next => { next.profile_id = select.value; }, true);
  } else if (action.type === 'hotkey') hotkeyFields(get, edit, field, box);
  else if (action.type === 'audio') audioFields(action, edit, field, box);
  else if (action.type === 'launch_app') programFields(action, edit, field, box);
  else if (action.type === 'type_text') {
    const area = field('按下時要打出的常用文字（最多 500 字）', make('textarea', { value: action.text || '', maxLength: 500, placeholder: '例如：您好，感謝您的來信，' }), 'type-text');
    area.onchange = () => edit(next => { next.text = area.value; });
    box.append(make('p', { className: 'soft', textContent: '直接送出文字，不會覆蓋你的剪貼簿。換行會自動按 Enter；匯出乾淨設定檔時會自動清空內容。' }));
  } else if (action.type === 'timer') {
    const mode = field('模式', make('select'), 'timer-mode');
    mode.append(make('option', { value: 'pomodoro', textContent: '番茄鐘（專注 25 分／休息 5 分）' }), make('option', { value: 'countdown', textContent: '一般倒數計時' }), make('option', { value: 'stopwatch', textContent: '碼表（從零往上數）' }));
    const counts = action.mode === 'stopwatch';
    mode.value = action.mode || 'countdown';
    mode.onchange = () => edit(next => { next.mode = mode.value; if (mode.value !== 'stopwatch' && next.seconds < 60) Object.assign(next, { seconds: mode.value === 'pomodoro' ? 1500 : 300, flash_seconds: 6 }); }, true);
    if (!counts) {
    const mins = field('時間（分鐘）', make('input', { type: 'number', min: 1, max: 1440, value: Math.max(1, Math.round((action.seconds || 300) / 60)) }), 'timer-mins');
    mins.onchange = () => { const n = Number(mins.value); if (!Number.isFinite(n) || n < 1 || n > 1440) return void ($('field-error').textContent = '請填 1 到 1440 分鐘。'); edit(next => { next.seconds = Math.round(n * 60); }); };
    const flash = field('時間到閃燈幾秒？（1 到 30）', make('input', { type: 'number', min: 1, max: 30, value: action.flash_seconds ?? 6 }), 'timer-flash');
    flash.onchange = () => { const n = Number(flash.value); if (!Number.isInteger(n) || n < 1 || n > 30) return void ($('field-error').textContent = '請填 1 到 30 秒。'); edit(next => { next.flash_seconds = n; }); };
    }
    if (!ui.pending && ui.sel) {
      const { model, index } = parseCid(ui.sel), active = liveState.timers?.find(t => t.model === model && t.control_index === index);
      const badgeText = active ? `${active.phase === 'flashing' ? '時間到！閃燈中' : active.phase === 'paused' ? '已暫停' : '計時中'} ${active.display}` : '尚未啟動';
      const badgeCls = active ? `timer-badge ${active.phase}` : 'timer-badge paused';
      const row = make('div', { className: 'row-buttons' },
        make('button', { type: 'button', textContent: ['running', 'counting'].includes(active?.phase) ? '暫停計時' : '開始計時', onclick: async () => { try { const r = await api('timers/toggle', 'POST', { model, control_index: index, seconds: action.seconds, mode: action.mode, flash_seconds: action.flash_seconds }); toast(r.summary); await pollActivity(); renderPanel(); } catch (e) { toast(e.detail || e.message); } } }),
        make('button', { type: 'button', textContent: '重設', onclick: async () => { try { await api('timers/reset', 'POST', { model, control_index: index }); toast('已重設計時器'); await pollActivity(); renderPanel(); } catch (e) { toast(e.detail || e.message); } } })
      );
      box.append(make('p', {}, '目前狀態：', make('span', { className: badgeCls, textContent: badgeText })), row);
    }
    box.append(make('p', { className: 'soft', textContent: counts ? '按一下開始或暫停，長按 0.5 秒歸零並回到原本圖示。時間會顯示在這顆鍵上；超過 100 分鐘改成「時:分」。' : '按一下開始或暫停，長按 0.5 秒可直接重設並回到原本圖示；時間到時所有亮燈模組（含底座）會閃燈提醒。' }));
  }
  else if (/_brightness$/.test(action.type)) {
    const steps = action.type === 'step_brightness', now = steps ? Math.abs(action.step) : action.level;
    if (!steps && follows()) return;
    const input = field(steps ? '每次調多少？（1 到 100）' : '亮度（5 到 100）', make('input', { type: 'number', min: steps ? 1 : 5, max: 100, value: now }), 'level');
    input.onchange = () => { const n = Number(input.value); if (!Number.isInteger(n) || n < Number(input.min) || n > 100) { input.value = now; return void ($('field-error').textContent = `請填 ${input.min} 到 100 的整數。`); } edit(next => { if (steps) next.step = next.step < 0 ? -n : n; else next.level = n; }); };
    box.append(make('p', { className: 'soft', textContent: '接在這台電腦上的螢幕會一起調。少數螢幕不讓程式調，就要用螢幕上的按鈕。' }));
  }
}
/** Whether the action that is being set goes where the fader is, so that nobody has to say how much. */
const follows = () => parseCid(ui.sel).model === 'M005S' && !ui.pending?.adding && !(find(acting())?.action.steps && !ui.pending);
async function loadApps() {
  if (apps) return; const { apps: list } = await api('apps'); apps = list; for (const { name, program } of list) programs.set(program, name);
  if (ui.view === 'control' && !trying()) { refresh(); renderPanel(); }
}
function programFields(action, edit, field, box) {
  if (!apps) { quietly(loadApps()); box.append(make('p', { textContent: '正在找這台電腦上的程式…' })); return; }
  let { program } = action;
  const query = field('找程式', make('input', { placeholder: '例如：記事本', autocomplete: 'off', value: programFields.query || '' }), 'program-find'), list = field('選一個', make('select', { size: 8 }), 'program');
  const fill = () => {
    const q = query.value.trim().toLowerCase(), some = apps.filter(app => app.name.toLowerCase().includes(q)).slice(0, 400); programFields.query = query.value;
    list.replaceChildren(...some.map(app => make('option', { value: app.program, textContent: app.name }))); list.value = program; if (!some.length) list.append(make('option', { disabled: true, textContent: '找不到，換個字試試' }));
  };
  query.oninput = fill; fill(); list.onchange = () => { if (!list.value) return; path.value = ''; program = list.value; edit(next => { next.program = program; }); };
  const path = field('或貼上程式、檔案、資料夾的完整路徑', make('input', { value: programs.has(program) ? '' : program, placeholder: '例如 D:\\遊戲\\game.exe', autocomplete: 'off', spellcheck: false, maxLength: 1024 }), 'path');
  path.onchange = () => { const text = path.value.trim().replace(/^"|"$/g, ''); if (text) { list.value = ''; program = text; edit(next => { next.program = text; }); } };
  if (!ui.pending && ui.sel && HAS_SCREEN.includes(parseCid(ui.sel).model)) {
    const fetchBtn = make('button', { type: 'button', className: 'line wide', textContent: '抓取這個程式的真正圖示放到按鍵上' });
    fetchBtn.onclick = () => { if (!program) return toast('請先選一個程式'); applyAppIcon(pictured(), program, false); };
    box.append(fetchBtn);
  }
  box.append(make('p', { className: 'soft', textContent: '和在開始功能表點它一樣。程式已經開著的話，由它自己決定要跳出來還是再開一個。' }));
}
async function applyAppIcon(id, program, silent = false) {
  try {
    const res = await api('apps/icon', 'POST', { program, side: sideOf(parseCid(id).model) });
    if (!res.available || !res.png) { if (!silent) toast('找不到這個程式的圖示，維持使用預設圖示。'); return; }
    const [name] = (await api('pictures', 'PUT', { images: [res.png] })).images;
    images.set(name, await canvasFrom(res.png));
    change(next => editBinding(next, id, b => { b[parseCid(id).way ? 'moved_picture' : 'picture'] = name; }), { always: true });
    lastDeck = ''; refresh(); renderPanel();
    if (!silent) toast('已套用程式的真正圖示！');
  } catch (error) { if (!silent) toast(`抓取程式圖示失敗：${error.detail || error.message}`); }
}
function hotkeyFields(get, edit, field, box, what = '按鍵（用 + 隔開）') {
  const listen = make('button', { className: 'line wide', textContent: '直接按鍵盤' });
  const input = field(what, make('input', { value: get().keys.join(' + '), placeholder: '例如 Ctrl + Shift + M', autocomplete: 'off', spellcheck: false }), 'keys');
  input.onchange = () => edit(next => { next.keys = input.value.split('+').map(k => k.trim()).filter(Boolean); });
  listen.onclick = () => {
    const ears = new AbortController(), options = { capture: true, signal: ears.signal };
    const stop = names => { ears.abort(); listen.textContent = '直接按鍵盤'; if (names) { input.value = names.join(' + '); edit(next => { next.keys = names; }); } };
    listen.textContent = '正在聽，請按鍵盤…（點別的地方就停止）'; listen.focus(); let alone = null;
    addEventListener('keydown', event => {
      event.preventDefault(); event.stopImmediatePropagation(); if (event.repeat) return;
      if (isModifier(event)) { alone = heldModifiers(event); return; }
      const name = keyName(event); if (name) stop([...heldModifiers(event), name]); else { alone = null; listen.textContent = '這個鍵還不能用，請換一個'; }
    }, options);
    addEventListener('keyup', event => { event.preventDefault(); event.stopImmediatePropagation(); if (isModifier(event) && alone?.length) stop(alone); }, options);
    listen.addEventListener('blur', () => stop(), { signal: ears.signal }); addEventListener('blur', () => stop(), { signal: ears.signal });
  };
  box.append(listen, make('p', { className: 'soft', textContent: 'Alt+Tab、Ctrl+W 和 Windows 鍵這類組合會先被電腦拿走，請直接用打字的。' }));
}
// A device is found by its name, so two with the same name cannot be told apart.
function markAmbiguous(list, all) {
  const same = name => all.filter(other => other.name.trim().toLowerCase() === name.trim().toLowerCase()).length;
  return list.map(device => ({ name: device.name, ambiguous: same(device.name) > 1 }));
}
async function refreshAudio() {
  try { loud = (await api('audio/programs')).programs; } catch { loud = []; }
  try {
    const { outputs, inputs } = await api('audio/endpoints');
    audioDevices = { outputs: markAmbiguous(outputs, outputs), inputs: markAmbiguous(inputs, inputs), all: [...outputs, ...inputs], failed: false };
  } catch { audioDevices = { outputs: [], inputs: [], all: [], failed: true }; }
}
// Devices as choices; a saved one that is not plugged in stays visible.
function deviceOptions(select, groups, saved, value) {
  let found = !saved;
  for (const [title, list] of groups) {
    if (!list.length) continue;
    const group = make('optgroup', { label: title });
    for (const { name, ambiguous } of list) { group.append(make('option', { value: value(name), textContent: ambiguous ? `${name}（有同名裝置，請先在 Windows 改名）` : name, disabled: ambiguous })); found ||= name === saved; }
    select.append(group);
  }
  if (!found) select.append(make('option', { value: value(saved), textContent: `${saved}（目前沒有接上）` }));
}
function audioFields(action, edit, field, box) {
  const { target, op } = action;
  if (op.SwapDefaultOutput) {
    op.SwapDefaultOutput.forEach((own, i) => {
      const select = field(i ? '再按一次換到哪裡？' : '先換到哪裡？', make('select'), `swap-${i}`); if (!own) select.append(make('option', { value: '', textContent: '請選擇' }));
      deviceOptions(select, [['這台電腦的喇叭與耳機', audioDevices.outputs]], own, name => name); select.value = own;
      select.onchange = () => edit(next => { next.op.SwapDefaultOutput[i] = select.value; }, true);
    });
    box.append(make('p', { className: 'soft', textContent: '會先看現在用的是哪一個，再換到另一個；在別的地方換過也不會亂。沒接上的裝置會告訴你。' }));
  } else if (op.SwitchDefaultOutput !== undefined) {
    const select = field('聲音要改從哪裡出來？', make('select'), 'output'); if (!op.SwitchDefaultOutput) select.append(make('option', { value: '', textContent: '請選擇' }));
    deviceOptions(select, [['這台電腦的喇叭與耳機', audioDevices.outputs]], op.SwitchDefaultOutput, name => name); select.value = op.SwitchDefaultOutput;
    select.onchange = () => edit(next => { next.op = { SwitchDefaultOutput: select.value }; }, true);
    box.append(make('p', { className: 'soft', textContent: '一顆按鍵固定換到一個裝置。想用一顆按鍵來回換，請選「喇叭和耳機來回換」。' }));
  } else {
    const select = field('要調整哪個聲音？', make('select'), 'target'), named = list => markAmbiguous(list, audioDevices.all);
    for (const [value, text] of [['DefaultOutput', '電腦的聲音（喇叭或耳機）'], ['DefaultInput', '麥克風'], ['ForegroundApp', '目前使用中視窗的程式'], ['app', '指定一個程式…']]) select.append(make('option', { value, textContent: text }));
    deviceOptions(select, [['這台電腦的喇叭與耳機', named(audioDevices.outputs)], ['這台電腦的麥克風', named(audioDevices.inputs)]], target.NamedEndpoint, name => `device:${name}`);
    const input = make('input', { value: target.NamedApp || '', placeholder: '例如 Spotify.exe', maxLength: 128, autocomplete: 'off' });
    field('程式的檔名', input, 'app'); const label = make('div', { hidden: target.NamedApp === undefined }), now = make('div', { className: 'row-buttons' }); const whole = input.parentElement; whole.replaceWith(label); label.append(whole, make('p', { className: 'soft', textContent: loud.length ? '正在用聲音的程式，點一下就填好：' : '現在沒有程式在用聲音。先讓那個程式出聲，再按下面的「重新整理」，就能直接點選。' }), now);
    now.append(...loud.map(name => make('button', { type: 'button', textContent: name.replace(/\.exe$/i, ''), onclick: () => { input.value = name; input.onchange(); } })));
    select.value = target.NamedApp !== undefined ? 'app' : target.NamedEndpoint !== undefined ? `device:${target.NamedEndpoint}` : target;
    select.onchange = () => {
      label.hidden = select.value !== 'app';
      // Nothing to save until the program has a name.
      edit(next => { next.target = select.value === 'app' ? { NamedApp: input.value.trim() } : select.value.startsWith('device:') ? { NamedEndpoint: select.value.slice(7) } : select.value; }); if (select.value === 'app') input.focus();
    };
    input.onchange = () => edit(next => { next.target = { NamedApp: input.value.trim() }; });
    if (op.SetPercent !== undefined && follows()) { select.querySelector('[value=app]').textContent = '某一個程式…'; return audioRefresh(box); }
    const kind = op === 'ToggleMute' ? 'mute' : op.SetPercent !== undefined ? 'set' : op.StepPercent < 0 ? 'down' : 'up', how = field('怎麼調整？', make('select'), 'how');
    for (const [value, text] of [['up', '調大'], ['down', '調小'], ['set', '直接調到固定音量'], ['mute', '靜音，再按一次恢復']]) how.append(make('option', { value, textContent: text })); how.value = kind;
    how.onchange = () => edit(next => { next.op = { up: { StepPercent: 5 }, down: { StepPercent: -5 }, set: { SetPercent: 50 }, mute: 'ToggleMute' }[how.value]; }, true);
    if (kind !== 'mute') {
      const min = kind === 'set' ? 0 : 1, amount = field(kind === 'set' ? '音量（0 到 100）' : '每次調多少？（1 到 100）', make('input', { type: 'number', min, max: 100, value: op.SetPercent ?? Math.abs(op.StepPercent) }), 'amount');
      amount.onchange = () => {
        const n = Number(amount.value);
        if (!amount.value || !Number.isInteger(n) || n < min || n > 100) { amount.value = op.SetPercent ?? Math.abs(op.StepPercent); return void ($('field-error').textContent = `請填 ${min} 到 100 的整數。`); }
        edit(next => { next.op = kind === 'set' ? { SetPercent: n } : { StepPercent: kind === 'down' ? -n : n }; });
      };
    }
  }
  audioRefresh(box);
}
function audioRefresh(box) {
  if (audioDevices.failed) box.append(make('p', { textContent: '暫時讀不到這台電腦的音訊裝置，已存好的設定不受影響。' }));
  box.append(make('button', { className: 'line wide', textContent: '重新整理清單', onclick: async () => { await refreshAudio(); renderPanel(); toast(audioDevices.failed ? '暫時讀不到音訊裝置，請稍後再試。' : '清單已更新。'); } }));
}

/* ---------- several things in a row ---------- */
// The library of parts can be opened from any sequence; then the list below shows the part and not the key.
const placeNow = () => `${pageId()}|${acting()}`;
const partNow = () => ui.part?.at === placeNow() ? config.snippets?.find(part => part.id === ui.part.id) : undefined;
const stepsNow = () => partNow()?.steps || find(acting()).action.steps;
function saveSteps(steps) {
  const part = partNow(); if (part) return change(next => { next.snippets.find(p => p.id === part.id).steps = steps; });
  return editAction(acting(), { ...structuredClone(find(acting()).action), steps });
}
const tooLong = steps => steps.length > recordLimits.sequenceSteps || totalDelay(steps) > recordLimits.totalDelayMs;
function editSteps(edit) {
  const steps = structuredClone(stepsNow()); edit(steps);
  const wrong = tooLong(steps) ? '步驟太多，或等待加起來超過五分鐘。請減少一些再試。' : levels(steps) ? '' : '重複的一段要有開頭和結尾，最多套四層。';
  if (wrong) { status(wrong, true); return false; }
  saveSteps(steps); renderPanel(); return true;
}
/** Puts new steps behind the one that is open, or at the end, and opens the first of them. */
function addSteps(...added) {
  const at = typeof ui.step === 'number' ? ui.step + 1 : ui.after ?? stepsNow().length, was = ui.step; ui.step = at; ui.after = null;
  if (!editSteps(steps => steps.splice(at, 0, ...added))) { ui.step = was; renderPanel(); }
}
const usesPart = id => config.profiles.flatMap(p => p.bindings).filter(b => b.action.steps?.some(step => step.snippet === id)).length;
function renderSteps(box) {
  const part = partNow(), { action } = find(acting()), steps = stepsNow(), depth = levels(steps) || [], list = make('ol', { className: 'steps' });
  if (part) {
    const top = make('div', { className: 'tip' }), name = make('input', { value: part.name, maxLength: 40, autocomplete: 'off' }); name.dataset.field = 'part-name'; const mine = drawing;
    name.onchange = () => { const text = name.value.trim(); if (mine === drawing && text) change(next => { next.snippets.find(p => p.id === part.id).name = text; }); };
    top.append(`正在改一個片段，用到它的 ${usesPart(part.id)} 個組合都會一起變。`, make('label', { className: 'field', textContent: '片段的名字' }, name)); top.insertAdjacentHTML('beforeend', '<div class="row-buttons"><button class="main" data-do="partdone">改好了，回到這顆鍵</button></div>'); box.append(top);
  } else renderRounds(box, action);
  box.append(make('p', { textContent: steps.length ? '由上往下，一件一件做。點一步可以改內容，拖左邊的點點可以換順序。' : '還沒有步驟。可以錄一段，或按下面的按鈕自己加。' }), list);
  steps.forEach((step, i) => {
    const row = make('li', { className: `in${depth[i] || 0}${step.repeat !== undefined || step.repeat_end ? ' loop' : ''}` }), line = make('div', { className: 'step' }), open = ui.step === i, text = stepText(step, config);
    line.innerHTML = `<span class="grip" data-grip="${i}" aria-hidden="true">${icon('grip-vertical', 18)}</span><button class="name" data-do="step:${i}" aria-expanded="${open}">${step.action ? blockChip(blockOf(step.action), 34) : `<span class="wait">${icon(stepIcon(step), 20)}</span>`}<span>${esc(text)}</span></button><button class="small" data-do="move:${i}:-1" aria-label="第 ${i + 1} 步上移" ${i ? '' : 'disabled'}>↑</button><button class="small" data-do="move:${i}:1" aria-label="第 ${i + 1} 步下移" ${i < steps.length - 1 ? '' : 'disabled'}>↓</button><button class="small" data-do="drop:${i}" aria-label="${step.repeat !== undefined || step.repeat_end ? '不要重複（裡面的步驟會留著）' : `移除第 ${i + 1} 步`}">${icon('x', 15)}</button>`;
    row.append(line); list.append(row);
    if (!open) return;
    const inside = make('div', { className: 'step-edit' }); row.append(inside);
    renderStep(inside, step, i, line);
    if (!step.repeat_end) inside.insertAdjacentHTML('beforeend', `<div class="row-buttons"><button data-do="again:${i}">${icon('copy', 16)}複製這一步</button>${step.repeat === undefined ? `<button data-do="wrap:${i}">${icon('repeat', 16)}重複這一步</button>` : ''}</div>`);
  });
  const buttons = make('div', { className: 'row-buttons' }), parts = config.snippets || [];
  buttons.innerHTML = `${typeof ui.step === 'number' ? `<p class="soft">會加在第 ${ui.step + 1} 步後面：</p>` : ''}<button data-do="step:add">＋ 加一件事</button><button data-do="delay">＋ 等一下</button><button data-do="addstep:key">＋ 按住或放開鍵</button><button data-do="addstep:mouse">＋ 滑鼠</button><button data-do="addstep:repeat">＋ 重複一段</button>${part ? '' : '<button data-do="single">改回只做一件事</button>'}`;
  box.append(buttons); recorderPanel(box); if (!part) renderParts(box, parts, steps);
}
function renderRounds(box, action) {
  const now = action.repeat ?? 1, mine = drawing, kind = make('select'), times = make('input', { type: 'number', min: 2, max: recordLimits.rounds, value: now > 1 ? now : 3 }); kind.dataset.field = 'rounds'; times.dataset.field = 'times';
  for (const [value, text] of [['1', '做一次'], ['n', '重複做幾次'], ['0', '一直重複，再按一次就停']]) kind.append(make('option', { value, textContent: text }));
  kind.value = now > 1 ? 'n' : String(now);
  const save = () => {
    if (mine !== drawing) return; const n = kind.value === 'n' ? Number(times.value) : Number(kind.value); if (!Number.isInteger(n) || n < 0 || n > recordLimits.rounds || kind.value === 'n' && n < 2) return void ($('field-error').textContent = '次數請填 2 到 9999。');
    const next = structuredClone(find(acting()).action); if (n === 1) delete next.repeat; else next.repeat = n; editAction(acting(), next); renderPanel();
  };
  kind.onchange = save; times.onchange = save;
  box.append(make('label', { className: 'field', textContent: '按一次要做幾遍？' }, kind)); if (now > 1) box.append(make('label', { className: 'field', textContent: '次數' }, times));
  box.append(make('p', { className: 'soft', textContent: '做到一半時再按同一顆鍵，會馬上停下來，按住的鍵也會全部放開。' }));
}
/** What can be changed about one step. */
function renderStep(box, step, i, line) {
  const mine = drawing, wrongIf = text => { $('field-error').textContent = text; return !!text; };
  const field = (text, input, name) => { input.dataset.field = name; box.append(make('label', { className: 'field', textContent: text }, input)); return input; };
  const pick = (text, name, options, value) => { const select = field(text, make('select'), name); for (const [id, label] of options) select.append(make('option', { value: id, textContent: label })); select.value = value; return select; };
  const put = next => { if (mine === drawing) editSteps(all => { all[i] = next; }); };
  const whole = (input, min, max, text) => { const n = Number(input.value); return wrongIf(input.value === '' || !Number.isInteger(n) || n < min || n > max ? text : '') ? null : n; };
  if (step.delay_ms !== undefined) {
    const input = field('等待多久（毫秒，1000 是一秒）', make('input', { type: 'number', min: 0, max: recordLimits.delayMs, value: step.delay_ms }), 'delay');
    input.onchange = () => { const ms = whole(input, 0, recordLimits.delayMs, '等待時間請填 0 到 60000 毫秒。'); if (ms !== null) put({ delay_ms: ms }); };
  } else if (step.action) {
    actionFields(() => stepsNow()[i].action, (next, redraw) => {
      if (wrongIf(problem(next, config))) return;
      const steps = structuredClone(stepsNow()); steps[i] = { action: next }; saveSteps(steps); if (redraw) renderPanel(); else { line.querySelector('.name span').textContent = describe(next, config); touchHeader(); }
    }, box);
    const swap = make('button', { className: 'line wide', textContent: '換成別的動作' }); swap.dataset.do = `swap:${i}`; box.append(swap);
  } else if (step.repeat !== undefined) {
    const kind = pick('做幾次？', 'loop', [['n', '做指定的次數'], ['0', '一直重複，再按一次就停']], step.repeat ? 'n' : '0'), times = step.repeat ? field('次數', make('input', { type: 'number', min: 1, max: recordLimits.rounds, value: step.repeat }), 'loop-times') : null;
    kind.onchange = () => put({ repeat: kind.value === 'n' ? 3 : 0 }); if (times) times.onchange = () => { const n = whole(times, 1, recordLimits.rounds, '次數請填 1 到 9999。'); if (n !== null) put({ repeat: n }); };
    box.append(make('p', { className: 'soft', textContent: '從這裡到「重複到這裡」中間的步驟會重複。把別的步驟拖進來，就會一起重複。' }));
  } else if (step.repeat_end) box.append(make('p', { className: 'soft', textContent: '拖這一行，可以改變重複到哪裡為止。' }));
  else if (step.snippet !== undefined) box.insertAdjacentHTML('beforeend', `<div class="row-buttons"><button data-do="partopen:${esc(step.snippet)}">改這個片段的內容</button><button data-do="unpack:${i}">拆開成一步一步</button></div>`);
  else renderInput(step, field, pick, put, whole, box);
}
function renderInput(step, field, pick, put, whole, box) {
  const [[kind, what]] = Object.entries(step.input);
  if (kind === 'key_down' || kind === 'key_up') {
    const way = pick('要做什麼？', 'way', [['key_down', '按住不放'], ['key_up', '放開']], kind); way.onchange = () => put({ input: { [way.value]: what } });
    // One key only: the last one of what was pressed.
    hotkeyFields(() => ({ keys: [what] }), edit => { const next = { type: 'hotkey', keys: [what] }; edit(next); next.keys = next.keys.slice(-1); const wrong = problem(next, config); $('field-error').textContent = wrong; if (!wrong) put({ input: { [kind]: next.keys[0] } }); }, field, box, '哪一個鍵？');
    if (kind === 'key_down') box.append(make('p', { className: 'soft', textContent: '會按著直到「放開」那一步；整個組合做完或停下來時也一定會放開。' }));
    return;
  }
  const now = kind === 'click' ? `click${what.count}` : kind, button = what.button || 'left', at = kind === 'move_to' ? what : what.at;
  const build = (way, button, at, notches) => ({ input: way === 'wheel' ? { wheel: notches || -3 } : way === 'move_to' ? { move_to: at || [0, 0] } : { [way.startsWith('click') ? 'click' : way]: { button, ...way.startsWith('click') && { count: Number(way.slice(5)) }, ...at && { at } } } });
  const way = pick('滑鼠要做什麼？', 'way', [['click1', '點一下'], ['click2', '點兩下'], ['click3', '點三下'], ['button_down', '按住不放'], ['button_up', '放開'], ['move_to', '只移動位置'], ['wheel', '滾輪']], now);
  way.onchange = () => put(build(way.value, button, at));
  if (kind === 'wheel') { const n = field('滾幾格？（正數往上，負數往下）', make('input', { type: 'number', min: -100, max: 100, value: what }), 'notches'); n.onchange = () => { const value = whole(n, -100, 100, '請填 -100 到 100，不能是 0。'); if (value) put({ input: { wheel: value } }); else n.value = what; }; return; }
  if (kind !== 'move_to') {
    const which = pick('哪一個鍵？', 'button', Object.entries(BUTTONS), button); which.onchange = () => put(build(now, which.value, at));
    const fixed = pick('在哪裡？', 'where', [['here', '滑鼠當時停在哪就在哪'], ['at', '每次都在同一個位置']], at ? 'at' : 'here'); fixed.onchange = () => put(build(now, button, fixed.value === 'at' ? [0, 0] : null));
  }
  if (!at) return;
  const places = ['左右', '上下'].map((text, n) => field(`${text}（從主螢幕${n ? '上' : '左'}邊算，像素）`, make('input', { type: 'number', value: at[n] }), `at${n}`));
  for (const input of places) input.onchange = () => { const [x, y] = places.map(p => whole(p, -100000, 100000, '位置請填整數。')); if (x !== null && y !== null) put(build(now, button, [x, y])); };
  const take = make('button', { className: 'line wide', textContent: '3 秒後，用滑鼠停的位置' }); box.append(take);
  take.onclick = async () => {
    for (let left = 3; left; left--) { take.textContent = `把滑鼠移到要點的地方… ${left}`; await new Promise(go => setTimeout(go, 1000)); if (!take.isConnected) return; }
    try { const { x, y } = await api('pointer'); put(build(now, button, [x, y])); toast(`位置是（${x}, ${y}）`); } catch { take.textContent = '沒有抓到，再按一次試試'; }
  };
}
/** The library: parts that several keys can use. */
function renderParts(box, parts, steps) {
  const panel = make('section', { className: 'recorder' }); panel.setAttribute('aria-label', '片段庫');
  panel.innerHTML = `<h3>片段庫</h3><p>把常用的幾步存成片段，就能放進別的組合。改一次，用到它的地方全部跟著變。</p>${parts.length ? `<ul class="plain">${parts.map(part => `<li class="tall"><span><b>${esc(part.name)}</b>　${part.steps.filter(doesSomething).length} 件事，${usesPart(part.id) ? `${usesPart(part.id)} 個組合在用` : '還沒有組合用到'}</span><span class="gap"></span><button data-do="partput:${esc(part.id)}">放進來</button><button data-do="partopen:${esc(part.id)}">改內容</button><button data-do="partdrop:${esc(part.id)}">刪除</button></li>`).join('')}</ul>` : ''}`;
  if (steps.length) {
    const name = make('input', { maxLength: 40, autocomplete: 'off', placeholder: '例如 匯出影片' }); name.dataset.field = 'new-part';
    const save = make('button', { textContent: '把上面的步驟存成片段', onclick: () => savePart(name.value.trim()) }); name.onkeydown = event => { if (event.key === 'Enter') save.click(); };
    panel.append(make('label', { className: 'field', textContent: '新片段的名字' }, name), make('div', { className: 'row-buttons' }, save));
  }
  box.append(panel);
}
function savePart(name) {
  if (!name) { $('panel').querySelector('[data-field="new-part"]')?.focus(); return toast('先幫這個片段取個名字'); }
  if ((config.snippets?.length || 0) >= 100) return toast('片段最多 100 個，請先刪掉不用的');
  const steps = unpack(stepsNow(), config.snippets), id = `part-${Date.now().toString(36)}`; if (tooLong(steps)) return toast('步驟太多，不能存成一個片段');
  ui.step = null;
  change(next => { (next.snippets ??= []).push({ id, name, steps: structuredClone(steps) }); editBinding(next, acting(), b => { b.action.steps = [{ snippet: id }]; }); }); renderPanel(); toast(`存成片段「${name}」了，這顆鍵現在用的就是它`);
}
/** Whatever uses the part gets its steps instead, so that no key does less than before. */
function dropPart(id) {
  const part = config.snippets.find(p => p.id === id), used = usesPart(id), open = steps => steps.flatMap(step => step.snippet === id ? structuredClone(part.steps) : [step]), users = config.profiles.flatMap(p => p.bindings).filter(b => b.action.steps);
  if (users.some(b => tooLong(open(b.action.steps)))) return toast('有組合拆開後會太長，請先把那裡的片段移掉');
  ui.step = null;
  change(next => { next.snippets = next.snippets.filter(p => p.id !== id); if (!next.snippets.length) delete next.snippets; for (const b of next.profiles.flatMap(p => p.bindings)) if (b.action.steps) b.action.steps = open(b.action.steps); }, { raw: true });
  renderPanel(); toast(`刪掉片段「${part.name}」了${used ? '，用到它的組合都保留了原本的步驟' : ''}。按「復原」可以拿回來`);
}
/** A step follows the pointer, and a line shows where it would go. */
function wireSteps() {
  let taken = null;
  const show = () => { for (const row of $('panel').querySelectorAll('.steps li')) row.classList.remove('taken', 'before', 'after'); if (!taken?.moved) return; const rows = $('panel').querySelectorAll('.steps li'); rows[taken.from]?.classList.add('taken'); if (taken.to < rows.length) rows[taken.to].classList.add('before'); else rows[rows.length - 1]?.classList.add('after'); };
  $('panel').addEventListener('pointerdown', event => { const grip = event.target.closest('[data-grip]'); if (!grip || event.button || recording || !connected) return; event.preventDefault(); taken = { from: Number(grip.dataset.grip), to: null, y: event.clientY, moved: false, id: event.pointerId }; });
  addEventListener('pointermove', event => {
    if (!taken || event.pointerId !== taken.id || !taken.moved && Math.abs(event.clientY - taken.y) < 5) return;
    const rows = [...$('panel').querySelectorAll('.steps li')], under = rows.findIndex(row => { const { top, height } = row.getBoundingClientRect(); return event.clientY < top + height / 2; });
    taken.moved = true; taken.to = under < 0 ? rows.length : under; const { top, bottom } = $('panel').getBoundingClientRect(); if (event.clientY < top + 40) $('panel').scrollTop -= 14; if (event.clientY > bottom - 40) $('panel').scrollTop += 14; show();
  });
  const end = event => {
    if (!taken || event.pointerId !== taken.id) return; const { from, to, moved: far } = taken; taken = null; show(); if (!far || event.type !== 'pointerup') return;
    if (to === from || to === from + 1) return; const next = moved(stepsNow(), from, to); if (!next) return toast('不能放在那裡：重複的開頭要在結尾前面');
    ui.step = null; editSteps(steps => steps.splice(0, steps.length, ...next));
  };
  addEventListener('pointerup', end); addEventListener('pointercancel', end);
}
// How the next recording is made; stays as long as the page is open.
const recordAs = { mouse: true, exact: false, waits: 'as' };
/** The engine listens, so it also hears what is done in other windows. Only stopping brings the content here. */
function recorderPanel(box) {
  const steps = stepsNow(), panel = make('section', { className: 'recorder' }); panel.setAttribute('aria-label', '錄製動作');
  const note = make('p', { textContent: '按「開始錄製」後，照平常那樣操作一遍：按鍵盤、點滑鼠、換到別的程式都會記下來。' }); note.setAttribute('role', 'status');
  const check = (text, name) => { const input = make('input', { type: 'checkbox', checked: recordAs[name] }); input.dataset.field = `record-${name}`; input.onchange = () => { recordAs[name] = input.checked; }; return make('label', { className: 'check' }, input, text); };
  const waits = make('select', { onchange: () => { recordAs.waits = waits.value; } }); waits.dataset.field = 'record-waits'; for (const [value, text] of [['as', '照我停多久就等多久'], ['even', '每一步之間都等 0.1 秒'], ['none', '不等，越快越好']]) waits.append(make('option', { value, textContent: text })); waits.value = recordAs.waits;
  const start = make('button', { className: 'main', textContent: '開始錄製' }), stop = make('button', { className: 'main', textContent: '停止並加進步驟', hidden: true }), cancel = make('button', { textContent: '放棄這次錄製', hidden: true });
  // Keeps every other control still until the recording ends.
  const hold = on => { recording = on; for (const id of ['top', 'side', 'stage']) $(id).inert = on; for (const e of $('panel').querySelectorAll('button,input,select')) if (e !== stop && e !== cancel) e.disabled = on; start.hidden = on; stop.hidden = cancel.hidden = !on; $('app').classList.toggle('recording', on); };
  const finish = async (save, how = '', reason = '') => {
    if (!recording || finish.done) return; finish.done = true;
    let heard = null; try { heard = (await api('record/stop', 'POST', {})).events; } catch { /* the engine is gone, and with it what it has heard */ }
    hold(false); renderPanel();
    if (!save || !heard) return toast(heard ? '已放棄這次錄製，設定沒有變更。' : '錄製中斷了，設定沒有變更。');
    const all = arrange(native && how ? withoutStop(heard, how) : heard, recordAs), added = fitting(stepsNow(), all);
    if (!added.length) return toast(all.length ? '步驟已滿，請先移除一些再錄製。' : '沒有錄到動作，設定沒有變更。');
    ui.step = null; editSteps(now => now.push(...added)); toast(`${reason}錄到 ${added.filter(doesSomething).length} 個動作，已加進步驟。${added.length < all.length ? '後面的放不下，沒有加。' : ''}`);
  };
  start.onclick = async () => {
    if (!connected || recording) return; if (steps.length >= recordLimits.sequenceSteps) return toast('步驟已滿，請先移除一些再錄製。');
    start.disabled = true; await settled();
    try { await api('record/start', 'POST', { mouse: recordAs.mouse }); } catch (error) { start.disabled = false; return toast(error.offline ? error.message : 'Windows 不讓這個程式錄製，請再試一次。'); }
    hold(true); stop.focus();
    while (recording && !finish.done) {
      try {
        const now = await api('record'); if (finish.done) return;
        if (now.ended || !now.recording) return void await finish(true, '', { too_long: '錄滿五分鐘，自動停止。', too_many: '動作太多，自動停止。' }[now.ended] || '');
        note.textContent = `錄製中，已記下 ${now.count} 個動作。在別的程式裡做完後，按 Ctrl + F12 或點螢幕最上面的紅色牌子就會停止。`;
      } catch { return void await finish(false); }
      await new Promise(go => setTimeout(go, 400));
    }
  };
  stop.onclick = event => finish(true, event.detail ? 'click' : 'key'); cancel.onclick = () => finish(false);
  panel.append(make('h3', { textContent: '錄製動作' }), note, check('連滑鼠一起錄', 'mouse'), check('照實記下每個鍵按住多久（玩遊戲、畫圖用；平常不用勾）', 'exact'), make('label', { className: 'field', textContent: '步驟之間要等多久？' }, waits), make('div', { className: 'row-buttons' }, start, stop, cancel),
    make('p', { className: 'soft', textContent: `${steps.length ? '錄到的步驟會接在現有步驟後面。' : ''}只有按下「開始錄製」到停止之間會記，這段時間螢幕最上面一直有紅色的「正在錄製」；最多五分鐘。滑鼠點的是螢幕上的固定位置，視窗移動了就會點錯地方。請不要錄密碼，錄到的內容會存在設定檔裡。` }));
  box.append(panel);
}
// Browser key codes and the names that hub-win32 can press.
const keyNames = { Enter: 'Enter', NumpadEnter: 'Enter', Escape: 'Esc', Space: 'Space', Tab: 'Tab', Backspace: 'Backspace', Delete: 'Delete', Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', ArrowLeft: 'Left', ArrowUp: 'Up', ArrowRight: 'Right', ArrowDown: 'Down' };
const signNames = { Semicolon: ';', Equal: '=', Comma: ',', Minus: '-', Period: '.', Slash: '/', Backquote: '`', BracketLeft: '[', Backslash: '\\', BracketRight: ']', Quote: "'", CapsLock: 'CapsLock', NumpadAdd: 'NumAdd', NumpadSubtract: 'NumSubtract', NumpadMultiply: 'NumMultiply', NumpadDivide: 'NumDivide', NumpadDecimal: 'NumDecimal', ...Object.fromEntries([...'0123456789'].map(n => [`Numpad${n}`, `Num${n}`])) };
const isModifier = ({ key, code }) => /^(Control|Shift|Alt|Meta|OS)(Left|Right)$/.test(code) || ['Control', 'Shift', 'Alt', 'AltGraph', 'Meta'].includes(key);
const heldModifiers = event => [['ctrlKey', 'Ctrl'], ['altKey', 'Alt'], ['shiftKey', 'Shift'], ['metaKey', 'Win']].filter(([flag]) => event[flag]).map(([, name]) => name);
function keyName({ key, code }) {
  // Windows goes by the letter of the layout. An input method hides it, so then by position.
  if (/^[a-z]$/i.test(key)) return key.toUpperCase();
  // Keys that a program sends, MasterHub's own included, can come without a position.
  const id = code || (key === ' ' ? 'Space' : /^[0-9]$/.test(key) ? `Digit${key}` : key);
  return id.match(/^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[0-9]|2[0-4])))$/)?.slice(1).find(Boolean) || keyNames[id] || signNames[id];
}

/* ---------- pictures on the keys ---------- */
// The engine keeps them and puts them on the panel by itself. The page draws what they look like.
const sideOf = model => model === 'M131E' ? 240 : 72;
let known = new Set();
/** Hands over the usual pictures that the engine does not have yet. Without them it uses simpler ones. */
async function sendFaces(profiles) {
  const missing = new Map();
  const moved = profiles.flatMap(p => [...Array(modesOf(p.bindings, 'M131E', 0)).keys()].flatMap(mode => { const own = inModes(p.bindings, () => mode); return WAYS.M131E.map(way => movedFace(own, way)).filter(Boolean); }));
  for (const b of [...profiles.flatMap(p => p.bindings), ...moved]) if (HAS_SCREEN.includes(b.model) && !known.has(lookOf(b))) missing.set(lookOf(b), b);
  const draw = b => { if (!b.picture || !nameOn(b)) return drawFace(b); const own = images.get(b.picture); return own && drawNamed(own, b); };
  // Without the file of a picture there is nothing to write the name on; the engine then shows what it has.
  const drawn = [...missing].slice(0, 256).map(([look, b]) => [look, draw(b)]).filter(([, canvas]) => canvas);
  const faces = await Promise.all(drawn.map(async ([look, canvas]) => ({ look, png: await pngOf(canvas) })));
  while (faces.length) {
    const some = []; let size = 0;
    while (faces.length && some.length < 32 && (!size || size + faces[0].png.length < 200000)) { size += faces[0].png.length + 200; some.push(faces.shift()); }
    await api('pictures', 'PUT', { faces: some }); for (const { look } of some) known.add(look);
  }
}
const quietly = async work => { try { await work; } catch { /* the engine has simpler pictures of its own */ } };
/** Fetches the user's pictures that this page does not have yet. */
async function loadImages() {
  const names = new Set([...config.profiles, ...config.panels || []].flatMap(p => p.bindings).flatMap(b => [b.picture, b.moved_picture]).filter(name => name && !images.has(name)));
  await Promise.all([...names].map(async name => { images.set(name, null); try { images.set(name, await canvasFrom((await api(`pictures/${name}`)).png)); } catch { /* the usual picture is shown */ } }));
  if (names.size) { lastDeck = ''; refresh(); renderPanel(); }
}
/** What the engine said before the latest save says nothing about the pictures of that save. */
const panelsNow = () => activity.saves === saves ? activity.panels : activity.panels.map(panel => ({ ...panel, state: 'sending', keys: panel.keys.map(() => 'sending') }));
/** Whether the key on the real panel shows what the page shows. Only the engine knows. */
function sentText(id) {
  const { model, index, way } = parseCid(id);
  if (cut?.id === id && cut.error) return cut.error;
  if (dirty || sending || cut?.id === id && cut.busy) return '正在存…';
  if (way) return `已經存好，${wayName(model, way)}的時候就會出現在裝置上。`;
  const { name } = MODULES[model], panel = panelsNow().find(p => p.model === model); if (!panel) return devicesKnown ? `${name}沒接上。圖示已經存好，接上後會自動送過去。` : '圖示已經存好。';
  return { sent: panel.simulated ? '已送出到模擬的螢幕。虛擬體驗不會寫入任何裝置。' : '已送出，請看裝置確認。', sending: '正在送到裝置…', wall: '已經存好。現在在播拼圖牆，按任一顆鍵就會看到。', official_software: '官方軟體正在用這個螢幕，等它結束後會自動送出。' }[panel.keys[index]] || `送不出去。請確認${name}已接好，再按「再送一次」。`;
}
function showSent() {
  // The screen that needs the most attention decides what is said.
  const place = $('sent'), panels = connected ? panelsNow() : [], state = ['failed', 'official_software', 'sending', 'wall', 'sent'].find(s => panels.some(p => p.state === s)), which = panels.filter(p => p.state === state), on = which.map(p => MODULES[p.model].name).join('、');
  const text = activity.dark && state ? '裝置的螢幕和燈現在關著，碰任何一顆就會回來。' : !state ? '接上 15 鍵螢幕或螢幕旋鈕後，圖示和名字會自動出現在上面。' : { sent: `圖示已送出到${which[0].simulated ? '模擬的' : ''}${on}。`, sending: `正在把圖示送到${on}…`, wall: `${on}正在播拼圖牆，按任一顆鍵就會回到圖示。`, official_software: `官方軟體正在用${on}，等它結束後會自動送出圖示。`, failed: `圖示送不到${on}。請確認接線後，點圖上的那個模組，再按「再送一次」。` }[state];
  if ($('picture-note').textContent !== text) $('picture-note').textContent = text;
  if (!place) return;
  const own = sentText(pictured()), failed = own.startsWith('送不出去'); if (place.textContent !== own) place.textContent = own;
  $('resend').hidden = !failed;
}
function renderPicture(box, b, id, movement) {
  const { model, way } = parseCid(id), dial = model === 'M131E', part = make('div', { className: 'block', id: 'picture' }), editing = cut?.id === id && cut.page === pageId();
  const file = make('input', { type: 'file', accept: '.png,.jpg,.jpeg,.webp,.gif,.bmp,image/png,image/jpeg,image/webp,image/gif,image/bmp', hidden: true, id: 'picture-file' });
  file.onchange = () => choosePicture(file.files[0], id);
  const choice = (whole, text) => `<button data-do="fit:${whole ? 'whole' : 'fill'}" aria-pressed="${cut?.whole === whole}">${text}</button>`;
  part.innerHTML = `<h3>${dial ? '螢幕上的圖' : '按鍵上的圖'}</h3>${dial ? `<div class="seg" role="group" aria-label="哪個時候的圖"><button data-do="moment:" aria-pressed="${!way}">平常顯示</button><button data-do="moment:on" aria-pressed="${!!way}">${movement}的時候</button></div>` : ''}<p>${way ? movedLevel(page().bindings, way) ? `${movement}的時候，螢幕會直接顯示目前的數字，例如 45%。選自己的圖片，就改成顯示那張圖。` : `${movement}的時候換成這張，停 1.5 秒就回到平常的圖。` : dial && page().dial ? `平常顯示的是「${DIAL_FACES.find(([face]) => face === page().dial)?.[1]}」，所以下面這張圖現在看不到。` : ''}${way && !b.picture && !editing && movedLevel(page().bindings, way) ? '' : b.picture || editing ? '現在用的是你自己的圖片。' : '現在是預設圖示，會跟著動作和名字自動更新。'}</p>${editing ? `
  <canvas id="cut" class="${model === 'M131E' ? 'round' : ''}" width="240" height="240" tabindex="0" role="img" aria-label="裁切預覽。用方向鍵移動圖片，加號放大，減號縮小"></canvas><div class="seg" role="group" aria-label="怎麼放">${choice(false, '填滿裁切')}${choice(true, '完整放入')}</div>
  <label class="field">放大<input id="zoom" data-field="zoom" type="range" min="100" max="500" value="${Math.round(cut.zoom * 100)}"></label><p class="soft">在圖上拖曳可以移動，滾輪可以縮放。用鍵盤也行：方向鍵移動，＋、－縮放。${cut.holes ? '透明的地方已補上底色。' : ''}</p>` : ''}
  <div class="row-buttons"><button data-do="picture">${b.picture || editing ? '換一張圖片' : '選自己的圖片'}</button>${editing ? '<button data-do="centre">擺回中間</button>' : ''}${b.picture || editing ? '<button data-do="usual">換回預設圖示</button>' : ''}</div>
  <p class="soft">${b.picture && !editing ? '想重新裁切，請再選一次原圖。' : `支援靜態圖片（最大 ${MAX_FILE_MB} MB）與單鍵動圖 GIF（最大 1.5 MB，會直接在按鍵上播放動畫）。`}圖片只存在這台電腦，匯出乾淨設定檔時不會包含（整套備份會包含）。</p><p id="sent" role="status"></p><div class="row-buttons"><button id="resend" data-do="resend" hidden>再送一次</button></div>`;
  part.append(file); box.append(part); if (!way) renderStyle(box, b, id);
  if (editing) { showCut(); wireCut($('cut'), () => cut, cutChanged); $('zoom').oninput = event => { zoomCut(cut, event.target.value / 100); cutChanged(); }; }
  showSent();
}
const BACKS = [['', '自動'], ['b3261e', '紅'], ['c2570c', '橘'], ['a37500', '黃'], ['2e7d32', '綠'], ['00798a', '青'], ['1e55b3', '藍'], ['6a35b8', '紫'], ['ad1f66', '粉紅'], ['4a4d57', '灰'], ['000000', '黑']];
/** The icon, the colour behind it and how the name is written. */
function renderStyle(box, b, id) {
  const { icon: own, back = '', size = '', place = '' } = b.style || {}, part = make('details', { className: 'block', id: 'style', open: hasStyle(b.style) || renderStyle.open === id });
  const row = (key, now, title, choices) => `<h3>${title}</h3><div class="seg" role="group" aria-label="${title}">${choices.map(([value, text]) => `<button data-do="style:${key}:${value}" aria-pressed="${now === value}">${text}</button>`).join('')}</div>`;
  part.innerHTML = `<summary>圖示、底色和文字</summary>${b.picture ? '' : `<h3>底色</h3><div class="swatches" role="group" aria-label="底色">${BACKS.map(([color, text]) => `<button data-do="style:back:${color}" aria-pressed="${back === color}" aria-label="${text}" title="${text}"><svg width="30" height="30" aria-hidden="true"><circle cx="15" cy="15" r="13" fill="${color ? `#${color}` : 'url(#g-rainbow)'}" stroke="#fff5"/></svg></button>`).join('')}<label title="自己選">自己選<input id="style-back" type="color" value="#${back || '1e55b3'}"></label></div>`}
    ${row('place', place, '名字放哪裡？', [['', '下面'], ['top', '上面'], ['only', b.picture ? '正中間' : '只有字']])}${row('size', size, '字多大？', [['small', '小'], ['', '適中'], ['large', '大']])}
    ${nameOn(b) ? '' : '<p class="soft">現在沒有顯示名字；要顯示，請勾選上面的「在圖上顯示名字」。</p>'}${b.picture || place === 'only' ? '' : `<h3>圖示</h3><div class="icons" role="group" aria-label="圖示"><button data-do="style:icon:" aria-pressed="${!own}">自動</button>${Object.keys(ICONS).filter(name => !['music-stop'].includes(name)).map(name => `<button data-do="style:icon:${name}" aria-pressed="${own === name}" aria-label="${name}" title="${name}">${icon(name, 22)}</button>`).join('')}</div>`}
    <div class="row-buttons">${hasStyle(b.style) ? '<button data-do="unstyle">全部回到自動</button>' : ''}${parseCid(id).model === 'M4315' ? '<button data-do="styleall">這一頁每顆都用這個底色和字</button>' : ''}</div>`;
  part.ontoggle = () => { renderStyle.open = part.open ? id : null; }; box.append(part);
  if ($('style-back')) $('style-back').onchange = event => setStyle('back', event.target.value.slice(1).toLowerCase());
}
function setStyle(key, value) {
  renderStyle.open = ui.sel;
  change(next => editBinding(next, ui.sel, b => { const style = { ...b.style, [key]: value }; for (const k of Object.keys(style)) if (!style[k]) delete style[k]; if (hasStyle(style)) b.style = style; else delete b.style; }));
  renderPanel();
}

/* ---------- moving and copying keys ---------- */
let clip = null;
/** Everything that belongs to one control on the page that is shown: what it does with every movement, its picture, and the value it shows. */
const contentOf = (p, id) => { const { model, index } = parseCid(id); return structuredClone({ model, bindings: p.bindings.filter(b => b.model === model && b.control_index === index), face: model === 'M4315' && p.key_faces?.find(f => f.slot === index)?.face || '' }); };
const isEmpty = content => !content.bindings.length && !content.face;
function putContent(p, id, content) {
  const { model, index } = parseCid(id);
  p.bindings = [...p.bindings.filter(b => b.model !== model || b.control_index !== index), ...content.bindings.map(b => ({ ...structuredClone(b), control_index: index }))];
  if (model === 'M4315') { const faces = withFace(p.key_faces, index, content.face); if (faces.length) p.key_faces = faces; else delete p.key_faces; }
}
function moveKey(from, to, copies) {
  change(next => { const p = pageOf(next), one = contentOf(p, from), other = contentOf(p, to); putContent(p, to, one); if (!copies) putContent(p, from, other); }, { raw: true });
  if (ui.view === 'control') { ui.sel = to; renderPanel(); } refreshValues();
  toast(`${controlName(from)}${copies ? '複製到' : '和'}${controlName(to)}${copies ? '了' : '互換了'}，按「復原」可以改回來`);
}
function copyControl(id) { const content = contentOf(page(), id); if (isEmpty(content)) return toast('這顆還沒有設定，沒有東西可以複製'); clip = content; toast(`複製了「${content.bindings[0]?.label || controlName(id)}」，點另一顆再按「貼上」；也可以換到別頁或別組再貼`); renderPanel(); }
function pasteControl(id) {
  if (!clip) return toast('還沒有複製任何一顆'); if (clip.model !== parseCid(id).model) return toast(`這是從${MODULES[clip.model].name}複製的，只能貼到同一種模組`);
  change(next => putContent(pageOf(next), id, clip), { raw: true }); renderPanel(); refreshValues(); toast(`貼到${controlName(id)}了`);
}
let cutTimer = 0;
const bytesToBase64 = bytes => { let s = ''; for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000)); return btoa(s); };
async function choosePicture(file, id) {
  if (!file || !connected || trying()) return;
  await saveCut();
  const isGif = file.type === 'image/gif' || /\.gif$/i.test(file.name);
  if (isGif && file.size <= 1.5 * 1024 * 1024) {
    try {
      const opened = await openPicture(file);
      const rawB64 = bytesToBase64(new Uint8Array(await file.arrayBuffer()));
      const [name] = (await api('pictures', 'PUT', { images: [rawB64] })).images;
      images.set(name, cutTo(opened, sideOf(parseCid(id).model)));
      if (id === 'M131E:0' && page().dial) change(next => { delete pageOf(next).dial; });
      change(next => editBinding(next, id, b => { b[parseCid(id).way ? 'moved_picture' : 'picture'] = name; }), { always: true });
      lastDeck = ''; refresh(); renderPanel();
      toast('已上傳單鍵動圖（GIF），會在按鍵上自動播放！');
      return;
    } catch (error) { return toast(`動圖上傳失敗：${error.detail || error.message}`); }
  }
  try { const opened = await openPicture(file); if (pictured() !== id || !find(id)) return; cut = Object.assign(opened, { id, page: pageId(), step: `picture:${++choosePicture.count}` }); }
  catch (error) { return toast(error.message); }
  // Whoever chooses a picture for the dial wants to see it.
  if (id === 'M131E:0' && page().dial) change(next => { delete pageOf(next).dial; });
  cutChanged(); renderPanel(); $('cut')?.scrollIntoView({ block: 'nearest' });
}
choosePicture.count = 0;
/** Shows it at once, and saves a moment after the last change. */
function cutChanged() {
  cut.busy = true; cut.error = ''; images.set('cut', cutTo(cut, sideOf(parseCid(cut.id).model)));
  showCut(); if ($('zoom')) $('zoom').value = Math.round(cut.zoom * 100);
  if (document.querySelector('[data-picture=cut] canvas')) for (const canvas of document.querySelectorAll('[data-picture=cut] canvas')) canvas.getContext('2d').drawImage(images.get('cut'), 0, 0); else { refresh(); touchHeader(); }
  showSent(); clearTimeout(cutTimer); cutTimer = setTimeout(saveCut, 500);
}
async function saveCut() {
  clearTimeout(cutTimer); const mine = cut; if (!mine?.busy || mine.saving) return mine?.saving;
  const work = async () => {
    const canvas = images.get('cut'), [name] = (await api('pictures', 'PUT', { images: [await pngOf(canvas)] })).images;
    if (cut === mine && images.get('cut') !== canvas) return; // changed meanwhile; the next round saves that
    images.set(name, canvas); mine.busy = false;
    change(next => { const p = next.profiles.find(p => p.id === mine.page); if (p) editBinding(next, mine.id, b => { b[parseCid(mine.id).way ? 'moved_picture' : 'picture'] = name; }, p.bindings); if (p) sharePages(next, p.id); }, { typing: mine.step, always: true });
  };
  mine.saving = work().catch(error => { mine.busy = false; mine.error = `圖片沒有存成功。${error.detail || error.message}`; }).finally(() => { mine.saving = null; if (mine.busy && cut === mine) saveCut(); showSent(); });
  return mine.saving;
}
/** The picture is done with; what was changed last is still saved. */
function closeCut() { if (cut) { saveCut(); cut = null; } }
/** Lets a picture be moved and zoomed on its canvas. */
function wireCut(canvas, get, changed) {
  let from = null;
  canvas.onpointerdown = event => { if (event.button) return; from = [event.clientX, event.clientY]; canvas.setPointerCapture(event.pointerId); canvas.classList.add('moving'); };
  canvas.onpointermove = event => { if (!from) return; const { width, height } = canvas.getBoundingClientRect(); moveCut(get(), (event.clientX - from[0]) / width, (event.clientY - from[1]) / height); from = [event.clientX, event.clientY]; changed(); };
  canvas.onpointerup = canvas.onpointercancel = () => { from = null; canvas.classList.remove('moving'); };
  canvas.addEventListener('wheel', event => { event.preventDefault(); const cut = get(); zoomCut(cut, cut.zoom * (event.deltaY < 0 ? 1.1 : 1 / 1.1)); changed(); }, { passive: false });
  canvas.onkeydown = event => {
    const cut = get();
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key], by = event.shiftKey ? .1 : .02;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (way) moveCut(cut, way[0] * by, way[1] * by); else if (event.key === '+' || event.key === '=') zoomCut(cut, cut.zoom * 1.1); else if (event.key === '-') zoomCut(cut, cut.zoom / 1.1); else return;
    event.preventDefault(); changed();
  };
}

/* ---------- lights ---------- */
// Strong ones, because the lights show pale colours as white.
const LEDS = [['ff0000', '紅色'], ['ff5a00', '橘色'], ['ffc800', '黃色'], ['00ff30', '綠色'], ['00d8ff', '青色'], ['0040ff', '藍色'], ['7a00ff', '紫色'], ['ff1478', '粉紅色'], ['ffffff', '白色']];
const rgbOf = hex => [0, 2, 4].map(i => parseInt(hex.replace('#', '').slice(i, i + 2), 16));
const GLOWS = [['steady', '固定一色'], ['breathing', '呼吸'], ['cycling', '慢慢變色'], ['rainbow', '七彩'], ['by_temperature', '跟溫度變色'], ['by_volume', '跟音量變色']];
const lightTarget = () => ui.view === 'base-light' ? 'M0064:0' : ui.sel;
/** `light`: { color, effect }, or null to leave the light to the module. */
function setLight(zones, light, options) {
  const { model } = parseCid(lightTarget()), { color, effect } = light || {};
  change(next => { const p = pageOf(next), lights = (p.lights || []).filter(l => l.model !== model || !zones.includes(l.zone)); if (light) lights.push(...zones.map(zone => ({ model, zone, color, ...(effect && effect !== 'steady' ? { effect } : {}) }))); if (lights.length) p.lights = lights; else delete p.lights; }, options);
  if (!options) renderPanel();
}
/** The light with another colour. Several colours at once make place for it. */
const coloured = color => { const { model, index } = parseCid(lightTarget()), now = lightOf(model, index); return { color, effect: now?.effect === 'breathing' && color.some(Boolean) ? 'breathing' : 'steady' }; };
function renderBaseLight(box) {
  box.innerHTML = head('底座燈光', '幫 MasterHub 底座（M0064）設定專屬燈光顏色，或讓它跟著電腦溫度、音量自動變色。') + '<div id="base-light-box" class="block"></div>';
  renderLight($('base-light-box'), 'M0064:0');
}
function renderLight(box, id) {
  const { model, index } = parseCid(id), light = lightOf(model, index), many = manyColours(light), now = many ? '' : hexOf(light), effect = light?.effect || 'steady', off = now === '#000000', own = now && !off && !LEDS.some(([hex]) => `#${hex}` === now);
  const dot = (hex, ring) => `<svg width="30" height="30" viewBox="0 0 30 30" aria-hidden="true"><circle cx="15" cy="15" r="12" fill="#${hex}"${ring ? ' stroke="#fff" stroke-width="2.5"' : ''}/></svg>`;
  const hint = !light
    ? '「不指定」就是不去管它，燈照模組自己的方式亮，剛接上電時通常就是七彩變化。想確定是七彩，請選「七彩」。'
    : effect === 'by_temperature'
      ? '跟著 CPU／GPU 最高溫度自動變色：低溫藍色 → 正常綠色 → 偏熱橘色 → 高溫紅色。'
      : effect === 'by_volume'
        ? '跟著電腦音量自動變色：靜音紅色、低音量綠色、中音量青色、高音量橘紅色。'
        : many
          ? '顏色由模組自己輪流變，不用選。'
          : '每一組按鍵可以有自己的燈光，換組時會跟著變。';
  box.innerHTML = `<h3 id="light-title">燈光</h3><div class="tiles faces" role="group" aria-labelledby="light-title"><button class="tile" data-do="led:none" aria-pressed="${!light}">不指定</button>${GLOWS.map(([name, text]) => `<button class="tile" data-do="glow:${name}" aria-pressed="${!!light && !off && effect === name}">${text}</button>`).join('')}<button class="tile" data-do="led:off" aria-pressed="${off}">關燈</button></div>
  ${many ? '' : `<div class="leds" role="group" aria-label="燈光顏色">${LEDS.map(([hex, name]) => `<button data-do="led:${hex}" aria-label="${name}" title="${name}" aria-pressed="${now === `#${hex}`}">${dot(hex, now === `#${hex}`)}</button>`).join('')}<label class="${own ? 'on' : ''}" title="自己調顏色"><input id="led-pick" type="color" aria-label="自己調顏色" value="${now && !off ? now : '#ffb057'}"></label></div>`}
  <p class="soft">${hint}</p>${model === 'M0064' ? '' : `<div class="row-buttons"><button data-do="leds">${MODULES[model].count} ${model === 'M005S' ? '根' : '顆'}都一樣</button></div>`}`;
}

/* ---------- the wall across the fifteen screens ---------- */
const wallPanel = () => activity.panels.find(p => p.model === 'M4315'), wallTurns = () => wallPanel()?.turns ?? 0;
/** Asks the engine what it has; draws the panel again only if that changed. */
async function loadWall(quiet = false) {
  const before = JSON.stringify(wall); wall = await api('wall');
  for (const id of covers.keys()) if (!wall.walls.some(w => w.id === id)) covers.delete(id);
  const missing = wall.walls.filter(w => !covers.has(w.id)); for (const { id } of missing) covers.set(id, null);
  await Promise.all(missing.map(async ({ id }) => { try { covers.set(id, await coverOf(await api(`wall/cover/${id}`))); } catch { /* the name is enough */ } }));
  if (!quiet && ui.view === 'wall' && !trying() && (missing.length || before !== JSON.stringify(wall)) && !document.activeElement?.matches('#dynamic select')) renderPanel();
}
const secondsText = seconds => `${Math.round(seconds * 10) / 10} 秒`;
function renderWall(box) {
  const all = wall?.walls || [], full = all.length >= (wall?.limits.walls ?? 8), panel = wallPanel(), choice = (whole, text) => `<button data-do="wallfit:${whole ? 'whole' : 'fill'}" aria-pressed="${film?.whole === whole}">${text}</button>`, times = [[10, '10 秒'], [30, '30 秒'], [60, '1 分鐘'], [300, '5 分鐘'], [1800, '30 分鐘']];
  const pick = (id, text, now, never) => `<label class="field">${text}<select id="${id}">${[...times, ...(now && !times.some(([n]) => n === now) ? [[now, `${now} 秒`]] : []), ['', never]].map(([n, words]) => `<option value="${n}" ${n === (now ?? '') ? 'selected' : ''}>${words}</option>`).join('')}</select></label>`;
  const follow = item => `<label class="field">什麼時候播？<select data-wallpage="${item.id}"><option value="">每一組按鍵都播</option>${setsOf(config).map(p => `<option value="${esc(p.id)}" ${p.id === item.page ? 'selected' : ''}>只在「${esc(pageName(p))}」這組</option>`).join('')}${item.page && !config.profiles.some(p => p.id === item.page) ? `<option value="${esc(item.page)}" selected>那一組已經刪掉了，不會播</option>` : ''}</select></label>`;
  box.innerHTML = head('十五屏拼圖牆', '圖片或影片拼滿 15 個按鍵螢幕，最多放 8 面，會輪流播。按任一顆鍵，就回到平常的按鍵圖示。') +
    (panel ? '' : '<p class="tip">15 鍵螢幕還沒接上。可以先做好，接上後就會出現。</p>') +
    (making ? `<div class="block"><h3 id="making-text" role="status">${esc(making.text)}</h3><progress id="making" max="1" value="${making.part}" aria-label="進度"></progress><div class="row-buttons"><button data-do="wallstop">停止</button></div><p class="soft">做好之前請不要關掉這個畫面。</p></div>`
      : film ? `<div class="block"><h3>怎麼裁？</h3><canvas id="wall" tabindex="0" role="img" aria-label="拼圖牆預覽。用方向鍵移動，加號放大，減號縮小"></canvas><div class="seg" role="group" aria-label="怎麼放">${choice(false, '填滿裁切')}${choice(true, '完整放入')}</div>
      <label class="field">放大<input id="wall-zoom" type="range" min="100" max="500" value="${Math.round(film.zoom * 100)}"></label>${film.seconds > MAX_SECONDS ? `<label class="field">從第 <span id="wall-from">${secondsText(film.start)}</span>開始<input id="wall-start" type="range" min="0" max="${Math.floor(film.seconds - 1)}" step="0.5" value="${film.start}"></label>` : ''}
      ${film.seconds ? `<h3 id="wall-speed">每秒幾張？</h3><div class="seg" role="group" aria-labelledby="wall-speed">${SPEEDS.map(n => `<button data-do="wallspeed:${n}" aria-pressed="${film.speed === n}">${n} 張</button>`).join('')}</div><p class="soft">張數越多越順，電腦也要多做一點事。一般用 15 張就好。</p>` : ''}
      <p class="soft">已經自動置中裁好，可以在圖上拖曳調整。${film.seconds ? `會放 ${secondsText(framesOf(film) * delayOf(film) / 1000)}，然後重複。` : ''}${film.converted ? '這段影片已自動轉換格式。' : ''}${film.stuck ? '這個瀏覽器讀不了會動的圖，只用第一張畫面。' : ''}</p>
      <div class="row-buttons"><button class="main" data-do="wallput" ${connected ? '' : 'disabled'}>放到 15 個螢幕</button><button data-do="wallcentre">擺回中間</button><button data-do="wallfile">換一個檔案</button><button data-do="wallclose">取消</button></div></div>`
        : `${all.length ? `<div class="block"><p role="status">${wall.showing ? `正在播放「${esc(all.find(w => w.id === wall.showing)?.name)}」。` : wall.on ? wall.idle_seconds ? '現在顯示按鍵圖示，停手一會兒就會自動播放。' : '現在顯示按鍵圖示。' : '已停用，螢幕只顯示按鍵圖示。'}</p><div class="row-buttons">${wall.showing ? '<button class="main" data-do="wall:icons">回到按鍵圖示</button>' : ''}<button data-do="wall:settings">${wall.on ? '全部停用' : '重新啟用'}</button></div>
      ${pick('wall-idle', '按過按鍵後，多久再播？', wall.idle_seconds, '不要自動播')}${all.length > 1 ? pick('wall-change', '多久換下一面？', wall.change_seconds, '不要自動換') : ''}</div>
      ${all.map(item => `<div class="card"><h3>${esc(item.name)}</h3><canvas class="wall-cover" data-cover="${item.id}" role="img" aria-label="${esc(item.name)}"></canvas><p>${wall.showing === item.id ? '正在播放。' : ''}${item.frames > 1 ? `長度 ${secondsText(item.frames * item.delay_ms / 1000)}，每秒 ${Math.round(1000 / item.delay_ms)} 張。` : '一張圖片。'}</p>${panel && item.turns !== panel.turns ? '<p class="tip warn">15 鍵螢幕後來轉了方向，這一面會是歪的。請移除後重新選一次檔案。</p>' : ''}${follow(item)}<div class="row-buttons">${wall.showing === item.id ? '' : `<button data-do="wall:show:${item.id}">現在播放</button>`}<button class="danger" data-do="wall:remove:${item.id}">移除</button></div></div>`).join('')}` : ''}
      <div class="block"><h3>${all.length ? '再加一面' : '選圖片或影片'}</h3>${full ? '<p>已經放滿了，請先移除一面。</p>' : ''}<div class="row-buttons"><button ${all.length ? '' : 'class="main"'} data-do="wallfile" ${connected && !full ? '' : 'disabled'}>選圖片或影片</button></div>
      <ul class="bullets soft"><li>會自動裁成螢幕的比例，也可以自己調整位置。</li><li>影片最長 ${MAX_SECONDS} 秒、沒有聲音，會一直重複。每秒可選 ${SPEEDS.join('、')} 張；以前放的影片要重新選一次檔案才會變順。</li><li>MP4、MOV、WebM、GIF 直接可用；WMV、AVI 等會自動轉換。少數沒有解碼器的影片轉不了，會告訴你。</li><li>第一下按鍵只會叫回圖示，再按一次才執行動作。旋鈕和滾輪不受影響。</li><li>每個螢幕只有 72 × 72 點，字太小會看不清楚。</li></ul></div>`) +
    '<input id="wall-file" type="file" accept="image/*,video/*,.mkv,.wmv,.asf,.avi,.mov,.m2ts,.mts,.ts,.vob,.3gp" hidden>';
  $('wall-file').onchange = () => chooseWall($('wall-file').files[0]);
  if ($('wall')) { [$('wall').width, $('wall').height] = wallSize(film.turns); drawWall(); wireCut($('wall'), () => film, drawWall); $('wall-zoom').oninput = event => { zoomCut(film, event.target.value / 100); drawWall(); }; }
  if ($('wall-start')) $('wall-start').oninput = event => { film.start = Number(event.target.value); film.restart?.(); $('wall-from').textContent = secondsText(film.start); };
  for (const canvas of box.querySelectorAll('[data-cover]')) { const { id, turns } = all.find(w => w.id === Number(canvas.dataset.cover)); [canvas.width, canvas.height] = wallSize(turns); if (covers.get(id)) drawTiles(canvas, covers.get(id), turns); }
  const seconds = value => value ? Number(value) : null;
  if ($('wall-idle')) $('wall-idle').onchange = event => tellWall('settings', { on: wall.on, idle_seconds: seconds(event.target.value), change_seconds: wall.change_seconds });
  if ($('wall-change')) $('wall-change').onchange = event => tellWall('settings', { on: wall.on, idle_seconds: wall.idle_seconds, change_seconds: seconds(event.target.value) });
  for (const select of box.querySelectorAll('[data-wallpage]')) select.onchange = () => tellWall('page', { id: Number(select.dataset.wallpage), page: select.value || null });
}
async function tellWall(what, body) { try { wall = await api(`wall/${what}`, 'POST', body); if (what === 'remove') covers.delete(body.id); await loadWall(true); renderPanel(); } catch (error) { toast(error.detail || error.message); } }
/** Shows a wall as the keys will: with the gaps between them. */
function drawTiles(canvas, whole, turns) { const pen = canvas.getContext('2d'); pen.fillStyle = '#0b0a0d'; pen.fillRect(0, 0, canvas.width, canvas.height); pen.save(); pen.beginPath(); for (const place of wallPlaces(turns)) { const [x, y, side] = placeOf(place); pen.roundRect(x, y, side, side, 10); } pen.clip(); pen.drawImage(whole, 0, 0); pen.restore(); }
function drawWall() {
  const canvas = $('wall'); if (!canvas || !film) return;
  const [width, height] = wallSize(film.turns); drawTiles(canvas, drawCut(make('canvas', { width, height }), film), film.turns);
  if ($('wall-zoom')) $('wall-zoom').value = Math.round(film.zoom * 100);
}
function closeFilm() { clearInterval(film?.timer); film?.close(); film = null; }
/** Plays the part that will be used, over and over. */
function playFilm() {
  const mine = film; if (!mine?.seconds) return; let begun = performance.now(), drawing = false;
  mine.restart = () => { begun = performance.now(); if (mine.video) { mine.video.currentTime = mine.start; mine.video.play().catch(() => {}); } }; mine.restart();
  mine.timer = setInterval(async () => {
    if (drawing || document.hidden || ui.view !== 'wall') return; const length = framesOf(mine) * delayOf(mine) / 1000; drawing = true;
    try { if (mine.video) { if (mine.video.ended || mine.video.currentTime >= mine.start + length) mine.restart(); mine.draw(); } else await mine.at(mine.start + (performance.now() - begun) / 1000 % length); if (film === mine) drawWall(); } catch { /* the next one */ } finally { drawing = false; }
  }, delayOf(mine));
}
function progress(mine, text, part) { if (making !== mine) return; Object.assign(mine, { text, part }); if ($('making')) { $('making').value = part; if ($('making-text').textContent !== text) $('making-text').textContent = text; } }
const stopped = () => Object.assign(Error('已停止'), { stopped: true });
/** Has Windows make an MP4 of a film that the browser cannot play. */
async function convertFilm(file, mine) {
  const piece = 2 * 1048576, go = () => { if (making !== mine) throw stopped(); };
  try {
    const { source } = await api('wall/source', 'POST', { name: file.name, size: file.size });
    for (let at = 0; at < file.size; at += piece) {
      go(); progress(mine, '正在把影片交給 Windows 轉換…', at / file.size / 2);
      const response = await fetch(`${API_BASE}/api/wall/source/${source}/${at}`, { method: 'PUT', headers: { 'Content-Type': 'application/octet-stream' }, body: file.slice(at, at + piece) });
      if (!response.ok) throw Object.assign(Error(), { detail: (await response.json()).error });
    }
    progress(mine, '正在自動轉換格式…', .6);
    for (;;) {
      go(); const { state, error } = await api(`wall/source/${source}`); if (state === 'failed') throw Object.assign(Error(), { detail: error }); if (state === 'ready') break;
      await new Promise(done => setTimeout(done, 400));
    }
    return await (await fetch(`${API_BASE}/api/wall/source/${source}/film`)).blob();
  } finally { quietly(api('wall/source/done', 'POST', {})); }
}
async function chooseWall(file) {
  if (!file || !connected || making) return;
  closeFilm(); const mine = making = { text: '正在打開…', part: 0 }; renderPanel(true);
  try { const opened = await openWall(file, wallTurns(), one => convertFilm(one, mine)); if (making !== mine) return opened.close(); film = opened; }
  catch (error) { if (!error.stopped) toast(error.detail || error.message || '這個檔案打不開'); }
  finally { if (making === mine) making = null; if (ui.view === 'wall') renderPanel(true); }
  playFilm();
}
async function putWall() {
  if (!film || making || !connected) return;
  const mine = making = { text: '正在切成 15 格…', part: 0 }, source = film; clearInterval(source.timer); source.video?.pause(); renderPanel(true);
  try {
    const { upload } = await api('wall/begin', 'POST', { name: source.name, frames: framesOf(source), delay_ms: delayOf(source), turns: source.turns });
    const done = await makeWall(source, { draw: canvas => drawCut(canvas, source), send: tiles => api('wall/tiles', 'POST', { upload, tiles }), progress: (n, all) => progress(mine, `正在切成 15 格…${all > 1 ? `第 ${n} 張，共 ${all} 張` : ''}`, n / all), go: () => making === mine });
    if (!done) return;
    wall = await api('wall/finish', 'POST', { upload }); making = null; closeFilm(); covers.delete(wall.showing); await loadWall(true); toast('放好了，請看 15 鍵螢幕');
  } catch (error) { toast(`沒有放成功。${error.detail || error.message}`); }
  finally { if (making === mine) making = null; if (film) playFilm(); if (ui.view === 'wall') renderPanel(true); }
}

/* ---------- how bright the screens are ---------- */
async function loadBright() { bright = await api('brightness'); if (ui.view === 'bright' && !trying()) renderPanel(); }
function renderBright(box) {
  if (!bright) { box.innerHTML = head('螢幕亮度', '正在問螢幕…'); return; }
  const now = bright.modules || { keys: 100, dial: 100, dim_after_seconds: null, dim_to: 10 }, level = bright.computer.length ? Math.round(bright.computer.reduce((sum, n) => sum + n, 0) / bright.computer.length) : null, slider = (id, text, value, min) => `<label class="field">${text}　<output id="${id}-text">${value}%</output><input class="slider" id="${id}" type="range" min="${min}" max="100" value="${value}"></label>`;
  const waits = [['', '不要自動變暗'], [60, '1 分鐘'], [300, '5 分鐘'], [600, '10 分鐘'], [1800, '30 分鐘'], [3600, '1 小時']]; if (now.dim_after_seconds && !waits.some(([n]) => n === now.dim_after_seconds)) waits.push([now.dim_after_seconds, `${now.dim_after_seconds} 秒`]);
  box.innerHTML = head('螢幕亮度和方向', '每一組按鍵都一樣。') + `<div class="card"><h3>MasterHub 的螢幕</h3>${slider('light-keys', '15 鍵螢幕', now.keys, 1)}${slider('light-dial', '螢幕旋鈕', now.dial, 1)}
    <label class="field">多久沒用就變暗？<select id="light-after">${waits.map(([n, text]) => `<option value="${n}" ${n === (now.dim_after_seconds ?? '') ? 'selected' : ''}>${text}</option>`).join('')}</select></label>${now.dim_after_seconds ? slider('light-dim', '變暗到', now.dim_to, 1) + '<p class="soft">碰任何一顆按鍵、旋鈕、滾輪或推桿就會亮回來，那一下也照樣有作用。</p>' : ''}<label class="check"><input id="light-away" type="checkbox" ${bright.dark_when_away ? 'checked' : ''}>電腦鎖定、睡眠或螢幕關掉時，裝置的螢幕和燈也關掉</label><p class="soft">回來就自動恢復。想自己關，可以把「關掉裝置的螢幕和燈」放到一顆按鍵上，碰任何一顆就回來。</p>${bright.modules ? '' : '<p class="soft">還沒設定過，現在是裝置自己的亮度。你一調整，之後就照這裡的。</p>'}</div>
    <div class="card"><h3>電腦的螢幕</h3>${level === null ? '<p>這台電腦的螢幕不讓程式調亮度，請用螢幕上的按鈕。</p>' : slider('light-computer', bright.computer.length > 1 ? `${bright.computer.length} 個螢幕一起` : '亮度', Math.max(5, level), 5)}<p class="soft">也可以讓旋鈕、滾輪、推桿或按鍵來調：點圖上的那一顆，選「電腦螢幕亮度」。</p></div>${HAS_SCREEN.map(turnBox).join('')}`;
  const wire = (id, send) => { const input = $(id); if (!input) return; input.oninput = () => { $(`${id}-text`).textContent = `${input.value}%`; clearTimeout(wire[id]); wire[id] = setTimeout(async () => { try { await send(Number(input.value)); } catch (error) { toast(error.detail || error.message); } }, 200); }; };
  const save = async more => { bright.modules = await api('brightness/modules', 'PUT', { ...now, ...more }); Object.assign(now, bright.modules); };
  wire('light-keys', keys => save({ keys })); wire('light-dial', dial => save({ dial })); wire('light-dim', dim_to => save({ dim_to }));
  wire('light-computer', async level => { await api('brightness/computer', 'POST', { level }); bright.computer = bright.computer.map(() => level); });
  $('light-away').onchange = async event => { const on = event.target.checked; try { bright.dark_when_away = (await api('brightness/away', 'PUT', { on })).on; } catch (error) { event.target.checked = !on; toast(error.detail || error.message); } };
  $('light-after').onchange = async event => { try { await save({ dim_after_seconds: event.target.value ? Number(event.target.value) : null }); renderPanel(); } catch (error) { toast(error.detail || error.message); } };
}

/* ---------- what the real keys do ---------- */
async function pollActivity() {
  if (pollActivity.running || document.hidden || !connected) return; pollActivity.running = true;
  const before = saves, clicks = useClicks;
  try {
    const [act, live] = await Promise.all([api('activity'), api('live-state').catch(() => liveState)]);
    activity = { ...act, saves: before };
    liveState = live;
    await loadValues().catch(() => {});
    if (act.active_profile_id && act.active_profile_id !== config.active_profile_id && before === saves && !dirty && !sending) await look(true);
    if (clicks === useClicks && !usePosts && !trying() && !dirty && !sending) followUses(act);
    showSent(); showHeard(); showPlaying(); paintDeck();
    if (ui.view === 'wall') await loadWall();
  } catch { /* engineDown has said so */ } finally { pollActivity.running = false; }
}
const heardAt = ({ kind, value, model }) => kind === 'press' ? '按下' : kind === 'long_press' ? '長按' : kind === 'double_press' ? '連按兩下' : kind === 'hold_turn' ? value > 0 ? '按住右轉' : '按住左轉' : kind === 'slide' ? `推到 ${value}%` : model === 'M032LE' ? value > 0 ? '往上滾' : '往下滾' : value > 0 ? '往右轉' : '往左轉';
function showHeard() {
  const last = activity.events[0], { volume } = activity, fresh = last && last.ago_ms < 20000, parts = [];
  if (fresh) {
    const id = cid(last.model, last.control_index), text = last.text.startsWith('switched profile to ') ? `已換到「${pageName(config.profiles.find(p => p.id === config.active_profile_id))}」` : last.text;
    parts.push(`${native ? '剛才收到' : '虛擬引擎剛才收到'}：${MODULES[last.model]?.name || ''}${controlName(id) === MODULES[last.model]?.name ? '' : `的${controlName(id)}`}${heardAt(last)}。${last.label ? `${last.label}：` : ''}${text}`);
  }
  if (volume && !(fresh && last.text.includes(`電腦音量 ${volume.percent}%`))) parts.push(`電腦音量 ${volume.percent}%${volume.muted ? '（靜音）' : ''}`);
  const text = parts.join('　｜　'), box = $('heard'); if (box.textContent !== text) box.textContent = text;
  box.hidden = !text; box.classList.toggle('bad', !!fresh && !last.ok);
  if (fresh && last.number !== showHeard.last) { showHeard.last = last.number; if (last.text.startsWith('switched profile to ')) look(false); }
}
/** A sequence that the engine runs on its own can be stopped here too. */
function showPlaying() {
  const { playing, ended } = activity, box = $('playing'), text = playing ? `正在執行「${playing.name}」` : '';
  if (box.dataset.text !== text) { box.dataset.text = text; box.innerHTML = text ? `<span>${esc(text)}</span><button data-do="halt">停止</button>` : ''; box.hidden = !text; }
  if (ended && showPlaying.last !== undefined && ended.number !== showPlaying.last) toast(`「${ended.name}」${ended.text}`);
  showPlaying.last = ended?.number ?? 0;
}
setInterval(pollActivity, 1000);

/* ---------- trying: happens in this page only and never calls the engine ---------- */
let run = 0, bubbleTimer = 0, flash = null;
// The sequence that is being tried; the same key stops it.
let looping = null;
const setMode = mode => {
  if (recording || !connected || ui.mode === mode) return;
  closeCut();
  run++; looping = null; ui.mode = mode; pc = newComputer(); turns = {}; faders = {}; log = []; ui.pending = null; ui.step = null; ui.ask = null; ui.placing = null;
  ui.tryPage = config.active_profile_id; $('bubble').classList.remove('on'); refresh(); renderPanel(true);
};
function report(way, who, text) {
  const { model, index } = parseCid(way), id = cid(model, index);
  const box = $('deckbox').querySelector(`[data-c="${id}"] .area`), stage = $('stage').getBoundingClientRect();
  if (log[0]?.id === id && !id.startsWith('M4315')) log.shift();
  log = [{ id, who, text }, ...log].slice(0, 6);
  if (box) {
    const r = box.getBoundingClientRect(), b = $('bubble'); b.textContent = text;
    const half = Math.min(b.offsetWidth / 2 + 8, stage.width / 2); b.style.left = `${clamp(r.left + r.width / 2 - stage.left, half, stage.width - half)}px`; b.style.top = `${r.top - stage.top + 2}px`;
    b.classList.add('on'); clearTimeout(bubbleTimer); bubbleTimer = setTimeout(() => b.classList.remove('on'), 1900);
  } else toast(text);
}
async function runBinding(id) {
  const { model, way } = parseCid(id), b = find(id), at = model === 'M005S' ? faders[id] ?? 50 : undefined, level = model === 'M131E' && way && !(way === 'press' && several(id)) && movedLevel(page().bindings, way), who = way ? `${controlName(id)}${wayName(model, way)}` : b?.label || controlName(id), mine = run, done = text => { report(id, who, text); if (trying()) { refresh(); renderPanel(); } else paintDeck(); };
  if (way && model === 'M131E' && b) { const mine = flash = { id: cid(model, 0), way }; setTimeout(() => { if (flash === mine) { flash = null; paintDeck(); } }, 1500); }
  if (way === 'press' && several(id)) { const { index } = parseCid(id), p = rawPage(); (pc.uses ??= {})[useKey(p.id, model, index)] = (usesOn(p)(model, index) + 1) % modesOf(p.bindings, model, index); return done(`旋鈕現在是「${find(cid(model, index))?.label || ''}」`); }
  if (looping?.id === id) { looping = null; return done('停下來了'); }
  if (!b) return done(way ? `${wayName(model, way)}還沒設定` : '這顆還沒設定');
  if (awaiting(b)) return done('匯入的設定還沒允許，不會執行');
  pc.page = pageId();
  let whole = b.action; if (whole.type === 'alternate') { const turn = `${pageId()}|${id}`; pc.second ??= {}; whole = (pc.second[turn] = !pc.second[turn]) ? whole.first : whole.second; }
  const act = action => { const result = simulate(action, pc, config, at); if (level && flash) { const number = Number(result.text.match(/(\d+)%$/)?.[1]); if (!Number.isNaN(number)) flash.reading = levelReading(level === 'volume' ? '音量' : '亮度', number); } if (result.page && trying()) pc.page = ui.tryPage = result.page; done(result.text); return result; }, home = () => { const p = page(); if (trying() && mine === run && model === 'M4315' && p?.page_of && p.back_to_first && !actionsIn(b.action, config.snippets).some(a => /^(switch_profile|key_page)$/.test(a.type))) { ui.tryPage = p.page_of; refresh(); } };
  if (!b.action.steps) { act(whole); return home(); }
  if (!b.action.steps.length) return done('還沒有步驟');
  const me = looping = { id }, over = () => mine !== run || looping !== me, steps = unpack(b.action.steps, config.snippets), rounds = [{ first: 0, left: b.action.repeat ?? 1 }];
  for (let at = 0; ; at++) {
    const step = steps[at];
    if (!step || step.repeat_end) {
      const round = rounds.at(-1); if (round.left !== 1) { if (round.left) round.left--; at = round.first - 1; } else { rounds.pop(); if (!step) break; }
      if (round.left !== 1 || step) await new Promise(go => setTimeout(go, 10));
    } else if (step.repeat !== undefined) rounds.push({ first: at + 1, left: step.repeat });
    else if (step.action) { if (act(step.action).stop) break; await new Promise(go => setTimeout(go, 350)); }
    else if (step.input) { done(`${stepText(step, config)}（只是示範）`); await new Promise(go => setTimeout(go, 350)); }
    else { done(waitText(step.delay_ms)); await new Promise(go => setTimeout(go, step.delay_ms)); }
    if (over()) return;
  }
  looping = null;
  home();
}
function renderTry(box) {
  const meters = Object.entries(pc.volumes).map(([name, value]) => `<div class="meter">${icon(name === '螢幕亮度' ? 'sun' : name === '麥克風' ? (pc.muted[name] ? 'mic-off' : 'mic') : pc.muted[name] ? 'volume-x' : 'volume-2', 19)}<span>${esc(name)}</span><progress max="100" value="${value}" aria-label="${esc(name)}${name === '螢幕亮度' ? '' : '音量'}"></progress><em>${pc.muted[name] ? '靜音' : `${value}%`}</em></div>`).join('');
  const flag = (on, yes, no) => `<span class="${on ? 'on' : ''}">${on ? yes : no}</span>`;
  box.innerHTML = head('試按中', '左邊的按鍵可以按、旋鈕可以轉。下面是模擬的電腦，不會動到你真正的電腦。', '') + (trayPaused || protectedMode ? '<p class="tip warn">現在真的按下按鍵不會有反應，因為控制暫停了或開著編輯保護。這裡先當作可以用。</p>' : '') +
    `<div class="pc">${meters}<div class="flags">${flag(pc.playing, '正在播放', '沒在播放')}${flag(pc.live, '直播中', '沒在直播')}${flag(pc.record, '錄影中', '沒在錄影')}${pc.scene ? `<span>場景：${esc(pc.scene)}</span>` : ''}${pc.output ? `<span>聲音從：${esc(pc.output)}</span>` : ''}</div>${pc.note ? `<p class="note">${esc(pc.note)}</p>` : ''}</div>
    <div class="block"><h3>剛剛發生</h3><ul class="log" aria-live="polite">${log.map(l => `<li><b>${esc(l.who)}</b>${esc(l.text)}</li>`).join('') || '<li><b>按鍵</b>點一下</li><li><b>旋鈕、滾輪</b>上下拖曳，或停在上面滾滑鼠</li><li><b>按住再轉</b>按著 Shift 再拖曳</li><li><b>推桿</b>上下拖曳</li>'}</ul></div><button class="main wide" data-do="mode:edit">${icon('pen-line', 18)}回去改設定</button>`;
}
function turn(id, step, held) { if (held && !find(`${id}:hold_increase`) && !find(`${id}:hold_decrease`)) held = false; turns[id] = (turns[id] || 0) + step; paintDeck(); runBinding(`${id}:${held ? 'hold_' : ''}${step > 0 ? 'increase' : 'decrease'}`); }
/** A click on a control. Rollers cannot be pressed. */
function press(id) { const ways = WAYS[parseCid(id).model]; if (!ways) runBinding(id); else if (ways.includes('press')) runBinding(`${id}:press`); else toast('滾輪要上下拖曳，或停在上面滾滑鼠'); }

/* ---------- pointer and keyboard on the deck ---------- */
let drag = null, dragBlock = null, swallowClick = false;
const hitAt = event => event.target.closest?.('.hit')?.dataset.c;
const deckScale = () => $('deck').getScreenCTM().a;
const isTurnable = id => /^M003K|^M032LE|^M131E/.test(id);
const mark = target => { document.querySelectorAll('.hit.drop').forEach(e => e.classList.remove('drop')); target?.classList?.add('drop'); };
function wireStage() {
  const stage = $('stage');
  stage.addEventListener('pointerdown', event => {
    swallowClick = false; if (event.button || recording || drag) return;
    const id = hitAt(event), spare = event.target.closest?.('[data-spare]')?.dataset.spare, onBase = !trying() && !event.target.closest?.('.takeoff,.turner,#placer') && event.target.closest?.('.mod')?.dataset.model;
    if (id?.startsWith('M4315') && !trying() && connected && !isEmpty(contentOf(page(), id))) drag = { key: id, x: event.clientX, y: event.clientY, to: null, started: false };
    else if (spare || onBase) startModule(spare || onBase, !!spare, event);
    else if (id && trying()) { drag = { id, x: event.clientX, y: event.clientY, from: faders[id] ?? 50, ran: null, moved: false, up: upOf(layout.at[parseCid(id).model][2]) }; stage.querySelector(`[data-c="${id}"]`).classList.add('down'); }
    else if (event.target.id === 'placer') movePlace(event);
  });
  stage.addEventListener('pointermove', event => { if (event.target.id === 'placer' && !drag) movePlace(event); });
  addEventListener('pointermove', event => {
    if (!drag) return;
    if (drag.key) {
      if (!drag.started) {
        if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 8) return;
        const { index } = parseCid(drag.key); drag.started = true; document.body.classList.add('dragging');
        const own = shownOf(index); $('ghost').innerHTML = `<svg width="64" height="64" viewBox="0 0 72 72">${face(find(drag.key), null, pictureOf(drag.key), null, own)}</svg>`; fillPictures($('ghost')); $('ghost').hidden = false;
      }
      $('ghost').style.left = `${event.clientX}px`; $('ghost').style.top = `${event.clientY}px`;
      const hit = document.elementFromPoint(event.clientX, event.clientY)?.closest?.('.hit'), to = hit?.dataset.c; drag.to = to?.startsWith('M4315') && to !== drag.key ? to : null; mark(drag.to && hit); return;
    }
    if (drag.model) return moveModule(event);
    // How far along the way that is up on the module: a module that is turned is pushed and rolled sideways.
    const dx = event.clientX - drag.x, dy = event.clientY - drag.y, along = dx * drag.up[0] + dy * drag.up[1];
    if (drag.id.startsWith('M005S')) {
      const value = clamp(Math.round(drag.from + along / (deckScale() * 1.14)), 0, 100); if (value === (faders[drag.id] ?? 50)) return;
      drag.moved = true; faders[drag.id] = value; paintDeck(); if (drag.ran === null || slides(find(drag.id)?.action)) { drag.ran = value; runBinding(drag.id); }
    } else if (isTurnable(drag.id)) {
      const moved = drag.id.startsWith('M032LE') ? along : dx - dy; if (Math.abs(moved) < 12) return;
      drag.moved = true; drag.x = event.clientX; drag.y = event.clientY; turn(drag.id, moved > 0 ? 1 : -1, event.shiftKey);
    }
  });
  const end = event => {
    if (!drag) return; const { id, model, started, spare, moved, at, key, to } = drag; drag = null; document.body.classList.remove('dragging'); $('ghost').hidden = true;
    document.querySelectorAll('.hit.down').forEach(e => e.classList.remove('down'));
    if (key) {
      mark(); if (!started) return;
      swallowClick = true; setTimeout(() => { swallowClick = false; }, 0);
      if (event.type === 'pointerup' && to) moveKey(key, to, event.ctrlKey);
      return;
    }
    if (model) {
      if (!started) return;
      // The click that follows belongs to the drag, not to the key under it.
      swallowClick = true; setTimeout(() => { swallowClick = false; }, 0); lastDeck = '';
      if (event.type !== 'pointerup' || !at) refresh(); else if (at !== 'off') putDown(model, at); else if (spare) refresh(); else takeOff(model);
    }
    else if (!moved && event.type === 'pointerup' && !id.startsWith('M005S')) press(id);
  };
  addEventListener('pointerup', end); addEventListener('pointercancel', end);
  stage.addEventListener('wheel', event => { const id = hitAt(event); if (!trying() || !id || !isTurnable(id)) return; event.preventDefault(); if (event.timeStamp - (wireStage.last || 0) < 60) return; wireStage.last = event.timeStamp; turn(id, event.deltaY < 0 ? 1 : -1); }, { passive: false });
  stage.addEventListener('click', event => {
    if (swallowClick) return event.stopPropagation();
    const id = hitAt(event), off = event.target.closest?.('.takeoff')?.dataset.off, turner = event.target.closest?.('.turner')?.dataset.turn, hold = event.target.closest?.('.hold')?.dataset.hold;
    if (off) takeOff(off); else if (turner) DO.rotate(turner); else if (event.target.id === 'placer') putDown(ui.placing, place); else if (hold) DO.place(hold); else if (id && !trying()) DO.select(id);
  });
  stage.addEventListener('keydown', event => {
    const id = hitAt(event), target = event.target, press = event.key === 'Enter' || event.key === ' ', rotate = event.key.toLowerCase() === 'r' && !event.ctrlKey && !event.metaKey && !event.altKey;
    if (target.dataset?.off && press) { event.preventDefault(); return takeOff(target.dataset.off); }
    if (target.dataset?.turn && press) { event.preventDefault(); return DO.rotate(target.dataset.turn); }
    const way = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[event.key];
    if (target.dataset?.hold) {
      const model = target.dataset.hold;
      if (event.key === 'Delete' || event.key === 'Backspace') { event.preventDefault(); takeOff(model); }
      if (rotate) { event.preventDefault(); DO.rotate(model); }
      if (way || press) { event.preventDefault(); DO.place(model); if (way) stepPlace(way); }
      return;
    }
    if (target.id === 'placer') { if (way) { event.preventDefault(); stepPlace(way); } if (press) { event.preventDefault(); putDown(ui.placing, place); } if (rotate) { event.preventDefault(); DO.rotate(ui.placing); } return; }
    if (!id) return;
    const letter = (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !trying() && event.key.toLowerCase();
    if (letter === 'c') { event.preventDefault(); return copyControl(id); }
    if (letter === 'v') { event.preventDefault(); return pasteControl(id); }
    if (press) { event.preventDefault(); if (trying()) { if (!event.repeat) press(id); } else DO.select(id); }
    else if (way && trying() && !id.startsWith('M4315')) {
      event.preventDefault();
      const { model } = parseCid(id), up = upOf(['M005S', 'M032LE'].includes(model) ? layout.at[model][2] : 0), step = way[0] * up[0] + way[1] * up[1] || way[0] - way[1];
      if (id.startsWith('M005S')) { faders[id] = clamp((faders[id] ?? 50) + step * 10, 0, 100); paintDeck(); runBinding(id); } else turn(id, step, event.shiftKey); }
  });
  // A block can be dragged straight onto a control.
  stage.addEventListener('dragover', event => { const hit = event.target.closest?.('.hit'); mark(dragBlock && hit); if (dragBlock && hit) event.preventDefault(); });
  stage.addEventListener('drop', event => { const id = hitAt(event), block = dragBlock; mark(); dragBlock = null; if (!id || !block || trying()) return; event.preventDefault(); DO.select(id); const ways = WAYS[parseCid(id).model]; if (ways && ['louder', 'quieter'].includes(block)) return bindWhole(id); if (ways && ['brighter', 'dimmer', 'set_brightness'].includes(block)) return bindWhole(id, 'light'); if (ways?.includes('press')) ui.way = 'press'; choose(ACTIONS[block]); });
  addEventListener('dragstart', event => { const tile = event.target.closest?.('[data-drag]'); if (tile) { dragBlock = tile.dataset.drag; event.dataTransfer.setData('text/plain', tile.textContent); } });
  addEventListener('dragend', () => { dragBlock = null; mark(); });
}

/* ---------- where the modules sit ---------- */
// `place` is where a module would land while a place is being chosen: [column, row, direction].
let place = [0, 0, 0];
const cellAt = event => { const m = $('deck').getScreenCTM(); return [(event.clientX - m.e) / m.a / 100, (event.clientY - m.f) / m.a / 100]; };
const names = models => models.map(m => MODULES[m].name).join('、');
const showLanding = (model, at) => { $('landing').innerHTML = at ? drawLanding(layout, model, at) : ''; };
const showPlaces = (model, turn) => { $('places').innerHTML = drawPlaces(layout, model, turn); };
function startModule(model, spare, event) {
  const turn = layout.at[model]?.[2] ?? 0, { w, h } = sizeOf(model, turn), [x, y] = cellAt(event);
  drag = { model, spare, turn, x: event.clientX, y: event.clientY, grab: spare ? [w / 2, h / 2] : [x - layout.at[model][0], y - layout.at[model][1]], at: null, started: false };
}
function moveModule(event) {
  const { model, spare, grab, turn } = drag;
  if (!drag.started) {
    if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 8) return;
    drag.started = true; document.body.classList.add('dragging'); closeAsk(); showPlaces(model, turn);
    if (spare) { $('ghost').innerHTML = moduleThumb(model, turn); $('ghost').hidden = false; } else $(`m-${model}`).classList.add('lifted');
  }
  const { w, h } = sizeOf(model, turn), [cols, rows] = grid(layout), [px, py] = cellAt(event), left = px - grab[0], top = py - grab[1], middle = [left + w / 2, top + h / 2];
  if (spare) { $('ghost').style.left = `${event.clientX}px`; $('ghost').style.top = `${event.clientY}px`; } else $(`m-${model}`).setAttribute('transform', `translate(${left * 100} ${top * 100})`);
  drag.at = middle[0] < 0 || middle[1] < 0 || middle[0] > cols || middle[1] > rows ? 'off' : nearestPlace(layout, model, [left, top, turn]);
  showLanding(model, drag.at === 'off' ? null : drag.at);
}
const placeNote = () => {
  const blocked = inTheWay(layout, ui.placing, place);
  return `${turnName(place[2])}，第 ${place[1] + 1} 排、左邊數來第 ${place[0] + 1} 格：${blocked.length ? `有${names(blocked)}，放下時會問你要不要交換` : '可以放'}`;
};
function showPlace() {
  showPlaces(ui.placing, place[2]); showLanding(ui.placing, place);
  const note = $('place-note'); if (note) note.textContent = placeNote();
}
const movePlace = event => { const { w, h } = sizeOf(ui.placing, place[2]), [x, y] = cellAt(event); place = nearestPlace(layout, ui.placing, [x - w / 2, y - h / 2, place[2]]); showPlace(); };
const stepPlace = way => { place = stepFrom(ui.placing, layout.standing, place, way); showPlace(); };
/** Turns a module to the next direction that fits, here or at the nearest free place. While a place is being chosen, only the choice turns. */
function rotate(model) {
  const { name } = MODULES[model];
  if (ui.placing === model) { place = turned(layout, model, place, true); showPlace(); return renderPanel(); }
  const from = layout.at[model], to = turned(layout, model, from);
  if (!to) return toast(`${name}現在轉不了：換個方向後，接得上的位置都有別的模組。先拿下旁邊的模組再轉，或按「換位置」，選好方向後和它們交換`);
  layout.at[model] = to; if (ui.ask) closeAsk();
  layoutChanged(`${name}現在是${turnName(to[2])}${to[0] === from[0] && to[1] === from[1] ? '' : '。原本的位置接不上，已移到最近的空位'}`);
}
/** Where choosing a place starts: where it is, a free place, or the nearest one that is taken. */
const startPlace = model => layout.shown.includes(model) ? [...layout.at[model]] : freePlace(layout, model) || nearestPlace(layout, model, layout.at[model] || [0, 0, 0]);
function layoutChanged(text) { layoutStored = saveLayout(layout); lastDeck = ''; ui.ask = null; refresh(); renderPanel(); if (text) toast(text); }
/** Puts a module down when the place is free; otherwise says why not and offers to exchange. */
function putDown(model, at) {
  if (inTheWay(layout, model, at).length) { ui.ask = { model, at }; lastDeck = ''; refresh(); $('ask').querySelector('button')?.focus(); return; }
  putOnBase(layout, model, at, connectedModels()); if (ui.placing === model) ui.placing = null;
  layoutChanged(`${MODULES[model].name}放好了${connectedModels().has(model) || !devicesKnown ? '' : '，只是預覽'}`); focusModule(model);
}
function focusModule(model) { $('deckbox').querySelector(ui.view === 'arrange' ? `[data-hold="${model}"]` : `#m-${model} .hit`)?.focus({ preventScroll: true }); }
function takeOff(model) { takeOffBase(layout, model, connectedModels()); if (ui.view === 'module') { ui.placing = ui.module; place = startPlace(ui.module); } layoutChanged(`${MODULES[model].name}拿下來了，收在旁邊`); $('spare').querySelector(`[data-spare="${model}"]`)?.focus({ preventScroll: true }); }
function renderAsk() {
  const box = $('ask'), { ask } = ui; box.hidden = !ask; if (!ask) return;
  const { model, at } = ask, { name } = MODULES[model], { w, h } = sizeOf(model, at[2]), blocked = inTheWay(layout, model, at), trial = exchange(structuredClone(layout), model, at, connectedModels()), room = freePlace(layout, model);
  const html = `<h2>這裡放不下${name}</h2><p>它要佔 ${w} × ${h} 格，這個位置已經有「${names(blocked)}」。${[trial.moved.length ? `交換後，${names(trial.moved)}會移到別的空位，必要時會轉方向。` : '', trial.off.length ? `交換後，${names(trial.off)}會先收到旁邊。` : ''].join('')}</p><div class="row-buttons"><button class="main" data-do="exchange">交換</button>${room ? '<button data-do="room">放到空位</button>' : ''}<button data-do="cancel">不換</button></div>`;
  if (box.drawn !== html) { box.innerHTML = html; box.drawn = html; }
}
function closeAsk() { ui.ask = null; $('ask').hidden = true; }
/** Follows what is plugged in and out. Returns what to tell the user. */
function follow(before) {
  const old = JSON.stringify(layout), real = followBase(layout, places, standing, connectedModels()), { placed, noRoom, gone } = settle(layout, connectedModels());
  if (JSON.stringify(layout) !== old) { layoutStored = saveLayout(layout); ui.ask = null; if (ui.placing && layout.shown.includes(ui.placing)) ui.placing = null; }
  const found = [real.changed ? real.moved.length ? `${names(real.moved)}已照實際的位置和方向擺好` : `底座現在是${layout.standing ? '直放' : '橫放'}` : '', real.outside.length ? `${names(real.outside)}伸出底座邊緣，畫面先放在最近的位置` : ''];
  if (!before) return found.filter(Boolean).join('；');
  const fresh = list => list.filter(m => !before.has(m)), left = Object.keys(MODULES).filter(m => before.has(m) && !connectedModels().has(m)), joined = Object.keys(MODULES).filter(m => connectedModels().has(m) && !before.has(m) && layout.shown.includes(m));
  return [joined.length ? `${names(joined)}接上了${fresh(placed).length ? '，已放到底座的空位' : ''}` : '', fresh(noRoom).length ? `${names(fresh(noRoom))}接上了，底座沒有空位，先收在旁邊` : '', left.length ? `${names(left)}拔掉了${gone.length ? '，先收在旁邊' : ''}` : '', ...found].filter(Boolean).join('；');
}

/* ---------- pages ---------- */
function newPage() {
  let number = config.profiles.length + 1;
  while (config.profiles.some(p => p.id === `page-${number}`)) number++;
  change(next => { next.profiles.push({ id: `page-${number}`, name: `新的一組 ${number}`, match_process: null, bindings: [] }); next.active_profile_id = `page-${number}`; }, { select: true });
}
/** Another page for the same set, with keys that lead there and back. */
function addLeaf() {
  const set = setOf(config, config.active_profile_id), pages = pagesOf(config, set), last = pages.at(-1), go = (control_index, step) => { const id = step === 'next' ? 'page-next' : 'page-prev'; return { model: 'M4315', control_index, label: ACTIONS[id].short, action: ACTIONS[id].make(), awaiting_import_consent: false }; };
  let number = pages.length + 1; while (config.profiles.some(p => p.id === `${set}-${number}`)) number++;
  const free = !bindingOf(last.bindings, 'M4315:14', config) && !last.key_faces?.some(f => f.slot === 14);
  change(next => {
    if (free) next.profiles.find(p => p.id === last.id).bindings.push(go(14, 'next'));
    next.profiles.push({ id: `${set}-${number}`, name: `${pageName(pages[0])} ${pages.length + 1}`, match_process: null, bindings: [go(10, 'previous'), go(14, 'next')], page_of: set });
    sharePages(next, next.active_profile_id); next.active_profile_id = `${set}-${number}`;
  }, { select: true });
  renderPanel(); toast(free ? '加好了，已放上換頁用的按鍵' : `加好了。第 ${pages.length} 頁的右下角已經有別的功能，請自己放一顆「下一頁」。`);
}
function dropLeaf() {
  const gone = config.active_profile_id, pages = pagesOf(config, gone), at = pages.findIndex(p => p.id === gone); if (at < 1) return;
  change(next => { next.profiles = next.profiles.filter(p => p.id !== gone); next.active_profile_id = pages[at - 1].id; }, { select: true });
  renderPanel(); toast(`已刪除第 ${at + 1} 頁，按「復原」可以拿回來`);
}
function selectPage(id) {
  if (trying() || recording || !connected) return;
  closeCut(); ui.pending = null; ui.step = null; ui.picking = false;
  if (!id) newPage();
  else if (id !== config.active_profile_id) { config.active_profile_id = id; manualPage = true; typingKey = null; queueSave(); refresh(); }
  renderPanel();
}
function renderPageTool() {
  const p = config.profiles.find(p => p.id === setOf(config, pageId())), only = setsOf(config).length < 2, pages = pagesOf(config, p.id), at = pages.findIndex(q => q.id === pageId());
  $('leaf-tools').innerHTML = `<div class="row-buttons">${pages.length < MAX_PAGES ? `<button data-do="leafadd">${icon('plus', 16)}加一頁</button>` : ''}${at > 0 ? `<button class="danger" data-do="leafdrop">刪除第 ${at + 1} 頁</button>` : ''}</div>${pages.length > 1 ? `<label class="check"><input id="leaf-back" type="checkbox" ${page().back_to_first ? 'checked' : ''}>在別頁按完一顆鍵，就自動回第 1 頁</label><p class="soft">現在是第 ${at + 1} 頁，共 ${pages.length} 頁。用畫面上方的數字換頁，裝置會一起換；在裝置上換頁要用「上一頁」「下一頁」的按鍵。</p>` : ''}`;
  if ($('leaf-back')) $('leaf-back').onchange = event => { change(next => { if (event.target.checked) pageOf(next).back_to_first = true; else delete pageOf(next).back_to_first; }); };
  $('page-title').textContent = pageName(p);
  if (document.activeElement !== $('page-name')) $('page-name').value = pageName(p);
  if (document.activeElement !== $('match-process')) $('match-process').value = p.match_process || '';
  $('rule-error').textContent = ''; $('clear-rule').disabled = !p.match_process;
  $('rule-list').replaceChildren(...config.profiles.filter(q => q.match_process).map(q => make('li', {}, make('b', { textContent: q.match_process }), '→', pageName(q))));
  $('page-delete').disabled = only; $('page-delete-note').textContent = only ? '這是最後一組，不能刪除。' : '刪掉後，可以按「復原」拿回來。';
  $('test-foreground').disabled = $('leave-foreground').disabled = $('foreground-process').disabled = native || !connected;
}
function saveRule(value) {
  const name = value.trim();
  if (name && !/^[^\\/:*?"<>|]+\.exe$/i.test(name)) return void ($('rule-error').textContent = '請只填程式的檔名，結尾是 .exe，例如 obs64.exe。');
  const taken = name && config.profiles.find(p => p.id !== setOf(config, config.active_profile_id) && p.match_process?.toLowerCase() === name.toLowerCase());
  if (taken) return void ($('rule-error').textContent = `「${pageName(taken)}」已經用了這個程式。請先到那一組取消。`);
  change(next => { next.profiles.find(p => p.id === setOf(next, next.active_profile_id)).match_process = name || null; }); renderPanel();
}
$('page-name').onchange = () => { const name = $('page-name').value.trim(); if (name) change(next => { next.profiles.find(p => p.id === setOf(next, next.active_profile_id)).name = name === '我的日常' ? 'Default' : name; }); renderPanel(); };
function dropSet() {
  ui.clearing = null; if (setsOf(config).length < 2) return refresh();
  const gone = setOf(config, config.active_profile_id), name = pageName(config.profiles.find(p => p.id === gone)), used = config.profiles.some(p => setOf(config, p.id) !== gone && p.bindings.some(b => actionsIn(b.action, config.snippets).some(a => a.type === 'switch_profile' && a.profile_id === gone)));
  change(next => { next.profiles = next.profiles.filter(p => p.id !== gone && p.page_of !== gone); next.active_profile_id = next.profiles[0].id; }, { select: true });
  renderPanel(); toast(`已刪除「${name}」。${used ? '有按鍵原本會換到這一組，現在不會有作用。' : '按「復原」可以拿回來。'}`);
}
$('page-delete').onclick = dropSet;
$('match-process').onchange = () => saveRule($('match-process').value);
$('use-obs').onclick = () => saveRule('obs64.exe');
$('use-chrome').onclick = () => saveRule('chrome.exe');
$('clear-rule').onclick = () => saveRule('');
async function foreground(process_name) {
  if (native || busy || !connected) return;
  await settled(); lock(true);
  try { await api('simulate/foreground', 'POST', { process_name }); adopt(await api('config')); $('foreground-result').textContent = `現在用的是「${pageName(page())}」`; }
  catch (error) { $('foreground-result').textContent = error.message; } finally { lock(false); }
}
$('test-foreground').onclick = () => foreground($('foreground-process').value.trim() || $('match-process').value.trim() || null);
$('leave-foreground').onclick = () => foreground(null);

/* ---------- connecting and keeping up to date ---------- */
function adopt(latest) {
  if (confirmed && latest.revision !== confirmed.revision) undoStack.length = 0;
  confirmed = latest; config = structuredClone(latest); ui.pending = null; ui.step = null; refresh(); renderPanel();
  if (config.profiles.some(p => p.bindings.some(b => actionsIn(b.action, config.snippets).some(a => a.type === 'launch_app')))) quietly(loadApps());
  loadImages().then(() => quietly(sendFaces(config.profiles)));
}
function engineDown() { if (!connected) return; connected = false; run++; ui.mode = 'edit'; refresh(); lock(busy); }
// The one place that knows the shape of the engine's device list. Fields may be missing.
// `connected`: the models that are plugged in; `sure`: the engine said so in `modules`, otherwise it is a guess from the list.
// `placement` counts columns and rows from 1 on the base lying down, and is null while the engine does not know it.
async function readDevices() {
  const { devices: list, modules } = await api('devices'), sure = Array.isArray(modules) && modules.length > 0 && modules.every(m => typeof m?.model === 'string' && typeof m.connected === 'boolean');
  if (!sure && !Array.isArray(list)) throw new Error('unexpected device list');
  const devices = (Array.isArray(list) ? list : []).map(d => ({ id: d.logical_id, model: d.model, simulated: d.simulated === true, reportBytes: d.capabilities?.output_report_bytes ?? 0 }));
  const placed = (Array.isArray(list) ? list : []).filter(({ placement: p }) => p && [p.column, p.row, p.rotation_degrees].every(Number.isInteger) && [0, 90, 180, 270].includes(p.rotation_degrees));
  return { devices, sure, standing: placed.map(d => d.placement.standing).find(s => typeof s === 'boolean'), places: Object.fromEntries(placed.map(({ model, placement: p }) => [model, [p.column - 1, p.row - 1, p.rotation_degrees]])), connected: new Set(sure ? modules.filter(m => m.connected).map(m => m.model) : devices.map(d => d.model)) };
}
async function refreshDevices() {
  const before = detected;
  try { const now = await readDevices(); ({ devices, places, standing } = now); devicesKnown = now.sure; if (now.sure || now.connected.size) detected = now.connected; }
  catch (error) { if (error.offline) throw error; devicesKnown = false; return; }
  const old = repaired.length && detected ? `${names(repaired)}原本的位置接口對不上，已移到最近可用的位置` : ''; if (old) { repaired = []; layoutStored = saveLayout(layout); }
  const news = follow(before), text = [old, devicesKnown ? news : ''].filter(Boolean).join('；'); if (text) toast(text); if (text || news) renderPanel();
}
async function connect() {
  if (connect.running) return; connect.running = true;
  try {
    const [health, data] = await Promise.all([api('health'), api('config')]);
    native = health.mode === 'native'; version = health.version; protectedMode = health.dispatch_mode === 'editing_preview';
    known = new Set((await api('pictures')).looks);
    const lost = dirty; dirty = false; clearTimeout(saveTimer); undoStack.length = 0;
    await Promise.all([refreshDevices(), refreshTray()]); protectedMode &&= !trayPaused;
    connected = true; $('preview').checked = protectedMode;
    $('about-version').textContent = `版本 ${version}，${native ? '實機探索模式' : '虛擬體驗模式'}`;
    $('foreground-note').textContent = native ? '這個功能只有虛擬體驗能用。實機模式會自己看你正在用哪個程式。' : '假裝換到某個程式，看看會換成哪一組。';
    adopt(data); status(lost ? '剛才最後一步沒有存到，請再做一次。' : '設定已載入', lost); lock(false);
    await Promise.all([refreshAudio(), refreshIntegrations(), refreshAutostart()]); renderPanel();
  } catch { connected = false; } finally { refresh.started = true; connect.running = false; refresh(); lock(false); }
}
$('reload').onclick = async () => { await settled(); await connect(); if (connected) toast('已重新連線。'); };
async function refreshTray() {
  const { summary, device_discovery_available } = await api('tray/state'); trayPaused = summary.paused; refresh.official = summary.official_software_running;
  $('tray-modules').textContent = device_discovery_available ? `引擎找到 ${summary.modules_detected} 個裝置（包含底座）` : '暫時無法確認模組，仍可暫停控制';
  $('tray-official').textContent = summary.official_software_running ? '官方軟體也在執行，按鍵可能重複反應。' : '官方軟體沒有在執行。';
  $('tray-toggle').innerHTML = icon(trayPaused ? 'play' : 'pause', 16); $('tray-toggle').append(trayPaused ? '恢復控制' : '暫停控制');
  $('tray-toggle').setAttribute('aria-pressed', String(trayPaused)); refreshTray.closing = summary.is_shutting_down;
}
// Looks for modules every five seconds, also while trying: that only reads. The rest waits until trying is over.
let looks = 0, looking = false;
async function look(all) {
  if (looking || document.hidden || busy || recording || drag) return;
  if (!connected) return connect();
  looking = true;
  try {
    const tray = all && !trying(); await Promise.all([refreshDevices(), tray && refreshTray()]);
    if (!tray) return refresh();
    const known = saves, latest = await api('config'), typing = document.activeElement?.closest('#panel') && document.activeElement.matches('input,select,textarea');
    if (trying() || recording || drag) return;
    // Something saved meanwhile is newer than this answer.
    if (known === saves && !dirty && !sending && !typing && !ui.pending && (latest.revision !== confirmed.revision || latest.active_profile_id !== config.active_profile_id)) adopt(latest); else refresh();
  } catch { /* engineDown has said so */ } finally { looking = false; }
}
setInterval(() => look(++looks % 2 === 0), 5000);
document.addEventListener('visibilitychange', () => { look(true); pollActivity(); });
/** While a service request runs, the static tools wait. Editing keys does not use this. */
function lock(value) {
  busy = value;
  for (const element of $('tools').querySelectorAll('button:not(.back),input,textarea')) element.disabled = value || !connected || element.dataset.boundary === 'true';
  $('tray-toggle').disabled = value || !connected || !!refreshTray.closing; $('reload').disabled = value;
  for (const [app, secret] of secrets) $(`${app}-${secret}`).disabled = value || !connected || $(`${app}-clear`).checked;
  if (config) { renderPageTool(); renderTest(); }
}
$('tray-toggle').onclick = async () => {
  if (busy || !connected) return; lock(true);
  try { await api('tray/command', 'POST', { command: trayPaused ? 'resume' : 'pause' }); await refreshTray(); toast(trayPaused ? '控制已暫停，所有按鍵已放開。' : '控制已恢復。'); }
  catch (error) { toast(error.message); } finally { lock(false); refresh(); }
};
$('preview').onchange = async () => {
  const enabled = $('preview').checked; lock(true);
  try { await api('mode', 'POST', { mode: enabled ? 'editing_preview' : 'active' }); protectedMode = enabled; toast(enabled ? '編輯保護已開啟' : '編輯保護已關閉，按鍵會執行動作'); }
  catch (error) { $('preview').checked = !enabled; toast(error.message); } finally { lock(false); refresh(); }
};
function renderTest() {
  $('test').disabled = busy || !connected || native || !ui.sel;
  $('test-note').textContent = native ? '只有虛擬體驗能用。實機模式請直接按裝置上的按鍵。' : ui.sel ? `把「${controlName(ui.sel)}${ui.way ? wayName(parseCid(ui.sel).model, ui.way) : ''}」送給虛擬引擎處理一次，看它收到什麼。不會動到你的電腦，但可能會切換按鍵組。` : '先在圖上點一顆，再回來測試。不會動到你的電腦。';
}
$('test').onclick = async () => {
  if (native || busy || !connected || !ui.sel) return;
  await settled(); if (!find(acting())) return void ($('result').textContent = '這顆還沒設定動作。');
  lock(true);
  const { model, index: control_index } = parseCid(ui.sel), kind = model === 'M005S' ? 'move' : ui.way && ui.way !== 'press' ? 'rotate' : 'press';
  try {
    const result = await api('simulate/event', 'POST', { model, control_index, kind, value: kind === 'move' ? 50 : ui.way === 'decrease' ? -1 : 1 });
    if (result.active_profile_id !== config.active_profile_id) adopt(await api('config'));
    $('result').textContent = result.paused ? '控制已暫停，按鍵不會執行動作。' : result.preview ? '已收到。編輯保護中，不執行動作。' : `${[...result.outcomes, ...(result.steps || []).map(s => ({ summary: `第 ${s.index + 1} 步：${s.summary}` }))].map(o => o.summary.startsWith('switched profile to ') ? `已切換到「${pageName(page())}」` : o.summary).join('\n') || '這顆還沒設定動作'}\n按鍵已安全釋放。`;
  } catch (error) { $('result').textContent = error.detail || error.message; } finally { lock(false); }
};

/* ---------- sharing ---------- */
let importReviewId = null, importGeneration = 0, importSaving = false;
function clearImportReview() { importReviewId = null; $('import-review').hidden = true; $('import-risks').replaceChildren(); }
$('import-open').onclick = () => { if (busy || !connected) return; clearImportReview(); $('import-file').value = ''; $('import-status').textContent = '尚未選擇設定檔。'; $('import-dialog').showModal(); };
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
    $('import-summary').textContent = `${report.safe_everyday_count} 顆安全按鍵可直接使用；${report.requires_consent_items.length} 顆涉及開啟外部程式或控制其他軟體，需要你確認。`;
    for (const item of report.requires_consent_items) $('import-risks').append(make('li', { textContent: `「${item.profile_name}」${item.position.zh_tw}「${item.label}」：` + item.risks.map(risk => `${risk.step ? `第 ${risk.step} 步：` : ''}${risk.action.zh_tw}${risk.target ? `（${risk.target}）` : ''}`).join('；') }));
    $('import-ignored').textContent = report.ignored_items.length ? `${report.ignored_items.length} 顆重複或無法使用的按鍵會略過。` : '';
    $('import-status').textContent = '檢查完成，請在十分鐘內選擇匯入方式。';
    $('import-review').hidden = false;
  } catch { if (generation === importGeneration) $('import-status').textContent = '無法檢查設定檔，請確認是本程式支援的設定檔後重新選擇。'; }
};
async function commitImport(decision) {
  if (!importReviewId || importSaving || busy || !connected) return;
  const review_id = importReviewId, parts = ['import-safe', 'import-all', 'import-file', 'import-close'];
  importSaving = true; lock(true);
  for (const id of parts) $(id).disabled = true;
  $('import-status').textContent = '正在加入按鍵組…';
  try {
    await settled();
    const before = snapshot(), result = await api('profiles/import/commit', 'POST', { review_id, decision, conflict_policy: 'rename_on_conflict' });
    confirmed = result.config; config = structuredClone(confirmed); undoStack.push(before); typingKey = null; refresh(); renderPanel(); quietly(sendFaces(config.profiles));
    $('sharing-status').textContent = `已加入 ${result.profiles.length} 組，略過 ${result.skipped_count} 顆需確認的按鍵。原本的都還在，可以從按鍵組切換。`;
    $('import-dialog').close();
  } catch { clearImportReview(); $('import-status').textContent = '未能完成匯入。請重新選擇檔案檢查，再試一次。'; }
  finally { importSaving = false; lock(false); for (const id of parts) $(id).disabled = false; }
}
$('import-safe').onclick = () => commitImport('safe_only');
$('import-all').onclick = () => commitImport('approve_all');
function download(data, name) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
  const link = make('a', { href: url, download: name });
  document.body.append(link); link.click(); link.remove(); setTimeout(() => URL.revokeObjectURL(url), 1000);
}
$('export-clean').onclick = async () => {
  if (busy || !connected) return;
  await settled(); lock(true);
  try { const result = await api('config/export'); download(result.config, 'masterhub-clean.json'); $('sharing-status').textContent = `已匯出乾淨設定檔，自動清理 ${result.cleaned_count} 處不適合分享的內容。自己的圖片不包含在內，別人匯入後會看到預設圖示。分享前請再確認檔案內容。`; }
  catch { $('sharing-status').textContent = '無法產生乾淨設定檔，請重新連線後再試。'; }
  finally { lock(false); }
};
$('backup-export').onclick = async () => {
  if (busy || !connected) return;
  await settled(); lock(true);
  try {
    const res = await api('backup/export');
    const stamp = new Date().toISOString().slice(0, 10);
    download(res.bundle, `masterhub-full-backup-${stamp}.mhbackup`);
    $('backup-status').textContent = `已匯出整套備份（含 ${res.summary?.profiles || 0} 組按鍵、${res.summary?.pictures || 0} 張圖片、${res.summary?.walls || 0} 個拼圖牆檔）。`;
  } catch (error) { $('backup-status').textContent = `整套備份匯出失敗：${error.detail || error.message}`; }
  finally { lock(false); }
};
$('backup-restore').onclick = () => { if (!busy && connected) { $('backup-restore-file').value = ''; $('backup-restore-file').click(); } };
$('backup-restore-file').onchange = async () => {
  const file = $('backup-restore-file').files[0];
  if (!file || busy || !connected) return;
  if (file.size > 34 * 1024 * 1024) { $('backup-status').textContent = '備份檔太大（上限 32 MB）。'; return; }
  lock(true); $('backup-status').textContent = '正在驗證並還原整套備份…';
  try {
    await settled();
    const raw = (await file.text()).replace(/^\uFEFF/, '');
    const result = await api('backup/restore', 'POST', raw);
    images.clear(); covers.clear();
    adopt(result.config);
    await loadImages();
    quietly(loadWall(true));
    const s = result.summary || {};
    $('backup-status').textContent = `已還原整套備份（${s.profiles || 0} 組按鍵、${s.pictures || 0} 張圖片、${s.walls || 0} 個拼圖牆檔）。`;
    toast('整套備份已還原完成！');
  } catch (error) { $('backup-status').textContent = `還原失敗：${error.detail || error.message}`; }
  finally { lock(false); }
};

/* ---------- other programs ---------- */
const secrets = [['obs', 'password'], ['discord', 'token'], ['streamlabs', 'token']];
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
    const result = integrations = await api('integrations/status');
    if (document.activeElement !== $('obs-port')) $('obs-port').value = result.obs.port;
    if (document.activeElement !== $('discord-id') && result.discord.application_id) $('discord-id').value = result.discord.application_id;
    for (const [app, secret] of secrets) {
      const { state, last_error, token_configured, enabled } = result[app], noun = secret === 'password' ? '密碼' : '權杖';
      $(`${app}-vault`).textContent = token_configured ? '已保存於 Windows 憑證保管庫' : app === 'streamlabs' ? '沒有保存權杖，本機連線通常不需要' : `尚未保存${noun}`;
      const text = enabled === false ? '目前沒有開啟這項連線。' : app === 'discord' && !token_configured ? '還沒有權杖，所以不會連接 Discord。' : connectionTexts[app][state] ?? '請重新查看連線狀態。';
      $(`${app}-status`).textContent = [text, last_error].filter(Boolean).join(' ');
    }
    if (checks > 0 && secrets.some(([app]) => result[app].state === 'connecting')) connectionTimer = setTimeout(() => { if (connected && !trying()) refreshIntegrations(checks - 1); }, 1500);
  } catch { for (const [app] of secrets) $(`${app}-vault`).textContent = '無法讀取憑證保管庫，請確認 Windows 權限。'; }
}
async function saveConnection(app, body, failed) {
  lock(true); $(`${app}-status`).textContent = '正在保存…';
  try { await api(`integrations/${app}/config`, 'PUT', body); $(`${app}-clear`).checked = false; await refreshIntegrations(); }
  catch (error) { $(`${app}-status`).textContent = error.detail || failed; }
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

/* ---------- this computer ---------- */
// Shows what Windows has, which can differ from what was asked for.
function showAutostart(state) {
  const input = $('autostart');
  input.checked = state === 'enabled';
  // `lock` leaves a control with a boundary switched off.
  input.dataset.boundary = String(state === 'unsupported' || state === 'unknown'); input.disabled = busy || !connected || input.dataset.boundary === 'true';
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
  catch (error) { await refreshAutostart(); $('autostart-status').textContent = `沒有變更成功。${error.detail || '請確認程式仍在執行，再試一次。'}`; }
  finally { lock(false); }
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
      ...(plugin.requires_user_approval ? ['使用前需要你同意一次；外掛不能替自己同意'] : []),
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
/** The states of the settings that the engine has kept. */
async function loadStates() {
  const list = $('states');
  try {
    await settled(); const { states } = await api('history'), when = time => { const at = new Date(time), days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(time).setHours(0, 0, 0, 0)) / 86400000); return `${days === 0 ? '今天' : days === 1 ? '昨天' : `${at.getMonth() + 1}/${at.getDate()}`} ${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`; };
    list.innerHTML = states.map(s => `<li><span><b>${when(s.time)} 改之前</b><small>${s.names.length} 組按鍵（${esc(s.names.slice(0, 3).map(name => pageName({ name })).join('、'))}${s.names.length > 3 ? '…' : ''}），設定了 ${s.bindings} 個動作</small></span><span class="gap"></span>${s.same ? '<small>和現在一樣</small>' : `<button class="line" data-do="goback:${s.time}">回到這時候</button>`}</li>`).join('') || '<li>還沒有。改過設定以後，這裡就會出現。</li>';
  } catch { list.innerHTML = '<li>現在讀不到，請稍後再試。</li>'; }
}
async function loadNotice() {
  try { const response = await fetch(`${API_BASE}/notice.txt`); if (!response.ok) throw new Error(); $('notice-text').textContent = await response.text(); }
  catch { $('notice-text').textContent = '讀不到授權聲明。同樣的內容放在安裝資料夾的 THIRD_PARTY_NOTICES.md。'; }
}

/* ---------- buttons ---------- */
function goTo(view) {
  if (ui.view === 'arrange' && view !== 'arrange') layoutBefore = null;
  if (view === 'arrange') layoutBefore ||= structuredClone(layout);
  if (trying()) setMode('edit');
  closeCut();
  Object.assign(ui, { view, picking: false, placing: null, ask: null, pending: null, step: null, swap: null, query: '', clearing: null, trial: null, naming: null });
  refresh(); renderPanel(true); if (view === 'control') quietly(freshChoices()); if (view === 'sets') loadValues(true).then(() => { if (ui.view === 'sets' && !ui.trial && document.activeElement?.id !== 'panel-name') renderPanel(); }).catch(() => {}); if (view === 'about') loadNotice(); if (view === 'share') loadStates(); if (view === 'wall') quietly(loadWall()); if (view === 'bright') quietly(loadBright());
}
const DO = {
  view: view => { goTo(view); ($('tools').hidden ? $('dynamic') : $('tools')).querySelector('section:not([hidden]) h2, header h2')?.focus({ preventScroll: true }); },
  select: id => { if (id !== ui.sel) { ui.way = WAYS[parseCid(id).model]?.[0] ?? null; ui.moment = false; } ui.sel = id; goTo('control'); },
  use: mode => { closeCut(); Object.assign(ui, { picking: false, pending: null, step: null }); showUse(ui.sel, Number(mode)); },
  useadd: () => {
    const id = ui.sel, { model, index: control_index } = parseCid(id), all = rawPage().bindings, mode = modesOf(all, model, control_index), used = all.filter(b => b.model === model && b.control_index === control_index && (!b.gesture || b.gesture === 'increase')).map(b => blockOf(b.action).id);
    const ways = USES.map(make => make()).find(([up]) => !used.includes(blockOf(up.action).id)) || USES[0](); closeCut();
    if (!change(next => { const { bindings } = pageOf(next); editControl(bindings, id, next, () => {}); bindings.push(...ways.map(way => ({ model, control_index, ...way, mode, awaiting_import_consent: false }))); }, { raw: true })) return;
    Object.assign(ui, { way: 'increase', picking: false, pending: null, step: null }); showUse(id, mode); toast(`多了第 ${mode + 1} 種用途，先設成「${ways[0].label}」，可以換成別的`);
  },
  usedrop: () => {
    const id = ui.sel, { model, index } = parseCid(id), gone = usesOn(rawPage())(model, index), turning = b => b.model === model && b.control_index === index && WAYS.M032LE.includes(b.gesture); closeCut();
    if (!change(next => { const p = pageOf(next); p.bindings = p.bindings.filter(b => !turning(b) || (b.mode || 0) !== gone); for (const b of p.bindings) if (turning(b) && b.mode > gone) { b.mode--; if (!b.mode) delete b.mode; } }, { raw: true })) return;
    Object.assign(ui, { picking: false, pending: null, step: null }); showUse(id, 0); toast('刪掉了，按「復原」可以拿回來');
  },
  moment: on => { closeCut(); ui.moment = !!on; renderPanel(); },
  led: how => setLight([parseCid(lightTarget()).index], how === 'none' ? null : coloured(how === 'off' ? [0, 0, 0] : rgbOf(how))),
  glow: effect => { const { model, index } = parseCid(lightTarget()), color = lightOf(model, index)?.color; setLight([index], { effect, color: ['rainbow', 'cycling', 'by_temperature', 'by_volume'].includes(effect) || !color?.some(Boolean) ? [255, 90, 0] : color }); },
  leds: () => { const { model, index } = parseCid(lightTarget()); setLight([...Array(MODULES[model].count).keys()], lightOf(model, index) || null); toast('每一顆的燈光都一樣了，按「復原」可以拿回來'); },
  whole: what => bindWhole(ui.sel, what), fader: bindFader,
  dial: kind => {
    const face = find('M131E:0'); if (kind === 'own' && !face) return toast('先幫右轉、左轉或按下選一個動作，才能放自己的圖片');
    if (kind !== 'own') { clearTimeout(cutTimer); cut = null; }
    change(next => { const p = pageOf(next); if (kind === 'icon' || kind === 'own') delete p.dial; else p.dial = kind; if (kind === 'icon') editBinding(next, 'M131E:0', b => { delete b.picture; }); });
    if (kind !== 'own' || face.picture) { renderPanel(); return pollActivity(); }
    Object.assign(ui, { moment: false, way: face.gesture || ui.way, picking: false, pending: null, step: null }); renderPanel(); $('picture-file')?.click();
  },
  marquee: speed => { change(next => { const p = pageOf(next); if (speed === 'normal') delete p.marquee_speed; else p.marquee_speed = speed; }); renderPanel(); },
  leaf: id => { if (trying()) { ui.tryPage = id; refresh(); } else if (id !== config.active_profile_id) { closeCut(); ui.pending = null; ui.step = null; ui.picking = false; config.active_profile_id = id; manualPage = true; typingKey = null; queueSave(); refresh(); renderPanel(); refreshValues(); } }, leafadd: addLeaf, leafdrop: dropLeaf,
  picturn: (model, turns) => { change(next => { const others = (next.picture_turns || []).filter(t => t.model !== model); next.picture_turns = turns === 'auto' ? others : [...others, { model, turns: Number(turns) }]; if (!next.picture_turns.length) delete next.picture_turns; }); renderPanel(); toast(turns === 'auto' ? '圖片的方向改回自動了' : `裝置上的圖改成轉 ${turns * 90} 度了`); },
  weatherfind: async () => { const name = $('weather-name').value.trim(); if (!name) return; try { found = (await api('weather/search', 'POST', { name })).places; } catch (error) { toast(error.detail || error.message); } renderPanel(); if ($('weather-name')) $('weather-name').value = name; },
  weatherpick: i => { const { name, latitude, longitude } = found[i]; setWeather({ name, latitude, longitude }); },
  style: (key, value) => setStyle(key, value), unstyle: () => { change(next => editBinding(next, ui.sel, b => { delete b.style; })); renderPanel(); },
  styleall: () => { const { back, size, place } = find(ui.sel)?.style || {}; change(next => { for (const b of pageOf(next).bindings) if (b.model === 'M4315') { const style = { ...b.style?.icon ? { icon: b.style.icon } : {}, ...back ? { back } : {}, ...size ? { size } : {}, ...place ? { place } : {} }; if (hasStyle(style)) b.style = style; else delete b.style; } }); renderPanel(); toast('這一頁每顆都一樣了，按「復原」可以改回來'); },
  side: side => { closeCut(); Object.assign(ui, { side, picking: false, pending: null, step: null, swap: null, query: '' }); renderPanel(); quietly(freshChoices()); },
  face: async face => {
    const id = ui.sel, { index } = parseCid(id), at = pageId(), use = face && !page().bindings.some(b => b.model === 'M4315' && b.control_index === index) && faceAction(face, await orcaProgram()); if (at !== pageId() || id !== ui.sel) return;
    closeCut(); change(next => { const p = pageOf(next), faces = withFace(p.key_faces, index, face); if (faces.length) p.key_faces = faces; else delete p.key_faces; if (use) p.bindings.push({ model: 'M4315', control_index: index, ...use, awaiting_import_consent: false }); });
    renderPanel(); refreshValues(); if (use) toast(`按下去會做「${use.label}」，不喜歡可以在「按一下做什麼」換掉`);
  },
  copykey: () => copyControl(ui.sel), pastekey: () => pasteControl(ui.sel),
  goback: async time => {
    await settled(); const before = snapshot();
    try { const { config: next } = await api('history/restore', 'POST', { time: Number(time) }); confirmed = next; config = structuredClone(next); saves += 1; undoStack.push(before); typingKey = null; await loadImages(); refresh(); quietly(sendFaces(config.profiles)); refreshValues(); toast('已經回到那時候的設定。想反悔，按「復原」就好'); } catch (error) { toast(error.detail || error.message); }
    loadStates();
  },
  restfill: () => { change(next => { pageOf(next).resting.faces = restFaces(); }); renderPanel(); refreshValues(); },
  restall: () => { const { resting: rest } = page(); change(next => { for (const p of next.profiles) p.resting = structuredClone(rest); }); toast('每一組按鍵都改成這樣了'); },
  dialall: () => { const { dial, marquee_speed } = page(); change(next => { for (const p of next.profiles) { if (dial) p.dial = dial; else delete p.dial; if (marquee_speed) p.marquee_speed = marquee_speed; else delete p.marquee_speed; } }); toast('每一組都這樣顯示了，按「復原」可以拿回來'); },
  wallfile: () => $('wall-file').click(), wallspeed: speed => { film.speed = Number(speed); clearInterval(film.timer); renderPanel(); playFilm(); }, wallfit: how => { Object.assign(film, { whole: how === 'whole', zoom: 1, x: 0, y: 0 }); renderPanel(); }, wallcentre: () => { Object.assign(film, { zoom: 1, x: 0, y: 0 }); renderPanel(); },
  wallput: putWall, wallstop: () => { making = null; renderPanel(); }, wallclose: () => { closeFilm(); renderPanel(); },
  wall: (what, id) => tellWall(what, what === 'settings' ? { on: !wall.on, idle_seconds: wall.idle_seconds, change_seconds: wall.change_seconds } : { id: Number(id) }),
  way: way => { closeCut(); Object.assign(ui, { way, picking: false, pending: null, step: null, swap: null, query: '' }); renderPanel(); renderTest(); $('dynamic').querySelector(`[data-do="way:${way}"]`)?.focus(); }, module: model => { ui.module = model; if (layout.shown.includes(model)) goTo('module'); else DO.place(model); },
  place: model => { ui.module = model; goTo('module'); ui.placing = model; place = startPlace(model); refresh(); renderPanel(true); $('placer')?.focus({ preventScroll: true }); },
  room: () => { const model = ui.ask?.model || ui.placing, near = ui.ask?.at || place; ui.ask = null; putDown(model, freePlace(layout, model, near)); },
  exchange: () => { const { model, at } = ui.ask, { off } = exchange(layout, model, at, connectedModels()); if (ui.placing === model) ui.placing = null; layoutChanged(`${MODULES[model].name}放好了${off.length ? `，${names(off)}收在旁邊` : ''}`); focusModule(model); },
  cancel: () => { if (ui.ask) { closeAsk(); if (ui.placing) $('placer')?.focus(); } else { ui.placing = null; refresh(); renderPanel(); } },
  links: () => { ui.adv = true; goTo('links'); }, reconnect: connect, mode: setMode, page: selectPage, undo,
  level: level => { ui.adv = level === 'adv'; if (!ui.adv && ['links', 'share', 'plugin', 'computer', 'later', 'about'].includes(ui.view)) ui.view = 'home'; if (!ui.adv && ui.step !== null) ui.step = null; refresh(); renderPanel(); },
  choose: id => choose(ACTIONS[id]), repick: () => { ui.picking = true; ui.query = ''; renderPanel(true); }, unpick: () => { ui.picking = false; ui.step = null; renderPanel(true); }, unpend: () => { ui.pending = null; renderPanel(true); },
  accept: () => { const { action, adding } = ui.pending, wrong = problem(action, config); if (wrong) return void ($('field-error').textContent = wrong); accept(action, adding); },
  allow: () => { change(next => editBinding(next, acting(), b => { b.awaiting_import_consent = false; if (b.action.steps) b.action.awaiting_import_consent = false; })); renderPanel(); },
  picture: () => $('picture-file').click(), centre: () => { Object.assign(cut, { zoom: 1, x: 0, y: 0 }); cutChanged(); },
  fit: how => { Object.assign(cut, { whole: how === 'whole', zoom: 1, x: 0, y: 0 }); cutChanged(); renderPanel(); },
  usual: () => { clearTimeout(cutTimer); cut = null; change(next => editBinding(next, pictured(), b => { delete b[parseCid(pictured()).way ? 'moved_picture' : 'picture']; })); renderPanel(); toast('換回預設圖示了，按「復原」可以拿回來'); },
  resend: async () => { try { await api('pictures/resend', 'POST', {}); } catch (error) { return toast(error.message); } setTimeout(pollActivity, 350); },
  once: () => { if (looping?.id !== acting()) { run++; looping = null; pc = newComputer(); } runBinding(acting()); },
  swap: i => { ui.swap = Number(i); ui.step = 'add'; ui.query = ''; renderPanel(true); },
  step: which => { ui.swap = null; ui.after = which === 'add' && typeof ui.step === 'number' ? ui.step + 1 : null; ui.step = which === 'add' ? 'add' : ui.step === Number(which) ? null : Number(which); ui.query = ''; renderPanel(which === 'add'); },
  move: (i, by) => {
    const from = Number(i), steps = stepsNow(), next = moved(steps, from, Number(by) < 0 ? from - 1 : (steps[from].repeat !== undefined ? endOf(steps, from) : from) + 2); ui.step = null;
    if (!next || next.length !== steps.length) return renderPanel(); editSteps(all => all.splice(0, all.length, ...next));
  },
  drop: i => { ui.step = null; editSteps(steps => steps.splice(0, steps.length, ...without(steps, Number(i)))); }, delay: () => addSteps({ delay_ms: 500 }),
  addstep: kind => addSteps(...{ key: [{ input: { key_down: 'Shift' } }], mouse: [{ input: { click: { button: 'left', count: 1 } } }], repeat: [{ repeat: 3 }, { repeat_end: {} }] }[kind]),
  again: i => { const from = Number(i), steps = stepsNow(), end = steps[from].repeat !== undefined ? endOf(steps, from) : from; ui.step = end; addSteps(...structuredClone(steps.slice(from, end + 1))); },
  wrap: i => { const at = Number(i); editSteps(steps => steps.splice(at, 1, { repeat: 3 }, steps[at], { repeat_end: {} })); },
  unpack: i => { const at = Number(i); ui.step = null; editSteps(steps => steps.splice(at, 1, ...unpack([steps[at]], config.snippets))); },
  partput: id => addSteps({ snippet: id }), partopen: id => { ui.part = { id, at: placeNow() }; ui.step = null; renderPanel(true); }, partdone: () => { ui.part = null; ui.step = null; renderPanel(true); }, partdrop: dropPart,
  halt: async () => { try { await api('play/stop', 'POST', {}); } catch { /* engineDown has said so */ } pollActivity(); },
  single: () => { const first = find(acting()).action.steps.find(s => s.action)?.action; ui.step = null; if (!first) return DO.repick(); const keep = awaiting(find(acting())); bind(acting(), first); if (keep) editBinding(config, acting(), b => { b.awaiting_import_consent = true; }); renderPanel(); },
  set: i => tryOn({ ...SETS[i], bindings: setBindings(SETS[i]), key_faces: SETS[i].faces || [] }),
  // Shown at once; which program Orca is follows, and nothing is put on the keys before that.
  panel: i => { const trial = { ...PANELS[i], ...panelKeys(PANELS[i]) }; trial.ready = orcaProgram().then(orca => { Object.assign(trial, panelKeys(PANELS[i], orca)); if (orca && ui.trial === trial) renderPanel(); }); tryOn(trial); },
  mine: id => { const own = config.panels.find(p => p.id === id); tryOn({ ...structuredClone(own), hint: '你自己存的面板', key_faces: own.key_faces || [] }); },
  trialback: () => { ui.trial = null; ui.naming = null; renderPanel(true); }, trialover: () => putPanel(false), trialadd: () => putPanel(true), panelsave: savePanel,
  panelname: id => { const own = config.panels.find(p => p.id === id), name = $('panel-name').value.trim(); if (!name) return; change(next => { next.panels.find(p => p.id === id).name = name; }); ui.trial.name = name; ui.naming = null; renderPanel(); toast(`改名成「${own.name}」了`); },
  paneldrop: id => { const { name } = config.panels.find(p => p.id === id); change(next => { next.panels = next.panels.filter(p => p.id !== id); if (!next.panels.length) delete next.panels; }); ui.trial = null; ui.naming = null; renderPanel(true); toast(`刪掉「${name}」了，已經套用的按鍵不受影響。按「復原」可以拿回來`); },
  clear: () => { if (isBlank()) { goTo('empty'); return toast('這一頁本來就是空的'); } ui.clearing = { page: pageId() }; refresh(); $('leaves').querySelector('[data-do="clearno"]')?.focus(); },
  setdrop: () => { ui.clearing = { page: pageId(), set: true }; refresh(); $('leaves').querySelector('[data-do="clearno"]')?.focus(); }, setyes: () => { if (ui.clearing?.set) dropSet(); },
  clearno: () => { ui.clearing = null; refresh(); }, clearyes: clearKeys, leafkeys: () => { change(next => { const p = pageOf(next); wayTo(p, 10, 'previous'); wayTo(p, 14, 'next'); }); renderPanel(); toast('換頁用的鍵放回左下角和右下角了'); },
  put: model => { const room = freePlace(layout, model); if (room) putDown(model, room); else DO.place(model); }, off: takeOff, rotate,
  base: way => { if (layout.standing !== (way === 'standing')) { turnBase(layout); layoutChanged(`模組跟著底座一起轉了。${knowsPlaces() ? '' : '想全部擺正，按「回到預設」'}`); } },
  layout: what => { layout = what === 'back' ? structuredClone(layoutBefore) : defaultLayout(layout.standing); if (detected) { followBase(layout, places, standing, connectedModels()); settle(layout, connectedModels()); } layoutChanged(what === 'back' ? '已回到調整前的樣子' : knowsPlaces() ? '已照實際的位置和方向擺好' : '已回到預設的位置'); }
};
document.addEventListener('click', event => { const button = event.target.closest('[data-do]'); if (!button || button.disabled || recording) return; const [name, ...rest] = button.dataset.do.split(':'); if (name !== 'reconnect' && !config) return; if (['select', 'page', 'view'].includes(name)) DO[name](rest.join(':')); else DO[name](...rest); });
document.addEventListener('input', event => {
  if (event.target.id === 'panel-name') ui.naming = event.target.value;
  if (event.target.id === 'find') { ui.query = event.target.value; filterTiles(); }
  if (event.target.id === 'label') { const label = event.target.value, id = ui.sel; change(next => editBinding(next, id, b => { b.label = label; }), { typing: `label:${pageId()}:${id}`, delay: 400 }); touchHeader(); }
  if (event.target.id === 'led-pick') { const { model, index } = parseCid(lightTarget()); setLight([index], coloured(rgbOf(event.target.value)), { typing: `led:${pageId()}:${model}:${index}`, delay: 250 }); }
  if (event.target.id === 'show-name') { const show = event.target.checked, id = ui.sel; change(next => editBinding(next, id, b => { if (show) delete b.hide_name; else b.hide_name = true; })); touchHeader(); }
});
document.addEventListener('focusout', event => { if (event.target.id === 'label') typingKey = null; });
document.addEventListener('keydown', event => {
  if (event.key === 'Escape') { if (drag?.model) { drag = null; $('ghost').hidden = true; document.body.classList.remove('dragging'); lastDeck = ''; refresh(); } else if (ui.ask || ui.placing) DO.cancel(); else if (trying()) setMode('edit'); }
  if (event.key === 'Enter' && event.target.matches?.('#fields input') && ui.pending) { event.target.dispatchEvent(new Event('change')); DO.accept(); }
  if ((event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === 'z' && !event.target.matches?.('input,textarea')) { event.preventDefault(); undo(); }
});
$('undo').onclick = undo; $('profiles').onchange = () => selectPage($('profiles').value);
$('undo').innerHTML = `${icon('undo-2', 17)}復原`; $('tool-back').innerHTML = `${icon('arrow-left', 18)}返回`;
document.body.insertAdjacentHTML('afterbegin', definitions());
wireStage(); wireSteps(); lock(false); refresh(); connect().then(pollActivity);
