import { contactsPanel, portName } from './device-svg.js';
import { T, Tk, chooseLanguage, language } from './lang.js';
import { MODULES, BASE, HAS_SCREEN, UNTRIED, ACTIONS, NAME_FIELDS, SERVICES, SETS, PANELS, panelKeys, faceAction, faceName, MOST_PANELS, WAYS, HAS_LIGHTS, wayName, cid, parseCid, bindingOf, faceOf, editControl, inModes, outOfModes, modesOf, MAX_MODES, HAS_MODES, movedFace, movedLevel, volumeWays, brightnessWays, DIAL_FACES, KEY_FACES, FACE_GROUPS, PLACES, setOf, pagesOf, setsOf, sharePages, MAX_PAGES, readingOf, levelReading, slides, programs, controlName, blockOf, nameOn, lookOf, USUAL_ART, hasStyle, pageName, describe, labelFor, problem, waitText, newComputer, simulate, setBindings, dialPages, setDialPages, dialAt, dialWays, accountOf, comparedOf, MAX_DIAL_PAGES, DIAL_FIELDS, HUES } from './model.js';
import { esc, icon, face, definitions, chip, blockChip, iconChip, useArt, currentArt, ARTS, miniDeck, moduleThumb, drawBase, paint, dialFace, grid, STATES, turnName, defaultLayout, loadLayout, saveLayout, inTheWay, freePlace, nearestPlace, turned, drawPlaces, drawLanding, drawSeat, drawTarget, boardThumb, takeOffBase, putOnBase, exchange, settle, turnBase, followBase } from './deck.js';
import { ICONS } from './icons.js';
import { sizeOf, stepFrom, upOf } from './mount.js';
import { MOST_BOARDS, boardKey, boardsOf, checkSeat, fromModules, groupsThatFit, nextStep, ranked, sameSeat, toModules, wayBetween } from './boards.js';
import { MAX_FILE_MB, drawFace, drawReel, drawNamed, nameOver, pngOf, openPicture, moveCut, zoomCut, drawCut, cutTo, canvasFrom } from './pictures.js';
import { SPEEDS, MAX_SECONDS, wallSize, wallPlaces, placeOf, openWall, delayOf, framesOf, makeWall, coverOf } from './wall.js';
import { followSong, placeSong } from './song.js';
import { dress, dialLayers, stepLayer, rollOn, strip, sample, moves, motionOf, MOVE_MS, MOVE_FRAMES, KEY_FRAMES, AI_SERVICES } from './skins.js';
import { recordLimits, BUTTONS, totalDelay, doesSomething, levels, endOf, moved, without, unpack, actionsIn, stepText, stepIcon, withoutStop, arrange, fitting, TEMPLATES } from './steps.js';

// Transport boundary: a Tauri shell can replace this adapter without changing the UI.
const API_BASE = location.protocol === 'file:' ? 'http://127.0.0.1:17890' : '';
// A string is sent as it is: it holds JSON that the service has to see unchanged.
const api = async (path, method = 'GET', body) => {
  let response;
  try { response = await fetch(`${API_BASE}/api/${path}`, { method, headers: body === undefined ? {} : { 'Content-Type': 'application/json' }, body: body === undefined || typeof body === 'string' ? body : JSON.stringify(body) }); }
  catch { engineDown(); throw Object.assign(new Error(T('連不到背景引擎。')), { offline: true }); }
  const result = await response.json();
  if (!response.ok) throw Object.assign(new Error(T('引擎沒有接受這次的操作。')), { detail: result.error, status: response.status });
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
let showContacts = false;
let { layout, repaired } = loadLayout(), layoutBefore = null, layoutStored = true;
const ui = { mode: 'edit', view: 'home', sel: null, way: null, moment: false, picking: false, pending: null, step: null, swap: null, query: '', module: null, placing: null, ask: null, tryPage: null, part: null, after: null, clearing: null, trial: null, naming: null, side: 'do', from: null, fold: '', cat: null, start: 0 };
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
const page = () => { const p = starting() ? startPage() : rawPage(); return p && { ...p, bindings: inModes(p.bindings, usesOn(p)) }; };
/* The first time there is nothing on any key: the panel asks what the pad is for, and the picture shows the keys of the choice before they are saved. */
const STARTS = [['work', 'presentation', T('上班'), T('行事曆、信箱、開會靜音、番茄鐘')], ['code', 'square-terminal', T('寫程式和 AI'), T('AI 額度、終端機、常用指令')], ['game', 'gamepad-2', T('遊戲'), T('溫度、使用率、聲音、截圖')], ['live', 'stream-start', T('直播'), T('開始直播、錄影、存重播、靜音')], ['', 'plus', T('我自己排'), T('從空白開始，點哪顆改哪顆')]];
const STARTED = 'masterhub-started';
const starting = () => !!config && connected && !trying() && ui.view === 'home' && !startedOnce() && config.profiles.every(p => !p.dial && ['bindings', 'key_faces', 'dial_more', 'lights'].every(what => !p[what]?.length));
const startedOnce = () => { try { return !!localStorage.getItem(STARTED); } catch { return !!ui.started; } };
const startPanel = () => PANELS.find(p => p.id === STARTS[ui.start][0]);
const startPage = () => ({ ...rawPage(), ...startPanel() ? panelKeys(startPanel()) : {} });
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
/** Which of the things that the dial shows in turn it is now. */
const dialNow = () => trying() ? dialAt(page(), pc.dial) : Math.min(activity.dial_page ?? 0, Math.max(0, dialPages(page()).length - 1));
/** What the dial shows by itself now, in the form of `readingOf`; undefined while it shows a picture. */
function dialReading() {
  const p = page(); if (!p) return undefined;
  if (flash?.id === 'M131E:0') { if (flash.reading) return flash.reading; if (flash.way === 'press' && several(flash.id) || movedFace(p.bindings, flash.way)) return undefined; }
  const at = dialNow(), shown = dialPages(p)[at], readings = activity.dial_readings?.[at] || activity.readings;
  const reading = shown && readingOf(shown.face, trying() ? { volume: { percent: pc.volumes[T('電腦')], muted: pc.muted[T('電腦')] }, readings, nowPlaying: liveState.now_playing } : { ...activity, nowPlaying: liveState.now_playing });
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
  return one ? callLit && values.get(`${one.face}!`) || values.get(valueName(one.face, one.account)) || 'dark' : rests ? 'dark' : undefined;
}
/** What to ask the engine for: the number of the page is known here. */
const valueName = (face, account) => { if (face !== 'page_number') return account !== undefined && accountOf(face) ? `${face}:${account}` : face; const pages = pagesOf(config, pageId()); return `page_number:${pages.findIndex(p => p.id === pageId()) + 1}:${pages.length}`; };
async function loadValues(choices = false) {
  const p = page(), wanted = [...new Set([...p?.key_faces || [], ...resting() && p?.resting?.faces || [], ...choices ? choiceFaces() : []].map(f => valueName(f.face, f.account)))].sort(); if (!wanted.length) return;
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
const withFace = (faces, slot, face, account) => [...(faces || []).filter(f => f.slot !== slot), ...face ? [{ slot, face, ...account !== undefined && accountOf(face) ? { account } : {} }] : []].sort((a, b) => a.slot - b.slot);
/** Changes the binding with this id, if there is one. */
const editBinding = (next, id, edit, bindings = pageOf(next).bindings) => { if (parseCid(id).way) return editControl(bindings, id, next, all => { const b = bindingOf(all, id, next); if (b) edit(b); }); const b = bindingOf(bindings, id, next); if (b) edit(b); };
const awaiting = b => !!(b?.awaiting_import_consent || b?.action.awaiting_import_consent);
// What was found last; a failed look does not mean that nothing is connected.
const connectedModels = () => detected || new Set();
const stateOf = model => layout.preview.includes(model) && !connectedModels().has(model) ? 'preview' : !devicesKnown ? 'unknown' : !connectedModels().has(model) ? 'preview' : devices.some(d => d.model === model && d.simulated) ? 'simulated' : 'on';
const stateText = model => !devicesKnown ? T('無法確認') : connectedModels().has(model) ? STATES[stateOf(model)][1] : T('還沒接上');
const pictureOf = id => { if (cut?.id === id && cut.page === pageId()) return 'cut'; const name = faceFor(id)?.picture; return images.get(name) ? name : ''; };

function toast(text) { $('toast').textContent = text; $('toast').classList.add('on'); clearTimeout(toast.timer); toast.timer = setTimeout(() => $('toast').classList.remove('on'), 3600); }
function status(text, error = false, saved = false) {
  $('save-status').innerHTML = saved ? icon('check', 16) : ''; $('save-status').append(text); $('save-status').title = text;
  $('save-status').classList.toggle('error', error); if (error) toast(text);
}

/* ---------- saving: shown at once, sent one at a time, reported as saved only after the engine says so ---------- */
const undoStack = [];
let dirty = false, manualPage = false, sending = null, saveTimer = 0, typingKey = null;
const snapshot = () => ({ profiles: structuredClone(config.profiles), active: config.active_profile_id, turned: structuredClone(config.picture_turns), parts: structuredClone(config.snippets), panels: structuredClone(config.panels), boards: structuredClone(config.boards), art: config.key_art, still: config.key_art_still, figures: structuredClone(config.ai_figures), port: config.usb_port });
const wholeText = () => JSON.stringify([config.profiles, config.active_profile_id, config.picture_turns, config.snippets, config.panels, config.boards, config.key_art, config.key_art_still, config.ai_figures, config.usb_port]);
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
function queueSave(delay = 0) { dirty = true; status(T('正在存…')); clearTimeout(saveTimer); saveTimer = setTimeout(flush, delay); $('undo').disabled = !undoStack.length; }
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
      if (!dirty) { config = structuredClone(confirmed); status(T('已自動存好'), false, true); }
    } catch (error) {
      dirty = false; undoStack.length = 0; typingKey = null;
      if (error.status === 409) { try { confirmed = await api('config'); } catch { /* the engine is gone; keep what was confirmed */ } }
      config = structuredClone(confirmed); ui.pending = null; ui.step = null;
      status(error.status === 409 ? T('別的地方剛改過設定，已載入最新的。剛才那一步沒有存，請再做一次。') : T('剛才那一步沒有存成功，已回到之前的設定。{0}', error.offline ? error.message : ''), true);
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
  if (before.boards) config.boards = before.boards; else delete config.boards;
  if (before.art) config.key_art = before.art; else delete config.key_art;
  if (before.still) config.key_art_still = true; else delete config.key_art_still; if (before.figures) config.ai_figures = before.figures; else delete config.ai_figures;
  if (before.port) config.usb_port = before.port; else delete config.usb_port;
  if (!config.profiles.some(p => p.id === active)) { config.active_profile_id = before.active; manualPage = true; }
  typingKey = null; ui.pending = null; ui.step = null; ui.picking = false;
  queueSave(); refresh(); renderPanel(); toast(T('已復原'));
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
    const { picture, hide_name, style } = bindingOf(p.bindings, id, next) || {}, ways = ({ volume: volumeWays, dial: dialWays }[what] || brightnessWays)(model).filter(way => way.gesture !== 'press' || !several(id)).map(way => ({ model, control_index, ...way, awaiting_import_consent: false }));
    const kept = p.bindings.filter(b => mine(b) && !ways.some(way => way.gesture === b.gesture)); for (const b of kept) { delete b.picture; delete b.hide_name; delete b.style; }
    if (style) ways[0].style = style; if (picture) ways[0].picture = picture; if (hide_name) ways[0].hide_name = true;
    for (const b of ways) { const own = p.bindings.find(o => mine(o) && o.gesture === b.gesture)?.moved_picture; if (own) b.moved_picture = own; }
    p.bindings = [...p.bindings.filter(b => !mine(b)), ...ways, ...kept];
  });
  Object.assign(ui, { pending: null, picking: false, step: null }); renderPanel(true);
  const [up, down] = model === 'M032LE' ? [T('往上滾'), T('往下滾')] : [T('右轉'), T('左轉')]; toast(volume ? T('設好了：{0}變大聲，{1}變小聲{2}', up, down, model === 'M032LE' || several(id) ? '' : T('，按下靜音')) : what === 'dial' ? T('設好了：{0}是下一個畫面，{1}是上一個', up, down) : T('設好了：{0}螢幕變亮，{1}螢幕變暗', up, down));
}
/** Sets what a fader is for. A program still has to be named. */
function bindFader(what) {
  const action = what === 'light' ? ACTIONS.set_brightness.make() : { ...ACTIONS.volume.make(), target: { out: 'DefaultOutput', in: 'DefaultInput', app: { NamedApp: '' } }[what] };
  if (what === 'app') { Object.assign(ui, { pending: { block: ACTIONS.volume, action, adding: false }, picking: false, step: null }); renderPanel(true); return $('dynamic').querySelector('[data-field=app]')?.focus(); }
  accept(action, false); toast(T('設好了，推到哪裡就是多少'));
}
const sequenceOf = action => ({ name: T('一鍵連發'), steps: action ? [{ action }] : [], awaiting_import_consent: false });
function choose(block) {
  const current = find(acting()), adding = ui.step === 'add';
  if (block.id === 'sequence') { bind(acting(), sequenceOf(current && !current.action.steps ? current.action : null), current?.label || Tk('連續動作')); ui.picking = false; return renderPanel(); }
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
  const guide = guiding(), placing = ui.view === 'module' && !trying() && ui.placing, html = guide ? drawBase(guide.layout, stateOf, false, null) : drawBase(layout, stateOf, ui.view === 'arrange' && !trying(), placing, { now: config?.usb_port, may: !!config && !trying(), light: !!config && !trying() && !starting() && !placing && ui.view !== 'arrange' });
  if (html !== lastDeck) {
    const { hold, c, turn: turner } = document.activeElement?.dataset || {}, placer = document.activeElement?.id === 'placer';
    $('deckbox').innerHTML = html; lastDeck = html;
    if (placer) $('placer')?.focus(); else if (hold || c || turner) $('deckbox').querySelector(hold ? `[data-hold="${hold}"]` : c ? `[data-c="${c}"]` : `[data-turn="${turner}"]`)?.focus();
  }
  const aside = Object.keys(MODULES).filter(m => !layout.shown.includes(m)), here = m => connectedModels().has(m);
  const group = (title, list, cls) => list.length ? `<div class="spares ${cls}"><h3>${title}</h3>${list.map(m => `<button class="spare" data-do="module:${m}" data-spare="${m}" aria-label="${T('{0}，{1}。按下後選位置，或直接拖到底座上', MODULES[m].name, stateText(m))}">${moduleThumb(m)}<span><b>${MODULES[m].name}</b><small>${stateText(m)}</small></span></button>`).join('')}</div>` : '';
  const spare = !config || guide ? '' : group(T('沒接上，可以拖上來預覽'), aside.filter(m => !here(m)), 'missing') + group(T('沒排在底座上'), aside.filter(here), 'waiting');
  if (spare !== lastSpare) { const focus = document.activeElement?.dataset?.spare; $('spare').innerHTML = spare; lastSpare = spare; if (focus) $('spare').querySelector(`[data-spare="${focus}"]`)?.focus(); }
  if (guide) { const drawn = drawTarget(guide.target, guide.step, guide.now, guide.layout); if ($('landing').drawn !== drawn) { $('landing').innerHTML = drawn; $('landing').drawn = drawn; } }
  renderAsk(); if (placing) showPlace();
}
function paintDeck() {
  if (!config) return;
  // While the dial shows for a moment what a movement did, so does the picture of it.
  const now = id => flash?.id === id ? `${id}:${flash.way}` : id;
  const reading = dialReading();
  paint($('deckbox'), { reelOf, dialLook: dialLook(reading), dialStep: stepLayer(currentArt(), stepNow(), paintDeck), find: id => faceFor(now(id)), pc: trying() ? pc : null, turns, faders, pictureOf: id => pictureOf(now(id)), timerOf: id => { const { model, index } = parseCid(id); return !trying() && liveState.timers?.find(t => t.model === model && t.control_index === index) || null; }, lightOf: (model, zone) => { const light = lightOf(model, zone); return manyColours(light) ? 'url(#g-rainbow)' : hexOf(light); }, shownOf, reading, editing: !trying(), turnOf: model => (guiding()?.layout || layout).at[model]?.[2] ?? 0 });
  // The strip around the base has the colour that was chosen for it.
  const strip = lightOf('M0064', 0), off = strip && !manyColours(strip) && hexOf(strip) === '#000000', glow = !trying() && activity.notice && !off ? activity.notice.color : !strip ? '' : manyColours(strip) ? 'url(#g-rainbow)' : hexOf(strip) === '#000000' ? '#3a3842' : hexOf(strip);
  for (const line of $('deckbox').querySelectorAll('.rim,.glow')) line.style.stroke = glow;
  fillPictures($('deckbox')); placeSong($('deckbox')); rollOn($('deckbox'));
  if (dialPages(page())[dialNow()]?.face === 'now_playing') followSong(liveState.now_playing?.key, page().marquee_speed || 'normal', speed => api(`media/now-playing/face/${speed}`));
  for (const hit of document.querySelectorAll('.hit')) {
    const id = hit.dataset.c, { model, index } = parseCid(id), b = find(id), ways = WAYS[model], does = !b ? T('還沒設定') : ways ? `${b.label}${T('，')}${ways.map(way => { const own = find(`${id}:${way}`); return `${wayName(b.model, way)}${own ? describe(own.action, config) : T('還沒設定')}`; }).join(T('，'))}` : `${b.label}${T('，')}${describe(b.action, config, b.model)}`, face = id === 'M131E:0' ? DIAL_FACES.find(([face]) => face === dialPages(page())[dialNow()]?.face) : model === 'M4315' && KEY_FACES.find(([face]) => page().key_faces?.some(f => f.slot === index && f.face === face));
    const muteAlert = liveState.muted && (b?.action?.type === 'media' && b.action.command === 'VolumeMute' || b?.action?.type === 'audio' && b.action.op === 'ToggleMute' && b.action.target === 'DefaultOutput');
    const timerAlert = b?.action?.type === 'timer' && liveState.timers?.some(t => t.model === model && t.control_index === index && t.phase === 'flashing');
    hit.classList.toggle('failed', !trying() && activity.events.some(e => !e.ok && e.model === model && e.control_index === index && e.ago_ms < 2500 && e.text !== T('目前不執行動作')));
    hit.classList.toggle('alert-active', !trying() && !!(muteAlert || timerAlert));
    hit.classList.toggle('sel', !trying() && ui.sel === id && ui.view === 'control');
    hit.setAttribute('aria-label', trying() ? T('試 {0}，現在是：{1}{2}', controlName(id), face ? T('平常顯示{0}，', face[1]) : '', does) : T('改 {0}，現在是：{1}{2}', controlName(id), face ? T('平常顯示{0}，', face[1]) : '', does));
  }
}
function fillPictures(root) {
  for (const place of root.querySelectorAll('[data-picture]:empty')) {
    const picture = images.get(place.dataset.picture), { width, height } = picture, canvas = make('canvas', { width, height });
    canvas.getContext('2d').drawImage(picture, 0, 0); place.append(canvas);
  }
}

/* ---------- frame ---------- */
// Where the way back leads, unless the panel was opened from somewhere else (`ui.from`).
const PARENTS = { page: 'sets', empty: 'sets', icons: 'looks', 'base-light': 'looks', bright: 'looks', rest: 'looks', wall: 'extras', arrange: 'extras', ai: 'extras', which: 'extras', links: 'settings', share: 'settings', computer: 'settings', about: 'settings', plugin: 'about', later: 'about' };
const backTo = () => ui.from || `view:${PARENTS[ui.view] || 'home'}`;
let lastArt = '';
const ART_NAMES = { circuit: T('迴路'), steel: T('切鋼'), twokey: T('雙鍵'), titanium: T('鈦金'), arcade: T('街機'), compass: T('圓規'), critter: T('小怪'), gale: T('疾風'), gauge: T('儀表'), fold: T('摺光'), starlatch: 'Starlatch', folio: T('索引'), sashiko: T('刺子繡'), diner: T('汽水吧'), plasma: T('霓管'), pudding: T('布丁'), seal: T('朱印'), summit: T('山嵐'), marquee: T('劇院'), vinyl: T('黑膠'), latchlive: T('星扣綻放'), tide: T('潮汐'), equalizer: T('音浪'), escapement: T('擒縱'), bloom: T('花時'), starpath: T('星航'), reel: T('捲帶'), surge: T('電湧'), iris: T('光圈'), flight: T('飛羽'), plain: T('原本的樣子') };
/** The styles of the icons, each shown on a few keys. */
function renderIcons(box) {
  const samples = ['mic', 'louder', 'play', 'shot', 'timer', 'web'].map(id => { const { make, short, name } = ACTIONS[id]; return { model: 'M4315', action: make ? make() : { type: id }, label: short || name }; });
  const list = (title, ids) => `<h3>${title}</h3><ul class="arts" aria-label="${title}">${ids.map(id => `<li><button data-do="keyart:${id}" aria-pressed="${currentArt() === id}"><b>${ART_NAMES[id]}</b><span>${id === 'plain' ? '' : sample(id)}${samples.slice(0, id === 'plain' ? 5 : 4).map(b => `<svg class="chip" width="46" height="46" viewBox="0 0 72 72" aria-hidden="true">${face(b, null, '', null, undefined, id)}</svg>`).join('')}</span></button></li>`).join('')}</ul>`;
  const alive = ARTS.filter(moves), calm = ARTS.filter(id => !moves(id)), figures = config.ai_figures || {}, names = { claude: 'Claude', codex: 'Codex', antigravity: T('反重力') };
  box.innerHTML = head(T('圖示風格'), T('選一種，按鍵和旋鈕的畫面就一起換。你自己放的圖片、名字和底色都會留著。')) + `<p class="soft preparing" role="status">${T('正在準備這個風格的畫面，幾秒鐘就好。')}</p>
  <div class="card"><label class="check"><input type="checkbox" id="art-moves" ${config.key_art_still ? '' : 'checked'}> ${T('讓會動的風格動起來')}</label><p class="soft">${T('關掉之後，會動的風格只顯示靜止的畫面，也比較省電腦資源。')}</p></div>
  ${list(T('會動的'), alive)}${list(T('靜止的'), calm)}
  <div class="card"><h3>${T('AI 額度後面的角色')}</h3><p class="soft">${T('顯示 AI 額度和重置時間的時候，數字後面淡淡的圖。可以換成你自己的圖片，或不要顯示。')}</p>${AI_SERVICES.map(id => `<div class="figure"><b>${names[id]}</b>${figures[id] && figures[id] !== 'none' && images.get(figures[id]) ? `<svg class="chip" width="46" height="46" viewBox="0 0 72 72"><foreignObject width="72" height="72" data-picture="${esc(figures[id])}"></foreignObject></svg>` : figures[id] === 'none' ? '' : `<img src="ai-art/${id}-240.webp" width="46" height="46" alt="">`}<div class="seg" role="group" aria-label="${T('{0} 的角色', names[id])}"><button data-do="figure:${id}:" aria-pressed="${!figures[id]}">${T('原本的角色')}</button><button data-do="figure:${id}:own" aria-pressed="${!!figures[id] && figures[id] !== 'none'}">${T('自己的圖片')}</button><button data-do="figure:${id}:none" aria-pressed="${figures[id] === 'none'}">${T('不要顯示')}</button></div></div>`).join('')}<input type="file" id="figure-file" accept="image/png,image/jpeg,image/webp,image/gif,image/bmp" hidden></div>`;
  $('art-moves').onchange = event => { const on = event.target.checked; change(next => { if (on) delete next.key_art_still; else next.key_art_still = true; }, { raw: true }); refresh(); };
  $('figure-file').onchange = event => ownFigure(event.target.files[0], $('figure-file').dataset.service);
  fillPictures(box);
}
async function ownFigure(file, service) {
  if (!file || !connected) return;
  try {
    const canvas = cutTo(await openPicture(file), 240), [name] = (await api('pictures', 'PUT', { images: [await pngOf(canvas)] })).images;
    images.set(name, canvas); setFigure(service, name);
  } catch (error) { toast(error.message); }
}
function setFigure(service, own) { change(next => { const all = { ...next.ai_figures }; if (own) all[service] = own; else delete all[service]; if (Object.keys(all).length) next.ai_figures = all; else delete next.ai_figures; }, { raw: true }); renderPanel(); }
const HOMES = {
  home: [['view:sets', 'key-set', T('換一套按鍵'), T('上班、遊戲、直播…也能存自己的')], ['select:M131E:0', 'dial-views', T('螢幕旋鈕顯示什麼'), T('時鐘、歌曲、溫度、AI 額度')], ['view:looks', 'icon-style', T('外觀和燈光'), T('圖示風格、燈光、亮度、待機畫面')], ['view:extras', 'board-builder', T('更多功能'), T('拼圖牆、拼板、AI 額度')]],
  looks: [['view:icons', 'icon-style', T('圖示風格'), T('30 種，按鍵和旋鈕一起換，有 10 種會動')], ['view:base-light', 'light-ring', T('底座燈光'), T('設定底座燈光顏色，或跟著溫度、音量自動變色')], ['view:bright', 'brightness-set', T('螢幕亮度和方向'), T('按鍵、旋鈕和電腦的螢幕，太久沒用自動變暗')], ['view:rest', 'moon', T('待機畫面'), T('停手一會兒，按鍵就改成顯示溫度、使用率、網速或時間')]],
  extras: [['view:wall', 'video-wall', T('十五屏拼圖牆'), T('圖片或影片拼滿 15 個按鍵螢幕，可以好幾面輪流')], ['view:arrange', 'board-builder', T('拼板'), T('列出所有擺法，一步一步照著拼；也能存自己的')], ['view:ai', 'ai-limits', T('AI 額度'), T('登入帳號、選要顯示哪一個、多久更新一次')], ['view:which', 'hand', T('從清單挑按鍵和旋鈕'), T('不用點圖，也能選要改哪一顆')]]
};
function refresh() {
  if (useArt(config?.key_art) !== lastArt) { lastArt = currentArt(); lastDeck = ''; }
  $('app').className = `${starting() ? 'first' : ''} ${ui.mode} ${connected ? '' : 'down'} ${recording ? 'recording' : ''} ${layout.standing ? 'standing' : ''}`;
  const modeButton = (mode, name, text) => `<button data-do="mode:${mode}" aria-pressed="${ui.mode === mode}" ${connected ? '' : 'disabled'}>${icon(name, 19)}${text}</button>`;
  $('modes').innerHTML = modeButton('edit', 'pen-line', T('改設定')) + modeButton('try', 'hand', T('試按看看'));
  $('settings').setAttribute('aria-pressed', String(!trying() && ['settings', 'links', 'share', 'computer', 'about', 'plugin', 'later'].includes(ui.view)));
  $('undo').disabled = !undoStack.length || trying() || !connected;
  $('say').textContent = !config ? '' : starting() ? startPanel() ? T('左邊是排好之後的樣子，還沒有套用') : '' : trying() ? T('直接按、轉、推。只在這個畫面裡模擬，不會動到你的電腦{0}', ui.tryPage === config.active_profile_id ? '' : T('（現在換到「{0}」這組）', pageName(page()))) : guiding() ? T('照著圖上亮起來的位置放，紫色圓點是模組紫色那一角的方向') : ui.view === 'arrange' ? T('拖著模組換位置，放到亮點上。拖出底座就是拿下來') : ui.view === 'module' && ui.placing ? T('點一個亮點，放下{0}', MODULES[ui.placing].name) : T('點一顆就能改，拖一顆到另一顆就互換');
  $('signal').classList.toggle('ok', connected);
  const count = Object.keys(MODULES).filter(m => connectedModels().has(m)).length;
  $('connection').textContent = !connected ? T('引擎沒開') : !devicesKnown ? T('無法確認模組') : native ? T('{0} 個模組已接上', count) : T('虛擬體驗，模擬 {0} 個模組', count);
  const alerts = [];
  if (connected && !devicesKnown) alerts.push(T('暫時偵測不到模組的狀態，不代表沒有接上。會自動再試，已存好的設定不受影響。'));
  if (connected && trayPaused) alerts.push(T('控制暫停中，真的按下按鍵不會有反應。'));
  if (connected && protectedMode) alerts.push(T('編輯保護開著，真的按下按鍵不會執行動作。可以在「設定 → 電腦與引擎」關掉。'));
  if (connected && refresh.official) alerts.push(T('官方軟體也在執行，按鍵可能會重複反應。'));
  $('alert').textContent = alerts.join(' '); $('alert').hidden = !alerts.length;
  const none = connected && devicesKnown && !count && !layout.shown.length && !ui.placing && ui.view !== 'arrange';
  $('notice').hidden = connected && !none;
  const notice = !connected ? (refresh.started ? `<h2>${T('背景引擎沒有在執行')}</h2><p>${T('按鍵現在不會有反應，你存好的設定都還在。請重新打開 Starlatch，這裡會自己接上。')}</p><button class="main" data-do="${ownWindow ? 'engine' : 'reconnect'}">${ownWindow ? T('重新啟動 Starlatch') : T('重新連線')}</button>` : `<h2>${T('正在連接…')}</h2>`) : `<h2>${T('還沒找到你的模組')}</h2><p>${T('把底座的 USB 線接上電腦，模組壓到底。這裡會自己更新。')}</p><button class="main" data-do="view:arrange">${T('先放模組上來預覽')}</button>`;
  if ($('notice').drawn !== notice) { $('notice').innerHTML = notice; $('notice').drawn = notice; }
  showRunning();
  if (config) { renderPages(); buildDeck(); paintDeck(); }
}
function renderPages() {
  const list = $('profiles'), current = document.activeElement === list ? list.value : null;
  list.replaceChildren(...setsOf(config).map(p => make('option', { value: p.id, textContent: pageName(p) })), make('option', { value: '', textContent: T('＋ 新增一組') }));
  list.value = setOf(config, pageId()); list.disabled = !connected || trying() || recording; if (current !== null) list.focus();
  const put = (id, html) => { if ($(id).drawn !== html) { const focus = document.activeElement?.closest(`#${id}`) && document.activeElement.dataset.do; $(id).innerHTML = html; $(id).drawn = html; if (focus) [...$(id).querySelectorAll('[data-do]')].find(e => e.dataset.do === focus)?.focus(); } };
  const pages = pagesOf(config, pageId());
  if (ui.clearing && ui.clearing.page !== pageId()) ui.clearing = null;
  $('leaves').hidden = ui.view === 'arrange' && !trying() || pages.length < 2 && !ui.clearing;
  if (ui.clearing && !trying()) put('leaves', `<span class="ask" role="alert">${ui.clearing.set ? T('刪除「{0}」整組{1}？', esc(pageName(pages[0])), pages.length > 1 ? T('，共 {0} 頁', pages.length) : '') : T('清空{0}的 15 顆鍵？{1}', pages.length > 1 ? T('第 {0} 頁', pages.findIndex(p => p.id === pageId()) + 1) : T('這一頁'), pages.length > 1 ? T('換頁用的鍵也會清掉。') : '')}</span><button class="danger" data-do="${ui.clearing.set ? 'setyes' : 'clearyes'}">${ui.clearing.set ? T('刪除') : T('清空')}</button><button data-do="clearno">${T('不要')}</button>`);
  else put('leaves', pages.map((p, i) => `<button data-do="leaf:${esc(p.id)}" aria-label="${T('第 {0} 頁', i + 1)}" ${p.id === pageId() ? 'aria-current="page"' : ''}>${i + 1}</button>`).join(''));
}

/* ---------- the panel ---------- */
const untried = model => UNTRIED[model] ? `<p class="tip">${UNTRIED[model]}</p>` : '';
const head = (title, text = '', back = backTo()) => `<header>${back ? `<button class="back" data-do="${back}">${icon('arrow-left', 18)}${T('返回')}</button>` : ''}<h2 tabindex="-1">${title}</h2>${text ? `<p>${text}</p>` : ''}</header>`;
// A field that is taken away can still report a change; `drawing` tells that it is from an older panel.
let drawing = 0;
/** Draws the part of the panel that depends on the settings. `top`: start from the top again. */
function renderPanel(top = false) {
  if (!config || recording) return;
  drawing++;
  const tool = !trying() && $('tools').querySelector(`[data-view="${ui.view}"]`);
  $('tools').hidden = !tool; $('dynamic').hidden = !!tool;
  for (const section of $('tools').querySelectorAll('[data-view]')) section.hidden = section !== tool;
  if (tool) { $('tool-back').dataset.do = backTo(); if (ui.view === 'page') renderPageTool(); if (ui.view === 'computer') renderTest(); $('dynamic').replaceChildren(); }
  else {
    const active = document.activeElement, focus = active?.closest('#dynamic') && (active.dataset.do ? `[data-do="${CSS.escape(active.dataset.do)}"]` : active.dataset.field ? `[data-field="${active.dataset.field}"]` : '');
    const scroll = $('panel').scrollTop, box = $('dynamic');
    if (trying()) renderTry(box); else ({ control: renderControl, which: renderWhich, sets: renderSets, empty: renderEmpty, arrange: renderArrange, icons: renderIcons, module: renderModule, wall: renderWall, rest: renderRest, bright: renderBright, ai: renderAi, 'base-light': renderBaseLight }[ui.view] || (starting() ? renderStart : renderHome))(box);
    fillPictures(box); $('panel').scrollTop = scroll;
    if (focus) box.querySelector(focus)?.focus({ preventScroll: true });
  }
  if (top) $('panel').scrollTop = 0;
}
const bigButton = ([go, name, title, text], on) => `<button class="big" data-do="${go}"${on === undefined ? '' : ` aria-pressed="${on}"`}><span class="pic">${icon(name, 28)}</span><span><b>${title}</b><small>${text}</small></span></button>`;
function renderHome(box) {
  const { view } = ui, list = HOMES[view] || HOMES.home, dial = connectedModels().has('M131E') || layout.shown.includes('M131E');
  box.innerHTML = (view === 'looks' ? head(T('外觀和燈光')) : view === 'extras' ? head(T('更多功能')) : head(T('點左邊任何一顆就能改'), T('或是從這裡開始：'), '')) + `<div class="homes">${list.filter(([go]) => dial || go !== 'select:M131E:0').map(one => bigButton(one)).join('')}</div>`;
}
function renderStart(box) {
  box.innerHTML = head(T('你想拿它來做什麼？'), T('選一個，先幫你排好 15 顆鍵。之後每一顆都能改。'), '') + `<div class="homes">${STARTS.map(([, name, title, text], i) => bigButton([`start:${i}`, name, title, text], i === ui.start)).join('')}</div><button class="main wide" data-do="begin">${startPanel() ? T('就用這一套') : T('開始排')}</button>`;
}
const pickButtons = models => models.map(m => `<h3>${MODULES[m].name}</h3><div class="row-buttons">${[...Array(MODULES[m].count).keys()].map(i => { const id = cid(m, i); return `<button data-do="select:${id}">${esc(find(id)?.label || controlName(id))}</button>`; }).join('')}</div>`).join('');
function renderWhich(box) { box.innerHTML = head(T('點圖上的任何一顆'), T('按鍵、旋鈕、滾輪都可以。也可以從下面挑。')) + pickButtons(Object.keys(MODULES).filter(m => connectedModels().has(m) || layout.shown.includes(m))); }
const ownPicture = b => images.get(b?.picture) ? b.picture : '';
const shownIn = faces => slot => { const one = faces?.find(f => f.slot === slot); return one ? values.get(valueName(one.face, one.account)) || 'dark' : undefined; };
/** The values that can be chosen in the panel now, or that the quick panels there show. */
const choiceFaces = () => trying() ? [] : starting() ? STARTS.flatMap(([id]) => PANELS.filter(p => p.id === id)).flatMap(p => panelKeys(p).key_faces) : ui.view === 'control' && (ui.side === 'face' && ui.sel?.startsWith('M4315') || ui.sel === 'M131E:0') ? KEY_FACES.map(([face]) => ({ face })) : ui.view !== 'sets' ? [] : ui.trial ? ui.trial.key_faces : [...PANELS.flatMap(p => panelKeys(p).key_faces), ...(config.panels || []).flatMap(p => p.key_faces || [])];
function renderSets(box) {
  if (ui.trial) return renderTrial(box);
  const row = (go, name, hint, bindings, faces) => `<button class="set" data-do="${go}">${miniDeck(bindings, shownIn(faces), ownPicture)}<span><b>${esc(name)}</b><small>${esc(hint)}</small></span></button>`, mine = config.panels || [];
  box.innerHTML = head(T('換一套按鍵'), T('15 顆鍵一次排好。點一個先看清楚，不會馬上換掉；旋鈕、滾輪和推桿都不變。')) + PANELS.map((p, i) => { const { bindings, key_faces } = panelKeys(p); return row(`panel:${i}`, p.name, p.hint, bindings, key_faces); }).join('') +
    `<div class="block"><h3>${T('我的面板')}</h3>${mine.map(p => row(`mine:${p.id}`, p.name, T('你自己存的'), p.bindings, p.key_faces)).join('')}<p>${isBlank() ? T('這一頁是空的，排好之後就能存成自己的面板。') : T('把現在這一頁的 15 顆鍵存起來，之後在任何一頁都能一鍵套用。')}</p>${isBlank() ? '' : `<label class="field">${T('取個名字')}<input id="panel-name" maxlength="40" value="${esc(ui.naming ?? pageName(page()))}" autocomplete="off"></label><div class="row-buttons"><button class="main" data-do="panelsave">${icon('bookmark', 18)}${T('存成我的面板')}</button></div>`}</div>
    <div class="block"><h3>${T('其他現成的')}</h3>${SETS.map((set, i) => row(`set:${i}`, set.name, set.hint, setBindings(set), set.faces)).join('')}</div><p class="tip">${T('直播那一組要先連上 OBS 才有作用。')}<button data-do="links">${T('去連線')}</button></p>
    <div class="block"><h3>${T('現在這一組')}</h3><div class="row-buttons">${pagesOf(config, pageId()).length < MAX_PAGES ? `<button data-do="leafadd">${icon('plus', 16)}${T('加一頁')}</button>` : ''}<button data-do="clear">${icon('eraser', 16)}${T('清空這一頁')}</button><button data-do="view:page">${icon('app-window', 16)}${T('名字、分頁、跟著程式換')}</button><button data-do="page:">${icon('plus', 16)}${T('新增一組')}</button></div></div>`;
}
/** Everything that a panel would put on the keys, before anything is changed. */
function renderTrial(box) {
  const { name, hint, id, bindings, key_faces } = ui.trial, own = id && config.panels?.some(p => p.id === id), pages = pagesOf(config, pageId()), full = pages.length >= MAX_PAGES;
  const keys = [...Array(15).keys()].map(i => { const face = key_faces.find(f => f.slot === i)?.face, b = bindings.find(b => b.control_index === i && !b.gesture), wrong = b && problem(b.action, config); return `<li><b>${esc(face ? faceName(face) : b?.label || T('空的'))}</b><span>${face ? T('一直顯示。') : ''}${b ? T('按下去：{0}', wrong ? T('還要自己選') : esc(describe(b.action, config, 'M4315'))) : face ? T('按下去沒有動作') : ''}</span></li>`; });
  const open = bindings.filter(b => problem(b.action, config)).map(b => b.label);
  box.innerHTML = `<header><button class="back" data-do="trialback">${icon('arrow-left', 18)}${T('看別的')}</button><h2 tabindex="-1">${esc(name)}</h2><p>${T('{0}。現在只是預覽，還沒有換掉任何按鍵。', esc(hint))}</p></header><div class="trial">${miniDeck(bindings, shownIn(key_faces), ownPicture)}</div>
    <div class="row-buttons"><button class="main" data-do="trialover">${T('蓋掉這一頁')}</button><button data-do="trialadd" ${full ? 'disabled' : ''}>${T('加成新的一頁')}</button></div><p class="soft">${full ? T('一組最多 {0} 頁，已經滿了。', MAX_PAGES) : T('加成新的一頁：現在的按鍵都留著。換頁時，按住右下角的鍵是下一頁，按住左下角的鍵是上一頁。')}</p>
    ${open.length ? `<p class="tip">${T('套用後，還要點這幾顆選一下才能用：{0}。', esc(open.join(T('、'))))}</p>` : ''}<h3>${T('15 顆鍵各做什麼')}</h3><ol class="keys">${keys.join('')}</ol>
    ${own ? `<div class="block"><label class="field">${T('面板的名字')}<input id="panel-name" maxlength="40" value="${esc(ui.naming ?? name)}" autocomplete="off"></label><div class="row-buttons"><button data-do="panelname:${id}">${T('改名字')}</button><button class="danger" data-do="paneldrop:${id}">${T('刪掉這個面板')}</button></div></div>` : ''}`;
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
function putPanel(adds) {
  const { trial } = ui;
  const { name, bindings, key_faces } = trial, pages = pagesOf(config, config.active_profile_id), set = setOf(config, config.active_profile_id); if (adds && pages.length >= MAX_PAGES) return;
  const fill = p => { p.bindings = [...p.bindings.filter(b => b.model !== 'M4315'), ...structuredClone(bindings)]; if (key_faces.length) p.key_faces = structuredClone(key_faces); else delete p.key_faces; };
  let number = pages.length + 1; while (config.profiles.some(p => p.id === `${set}-${number}`)) number++;
  change(next => {
    if (!adds) return fill(pageOf(next));
    const last = next.profiles.find(p => p.id === pages.at(-1).id), added = { id: `${set}-${number}`, name: `${pageName(pages[0])} ${pages.length + 1}`, match_process: null, bindings: [], page_of: set };
    fill(added); wayTo(added, 10, 'previous'); wayTo(added, 14, 'next'); wayTo(last, 14, 'next'); next.profiles.push(added); sharePages(next, next.active_profile_id); next.active_profile_id = added.id;
  }, { raw: true, select: adds });
  ui.trial = null; ui.sel = null; goTo('home'); quietly(loadImages()); refreshValues(); toast(adds ? T('「{0}」加成第 {1} 頁了，按「復原」可以拿掉', name, pages.length + 1) : T('這一頁換成「{0}」了，按「復原」可以改回來', name));
}
function savePanel() {
  const name = $('panel-name').value.trim(), p = pageOf(config), old = config.panels?.find(one => one.name === name); if (!name) return toast(T('先取個名字'));
  if (!old && (config.panels?.length || 0) >= MOST_PANELS) return toast(T('最多存 {0} 個，請先刪掉不用的', MOST_PANELS));
  // The parts of a sequence are put in, so that the panel stays whole when the library changes.
  const bindings = structuredClone(p.bindings.filter(b => b.model === 'M4315')); for (const b of bindings) if (b.action.steps) b.action.steps = unpack(b.action.steps, config.snippets);
  const panel = { id: old?.id || `panel-${Date.now().toString(36)}`, name, bindings, ...p.key_faces ? { key_faces: structuredClone(p.key_faces) } : {} };
  change(next => { next.panels = [...(next.panels || []).filter(one => one.id !== panel.id), panel]; }, { raw: true }); ui.naming = null; renderPanel(); toast(old ? T('「{0}」更新成現在這一頁了', name) : T('存成「{0}」了，在任何一頁都能套用', name));
}
/** Whether no key with a screen has anything on the page that is shown. */
const isBlank = () => { const p = rawPage(); return !p?.key_faces?.length && !p?.bindings.some(b => b.model === 'M4315'); };
function clearKeys() {
  if (ui.clearing?.page !== config.active_profile_id || ui.clearing.set) return refresh();
  closeCut(); ui.clearing = null; ui.sel = null; ui.pending = null; ui.picking = false; ui.step = null;
  change(next => { const p = pageOf(next); p.bindings = p.bindings.filter(b => b.model !== 'M4315'); delete p.key_faces; }, { raw: true });
  goTo('empty'); toast(T('15 顆都清空了，按「復原」可以拿回來'));
}
function renderEmpty(box) {
  const big = (go, name, title, text) => `<button class="big" data-do="${go}"><span class="pic">${icon(name, 30)}</span><span><b>${title}</b><small>${text}</small></span></button>`;
  box.innerHTML = head(isBlank() ? T('這一頁是空的，要怎麼排？') : T('重新排這一頁'), T('旋鈕、滾輪、推桿和燈光都沒有動。')) + `<div class="homes">${big('select:M4315:0', 'hand', T('自己排'), T('從左上角第一顆開始，點哪顆改哪顆'))}${big('view:sets', 'key-set', T('換一套按鍵'), T('15 顆一次排好，套用前可以先看'))}${pagesOf(config, pageId()).length > 1 ? big('leafkeys', 'page-first', T('放回換頁用的鍵'), T('左下角是上一頁，右下角是下一頁')) : ''}</div>`;
}
const turnButton = (model, cls = '') => `<button class="${cls}" data-do="rotate:${model}">${icon('rotate-cw', 16)}${T('轉方向')}</button>`;
function renderModule(box) {
  const m = ui.module, { name } = MODULES[m], turn = (ui.placing ? place : layout.at[m])?.[2] ?? 0, { w, h } = sizeOf(m, turn), here = connectedModels().has(m), on = layout.shown.includes(m), room = freePlace(layout, m);
  box.innerHTML = head(name, `${stateText(m)}${on ? here ? T('，已排在底座上。') : T('，正在底座上預覽。') : T('，還沒排在底座上。')}`) +
    (ui.placing ? `<div class="block"><h3>${T('選一個位置')}</h3><p>${T('亮點是接口對得上的位置。點一下，或用方向鍵移動、按 Enter 放下。它要佔 {0} × {1} 格。', w, h)}</p>${room ? '' : `<p class="tip warn">${T('現在沒有接得上的空位。點想放的位置，就能和那裡的模組交換。')}</p>`}<p id="place-note" role="status">${placeNote()}</p><div class="row-buttons">${room ? `<button class="main" data-do="room">${T('放到空位')}</button>` : ''}${turnButton(m)}${on ? `<button data-do="cancel">${T('不移動了')}</button>` : ''}</div></div>`
      : `<p class="soft">${T('方向：{0}', turnName(turn))}</p><div class="row-buttons"><button data-do="place:${m}">${T('換位置')}</button>${turnButton(m)}<button data-do="off:${m}">${T('拿下來')}</button></div>`) +
    untried(m) + (native && here && HAS_SCREEN.includes(m) ? `<p class="soft">${T('Starlatch 接手後，裝置的螢幕會先變黑，這是正常的。')}</p>` : '') +
    `<div class="block"><h3>${here ? T('設定這個模組') : T('沒接上也能先設定、試按')}</h3>${pickButtons([m]).replace(/<h3>.*?<\/h3>/, '')}</div>` +
    (HAS_SCREEN.includes(m) ? turnBox(m) : '') +
    (here || !devicesKnown ? '' : `<div class="block"><h3>${T('怎麼接上？')}</h3><ul class="bullets"><li>${T('把{0}放到底座的空位，壓到底。', name)}</li><li>${T('看看模組有沒有亮燈，這裡會自己更新。')}</li><li>${T('還是沒反應，就把底座的 USB 線拔掉再接一次。')}</li></ul></div>`);
}
const knowsPlaces = () => Object.keys(places).length > 0;
function renderByHand(box) {
  const off = Object.keys(MODULES).filter(m => !layout.shown.includes(m)), on = Object.keys(MODULES).filter(m => layout.shown.includes(m)), row = (m, buttons) => `<li class="${layout.shown.includes(m) ? 'tall' : ''}"><span><b>${MODULES[m].name}</b><small>${layout.shown.includes(m) ? `${STATES[stateOf(m)][1]}${T('，')}${turnName(layout.at[m][2])}` : stateText(m)}</small></span><span class="gap"></span>${buttons}</li>`;
  box.innerHTML = boardHead(knowsPlaces() ? T('接上的模組會自動照實際的位置和方向擺好，移動後幾秒內就會更新，不用自己排。沒接上的也可以放上來預覽。') : T('讓圖上的位置和你桌上的一樣。沒接上的也可以放上來預覽。按鍵的設定不會跟著變。')) + `<p class="tip">${T('拖的時候上面會告訴你：卡不卡得進去、有沒有通電。')}</p>` +
    `<h3>${T('底座怎麼放？')}</h3><div class="seg" role="group"><button data-do="base:lying" aria-pressed="${!layout.standing}">${T('橫放')}</button><button data-do="base:standing" aria-pressed="${layout.standing}">${T('直放')}</button></div>
    <div class="row-buttons"><button data-do="contacts" aria-pressed="${showContacts}">${T('顯示 27 個接點')}</button></div>${contactsPanel(layout, places, showContacts)}
    <h3 id="usb-title">${icon('usb-port', 18)} ${T('USB 線插在哪一孔？')}</h3><div class="tiles faces" role="group" aria-labelledby="usb-title">${['U1', 'U2', 'U4', 'U3'].map(id => `<button class="tile" data-do="usb:${id}" aria-pressed="${config.usb_port === id}">${portName(id, layout.standing)}</button>`).join('')}</div><p class="soft">${T('底座不會說線插在哪一孔，所以由你標記；直接點圖上的孔也可以。換孔時再點一次。')}</p>
    <div class="block"><h3>${T('在底座上')}</h3><ul class="plain">${on.map(m => row(m, `<button class="line" data-do="place:${m}">${T('換位置')}</button>${turnButton(m, 'line')}<button class="line" data-do="off:${m}">${T('拿下來')}</button>`)).join('') || `<li>${T('底座是空的。')}</li>`}</ul></div>
    ${off.length ? `<div class="block"><h3>${T('不在底座上')}</h3><ul class="plain">${off.map(m => row(m, `<button class="line" data-do="put:${m}">${T('放上去')}</button>`)).join('')}</ul></div>` : ''}
    <div class="row-buttons"><button class="main" data-do="view:home">${T('完成')}</button><button data-do="layout:back" ${layoutBefore && JSON.stringify(layoutBefore) !== JSON.stringify(layout) ? '' : 'disabled'}>${T('取消這次調整')}</button><button data-do="layout:default">${knowsPlaces() ? T('照實際位置重排') : T('回到預設')}</button></div>
    <p class="tip ${layoutStored ? '' : 'warn'}">${layoutStored ? knowsPlaces() ? T('如果和桌上不一樣，可以自己拖；下次真的移動那個模組時，會再照實際位置擺。') : T('現在讀不到模組在底座的哪裡，所以由你來排。位置只記在這個瀏覽器裡，不會寫進設定檔或裝置。') : T('這個瀏覽器不讓網頁記東西，關掉視窗後位置會回到預設。')}</p><p class="soft">${T('模組只能放在接口對得上的位置，也只轉得到裝得上的方向。接口位置是照別人量的資料推算的，和你的底座不一樣時，以真的為準。底座改成直放時，模組會跟著一起轉。')}</p>`;
}

/* ---------- putting a board together ---------- */
/**
 * `tab`: best, mine or hand. `models`: the modules to use, `null` for those that are connected.
 * `standing`: which way to list, `null` for the way the base is. `target`: what is being put
 * together, with `standing` of its own; `seats`: what the user says is done, while the engine
 * cannot see where modules are.
 */
const board = { tab: 'best', models: null, standing: null, only: { full: false, upright: false, side: '' }, shown: 6, target: null, seats: {}, since: 0, step: '', dry: false, naming: null };
const SLOW = 12000;
const boardModels = () => { const all = Object.keys(MODULES), here = all.filter(m => connectedModels().has(m)); const shown = all.filter(m => layout.shown.includes(m)); return board.models || [here, shown].find(list => list.length && groupsThatFit(list, layout.standing)[0]?.length === list.length) || ['M4315', 'M032LE', 'M003K', 'M131E']; };
const boardStands = () => board.standing ?? layout.standing;
const seatsNow = () => Object.fromEntries(layout.shown.map(m => [m, layout.at[m]]));
/** The arrangement that is being put together, what is right already, and what comes next. */
function guiding() {
  if (ui.view !== 'arrange' || trying() || !board.target) return null;
  const { at: target, standing: stands } = board.target;
  // Where the engine sees modules, that counts; otherwise what the user has confirmed.
  const now = knowsPlaces() ? Object.fromEntries([...connectedModels()].filter(m => MODULES[m]).map(m => { const p = places[m]; return [m, p ? fromModules([{ model: m, column: p[0] + 1, row: p[1] + 1, rotation_degrees: p[2] }], stands)[m] : null]; })) : board.seats;
  const step = nextStep(target, now), done = Object.keys(target).filter(m => sameSeat(now[m], target[m]));
  return { target, now, step, done, layout: { ...layout, standing: stands, at: { ...layout.at, ...target }, shown: done } };
}
function startGuide(at, standing) {
  Object.assign(board, { target: { at, standing }, seats: {}, since: Date.now(), step: '', dry: false, naming: null });
  lastDeck = ''; refresh(); renderPanel(true); $('dynamic').querySelector('h2')?.focus({ preventScroll: true });
}
const boardHead = text => head(T('拼板'), text) + `<div class="seg tabs" role="group" aria-label="${T('拼板')}">${[['best', T('推薦擺法')], ['mine', T('我的擺法')], ['hand', T('自己拖')]].map(([tab, name]) => `<button data-do="boardtab:${tab}" aria-pressed="${board.tab === tab}">${name}</button>`).join('')}</div>`;
function renderArrange(box) { if (guiding()) return renderGuide(box); (board.tab === 'mine' ? renderMine : board.tab === 'hand' ? renderByHand : renderBest)(box); }

/** What speaks for an arrangement, in a few words. */
function boardWhy(b, count) {
  if (b.stays === count) return T('就是現在的擺法');
  const why = [b.full ? T('排滿') : T('有空格'), b.upright ? T('字全部朝上') : b.same ? T('方向一致') : T('有 {0} 個轉了方向', count - b.straight)];
  if (b.stays) why.push(T('只要動 {0} 個', count - b.stays));
  return why.join(T('、'));
}
let listed = { key: '', all: [] };
/** All arrangements of the chosen modules, worked out once. */
function boardList(models, standing) {
  const now = layout.standing === standing ? seatsNow() : {}, key = JSON.stringify([models, standing, now]);
  if (listed.key !== key) listed = { key, all: ranked(boardsOf(models, standing), now) };
  return listed.all;
}
function renderBest(box) {
  const models = boardModels(), standing = boardStands(), all = boardList(models, standing), { only } = board;
  const middle = ({ at }) => { const [x, , turn] = at.M4315; return x + sizeOf('M4315', turn).w / 2 - grid({ standing })[0] / 2; };
  const list = all.filter(b => (!only.full || b.full) && (!only.upright || b.upright) && (!only.side || !b.at.M4315 || (only.side === 'left' ? middle(b) < 0 : middle(b) > 0)));
  const chips = Object.keys(MODULES).map(m => `<button data-do="boarduse:${m}" aria-pressed="${models.includes(m)}">${MODULES[m].name}</button>`).join('');
  const filter = (name, text) => `<button data-do="boardonly:${name}" aria-pressed="${name === 'left' || name === 'right' ? only.side === name : only[name]}">${text}</button>`;
  const groups = all.length || !models.length ? [] : groupsThatFit(models, standing);
  const card = (b, i) => `<li><button class="layout-card" data-do="boardgo:${i}">${boardThumb(b.at, standing)}<span><b>${i === 0 && list.length === all.length ? T('最推薦') : T('第 {0} 種', i + 1)}</b><small>${boardWhy(b, models.length)}</small></span></button></li>`;
  board.list = list;
  box.innerHTML = boardHead(T('選一種，畫面會一步一步帶你拼。這裡只列出卡得進去、也會通電的擺法。')) +
    `<h3>${T('要用哪些模組？')}</h3><div class="row-buttons picks">${chips}</div>
    <h3>${T('底座怎麼放？')}</h3><div class="seg" role="group"><button data-do="boardway:lying" aria-pressed="${!standing}">${T('橫放')}</button><button data-do="boardway:standing" aria-pressed="${standing}">${T('直放')}</button></div>
    ${all.length ? `<details class="group"${only.full || only.upright || only.side ? ' open' : ''}><summary>${T('只看')}</summary><div class="row-buttons picks">${filter('full', T('排滿的'))}${filter('upright', T('字全部朝上'))}${models.includes('M4315') ? filter('left', standing ? T('15 鍵偏左') : T('15 鍵在左')) + filter('right', standing ? T('15 鍵偏右') : T('15 鍵在右')) : ''}</div></details>` : ''}
    ${all.length ? `<h3>${list.length === all.length ? T('共 {0} 種擺法', all.length) : T('{0} 種裡符合的有 {1} 種', all.length, list.length)}</h3><ul class="layouts ${standing ? 'tall' : ''}">${list.slice(0, board.shown).map(card).join('')}</ul>${list.length ? '' : `<p>${T('沒有符合的擺法，少選一個條件試試。')}</p>`}${list.length > board.shown ? `<button class="main wide" data-do="boardmore">${T('再看 {0} 種', Math.min(24, list.length - board.shown))}</button>` : ''}`
      : models.length ? `<p class="tip warn">${T('這些模組一次放不下。底座只有 24 格，可以改成下面其中一組：')}</p><div class="row-buttons">${groups.map(group => `<button data-do="boardgroup:${group.join(',')}">${names(group)}</button>`).join('')}</div>` : `<p class="tip">${T('先選至少一個模組。')}</p>`}
    <p class="soft">${T('接口和定位柱的位置是照別人量的資料和照片推算的，和你的底座不一樣時，以真的為準。')}</p>`;
}

const cornerText = turn => ({ 0: T('左上'), 90: T('右上'), 180: T('右下'), 270: T('左下') })[turn];
function renderGuide(box) {
  const { target, now, step, done } = guiding(), count = Object.keys(target).length, sees = knowsPlaces(), { model } = step, { standing: stands } = board.target;
  const key = JSON.stringify([step.do, model, step.at, done]); if (board.step !== key) Object.assign(board, { step: key, since: Date.now(), dry: false });
  const turnBaseFirst = sees && typeof standing === 'boolean' && standing !== stands ? `<p class="tip warn">${stands ? T('這個擺法是底座直放看的，拼好後把底座立起來。') : T('這個擺法是底座橫放看的，拼好後把底座放平。')}</p>` : '';
  const list = `<ul class="plain guide">${Object.keys(target).map(m => `<li class="${done.includes(m) ? 'done' : m === model ? 'now' : ''}"><i class="lamp"></i><span><b>${MODULES[m].name}</b><small>${done.includes(m) ? T('放對了') : m === model ? (step.do === 'lift' ? T('先拿起來') : T('現在放這個')) : T('等一下')}</small></span></li>`).join('')}</ul>`;
  const back = `<button data-do="boardquit">${step.do === 'done' ? T('看別的擺法') : T('不拼了')}</button>`;
  if (step.do === 'done') {
    const { boards = [] } = config, own = boards.find(b => boardKey(fromModules(b.modules, stands)) === boardKey(target));
    box.innerHTML = head(T('拼好了'), sees ? T('{0} 個模組都卡對位置，也都通電了。', count) : T('{0} 個模組都放好了。', count), '') + list + turnBaseFirst +
      (own ? `<p class="tip">${T('這個擺法已經存在「{0}」。', esc(own.name))}</p>` : saveBoardBox()) + `<div class="row-buttons"><button class="main" data-do="boarddone">${T('完成')}</button>${back}</div>`;
    return;
  }
  const { name } = MODULES[model], [x, y, turn] = step.at || [], say = step.do === 'lift' ? T('先把{0}拿起來', name) : step.do === 'move' ? T('把{0}{1}', name, wayText(wayBetween(step.from, step.at))) : T('放上{0}', name);
  const hint = step.do === 'lift' ? T('它擋住下一個模組的位置，先放旁邊，等一下會再告訴你放哪裡。') : T('左上角對準第 {0} 排、左邊數來第 {1} 格。紫色那一角要在{2}，壓到底。', y + 1, x + 1, cornerText(turn));
  const slow = step.do === 'put' && (board.dry || sees && Date.now() - board.since > SLOW);
  const dry = slow ? `<div class="tip warn" role="status"><b>${sees && !board.dry ? T('已經放上去了嗎？我還讀不到它') : T('可能卡得進去，但沒通電')}</b><ul class="bullets"><li>${T('紫色那一角是不是在{0}？方向不對也卡得進去，但接點碰不到。', cornerText(turn))}</li><li>${T('位置和圖上一樣嗎？差一格也卡得進去，但不會通電。')}</li><li>${T('四個角都壓到底了嗎？')}</li></ul><p>${T('沒通電的模組電腦完全讀不到，所以要請你看一下。')}</p></div>` : '';
  box.innerHTML = head(T('照著拼'), T('放好 {0} 個，共 {1} 個', done.length, count), '') + `<progress class="built" max="${count}" value="${done.length}"></progress><div class="card step-card"><h3 id="guide-say" role="status">${say}</h3><p>${hint}</p>${sees ? `<p class="soft">${T('放對了會自動亮綠燈，換下一個。')}</p>` : `<div class="row-buttons"><button class="main" data-do="boardput">${step.do === 'lift' ? T('拿起來了') : T('放好了')}</button><button data-do="boarddry">${T('放了，但沒反應')}</button></div>`}</div>${dry}${turnBaseFirst}${list}<div class="row-buttons">${back}</div>` + (sees ? '' : `<p class="soft">${T('現在讀不到模組的位置，所以由你告訴我放好了沒。')}</p>`);
}
const boardName = () => { const { boards = [] } = config; let number = boards.length + 1; while (boards.some(b => b.name === T('擺法 {0}', number))) number++; return T('擺法 {0}', number); };
const saveBoardBox = () => `<div class="block"><h3>${T('存成我的擺法')}</h3><label class="field">${T('取個名字')}<input id="board-name" maxlength="40" value="${esc(board.naming ?? boardName())}" autocomplete="off"></label><div class="row-buttons"><button data-do="boardsave">${icon('bookmark', 18)}${T('存起來')}</button></div></div>`;
function renderMine(box) {
  const { boards = [] } = config, stands = layout.standing, now = seatsNow(), current = boardKey(now), known = boards.some(b => boardKey(fromModules(b.modules, stands)) === current);
  const rows = boards.map(b => {
    const at = fromModules(b.modules, !!b.standing), here = boardKey(fromModules(b.modules, stands)) === current;
    return `<div class="card mine"><div class="mine-top">${boardThumb(at, !!b.standing)}<span><input data-board="${esc(b.id)}" maxlength="40" value="${esc(b.name)}" aria-label="${T('擺法的名字')}" autocomplete="off"><small>${here ? T('就是現在的擺法') : names(b.modules.map(m => m.model))}</small></span></div>
      <label class="field">${T('拼成這樣時，自動換到')}<select data-boardpage="${esc(b.id)}"><option value="">${T('不換')}</option>${setsOf(config).map(p => `<option value="${esc(p.id)}" ${p.id === b.profile_id ? 'selected' : ''}>${esc(pageName(p))}</option>`).join('')}</select></label>
      <div class="row-buttons">${here ? '' : `<button class="main" data-do="boardbuild:${esc(b.id)}">${T('照著拼')}</button>`}<button class="danger" data-do="boarddrop:${esc(b.id)}">${T('刪除')}</button></div></div>`;
  }).join('');
  box.innerHTML = boardHead(T('存下常用的擺法，下次照著拼就好。按鍵的設定跟著模組走，換擺法不會弄丟。')) + (rows || `<p class="tip">${T('還沒有存過擺法。')}</p>`) +
    (!layout.shown.length ? '' : known ? '' : boards.length >= MOST_BOARDS ? `<p class="tip">${T('最多存 {0} 個，請先刪掉不用的', MOST_BOARDS)}</p>` : `<div class="block"><h3>${T('現在底座上的樣子')}</h3><div class="now-board">${boardThumb(now, stands)}</div></div>${saveBoardBox()}`) +
    `<p class="soft">${native ? T('自動換按鍵組只看真的裝置，要每個模組都通電、位置都一樣才算。') : T('虛擬體驗看不到真的位置，所以不會自動換按鍵組。')}</p>`;
}
function saveBoard() {
  const { boards = [] } = config, name = $('board-name').value.trim(), { at, standing: stands } = board.target || { at: seatsNow(), standing: layout.standing };
  if (!name) return toast(T('先取個名字')); if (boards.length >= MOST_BOARDS) return toast(T('最多存 {0} 個，請先刪掉不用的', MOST_BOARDS));
  change(next => { next.boards = [...next.boards || [], { id: `board-${Date.now().toString(36)}`, name, ...stands ? { standing: true } : {}, modules: toModules(at, stands) }]; }, { raw: true });
  board.naming = null; renderPanel(); toast(T('存成「{0}」了', name));
}
document.addEventListener('change', event => {
  const { board: named, boardpage } = event.target.dataset || {}; if (!named && !boardpage) return;
  const value = event.target.value.trim(), edit = to => change(next => { const own = next.boards?.find(b => b.id === (named || boardpage)); if (own) to(own); }, { raw: true });
  if (boardpage) { edit(own => { if (value) own.profile_id = value; else delete own.profile_id; }); return toast(value ? T('拼成這樣時會自動換到「{0}」', pageName(config.profiles.find(p => p.id === value))) : T('不會自動換按鍵組了')); }
  if (value) edit(own => { own.name = value; }); renderPanel();
});
document.addEventListener('input', event => { if (event.target.id === 'board-name') board.naming = event.target.value; });
/** While something is put together, the base is looked at more often, and the hint about power comes by itself. */
setInterval(() => { if (document.hidden || !guiding()) return; if (knowsPlaces()) look(false).then(() => { if (guiding()) { lastDeck = ''; refresh(); renderPanel(); } }); }, 2000);

const needs = block => block?.app && integrations?.[block.app.toLowerCase()]?.state !== 'ready' ? T('要先連上 {0}', block.app) : '';
/* What a control can do: the usual ones, then everything by what it is for. One kind is open at a time. */
const USUAL = ['play', 'mic', 'louder', 'quieter', 'web', 'shot'];
const KINDS = [
  ['sound', 'music', T('音樂和聲音'), ['play', 'next', 'prev', 'stop', 'mute', 'mic', 'louder', 'quieter', 'volume', 'output', 'swap-output']],
  ['open', 'app-window', T('打開程式'), ['launch_app', 'web']],
  ['record', 'macro-record', T('錄製動作'), ['sequence']],
  ['type', 'keyboard', T('快捷鍵和文字'), ['keyboard', 'type_text', 'copy', 'paste', 'undo', 'shot']],
  ['info', 'ai-limits', T('顯示資訊'), []],
  ['more', 'layers', T('更多'), []]
];
const possible = () => Object.values(ACTIONS).filter(b => ui.step !== 'add' || !['sequence', 'alternate'].includes(b.id));
const tile = (b, current) => { const step = ui.step === 'add'; return `<button class="tile" data-do="choose:${b.id}" ${step ? '' : `draggable="true" data-drag="${b.id}"`} aria-pressed="${!step && blockOf(current?.action) === b}">${blockChip(b, 42)}<span>${b.name}${needs(b) ? `<small>${needs(b)}</small>` : ''}</span></button>`; };
const tilesOf = (list, current) => `<div class="tiles">${list.map(b => tile(b, current)).join('')}</div>`;
function kindTiles(id, current) {
  if (id !== 'more') return tilesOf(possible().filter(b => KINDS.find(([kind]) => kind === id)[3].includes(b.id)), current);
  const rest = possible().filter(b => !KINDS.some(([, , , ids]) => ids.includes(b.id)));
  return [...new Set(rest.map(b => b.group))].map(group => { const some = rest.filter(b => b.group === group); return some[0].app ? `<details class="group"><summary>${group}</summary>${tilesOf(some, current)}</details>` : `<h4>${group}</h4>${tilesOf(some, current)}`; }).join('');
}
/** Buttons two in a row, with what belongs to the open one below its row. `go`: what a button does. */
const kindGrid = (kinds, open, content) => { let html = ''; for (let i = 0; i < kinds.length; i += 2) { const row = kinds.slice(i, i + 2); html += row.map(([id, name, title, go]) => `<button data-do="${go || `kind:${id}`}"${go ? '' : ` aria-expanded="${open === id}"`}>${name ? icon(name, 22) : ''}<span>${title}</span></button>`).join(''); if (row.some(([id]) => id === open)) html += `<div class="kind">${content(open)}</div>`; } return `<div class="kinds">${html}</div>`; };
/** What fits the words that were typed, from everything there is. */
function filterTiles() {
  const box = $('dynamic').querySelector('#found'); if (!box) return;
  const q = ui.query.trim().toLowerCase(), has = text => text.toLowerCase().includes(q), current = find(acting());
  $('all-kinds').hidden = !!q; box.hidden = !q; if (!q) return void (box.innerHTML = '');
  const kind = b => KINDS.find(([, , , ids]) => ids.includes(b.id))?.[2] || '', list = possible().filter(b => has(`${b.name}${b.group}${b.app || ''}${kind(b)}`));
  const faces = ui.step !== 'add' && ui.sel.startsWith('M4315') && ui.way === 'press' ? KEY_FACES.filter(([face, name]) => has(name) && !comparedOf(face)) : [];
  box.innerHTML = (list.length ? tilesOf(list, current) : '') + (faces.length ? `<h3>${T('顯示資訊')}</h3><div class="row-buttons picks">${faces.map(([face, name]) => `<button data-do="face:${face}">${name}</button>`).join('')}</div>` : '') || `<p>${T('找不到這個動作。換個說法試試，例如「音樂」或「截圖」。')}</p>`;
}
function picker(current, title) {
  const kinds = KINDS.filter(([id]) => id === 'info' ? ui.step !== 'add' && ui.sel.startsWith('M4315') && ui.way === 'press' : id !== 'record' || ui.step !== 'add').map(([id, name, text]) => [id, name, text, { record: 'choose:sequence', info: 'side:face' }[id]]);
  return `<h3>${title}</h3><label class="find">${icon('search', 18)}<input id="find" data-field="find" placeholder="${T('直接打字找，例如：音樂')}" value="${esc(ui.query)}" aria-label="${T('找動作')}"></label><div id="found" role="status" hidden></div><div id="all-kinds"><h3>${T('常用')}</h3>${tilesOf(USUAL.map(id => ACTIONS[id]), current)}<h3>${T('全部分類')}</h3>${kindGrid(kinds, ui.cat, id => kindTiles(id, current))}</div>`;
}

/** What a fader is for, as the first question. */
function faderChoice(b) {
  const { action } = ui.pending || b || {}, app = action?.target?.NamedApp, now = !slides(action) ? '' : action.type === 'set_brightness' ? 'light' : app !== undefined ? 'app' : { DefaultOutput: 'out', DefaultInput: 'in' }[action.target] || '';
  return `<h3 id="fader-title">${T('這根推桿管什麼？')}</h3><div class="tiles faces" role="group" aria-labelledby="fader-title">${[['out', T('電腦的聲音')], ['in', T('麥克風')], ['app', app ? esc(app) : T('某一個程式的聲音')], ['light', T('電腦螢幕亮度')]].map(([what, text]) => `<button class="tile" data-do="fader:${what}" aria-pressed="${now === what}">${text}</button>`).join('')}</div><p class="soft">${T('推到哪裡就是多少：推到一半是 50%，推到頂是 100%。五根可以各管一個程式。{0}', b && !slides(b.action) ? T('現在這個動作和位置無關，推一次只做一次。') : '')}</p>`;
}
/** Told next to a knob that turns the pages of the dial, while there are none. */
const dialTurner = (b, id) => [b, ...['increase', 'decrease'].map(way => find(`${id}:${way}`))].some(one => one?.action.type === 'dial_page') && dialPages(page()).length < 2 ? `<div class="tip"><p>${T('螢幕旋鈕現在只有一個平常畫面，轉了不會換。先到螢幕旋鈕多加幾個。')}</p><div class="row-buttons"><button data-do="select:M131E:0">${T('去加畫面')}</button></div></div>` : '';
/** Whose limits a face shows, where there are several accounts. `go`: what a choice does. */
function accountChoice(go, face, account) {
  const service = accountOf(face); if (!service) return ''; if (!ai) { quietly(loadAi().then(renderPanel)); return ''; }
  const mine = ai.accounts.filter(a => a.service === service); if (service === 'antigravity') return '';
  if (mine.length < 2) return `<p class="soft">${T('有好幾個帳號？在「AI 額度」加入，就能選這裡要看哪一個。')}</p><div class="row-buttons"><button data-do="view:ai">${T('加入另一個帳號')}</button></div>`;
  const usual = mine.find(a => a.id === ai.shown[service]);
  return `<h3 id="${go}-title">${T('看哪個帳號？')}</h3><div class="whose" role="group" aria-labelledby="${go}-title">${[['', T('跟著「AI 額度」'), usual], ...mine.map(a => [a.id, accountName(a), a])].map(([id, name, a]) => `<button data-do="${go}:${id}" aria-pressed="${String(account ?? '') === String(id)}"><i class="hue" data-hue="${mine.indexOf(a) % HUES.length}"></i><span><b>${esc(name)}</b>${id === '' ? `<small>${T('現在是{0}', esc(accountName(usual)))}</small>` : ''}</span></button>`).join('')}</div>`;
}
const accountName = a => a?.name || T('電腦上原本的帳號');
/** What the dial shows while nobody moves it: one thing, or several that take turns. */
function dialChoice(face) {
  const pages = dialPages(page()), at = Math.min(ui.dialAt || 0, Math.max(0, pages.length - 1)), one = pages[at], now = one?.face || (face?.picture || cut?.id === 'M131E:0' ? 'own' : 'icon'), degrees = /temperature/.test(now), graphics = /^gpu|temperatures/.test(now), several = pages.length > 1;
  const speed = page().marquee_speed || 'normal', every = page().dial_seconds || 0, times = [3, 5, 10, 15, 30, 60];
  const marqueeBox = now === 'now_playing'
    ? `<h3 id="marquee-title">${T('長歌名跑馬燈速度')}</h3><div class="seg" role="group" aria-labelledby="marquee-title">${[['slow', T('慢速')], ['normal', T('適中')], ['fast', T('快速')], ['off', T('不捲動')]].map(([val, text]) => `<button data-do="marquee:${val}" aria-pressed="${speed === val}">${text}</button>`).join('')}</div><p class="soft">${T('左邊的圖和旋鈕上的畫面同步。沒有在播歌時，會顯示動作的圖示。')}</p>`
    : '';
  const list = several ? `<ol class="dials">${pages.map((p, i) => `<li><button data-do="dialpick:${i}" aria-pressed="${i === at}"><b>${i + 1}</b><span>${faceName(p.face)}${p.account === undefined || !ai ? '' : `<small>${esc(accountName(ai.accounts.find(a => a.service === accountOf(p.face) && a.id === p.account)))}</small>`}</span></button></li>`).join('')}</ol>` : '';
  const turns = `<div class="row-buttons">${pages.length < MAX_DIAL_PAGES ? `<button data-do="dialadd">${icon('plus', 16)}${T('加一個畫面')}</button>` : ''}${several ? `<button data-do="dialmove:-1" ${at ? '' : 'disabled'}>${T('往前移')}</button><button data-do="dialmove:1" ${at < pages.length - 1 ? '' : 'disabled'}>${T('往後移')}</button><button class="danger" data-do="dialdrop">${T('拿掉這個')}</button>` : ''}</div>
    ${several ? `<label class="field">${T('自動輪播')}<select id="dial-every"><option value="0">${T('不自動換')}</option>${[...times, ...every && !times.includes(every) ? [every] : []].map(n => `<option value="${n}" ${n === every ? 'selected' : ''}>${T('每 {0} 秒換下一個', n)}</option>`).join('')}</select></label><p class="soft">${T('也可以用三旋鈕或滾輪換：點那一顆，選「換螢幕旋鈕的畫面」。順時針是下一個，逆時針是上一個。')}</p>` : `<p class="soft">${T('多加幾個畫面，就能輪流顯示，或用三旋鈕切換。')}</p>`}`;
  const notes = [degrees ? T('溫度大約兩秒更新一次，80 度以上變橘色，90 度以上變紅色。') : '', graphics ? T('顯示卡目前只讀得到 NVIDIA 的。') : '', degrees || graphics ? T('讀不到的會顯示「--」。') : ''].join('');
  return `<h3 id="dial-title">${T('平常顯示什麼？')}</h3>${list}${several ? `<h3>${T('第 {0} 個畫面顯示什麼？', at + 1)}</h3>` : `<div class="tiles faces" role="group" aria-labelledby="dial-title">${[['icon', T('動作的圖示')], ['own', T('自己的圖片')]].map(([kind, text]) => `<button class="tile" data-do="dial:${kind}" aria-pressed="${now === kind}">${text}</button>`).join('')}</div>`}${faceTiles('dial', now, DIAL_FACES)}${one ? accountChoice('dialaccount', one.face, one.account) : ''}${marqueeBox}${notes ? `<p class="soft">${notes}</p>` : ''}${pages.some(p => p.face === 'weather') ? weatherBox() : ''}${fold('turns', T('輪流顯示好幾個'), T('加畫面、自動輪播'), () => turns)}${config.profiles.length > 1 ? `<div class="row-buttons"><button data-do="dialall">${T('每一組按鍵都這樣顯示')}</button></div>` : ''}`;
}
/** Changes the list of what the dial shows. `at`: the one that is looked at afterwards; the dial shows it too. */
function changeDial(edit, at = ui.dialAt || 0) {
  change(next => { const p = pageOf(next), pages = dialPages(p); edit(pages); setDialPages(p, pages); }); ui.dialAt = Math.max(0, Math.min(at, dialPages(page()).length - 1)); renderPanel(); quietly(showDial(ui.dialAt));
}
async function showDial(at) { if (trying() || dialPages(page()).length < 2) return pollActivity(); await settled(); await api('dial-page', 'POST', { page: at }); await pollActivity(); }
document.addEventListener('change', ({ target }) => { if (target.id === 'dial-every') change(next => { const p = pageOf(next); if (Number(target.value)) p.dial_seconds = Number(target.value); else delete p.dial_seconds; }); });
/** Everything that can be shown, as it would look. `go`: what a tile does. */
function faceTiles(go, now, faces) {
  if (!ai) quietly(loadAi().then(() => ui.view === 'control' && renderPanel()));
  const plain = { temperatures: 'temperature', now_playing: 'music' }, look = face => { const picture = values.get(valueName(face)); return `<svg width="64" height="64" viewBox="0 0 72 72" aria-hidden="true"><rect width="72" height="72" fill="#111015"/>${plain[face] ? `<g transform="translate(18 18) scale(1.5)" fill="none" stroke="#b4b0bd" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICONS[plain[face]]}</g>` : picture ? `<foreignObject width="72" height="72" data-picture="${esc(picture)}"></foreignObject>` : ''}</svg>`; };
  const groups = FACE_GROUPS.map(([title, group], i) => [`face${i}`, '', title, group.filter(face => faces.some(([kind]) => kind === face) && (!comparedOf(face) || face === now || ai?.accounts.filter(a => a.service === comparedOf(face)).length > 1))]).filter(([, , , some]) => some.length);
  const open = groups.some(([id]) => id === ui.cat) ? ui.cat : ui.cat === '' ? '' : groups.find(([, , , some]) => some.includes(now))?.[0];
  return kindGrid(groups.map(([id, , title]) => [id, '', title]), open, id => `<div class="looks" role="group">${groups.find(([one]) => one === id)[3].map(face => `<button data-do="${go}:${face}" aria-pressed="${face === now}">${look(face)}<span>${faceName(face).replace(T('額度：'), ' ').replace(T(' Code 在做什麼'), T(' 狀態')).replace(T(' 在做什麼'), T(' 狀態'))}</span></button>`).join('')}</div>`);
}
const valueOf = id => { const { model, index } = parseCid(id); return model === 'M4315' && page().key_faces?.find(f => f.slot === index)?.face || ''; };
const accountAt = id => { const { model, index } = parseCid(id); return model === 'M4315' ? page().key_faces?.find(f => f.slot === index)?.account : undefined; };
/** What a key with a screen shows: the picture of its action, or a value of this computer. */
function keyChoice(id) {
  const now = valueOf(id), b = find(id);
  return `<div class="block"><h3>${T('平常顯示什麼？')}</h3><button class="now" data-do="face:" aria-pressed="${!now}">${b ? chip(b, 42, null, pictureOf(id)) : `<span class="blank">${icon('image', 20)}</span>`}<span>${T('<b>動作的圖示或自己的圖片</b>')}<small>${now ? T('不顯示數值，換回圖示') : b ? T('現在用的是這個，圖片在下面改') : T('先選按下去要做什麼，就會有圖示')}</small></span></button>${accountChoice('faceaccount', now, accountAt(id))}${faceTiles('face', now, KEY_FACES)}<p class="soft">${T('數值會一直顯示在這顆鍵上，按下去還是做原本設定的事。讀不到的會顯示「--」；AI 額度大約五分鐘更新一次。')}</p>${now === 'weather' ? weatherBox() : ''}</div>`;
}
/* ---------- AI accounts ---------- */
/** What the engine knows of the accounts; `aiAdding`: the service for which an account is being added. `aiDropping`: the account that may be removed. */
let ai, aiAdding = null, aiDropping = null, aiNaming = null;
const AI = [['claude', 'Claude', 'Claude Code', 'https://code.claude.com/docs/en/setup'], ['codex', 'Codex', 'Codex CLI', 'https://github.com/openai/codex'], ['antigravity', T('反重力'), 'Antigravity CLI', 'https://antigravity.google/docs/cli']];
async function loadAi() { showAi(await api('ai')); }
function showAi(next) { const changed = JSON.stringify(next) !== JSON.stringify(ai); ai = next; if (changed && ui.view === 'ai' && !trying() && !document.activeElement?.closest('#ai-new,#ai-rename')) renderPanel(); }
/** Changes something and shows what became of it. */
async function askAi(path, method, body) { try { showAi(await api(path, method, body)); return true; } catch (error) { toast(error.detail || error.message); return false; } }
setInterval(() => { if (ui.view === 'ai' && connected && !document.hidden && !trying()) quietly(loadAi()); }, 3000);
function renderAi(box) {
  if (!ai) { box.innerHTML = head(T('AI 額度'), T('正在讀…')); return; }
  const wait = n => n ? T('每 {0} 分鐘', n) : T('只在我按「現在更新」時'), busy = ai.accounts.some(a => a.signing_in);
  const limit = (word, one) => `<div><span>${word}</span><b>${one ? `${one.left}%` : '--'}</b><progress max="100" value="${one?.left ?? 0}" aria-label="${word}"></progress><small>${one?.resets ? T('{0} 後重置', one.resets) : ''}</small></div>`;
  const account = (service, program, a) => {
    const usual = a.id === 0, on = ai.shown[service] === a.id, many = ai.accounts.filter(b => b.service === service).length > 1, go = `${service}:${a.id}`;
    const wrong = { missing: T('這台電腦還沒安裝 {0}。', program), signed_out: T('還沒登入。'), too_old: T('這個版本的 {0} 不能查額度，請先更新它。', program), failed: T('剛才查不到，等一下會再試。'), unknown: T('還沒查過。') }[a.state] || '';
    return `<div class="account"><h4>${many ? `<i class="hue" data-hue="${ai.accounts.filter(b => b.service === service).indexOf(a) % HUES.length}"></i>` : ''}${esc(accountName(a))}${on && many ? `<em>${T('顯示這個')}</em>` : ''}</h4>
      ${a.usage ? `<div class="limits">${limit(T('5 小時剩餘'), a.usage.session)}${limit(T('本週剩餘'), a.usage.week)}</div>` : ''}
      <p class="soft">${a.signing_in ? T('請在打開的視窗和瀏覽器完成登入，完成後會自動更新。') : wrong}${a.at ? T('{0} 更新', a.at) : ''}</p>
      ${aiNaming === go ? `<form id="ai-rename" data-account="${go}"><label class="field">${T('這個帳號叫什麼？')}<input id="ai-name" maxlength="40" autocomplete="off" value="${esc(a.name)}" placeholder="${T('例如：公司')}"></label><p class="soft">${T('按鍵上會顯示這個名字，四個字以內最清楚。')}</p><div class="row-buttons"><button class="main">${T('存起來')}</button><button type="button" data-do="aicancel">${T('取消')}</button></div></form>` : aiDropping === go ? `<div class="tip" role="alert"><p>${a.own ? T('移除「{0}」？會從這裡登出，要用時再登入一次。', esc(a.name)) : T('移除「{0}」？只是不再顯示，那個資料夾和登入都不會動。', esc(a.name))}</p><div class="row-buttons"><button class="danger" data-do="aidropnow:${go}">${T('移除')}</button><button data-do="aikeep">${T('留著')}</button></div></div>` : `<div class="row-buttons">${many && !on ? `<button data-do="aishow:${go}">${T('改成顯示這個')}</button>` : ''}${a.state === 'signed_out' && !a.signing_in ? `<button data-do="aisignin:${go}" ${busy ? 'disabled' : ''}>${T('登入')}</button>` : ''}${service === 'antigravity' ? '' : `<button data-do="ainame:${go}">${T('改名字')}</button>`}${usual ? '' : `<button class="danger" data-do="aidrop:${go}">${T('移除')}</button>`}</div>`}</div>`;
  };
  const adding = service => `<form id="ai-new" data-service="${service}"><label class="field">${T('這個帳號叫什麼？')}<input id="ai-name" maxlength="40" autocomplete="off" placeholder="${T('例如：公司')}"></label><details><summary>${T('已經有登入好的資料夾')}</summary><label class="field">${T('資料夾的完整位置')}<input id="ai-folder" autocomplete="off" spellcheck="false"></label><p class="soft">${T('給同時用好幾個帳號的人。填了就直接用那個資料夾，不必再登入；移除時也不會動到它。')}</p></details><div class="row-buttons"><button class="main">${T('加入')}</button><button type="button" data-do="aicancel">${T('取消')}</button></div></form>`;
  box.innerHTML = head(T('AI 額度'), T('直接問每一家的官方程式，還剩多少額度。')) + `<div class="card"><h3>${T('多久更新一次？')}</h3><label class="field">${T('更新頻率')}<select id="ai-minutes">${ai.paces.map(n => `<option value="${n}" ${n === ai.minutes ? 'selected' : ''}>${wait(n)}</option>`).join('')}</select></label><p class="soft">${T('只有按鍵、旋鈕或這一頁正在顯示時才會查。反重力最快 2 分鐘一次；查不到時會越隔越久再試。')}</p><div class="row-buttons"><button data-do="airefresh">${icon('refresh-cw', 17)}${T('現在更新')}</button></div></div>` +
    AI.map(([service, name, program, site]) => { const mine = ai.accounts.filter(a => a.service === service), on = ai.on[service]; return `<div class="card"><h3>${name}</h3><label class="check"><input type="checkbox" role="switch" data-ai="${service}" ${on ? 'checked' : ''}>${T('查這一家的額度')}</label>
      ${on ? mine.map(a => account(service, program, a)).join('') : ''}${on && mine.some(a => a.state === 'missing') ? `<p class="tip"><a href="${site}" target="_blank" rel="noopener noreferrer">${T('看怎麼安裝 {0}', program)}</a></p>` : ''}
      ${!on ? '' : service === 'antigravity' ? `<p class="soft">${T('反重力目前只能用一個帳號。')}</p>` : aiAdding === service ? adding(service) : `<div class="row-buttons"><button data-do="aiadd:${service}">${icon('plus', 16)}${T('加入另一個帳號')}</button></div>`}</div>`; }).join('') +
    `<p class="tip">${T('登入都在官方程式裡完成，Starlatch 看不到也不會保存你的密碼和登入憑證。')}</p>`;
}
document.addEventListener('change', event => {
  const { target } = event, { ai: service } = target.dataset;
  if (service) askAi('ai', 'PUT', { on: { [service]: target.checked } }).then(done => { if (!done) target.checked = !target.checked; });
  if (target.id === 'ai-minutes') askAi('ai', 'PUT', { minutes: Number(target.value) });
});
document.addEventListener('submit', async event => {
  if (event.target.id === 'ai-rename') {
    event.preventDefault(); const [service, id] = event.target.dataset.account.split(':');
    if (await askAi('ai/accounts/name', 'POST', { service, id: Number(id), name: $('ai-name').value.trim() })) { aiNaming = null; renderPanel(); refreshValues(); }
    return;
  }
  if (event.target.id !== 'ai-new') return;
  event.preventDefault(); const { service } = event.target.dataset, folder = $('ai-folder').value.trim();
  if (!await askAi('ai/accounts', 'POST', { service, name: $('ai-name').value.trim(), ...folder ? { folder } : {} })) return;
  const id = ai.added; aiAdding = null; if (!folder) await askAi('ai/accounts/sign-in', 'POST', { service, id }); renderPanel();
});

/** Which place the weather is for. Nothing is asked from the internet before there is one. */
function weatherBox() {
  if (weather === undefined) { quietly(loadWeather()); return `<div class="card"><h3>${T('哪裡的天氣？')}</h3><p>${T('正在讀…')}</p></div>`; }
  const own = weather && !PLACES.some(p => p.name === weather.name), search = elsewhere || own;
  return `<div class="card"><h3>${T('哪裡的天氣？')}</h3><label class="field">${T('地點')}<select id="weather-place"><option value="">${T('不查天氣')}</option>${PLACES.map(({ name }) => `<option ${!search && weather?.name === name ? 'selected' : ''}>${name}</option>`).join('')}<option value="other" ${search ? 'selected' : ''}>${T('其他地方…')}</option></select></label>${search ? `${own ? `<p>${T('現在是：<b>{0}</b>', esc(weather.name))}</p>` : ''}<div class="find-place"><label class="field">${T('城市名稱')}<input id="weather-name" data-field="weather-name" maxlength="60" placeholder="${T('例如：東京、Osaka')}"></label><button data-do="weatherfind">${T('查詢')}</button></div>${found ? found.length ? `<div class="tiles faces">${found.map((p, i) => `<button class="tile" data-do="weatherpick:${i}">${esc(p.name)}<small>${esc(p.area)}</small></button>`).join('')}</div>` : `<p>${T('找不到，換英文名稱再試一次。')}</p>` : ''}` : ''}<p class="soft">${T('選了地點才會連網：有畫面在顯示天氣時，大約每 20 分鐘問一次，只送出那個地點的大約座標。資料來源：Open-Meteo.com（CC BY 4.0）。')}</p></div>`;
}
async function loadWeather() { weather = (await api('weather')).place; renderPanel(); }
async function setWeather(place) {
  try { weather = (await api('weather', 'PUT', { place })).place; elsewhere = false; found = null; toast(place ? T('天氣改成「{0}」了，幾秒後就會顯示', place.name) : T('不查天氣了')); } catch (error) { toast(error.detail || error.message); }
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
  const own = pictureTurn(model), now = own ?? activity.panels.find(p => p.model === model)?.turns ?? 0, choices = [['auto', T('自動')], [0, T('不轉')], [1, T('90 度')], [2, T('180 度')], [3, T('270 度')]];
  return `<div class="card"><h3>${T('{0}的圖歪了？', model === 'M4315' ? T('15 鍵螢幕') : T('螢幕旋鈕'))}</h3><p class="soft">${T('平常會照模組裝的方向自動轉正。實際看到的圖還是歪的，才需要按這裡；只改裝置上的圖，左邊的預覽一直是正的。')}</p><div class="row-buttons"><button class="main" data-do="picturn:${model}:${(now + 1) % 4}">${icon('rotate-cw', 16)}${T('圖片轉 90 度')}</button>${own === null ? '' : `<button data-do="picturn:${model}:auto">${T('回到自動')}</button>`}</div><details><summary>${T('直接選角度')}</summary><div class="seg" role="group" aria-label="${T('圖片轉幾度')}">${choices.map(([n, text]) => `<button data-do="picturn:${model}:${n}" aria-pressed="${(own ?? 'auto') === n}">${text}</button>`).join('')}</div></details><p>${T('現在：{0}，轉了 {1} 度', own === null ? T('自動') : T('自己設定'), now * 90)}</p></div>`;
}
/** A useful start: the time in the middle, the processor on the left, the graphics card on the right. */
const restFaces = () => [[0, 'cpu_temperature'], [2, 'clock'], [4, 'gpu_temperature'], [5, 'cpu_load'], [7, 'memory'], [9, 'gpu_load'], [10, 'download'], [12, 'volume'], [14, 'upload']].map(([slot, face]) => ({ slot, face }));
const refreshValues = () => loadValues().then(paintDeck).catch(() => {});
/** What all keys show while nobody uses them. */
function renderRest(box) {
  const { resting: rest } = page(), times = [[10, T('10 秒')], [30, T('30 秒')], [60, T('1 分鐘')], [300, T('5 分鐘')], [1800, T('30 分鐘')]], now = rest?.seconds ?? 30;
  const pick = i => { const own = rest.faces.find(f => f.slot === i)?.face || ''; return `<label class="field">${T('第 {0} 顆', i + 1)}<select data-rest="${i}"><option value="">${T('不顯示')}</option>${KEY_FACES.map(([face, text]) => `<option value="${face}" ${face === own ? 'selected' : ''}>${text}</option>`).join('')}</select></label>`; };
  box.innerHTML = head(T('待機畫面'), T('「{0}」這組按鍵停手一會兒，15 個螢幕就改成顯示你選的數值。', esc(pageName(page())))) + `<label class="check"><input id="rest-on" type="checkbox" ${rest ? 'checked' : ''}>${T('使用待機畫面')}</label>` + (rest ? `
    <label class="field">${T('多久沒按就出現？')}<select id="rest-after">${[...times, ...times.some(([n]) => n === now) ? [] : [[now, T('{0} 秒', now)]]].map(([n, words]) => `<option value="${n}" ${n === now ? 'selected' : ''}>${words}</option>`).join('')}</select></label>
    <h3>${T('每一顆顯示什麼？')}</h3><p class="soft">${T('左邊的圖就是待機時的樣子。')}</p><div class="rest-keys">${[...Array(15).keys()].map(pick).join('')}</div>${rest.faces.some(f => f.face === 'weather') ? weatherBox() : ''}
    <div class="row-buttons"><button data-do="restfill">${T('幫我排好')}</button>${config.profiles.length > 1 ? `<button data-do="restall">${T('每一組按鍵都這樣')}</button>` : ''}</div>` : '') +
    `<ul class="bullets soft"><li>${T('第一下按鍵只會叫回平常的畫面，再按一次才執行動作。旋鈕和滾輪不受影響。')}</li><li>${T('拼圖牆正在播時，先播拼圖牆。')}</li><li>${T('顯示卡目前只讀得到 NVIDIA 的；讀不到的會顯示「--」。')}</li></ul>`;
  const edit = fn => { change(next => fn(pageOf(next))); renderPanel(); refreshValues(); };
  $('rest-on').onchange = event => edit(p => { if (event.target.checked) p.resting = { seconds: 30, faces: restFaces() }; else delete p.resting; });
  if ($('rest-after')) $('rest-after').onchange = event => edit(p => { p.resting.seconds = Number(event.target.value); });
  for (const select of box.querySelectorAll('[data-rest]')) select.onchange = () => edit(p => { p.resting.faces = withFace(p.resting.faces, Number(select.dataset.rest), select.value); });
}
const movedChip = way => movedLevel(page().bindings, way) ? `<svg class="chip" width="44" height="44" viewBox="0 0 240 240" aria-hidden="true">${dialFace(movedLevel(page().bindings, way) === 'volume' ? levelReading(T('音量'), activity.volume?.percent ?? 45) : levelReading(T('亮度'), bright?.computer?.[0] ?? 50))}</svg>` : chip(faceFor(`M131E:0:${way}`), 44, null, pictureOf(`M131E:0:${way}`));

/** The uses of a knob: pressing it brings the next one. */
function useChoice(id) {
  const { model, index } = parseCid(id), p = rawPage(), count = modesOf(p.bindings, model, index), now = usesOn(p)(model, index), nameOf = mode => faceOf(inModes(p.bindings, () => mode).filter(b => WAYS.M032LE.includes(b.gesture)), model, index)?.label || T('還沒設定');
  if (count === 1 && !faceOf(p.bindings, model, index)) return '';
  return `<h3 id="uses-title">${T('這顆旋鈕的用途')}</h3>${count > 1 ? `<div class="ways" id="uses" role="group" aria-labelledby="uses-title">${[...Array(count).keys()].map(mode => `<button data-do="use:${mode}" aria-pressed="${mode === now}">${T('<b>第 {0} 種</b>', mode + 1)}<small>${esc(nameOf(mode))}</small></button>`).join('')}</div><p class="soft">${T('按一下旋鈕就換下一種{0}。左轉、右轉每種用途分開設定，其他動作共用。', model === 'M131E' ? T('，旋鈕的螢幕會顯示現在是哪一種') : '')}</p>` : `<p class="soft">${T('可以讓同一顆旋鈕有好幾種用途，按一下就換下一種，例如音量、亮度輪流用。')}</p>`}<div class="row-buttons">${count < MAX_MODES ? `<button data-do="useadd">${icon('plus', 16)}${T('加一種用途')}</button>` : ''}${count > 1 ? `<button class="danger" data-do="usedrop">${T('刪除第 {0} 種', now + 1)}</button>` : ''}</div>`;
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
const USES = [() => volumeWays('M003K').slice(0, 2), brightnessWays, () => ['next', 'prev'].map((name, i) => ({ gesture: WAYS.M032LE[i], label: i ? T('上一首') : T('切歌'), action: ACTIONS[name].make() }))];

/** A part of the panel that is closed until it is needed. */
const fold = (name, title, hint, content) => `<section class="fold"><button data-do="fold:${name}" aria-expanded="${ui.fold === name}"><b>${title}</b><small>${hint}</small>${icon('chevron-right', 18)}</button>${ui.fold === name ? `<div>${content()}</div>` : ''}</section>`;
/** What turning a whole knob or roller is for. */
const wholeOf = id => ({ louder: 'volume', brighter: 'light', 'dial-next': 'dial' })[blockOf(find(`${id}:increase`)?.action)?.id];
function wholeChoice(id) {
  const { model } = parseCid(id), now = wholeOf(id), kinds = [['volume', 'volume-set', T('音量')], ['light', 'brightness-set', T('電腦螢幕亮度')], ...model === 'M131E' ? [] : [['dial', 'dial-views', T('換螢幕旋鈕的畫面')]]];
  return `<h3 id="whole-title">${model === 'M032LE' ? T('滾它要做什麼？') : T('轉它要做什麼？')}</h3><div class="kinds" role="group" aria-labelledby="whole-title">${kinds.map(([what, name, title]) => `<button data-do="whole:${what}" aria-pressed="${now === what}">${icon(name, 22)}<span>${title}</span></button>`).join('')}<button data-do="fold:more" aria-pressed="${!now && !!find(`${id}:increase`)}">${icon('list-ordered', 22)}<span>${T('自己一個一個選')}</span></button></div>`;
}
const wayChoice = (id, ways, model) => `<h3 id="ways-title">${T('哪個動作？')}</h3><div class="ways" role="group" aria-labelledby="ways-title">${ways.map(w => { const next = w === 'press' && several(id), own = !next && find(`${id}:${w}`); return `<button data-do="way:${w}" aria-pressed="${ui.way === w}">${model === 'M131E' && own ? movedChip(w) : ''}<b>${wayName(model, w)}</b><small>${own ? esc(blockOf(own.action).name) : next ? T('換下一種用途') : T('還沒設定')}</small></button>`; }).join('')}</div>${model === 'M4315' ? `<p class="soft">${T('只設「按一下」時按下立刻執行、零延遲；加設「長按」或「連按兩下」才會自動區分。')}</p>` : ''}`;
function renderControl(box) {
  const id = ui.sel, { model } = parseCid(id), face = find(id), b = find(acting()), sequence = b && Array.isArray(b.action.steps), block = blockOf(b?.action), key = model === 'M4315';
  const ways = WAYS[model], way = ways && wayName(model, ui.way), value = key && valueOf(id), showing = key && ui.side === 'face', choosing = !!ui.pending || ui.picking || ui.step === 'add';
  const shown = value ? values.get(valueName(value, accountAt(id))) : '', content = contentOf(page(), id);
  const tools = () => `<div class="row-buttons">${b ? `<button data-do="once">${icon('hand', 16)}${T('在畫面上試一次{0}', way ? T('「{0}」', way) : '')}</button>` : ''}${isEmpty(content) ? '' : `<button data-do="copykey">${icon('copy', 16)}${T('複製這顆')}</button>`}${clip?.model === model ? `<button data-do="pastekey">${icon('clipboard-paste', 16)}${T('貼上{0}', clip.bindings[0] ? T('「{0}」', esc(clip.bindings[0].label)) : '')}</button>` : ''}</div>`;
  const more = () => (HAS_MODES.includes(model) ? useChoice(id) : '') + (ways ? wayChoice(id, ways, model) : '') + (key ? `<button class="line wide" data-do="side:face">${icon('image', 18)}${T('換圖片、名字或顯示數值')}</button>` : '<div id="editor"></div>') + tools();
  const parts = showing ? keyChoice(id) + '<div id="editor"></div>' : choosing ? '<div id="editor"></div>'
    : (key ? `${value ? `<button class="now shows" data-do="side:face">${shown ? `<svg class="chip" width="42" height="42" viewBox="0 0 72 72" aria-hidden="true"><foreignObject width="72" height="72" data-picture="${esc(shown)}"></foreignObject></svg>` : `<span class="blank">${icon('image', 20)}</span>`}<span><b>${faceName(value)}</b><small>${T('平常顯示這個')}</small></span>${T('<em>換一個</em>')}</button>` : ''}<div id="editor"></div>`
      : model === 'M005S' ? faderChoice(b) : (model === 'M131E' ? dialChoice(face) : '') + wholeChoice(id) + (model === 'M131E' ? '' : dialTurner(b, id)))
    + (HAS_LIGHTS.includes(model) ? fold('light', T('燈光'), T('顏色和變化'), () => '<div id="lights"></div>') : '')
    + fold('more', T('更多設定'), key ? T('長按、連按兩下、換圖片') : ways ? T('每個動作分開設定、名字') : T('名字、換別的動作'), more);
  box.innerHTML = `<header><button class="back" data-do="${showing ? 'side:do' : backTo()}">${icon('arrow-left', 18)}${T('返回')}</button><div class="idrow">${face ? chip(face, 52, null, pictureOf(id)) : `<span class="blank">${icon('plus', 24)}</span>`}<div><h2 tabindex="-1">${controlName(id)}</h2><p id="does">${way && way !== wayName(model, ways[0]) ? way + T('：') : ''}${ways && !key && ui.way === ways[0] && wholeOf(id) ? { volume: T('調音量'), light: T('調電腦螢幕亮度'), dial: T('換螢幕旋鈕的畫面') }[wholeOf(id)] : b ? esc(describe(b.action, config, model)) : T('還沒設定')}</p></div></div></header>
  ${awaiting(b) ? `<div class="tip warn">${T('這是匯入的設定，還沒允許執行。請先看清楚它會做什麼。')}<div class="row-buttons"><button class="main" data-do="allow">${T('我已檢查內容，允許執行')}</button></div></div>` : ''}
  ${devicesKnown && !connectedModels().has(model) ? `<p class="tip">${T('這個模組還沒接上，現在只是預覽。設定會照樣存起來，接上就能用。')}</p>` : ''}${parts}${untried(model)}`;
  if ($('lights')) renderLight($('lights'), id);
  const editor = $('editor'); if (!editor) return;
  const nameBox = face ? `<div class="block"><label class="field">${ways && !key ? T('整顆顯示的名字') : T('顯示的名字')}<input id="label" data-field="label" maxlength="40" value="${esc(face.label)}" autocomplete="off"></label>${HAS_SCREEN.includes(model) ? `<label class="check"><input id="show-name" type="checkbox"${face.hide_name ? '' : ' checked'}>${model === 'M131E' ? T('在圖上顯示名字') : T('在按鍵的圖上顯示名字')}</label>` : ''}<p class="soft">${HAS_SCREEN.includes(model) ? T('預設圖示和自己的圖片都適用，會自動更新到{0}。名字太長時只會顯示前面幾個字。', MODULES[model].name) : T('名字會存起來，只顯示在這個畫面。')}</p></div>` : '';
  if (showing) { if (face && !valueOf(id)) { editor.innerHTML = nameBox; renderPicture(editor, face, id, null); } return; }
  if (ui.way === 'press' && several(id)) { editor.innerHTML = `<p class="tip">${T('這顆旋鈕有好幾種用途，所以按一下就是換下一種。想讓按下做別的事，可以改用「長按」或「連按兩下」，或把用途刪到剩一種。')}</p>`; $('panel').querySelector('[data-do="once"]')?.remove(); return; }
  if (ui.pending) {
    const { block: chosen, adding } = ui.pending;
    editor.innerHTML = `<div class="block"><button class="back" data-do="unpend">${icon('arrow-left', 18)}${T('換別的動作')}</button><div class="now">${blockChip(chosen, 42)}<span><b>${chosen.name}</b><small>${T('還差一步，按「用這個」才會{0}', adding ? ui.swap === null ? T('加進去') : T('換掉這一步') : b ? T('換掉原本的設定') : T('存起來'))}</small></span></div><div id="fields"></div><p class="err" id="field-error" role="alert"></p><button class="main wide" data-do="accept">${T('用這個')}</button></div>`;
    actionFields(() => ui.pending.action, (next, redraw) => { ui.pending.action = next; $('field-error').textContent = ''; if (redraw) renderPanel(); }, $('fields')); return;
  }
  if (!b || ui.picking || ui.step === 'add') {
    editor.innerHTML = (b ? `<button class="line wide" data-do="unpick">${icon('arrow-left', 18)}${T('不換了')}</button>` : '') + picker(b, ui.step === 'add' ? ui.swap === null ? T('接著要做什麼？') : T('第 {0} 步要換成什麼？', ui.swap + 1) : key && ui.way === 'press' ? T('按下去要做什麼？') : way ? T('{0}的時候，要做什麼？', way) : T('動它的時候，要做什麼？'));
    filterTiles(); return;
  }
  editor.innerHTML = `<div class="block"><h3>${key && ui.way === 'press' ? T('按下去要做的事') : way ? T('{0}要做的事', way) : T('要做的事')}</h3><button class="now" data-do="repick">${blockChip(block, 42)}<span><b>${esc(block.name)}</b>${needs(block) ? `<small>${needs(block)}</small>` : ''}</span>${T('<em>換一個</em>')}</button>${needs(block) ? `<p class="tip">${T('還沒連上 {0}，按了不會有作用。', block.app)}<button data-do="links">${T('去連線')}</button></p>` : ''}<div id="fields"></div><p class="err" id="field-error" role="alert"></p></div>${key ? '' : nameBox}`;
  if (!sequence) actionFields(() => find(acting()).action, (next, redraw) => {
    const wrong = problem(next, config); $('field-error').textContent = wrong; if (wrong) return;
    editAction(acting(), next); if (redraw) renderPanel(); else touchHeader();
  }, $('fields'));
  else renderSteps($('fields'));
  if (HAS_SCREEN.includes(model) && model !== 'M4315') renderPicture(editor, ui.moment && way ? faceFor(acting()) : face, pictured(), way);
  editor.append(make('div', { className: 'row-buttons' }, Object.assign(make('button', { className: 'danger', textContent: way ? T('清空「{0}」', way) : T('清空這顆') }), { onclick: () => { change(next => editControl(pageOf(next).bindings, acting(), next, all => all.splice(all.indexOf(bindingOf(all, acting(), next)), 1))); ui.picking = false; renderPanel(); toast(T('清空了，按「復原」可以拿回來')); } })));
}
/** After typing: the header follows without rebuilding what the user is typing in. */
function touchHeader() {
  const b = find(acting()), face = find(ui.sel); if (!b || !$('does')) return;
  $('does').textContent = `${ui.way ? wayName(b.model, ui.way) + T('：') : ''}${describe(b.action, config, b.model)}`;
  const old = $('dynamic').querySelector('.idrow .chip'); if (old) { old.outerHTML = chip(face, 52, null, pictureOf(ui.sel)); fillPictures($('dynamic')); }
  if ($('label') && document.activeElement !== $('label')) $('label').value = b.label;
  showCut();
}
/** The big picture while it is being cut, with the name as the key will show it. */
function showCut() { if ($('cut') && cut) nameOver(drawCut($('cut'), cut), nameOn(faceFor(cut.id) || { label: '' }), parseCid(cut.id).model === 'M131E', faceFor(cut.id)?.style); }

/* ---------- what an action needs to know ---------- */
// The scenes and sounds that OBS has, once it is connected.
let obs = { state: '', names: null };
/** The engine tells what it knows and asks OBS again, so the second answer is the fresh one. */
async function lookAtObs(mine) {
  if (trying() || lookAtObs.busy) return; lookAtObs.busy = true;
  try {
    for (const pause of [0, 600]) {
      await new Promise(go => setTimeout(go, pause)); const next = await api('integrations/obs/names'), changed = JSON.stringify(next.names) !== JSON.stringify(obs.names); obs = next;
      if (changed && mine === drawing && !(document.activeElement?.matches('#dynamic input,#dynamic select') && document.activeElement.value)) { lookAtObs.busy = false; return renderPanel(); }
    }
  } catch { /* the name can still be typed */ } finally { lookAtObs.busy = false; }
}
/** `get` returns the action as it is now; `set(next, redraw)` takes a changed copy. */
function actionFields(get, set, box) {
  const action = get(), { id } = blockOf(action), mine = drawing, edit = (fn, redraw = false) => { if (mine !== drawing) return; const next = structuredClone(get()); fn(next); set(next, redraw); };
  const field = (text, input, name) => { input.dataset.field = name; box.append(make('label', { className: 'field', textContent: text }, input)); return input; };
  if (id === 'alternate') {
    for (const [part, text] of [['first', T('第一次按')], ['second', T('第二次按')]]) {
      const own = make('div', { className: 'turn-part' }), select = make('select'), now = blockOf(action[part]);
      select.append(...Object.values(ACTIONS).filter(b => b.make && b.id !== 'alternate').map(b => make('option', { value: b.id, textContent: b.app ? b.app + T('：') + b.name : b.name }))); select.value = now.id; select.dataset.field = `turn-${part}`;
      select.onchange = () => edit(next => { next[part] = ACTIONS[select.value].make(); }, true);
      own.append(make('label', { className: 'field', textContent: T('{0}，做什麼？', text) }, select)); box.append(own);
      actionFields(() => get()[part], (next, redraw) => edit(whole => { whole[part] = next; }, redraw), own);
    }
    box.append(make('p', { className: 'soft', textContent: T('按一次做第一件，再按一次做第二件，然後從頭來。沒做成功的會再試同一件。') }));
  } else if (NAME_FIELDS[id] && action.plugin_id === 'obs' && obs.names && !(ui.typeName && ui.typeName === ui.sel)) {
    const [name] = NAME_FIELDS[id], now = action.payload[name] || '', all = name === 'scene' ? obs.names.scenes : obs.names.sounds, select = field(name === 'scene' ? T('要換到哪個場景？') : T('要靜音哪個聲音？'), make('select'), name);
    if (!now) select.append(make('option', { value: '', textContent: T('請選擇') }));
    if (now && !all.includes(now)) select.append(make('option', { value: now, textContent: T('{0}（OBS 裡現在沒有）', now) }));
    select.append(...all.map(one => make('option', { value: one, textContent: one }))); select.value = now;
    select.onchange = () => edit(next => { next.payload[name] = select.value; }, true);
    box.append(make('p', { className: 'soft', textContent: T('這是 OBS 裡現在有的。在 OBS 改了名稱，這裡也要重新選。') }), make('button', { className: 'line wide', textContent: T('自己輸入名稱'), onclick: () => { ui.typeName = ui.sel; renderPanel(); } }));
    lookAtObs(mine);
  } else if (NAME_FIELDS[id]) {
    const [name, text] = NAME_FIELDS[id], input = field(text, make('input', { value: action.payload[name] || '', maxLength: 256, autocomplete: 'off' }), name);
    input.onchange = () => edit(next => { next.payload[name] = input.value.trim(); });
    box.append(make('p', { className: 'soft', textContent: T('要和那個程式裡的名稱一模一樣。') }));
    if (action.plugin_id === 'obs') {
      if (obs.names) box.append(make('button', { className: 'line wide', textContent: T('從 OBS 的清單選'), onclick: () => { ui.typeName = null; renderPanel(); } }));
      else { box.append(make('p', { className: 'soft', textContent: T('OBS 開著並連上後，這裡會變成清單，直接選就好。') })); const link = make('button', { className: 'line wide', textContent: T('去連接 OBS') }); link.dataset.do = 'links'; box.append(link); }
      lookAtObs(mine);
    }
  } else if (action.type === 'open_url') {
    const input = field(T('網址'), make('input', { value: action.url, placeholder: T('例如 www.youtube.com'), inputMode: 'url', autocomplete: 'off' }), 'url');
    input.onchange = () => { const text = input.value.trim(), url = text && !/^[a-z][a-z0-9+.-]*:/i.test(text) ? `https://${text}` : text; input.value = url; edit(next => { next.url = url; }); };
  } else if (action.type === 'switch_profile') {
    const others = setsOf(config).filter(p => p.id !== setOf(config, config.active_profile_id) || p.id === action.profile_id);
    const select = field(T('要換到哪一組？'), make('select'), 'page');
    if (!others.some(p => p.id === action.profile_id)) select.append(make('option', { value: action.profile_id, textContent: others.length ? T('請選擇') : T('目前只有這一組，請先新增') }));
    select.append(...others.map(p => make('option', { value: p.id, textContent: pageName(p) }))); select.value = action.profile_id;
    select.onchange = () => edit(next => { next.profile_id = select.value; }, true);
  } else if (action.type === 'hotkey') hotkeyFields(get, edit, field, box);
  else if (action.type === 'audio') audioFields(action, edit, field, box);
  else if (action.type === 'launch_app') programFields(action, edit, field, box);
  else if (action.type === 'type_text') {
    const area = field(T('按下時要打出的常用文字（最多 500 字）'), make('textarea', { value: action.text || '', maxLength: 500, placeholder: T('例如：您好，感謝您的來信，') }), 'type-text');
    area.onchange = () => edit(next => { next.text = area.value; });
    box.append(make('p', { className: 'soft', textContent: T('直接送出文字，不會覆蓋你的剪貼簿。換行會自動按 Enter；匯出乾淨設定檔時會自動清空內容。') }));
  } else if (action.type === 'timer') {
    const mode = field(T('模式'), make('select'), 'timer-mode');
    mode.append(make('option', { value: 'pomodoro', textContent: T('番茄鐘（專注 25 分／休息 5 分）') }), make('option', { value: 'countdown', textContent: T('一般倒數計時') }), make('option', { value: 'stopwatch', textContent: T('碼表（從零往上數）') }));
    const counts = action.mode === 'stopwatch';
    mode.value = action.mode || 'countdown';
    mode.onchange = () => edit(next => { next.mode = mode.value; if (mode.value !== 'stopwatch' && next.seconds < 60) Object.assign(next, { seconds: mode.value === 'pomodoro' ? 1500 : 300, flash_seconds: 6 }); }, true);
    if (!counts) {
    const mins = field(T('時間（分鐘）'), make('input', { type: 'number', min: 1, max: 1440, value: Math.max(1, Math.round((action.seconds || 300) / 60)) }), 'timer-mins');
    mins.onchange = () => { const n = Number(mins.value); if (!Number.isFinite(n) || n < 1 || n > 1440) return void ($('field-error').textContent = T('請填 1 到 1440 分鐘。')); edit(next => { next.seconds = Math.round(n * 60); }); };
    const flash = field(T('時間到閃燈幾秒？（1 到 30）'), make('input', { type: 'number', min: 1, max: 30, value: action.flash_seconds ?? 6 }), 'timer-flash');
    flash.onchange = () => { const n = Number(flash.value); if (!Number.isInteger(n) || n < 1 || n > 30) return void ($('field-error').textContent = T('請填 1 到 30 秒。')); edit(next => { next.flash_seconds = n; }); };
    }
    if (!ui.pending && ui.sel) {
      const { model, index } = parseCid(ui.sel), active = liveState.timers?.find(t => t.model === model && t.control_index === index);
      const badgeText = active ? `${active.phase === 'flashing' ? T('時間到！閃燈中') : active.phase === 'paused' ? T('已暫停') : T('計時中')} ${active.display}` : T('尚未啟動');
      const badgeCls = active ? `timer-badge ${active.phase}` : 'timer-badge paused';
      const row = make('div', { className: 'row-buttons' },
        make('button', { type: 'button', textContent: ['running', 'counting'].includes(active?.phase) ? T('暫停計時') : T('開始計時'), onclick: async () => { try { const r = await api('timers/toggle', 'POST', { model, control_index: index, seconds: action.seconds, mode: action.mode, flash_seconds: action.flash_seconds }); toast(r.summary); await pollActivity(); renderPanel(); } catch (e) { toast(e.detail || e.message); } } }),
        make('button', { type: 'button', textContent: T('重設'), onclick: async () => { try { await api('timers/reset', 'POST', { model, control_index: index }); toast(T('已重設計時器')); await pollActivity(); renderPanel(); } catch (e) { toast(e.detail || e.message); } } })
      );
      box.append(make('p', {}, T('目前狀態：'), make('span', { className: badgeCls, textContent: badgeText })), row);
    }
    box.append(make('p', { className: 'soft', textContent: counts ? T('按一下開始或暫停，長按 0.5 秒歸零並回到原本圖示。時間會顯示在這顆鍵上；超過 100 分鐘改成「時:分」。') : T('按一下開始或暫停，長按 0.5 秒可直接重設並回到原本圖示；時間到時所有亮燈模組（含底座）會閃燈提醒。') }));
  }
  else if (/_brightness$/.test(action.type)) {
    const steps = action.type === 'step_brightness', now = steps ? Math.abs(action.step) : action.level;
    if (!steps && follows()) return;
    const input = field(steps ? T('每次調多少？（1 到 100）') : T('亮度（5 到 100）'), make('input', { type: 'number', min: steps ? 1 : 5, max: 100, value: now }), 'level');
    input.onchange = () => { const n = Number(input.value); if (!Number.isInteger(n) || n < Number(input.min) || n > 100) { input.value = now; return void ($('field-error').textContent = T('請填 {0} 到 100 的整數。', input.min)); } edit(next => { if (steps) next.step = next.step < 0 ? -n : n; else next.level = n; }); };
    box.append(make('p', { className: 'soft', textContent: T('接在這台電腦上的螢幕會一起調。少數螢幕不讓程式調，就要用螢幕上的按鈕。') }));
  }
}
/** Whether the action that is being set goes where the fader is, so that nobody has to say how much. */
const follows = () => parseCid(ui.sel).model === 'M005S' && !ui.pending?.adding && !(find(acting())?.action.steps && !ui.pending);
async function loadApps() {
  if (apps) return; const { apps: list } = await api('apps'); apps = list; for (const { name, program } of list) programs.set(program, name);
  if (ui.view === 'control' && !trying()) { refresh(); renderPanel(); }
}
function programFields(action, edit, field, box) {
  if (!apps) { quietly(loadApps()); box.append(make('p', { textContent: T('正在找這台電腦上的程式…') })); return; }
  let { program } = action;
  const query = field(T('找程式'), make('input', { placeholder: T('例如：記事本'), autocomplete: 'off', value: programFields.query || '' }), 'program-find'), list = field(T('選一個'), make('select', { size: 8 }), 'program');
  const fill = () => {
    const q = query.value.trim().toLowerCase(), some = apps.filter(app => app.name.toLowerCase().includes(q)).slice(0, 400); programFields.query = query.value;
    list.replaceChildren(...some.map(app => make('option', { value: app.program, textContent: app.name }))); list.value = program; if (!some.length) list.append(make('option', { disabled: true, textContent: T('找不到，換個字試試') }));
  };
  query.oninput = fill; fill(); list.onchange = () => { if (!list.value) return; path.value = ''; program = list.value; edit(next => { next.program = program; }); };
  const path = field(T('或貼上程式、檔案、資料夾的完整路徑'), make('input', { value: programs.has(program) ? '' : program, placeholder: T('例如 D:\\遊戲\\game.exe'), autocomplete: 'off', spellcheck: false, maxLength: 1024 }), 'path');
  path.onchange = () => { const text = path.value.trim().replace(/^"|"$/g, ''); if (text) { list.value = ''; program = text; edit(next => { next.program = text; }); } };
  if (!ui.pending && ui.sel && HAS_SCREEN.includes(parseCid(ui.sel).model)) {
    const fetchBtn = make('button', { type: 'button', className: 'line wide', textContent: T('抓取這個程式的真正圖示放到按鍵上') });
    fetchBtn.onclick = () => { if (!program) return toast(T('請先選一個程式')); applyAppIcon(pictured(), program, false); };
    box.append(fetchBtn);
  }
  box.append(make('p', { className: 'soft', textContent: T('和在開始功能表點它一樣。程式已經開著的話，由它自己決定要跳出來還是再開一個。') }));
}
async function applyAppIcon(id, program, silent = false) {
  try {
    const res = await api('apps/icon', 'POST', { program, side: sideOf(parseCid(id).model) });
    if (!res.available || !res.png) { if (!silent) toast(T('找不到這個程式的圖示，維持使用預設圖示。')); return; }
    const [name] = (await api('pictures', 'PUT', { images: [res.png] })).images;
    images.set(name, await canvasFrom(res.png));
    change(next => editBinding(next, id, b => { b[parseCid(id).way ? 'moved_picture' : 'picture'] = name; }), { always: true });
    lastDeck = ''; refresh(); renderPanel();
    if (!silent) toast(T('已套用程式的真正圖示！'));
  } catch (error) { if (!silent) toast(T('抓取程式圖示失敗：{0}', error.detail || error.message)); }
}
function hotkeyFields(get, edit, field, box, what = T('按鍵（用 + 隔開）')) {
  const listen = make('button', { className: 'line wide', textContent: T('直接按鍵盤') });
  const input = field(what, make('input', { value: get().keys.join(' + '), placeholder: T('例如 Ctrl + Shift + M'), autocomplete: 'off', spellcheck: false }), 'keys');
  input.onchange = () => edit(next => { next.keys = input.value.split('+').map(k => k.trim()).filter(Boolean); });
  listen.onclick = () => {
    const ears = new AbortController(), options = { capture: true, signal: ears.signal };
    const stop = names => { ears.abort(); listen.textContent = T('直接按鍵盤'); if (names) { input.value = names.join(' + '); edit(next => { next.keys = names; }); } };
    listen.textContent = T('正在聽，請按鍵盤…（點別的地方就停止）'); listen.focus(); let alone = null;
    addEventListener('keydown', event => {
      event.preventDefault(); event.stopImmediatePropagation(); if (event.repeat) return;
      if (isModifier(event)) { alone = heldModifiers(event); return; }
      const name = keyName(event); if (name) stop([...heldModifiers(event), name]); else { alone = null; listen.textContent = T('這個鍵還不能用，請換一個'); }
    }, options);
    addEventListener('keyup', event => { event.preventDefault(); event.stopImmediatePropagation(); if (isModifier(event) && alone?.length) stop(alone); }, options);
    listen.addEventListener('blur', () => stop(), { signal: ears.signal }); addEventListener('blur', () => stop(), { signal: ears.signal });
  };
  box.append(listen, make('p', { className: 'soft', textContent: T('Alt+Tab、Ctrl+W 和 Windows 鍵這類組合會先被電腦拿走，請直接用打字的。') }));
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
    for (const { name, ambiguous } of list) { group.append(make('option', { value: value(name), textContent: ambiguous ? T('{0}（有同名裝置，請先在 Windows 改名）', name) : name, disabled: ambiguous })); found ||= name === saved; }
    select.append(group);
  }
  if (!found) select.append(make('option', { value: value(saved), textContent: T('{0}（目前沒有接上）', saved) }));
}
function audioFields(action, edit, field, box) {
  const { target, op } = action;
  if (op.SwapDefaultOutput) {
    op.SwapDefaultOutput.forEach((own, i) => {
      const select = field(i ? T('再按一次換到哪裡？') : T('先換到哪裡？'), make('select'), `swap-${i}`); if (!own) select.append(make('option', { value: '', textContent: T('請選擇') }));
      deviceOptions(select, [[T('這台電腦的喇叭與耳機'), audioDevices.outputs]], own, name => name); select.value = own;
      select.onchange = () => edit(next => { next.op.SwapDefaultOutput[i] = select.value; }, true);
    });
    box.append(make('p', { className: 'soft', textContent: T('會先看現在用的是哪一個，再換到另一個；在別的地方換過也不會亂。沒接上的裝置會告訴你。') }));
  } else if (op.SwitchDefaultOutput !== undefined) {
    const select = field(T('聲音要改從哪裡出來？'), make('select'), 'output'); if (!op.SwitchDefaultOutput) select.append(make('option', { value: '', textContent: T('請選擇') }));
    deviceOptions(select, [[T('這台電腦的喇叭與耳機'), audioDevices.outputs]], op.SwitchDefaultOutput, name => name); select.value = op.SwitchDefaultOutput;
    select.onchange = () => edit(next => { next.op = { SwitchDefaultOutput: select.value }; }, true);
    box.append(make('p', { className: 'soft', textContent: T('一顆按鍵固定換到一個裝置。想用一顆按鍵來回換，請選「喇叭和耳機來回換」。') }));
  } else {
    const select = field(T('要調整哪個聲音？'), make('select'), 'target'), named = list => markAmbiguous(list, audioDevices.all);
    for (const [value, text] of [['DefaultOutput', T('電腦的聲音（喇叭或耳機）')], ['DefaultInput', T('麥克風')], ['ForegroundApp', T('目前使用中視窗的程式')], ['app', T('指定一個程式…')]]) select.append(make('option', { value, textContent: text }));
    deviceOptions(select, [[T('這台電腦的喇叭與耳機'), named(audioDevices.outputs)], [T('這台電腦的麥克風'), named(audioDevices.inputs)]], target.NamedEndpoint, name => `device:${name}`);
    const input = make('input', { value: target.NamedApp || '', placeholder: T('例如 Spotify.exe'), maxLength: 128, autocomplete: 'off' });
    field(T('程式的檔名'), input, 'app'); const label = make('div', { hidden: target.NamedApp === undefined }), now = make('div', { className: 'row-buttons' }); const whole = input.parentElement; whole.replaceWith(label); label.append(whole, make('p', { className: 'soft', textContent: loud.length ? T('正在用聲音的程式，點一下就填好：') : T('現在沒有程式在用聲音。先讓那個程式出聲，再按下面的「重新整理」，就能直接點選。') }), now);
    now.append(...loud.map(name => make('button', { type: 'button', textContent: name.replace(/\.exe$/i, ''), onclick: () => { input.value = name; input.onchange(); } })));
    select.value = target.NamedApp !== undefined ? 'app' : target.NamedEndpoint !== undefined ? `device:${target.NamedEndpoint}` : target;
    select.onchange = () => {
      label.hidden = select.value !== 'app';
      // Nothing to save until the program has a name.
      edit(next => { next.target = select.value === 'app' ? { NamedApp: input.value.trim() } : select.value.startsWith('device:') ? { NamedEndpoint: select.value.slice(7) } : select.value; }); if (select.value === 'app') input.focus();
    };
    input.onchange = () => edit(next => { next.target = { NamedApp: input.value.trim() }; });
    if (op.SetPercent !== undefined && follows()) { select.querySelector('[value=app]').textContent = T('某一個程式…'); return audioRefresh(box); }
    const kind = op === 'ToggleMute' ? 'mute' : op.SetPercent !== undefined ? 'set' : op.StepPercent < 0 ? 'down' : 'up', how = field(T('怎麼調整？'), make('select'), 'how');
    for (const [value, text] of [['up', T('調大')], ['down', T('調小')], ['set', T('直接調到固定音量')], ['mute', T('靜音，再按一次恢復')]]) how.append(make('option', { value, textContent: text })); how.value = kind;
    how.onchange = () => edit(next => { next.op = { up: { StepPercent: 5 }, down: { StepPercent: -5 }, set: { SetPercent: 50 }, mute: 'ToggleMute' }[how.value]; }, true);
    if (kind !== 'mute') {
      const min = kind === 'set' ? 0 : 1, amount = field(kind === 'set' ? T('音量（0 到 100）') : T('每次調多少？（1 到 100）'), make('input', { type: 'number', min, max: 100, value: op.SetPercent ?? Math.abs(op.StepPercent) }), 'amount');
      amount.onchange = () => {
        const n = Number(amount.value);
        if (!amount.value || !Number.isInteger(n) || n < min || n > 100) { amount.value = op.SetPercent ?? Math.abs(op.StepPercent); return void ($('field-error').textContent = T('請填 {0} 到 100 的整數。', min)); }
        edit(next => { next.op = kind === 'set' ? { SetPercent: n } : { StepPercent: kind === 'down' ? -n : n }; });
      };
    }
  }
  audioRefresh(box);
}
function audioRefresh(box) {
  if (audioDevices.failed) box.append(make('p', { textContent: T('暫時讀不到這台電腦的音訊裝置，已存好的設定不受影響。') }));
  box.append(make('button', { className: 'line wide', textContent: T('重新整理清單'), onclick: async () => { await refreshAudio(); renderPanel(); toast(audioDevices.failed ? T('暫時讀不到音訊裝置，請稍後再試。') : T('清單已更新。')); } }));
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
  const wrong = tooLong(steps) ? T('步驟太多，或等待加起來超過五分鐘。請減少一些再試。') : levels(steps) ? '' : T('重複的一段要有開頭和結尾，最多套四層。');
  if (wrong) { status(wrong, true); return false; }
  saveSteps(steps); renderPanel(); return true;
}
/** Puts new steps behind the one that is open, or at the end, and opens the first of them. */
function addSteps(...added) {
  const at = typeof ui.step === 'number' ? ui.step + 1 : ui.after ?? stepsNow().length, was = ui.step; ui.step = at; ui.after = null;
  if (!editSteps(steps => steps.splice(at, 0, ...added))) { ui.step = was; renderPanel(); }
}
const templates = () => `<div class="kinds">${TEMPLATES.map(([id, name, title, what]) => `<button data-do="template:${id}">${icon(name, 22)}<span>${title}<small>${what}</small></span></button>`).join('')}</div><p class="soft">${T('加進來以後，每一步都可以再改。要先試的話，請在不重要的視窗裡試。')}</p>`;
const usesPart = id => config.profiles.flatMap(p => p.bindings).filter(b => b.action.steps?.some(step => step.snippet === id)).length;
function renderSteps(box) {
  const part = partNow(), { action } = find(acting()), steps = stepsNow(), depth = levels(steps) || [], list = make('ol', { className: 'steps' });
  if (part) {
    const top = make('div', { className: 'tip' }), name = make('input', { value: part.name, maxLength: 40, autocomplete: 'off' }); name.dataset.field = 'part-name'; const mine = drawing;
    name.onchange = () => { const text = name.value.trim(); if (mine === drawing && text) change(next => { next.snippets.find(p => p.id === part.id).name = text; }); };
    top.append(T('正在改一個片段，用到它的 {0} 個組合都會一起變。', usesPart(part.id)), make('label', { className: 'field', textContent: T('片段的名字') }, name)); top.insertAdjacentHTML('beforeend', `<div class="row-buttons"><button class="main" data-do="partdone">${T('改好了，回到這顆鍵')}</button></div>`); box.append(top);
  } else renderRounds(box, action);
  box.append(make('p', { textContent: steps.length ? T('由上往下，一件一件做。點一步可以改內容，拖左邊的點點可以換順序。') : T('還沒有步驟。可以錄一段，或按下面的按鈕自己加。') }), list);
  steps.forEach((step, i) => {
    const row = make('li', { className: `in${depth[i] || 0}${step.repeat !== undefined || step.repeat_end ? ' loop' : ''}` }), line = make('div', { className: 'step' }), open = ui.step === i, text = stepText(step, config);
    line.innerHTML = `<span class="grip" data-grip="${i}" aria-hidden="true">${icon('grip-vertical', 18)}</span><button class="name" data-do="step:${i}" aria-expanded="${open}">${step.action ? blockChip(blockOf(step.action), 34) : `<span class="wait">${icon(stepIcon(step), 20)}</span>`}<span>${esc(text)}</span></button><button class="small" data-do="move:${i}:-1" aria-label="${T('第 {0} 步上移', i + 1)}" ${i ? '' : 'disabled'}>↑</button><button class="small" data-do="move:${i}:1" aria-label="${T('第 {0} 步下移', i + 1)}" ${i < steps.length - 1 ? '' : 'disabled'}>↓</button><button class="small" data-do="drop:${i}" aria-label="${step.repeat !== undefined || step.repeat_end ? T('不要重複（裡面的步驟會留著）') : T('移除第 {0} 步', i + 1)}">${icon('x', 15)}</button>`;
    row.append(line); list.append(row);
    if (!open) return;
    const inside = make('div', { className: 'step-edit' }); row.append(inside);
    renderStep(inside, step, i, line);
    if (!step.repeat_end) inside.insertAdjacentHTML('beforeend', `<div class="row-buttons"><button data-do="again:${i}">${icon('copy', 16)}${T('複製這一步')}</button>${step.repeat === undefined ? `<button data-do="wrap:${i}">${icon('repeat', 16)}${T('重複這一步')}</button>` : ''}</div>`);
  });
  const buttons = make('div', { className: 'row-buttons' }), parts = config.snippets || [];
  buttons.innerHTML = `${typeof ui.step === 'number' ? `<p class="soft">${T('會加在第 {0} 步後面：', ui.step + 1)}</p>` : ''}<button data-do="step:add">${T('＋ 加一件事')}</button><button data-do="delay">${T('＋ 等一下')}</button><button data-do="addstep:key">${T('＋ 按住或放開鍵')}</button><button data-do="addstep:mouse">${T('＋ 滑鼠')}</button><button data-do="addstep:repeat">${T('＋ 重複一段')}</button>${part ? '' : `<button data-do="single">${T('改回只做一件事')}</button>`}`;
  box.append(buttons); buttons.insertAdjacentHTML('afterend', steps.length ? fold('templates', T('用現成的範本'), T('例如整頁複製、滑鼠連點、自動往下捲'), templates) : `<h3>${T('用現成的範本')}</h3>${templates()}`); recorderPanel(box); if (!part) renderParts(box, parts, steps);
}
function renderRounds(box, action) {
  const now = action.repeat ?? 1, mine = drawing, kind = make('select'), times = make('input', { type: 'number', min: 2, max: recordLimits.rounds, value: now > 1 ? now : 3 }); kind.dataset.field = 'rounds'; times.dataset.field = 'times';
  for (const [value, text] of [['1', T('做一次')], ['n', T('重複做幾次')], ['0', T('一直重複，再按一次就停')]]) kind.append(make('option', { value, textContent: text }));
  kind.value = now > 1 ? 'n' : String(now);
  const save = () => {
    if (mine !== drawing) return; const n = kind.value === 'n' ? Number(times.value) : Number(kind.value); if (!Number.isInteger(n) || n < 0 || n > recordLimits.rounds || kind.value === 'n' && n < 2) return void ($('field-error').textContent = T('次數請填 2 到 9999。'));
    const next = structuredClone(find(acting()).action); if (n === 1) delete next.repeat; else next.repeat = n; editAction(acting(), next); renderPanel();
  };
  kind.onchange = save; times.onchange = save;
  box.append(make('label', { className: 'field', textContent: T('按一次要做幾遍？') }, kind)); if (now > 1) box.append(make('label', { className: 'field', textContent: T('次數') }, times));
  box.append(make('p', { className: 'soft', textContent: T('做到一半時再按同一顆鍵，會馬上停下來，按住的鍵也會全部放開。') }));
}
/** What can be changed about one step. */
function renderStep(box, step, i, line) {
  const mine = drawing, wrongIf = text => { $('field-error').textContent = text; return !!text; };
  const field = (text, input, name) => { input.dataset.field = name; box.append(make('label', { className: 'field', textContent: text }, input)); return input; };
  const pick = (text, name, options, value) => { const select = field(text, make('select'), name); for (const [id, label] of options) select.append(make('option', { value: id, textContent: label })); select.value = value; return select; };
  const put = next => { if (mine === drawing) editSteps(all => { all[i] = next; }); };
  const whole = (input, min, max, text) => { const n = Number(input.value); return wrongIf(input.value === '' || !Number.isInteger(n) || n < min || n > max ? text : '') ? null : n; };
  if (step.delay_ms !== undefined) {
    const input = field(T('等待多久（毫秒，1000 是一秒）'), make('input', { type: 'number', min: 0, max: recordLimits.delayMs, value: step.delay_ms }), 'delay');
    input.onchange = () => { const ms = whole(input, 0, recordLimits.delayMs, T('等待時間請填 0 到 60000 毫秒。')); if (ms !== null) put({ delay_ms: ms }); };
  } else if (step.action) {
    actionFields(() => stepsNow()[i].action, (next, redraw) => {
      if (wrongIf(problem(next, config))) return;
      const steps = structuredClone(stepsNow()); steps[i] = { action: next }; saveSteps(steps); if (redraw) renderPanel(); else { line.querySelector('.name span').textContent = describe(next, config); touchHeader(); }
    }, box);
    const swap = make('button', { className: 'line wide', textContent: T('換成別的動作') }); swap.dataset.do = `swap:${i}`; box.append(swap);
  } else if (step.repeat !== undefined) {
    const kind = pick(T('做幾次？'), 'loop', [['n', T('做指定的次數')], ['0', T('一直重複，再按一次就停')]], step.repeat ? 'n' : '0'), times = step.repeat ? field(T('次數'), make('input', { type: 'number', min: 1, max: recordLimits.rounds, value: step.repeat }), 'loop-times') : null;
    kind.onchange = () => put({ repeat: kind.value === 'n' ? 3 : 0 }); if (times) times.onchange = () => { const n = whole(times, 1, recordLimits.rounds, T('次數請填 1 到 9999。')); if (n !== null) put({ repeat: n }); };
    box.append(make('p', { className: 'soft', textContent: T('從這裡到「重複到這裡」中間的步驟會重複。把別的步驟拖進來，就會一起重複。') }));
  } else if (step.repeat_end) box.append(make('p', { className: 'soft', textContent: T('拖這一行，可以改變重複到哪裡為止。') }));
  else if (step.snippet !== undefined) box.insertAdjacentHTML('beforeend', `<div class="row-buttons"><button data-do="partopen:${esc(step.snippet)}">${T('改這個片段的內容')}</button><button data-do="unpack:${i}">${T('拆開成一步一步')}</button></div>`);
  else renderInput(step, field, pick, put, whole, box);
}
function renderInput(step, field, pick, put, whole, box) {
  const [[kind, what]] = Object.entries(step.input);
  if (kind === 'key_down' || kind === 'key_up') {
    const way = pick(T('要做什麼？'), 'way', [['key_down', T('按住不放')], ['key_up', T('放開')]], kind); way.onchange = () => put({ input: { [way.value]: what } });
    // One key only: the last one of what was pressed.
    hotkeyFields(() => ({ keys: [what] }), edit => { const next = { type: 'hotkey', keys: [what] }; edit(next); next.keys = next.keys.slice(-1); const wrong = problem(next, config); $('field-error').textContent = wrong; if (!wrong) put({ input: { [kind]: next.keys[0] } }); }, field, box, T('哪一個鍵？'));
    if (kind === 'key_down') box.append(make('p', { className: 'soft', textContent: T('會按著直到「放開」那一步；整個組合做完或停下來時也一定會放開。') }));
    return;
  }
  const now = kind === 'click' ? `click${what.count}` : kind, button = what.button || 'left', at = kind === 'move_to' ? what : what.at;
  const build = (way, button, at, notches) => ({ input: way === 'wheel' ? { wheel: notches || -3 } : way === 'move_to' ? { move_to: at || [0, 0] } : { [way.startsWith('click') ? 'click' : way]: { button, ...way.startsWith('click') && { count: Number(way.slice(5)) }, ...at && { at } } } });
  const way = pick(T('滑鼠要做什麼？'), 'way', [['click1', T('點一下')], ['click2', T('點兩下')], ['click3', T('點三下')], ['button_down', T('按住不放')], ['button_up', T('放開')], ['move_to', T('只移動位置')], ['wheel', T('滾輪')]], now);
  way.onchange = () => put(build(way.value, button, at));
  if (kind === 'wheel') { const n = field(T('滾幾格？（正數往上，負數往下）'), make('input', { type: 'number', min: -100, max: 100, value: what }), 'notches'); n.onchange = () => { const value = whole(n, -100, 100, T('請填 -100 到 100，不能是 0。')); if (value) put({ input: { wheel: value } }); else n.value = what; }; return; }
  if (kind !== 'move_to') {
    const which = pick(T('哪一個鍵？'), 'button', Object.entries(BUTTONS), button); which.onchange = () => put(build(now, which.value, at));
    const fixed = pick(T('在哪裡？'), 'where', [['here', T('滑鼠當時停在哪就在哪')], ['at', T('每次都在同一個位置')]], at ? 'at' : 'here'); fixed.onchange = () => put(build(now, button, fixed.value === 'at' ? [0, 0] : null));
  }
  if (!at) return;
  const places = [T('左右（從主螢幕左邊算，像素）'), T('上下（從主螢幕上邊算，像素）')].map((text, n) => field(text, make('input', { type: 'number', value: at[n] }), `at${n}`));
  for (const input of places) input.onchange = () => { const [x, y] = places.map(p => whole(p, -100000, 100000, T('位置請填整數。'))); if (x !== null && y !== null) put(build(now, button, [x, y])); };
  const take = make('button', { className: 'line wide', textContent: T('3 秒後，用滑鼠停的位置') }); box.append(take);
  take.onclick = async () => {
    for (let left = 3; left; left--) { take.textContent = T('把滑鼠移到要點的地方… {0}', left); await new Promise(go => setTimeout(go, 1000)); if (!take.isConnected) return; }
    try { const { x, y } = await api('pointer'); put(build(now, button, [x, y])); toast(T('位置是（{0}, {1}）', x, y)); } catch { take.textContent = T('沒有抓到，再按一次試試'); }
  };
}
/** The library: parts that several keys can use. */
function renderParts(box, parts, steps) {
  const panel = make('section', { className: 'recorder' }); panel.setAttribute('aria-label', T('片段庫'));
  panel.innerHTML = `<h3>${T('片段庫')}</h3><p>${T('把常用的幾步存成片段，就能放進別的組合。改一次，用到它的地方全部跟著變。')}</p>${parts.length ? `<ul class="plain">${parts.map(part => `<li class="tall"><span>${T('<b>{0}</b>　{1} 件事，{2}', esc(part.name), part.steps.filter(doesSomething).length, usesPart(part.id) ? T('{0} 個組合在用', usesPart(part.id)) : T('還沒有組合用到'))}</span><span class="gap"></span><button data-do="partput:${esc(part.id)}">${T('放進來')}</button><button data-do="partopen:${esc(part.id)}">${T('改內容')}</button><button data-do="partdrop:${esc(part.id)}">${T('刪除')}</button></li>`).join('')}</ul>` : ''}`;
  if (steps.length) {
    const name = make('input', { maxLength: 40, autocomplete: 'off', placeholder: T('例如 匯出影片') }); name.dataset.field = 'new-part';
    const save = make('button', { textContent: T('把上面的步驟存成片段'), onclick: () => savePart(name.value.trim()) }); name.onkeydown = event => { if (event.key === 'Enter') save.click(); };
    panel.append(make('label', { className: 'field', textContent: T('新片段的名字') }, name), make('div', { className: 'row-buttons' }, save));
  }
  box.append(panel);
}
function savePart(name) {
  if (!name) { $('panel').querySelector('[data-field="new-part"]')?.focus(); return toast(T('先幫這個片段取個名字')); }
  if ((config.snippets?.length || 0) >= 100) return toast(T('片段最多 100 個，請先刪掉不用的'));
  const steps = unpack(stepsNow(), config.snippets), id = `part-${Date.now().toString(36)}`; if (tooLong(steps)) return toast(T('步驟太多，不能存成一個片段'));
  ui.step = null;
  change(next => { (next.snippets ??= []).push({ id, name, steps: structuredClone(steps) }); editBinding(next, acting(), b => { b.action.steps = [{ snippet: id }]; }); }); renderPanel(); toast(T('存成片段「{0}」了，這顆鍵現在用的就是它', name));
}
/** Whatever uses the part gets its steps instead, so that no key does less than before. */
function dropPart(id) {
  const part = config.snippets.find(p => p.id === id), used = usesPart(id), open = steps => steps.flatMap(step => step.snippet === id ? structuredClone(part.steps) : [step]), users = config.profiles.flatMap(p => p.bindings).filter(b => b.action.steps);
  if (users.some(b => tooLong(open(b.action.steps)))) return toast(T('有組合拆開後會太長，請先把那裡的片段移掉'));
  ui.step = null;
  change(next => { next.snippets = next.snippets.filter(p => p.id !== id); if (!next.snippets.length) delete next.snippets; for (const b of next.profiles.flatMap(p => p.bindings)) if (b.action.steps) b.action.steps = open(b.action.steps); }, { raw: true });
  renderPanel(); toast(T('刪掉片段「{0}」了{1}。按「復原」可以拿回來', part.name, used ? T('，用到它的組合都保留了原本的步驟') : ''));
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
    if (to === from || to === from + 1) return; const next = moved(stepsNow(), from, to); if (!next) return toast(T('不能放在那裡：重複的開頭要在結尾前面'));
    ui.step = null; editSteps(steps => steps.splice(0, steps.length, ...next));
  };
  addEventListener('pointerup', end); addEventListener('pointercancel', end);
}
// How the next recording is made; stays as long as the page is open.
const recordAs = { mouse: true, exact: false, waits: 'as' };
/** The engine listens, so it also hears what is done in other windows. Only stopping brings the content here. */
function recorderPanel(box) {
  const steps = stepsNow(), panel = make('section', { className: 'recorder' }); panel.setAttribute('aria-label', T('錄製動作'));
  const note = make('p', { textContent: T('按「開始錄製」後，照平常那樣操作一遍：按鍵盤、點滑鼠、換到別的程式都會記下來。') }); note.setAttribute('role', 'status');
  const check = (text, name) => { const input = make('input', { type: 'checkbox', checked: recordAs[name] }); input.dataset.field = `record-${name}`; input.onchange = () => { recordAs[name] = input.checked; }; return make('label', { className: 'check' }, input, text); };
  const waits = make('select', { onchange: () => { recordAs.waits = waits.value; } }); waits.dataset.field = 'record-waits'; for (const [value, text] of [['as', T('照我停多久就等多久')], ['even', T('每一步之間都等 0.1 秒')], ['none', T('不等，越快越好')]]) waits.append(make('option', { value, textContent: text })); waits.value = recordAs.waits;
  const start = make('button', { className: 'main', textContent: T('開始錄製') }), stop = make('button', { className: 'main', textContent: T('停止並加進步驟'), hidden: true }), cancel = make('button', { textContent: T('放棄這次錄製'), hidden: true });
  // Keeps every other control still until the recording ends.
  const hold = on => { recording = on; for (const id of ['top', 'stage']) $(id).inert = on; for (const e of $('panel').querySelectorAll('button,input,select')) if (e !== stop && e !== cancel) e.disabled = on; start.hidden = on; stop.hidden = cancel.hidden = !on; $('app').classList.toggle('recording', on); };
  const finish = async (save, how = '', reason = '') => {
    if (!recording || finish.done) return; finish.done = true;
    let heard = null; try { heard = (await api('record/stop', 'POST', {})).events; } catch { /* the engine is gone, and with it what it has heard */ }
    hold(false); renderPanel();
    if (!save || !heard) return toast(heard ? T('已放棄這次錄製，設定沒有變更。') : T('錄製中斷了，設定沒有變更。'));
    const all = arrange(native && how ? withoutStop(heard, how) : heard, recordAs), added = fitting(stepsNow(), all);
    if (!added.length) return toast(all.length ? T('步驟已滿，請先移除一些再錄製。') : T('沒有錄到動作，設定沒有變更。'));
    ui.step = null; editSteps(now => now.push(...added)); toast(`${T('{0}錄到 {1} 個動作，已加進步驟。', reason, added.filter(doesSomething).length)}${added.length < all.length ? T('後面的放不下，沒有加。') : ''}`);
  };
  start.onclick = async () => {
    if (!connected || recording) return; if (steps.length >= recordLimits.sequenceSteps) return toast(T('步驟已滿，請先移除一些再錄製。'));
    start.disabled = true; await settled();
    try { await api('record/start', 'POST', { mouse: recordAs.mouse }); } catch (error) { start.disabled = false; return toast(error.offline ? error.message : T('Windows 不讓這個程式錄製，請再試一次。')); }
    hold(true); stop.focus();
    while (recording && !finish.done) {
      try {
        const now = await api('record'); if (finish.done) return;
        if (now.ended || !now.recording) return void await finish(true, '', { too_long: T('錄滿五分鐘，自動停止。'), too_many: T('動作太多，自動停止。') }[now.ended] || '');
        note.textContent = T('錄製中，已記下 {0} 個動作。在別的程式裡做完後，按 Ctrl + F12 或點螢幕最上面的紅色牌子就會停止。', now.count);
      } catch { return void await finish(false); }
      await new Promise(go => setTimeout(go, 400));
    }
  };
  stop.onclick = event => finish(true, event.detail ? 'click' : 'key'); cancel.onclick = () => finish(false);
  panel.append(make('h3', { textContent: T('錄製動作') }), note, check(T('連滑鼠一起錄'), 'mouse'), check(T('照實記下每個鍵按住多久（玩遊戲、畫圖用；平常不用勾）'), 'exact'), make('label', { className: 'field', textContent: T('步驟之間要等多久？') }, waits), make('div', { className: 'row-buttons' }, start, stop, cancel),
    make('p', { className: 'soft', textContent: T('{0}只有按下「開始錄製」到停止之間會記，這段時間螢幕最上面一直有紅色的「正在錄製」；最多五分鐘。滑鼠點的是螢幕上的固定位置，視窗移動了就會點錯地方。請不要錄密碼，錄到的內容會存在設定檔裡。', steps.length ? T('錄到的步驟會接在現有步驟後面。') : '') }));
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
  // Keys that a program sends, Starlatch's own included, can come without a position.
  const id = code || (key === ' ' ? 'Space' : /^[0-9]$/.test(key) ? `Digit${key}` : key);
  return id.match(/^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[0-9]|2[0-4])))$/)?.slice(1).find(Boolean) || keyNames[id] || signNames[id];
}

/* ---------- pictures on the keys ---------- */
// The engine keeps them and puts them on the panel by itself. The page draws what they look like.
const sideOf = model => model === 'M131E' ? 240 : 72;
let known = new Set();
/** Hands over the usual pictures that the engine does not have yet. Without them it uses simpler ones. */
async function sendFaces(profiles) {
  quietly(dressUp());
  const missing = new Map();
  const moved = profiles.flatMap(p => [...Array(modesOf(p.bindings, 'M131E', 0)).keys()].flatMap(mode => { const own = inModes(p.bindings, () => mode); return WAYS.M131E.map(way => movedFace(own, way)).filter(Boolean); }));
  for (const b of [...profiles.flatMap(p => p.bindings), ...moved]) if (HAS_SCREEN.includes(b.model) && !known.has(lookOf(b, config.key_art))) missing.set(lookOf(b, config.key_art), b);
  const draw = async b => { if (!b.picture || !nameOn(b)) return b.model === 'M4315' && moves(currentArt()) ? drawReel(b) : drawFace(b); const own = images.get(b.picture); return own && drawNamed(own, b); };
  // Without the file of a picture there is nothing to write the name on; the engine then shows what it has.
  const drawn = (await Promise.all([...missing].slice(0, 256).map(async ([look, b]) => [look, await draw(b)]))).filter(([, canvas]) => canvas);
  const faces = await Promise.all(drawn.map(async ([look, canvas]) => ({ look, png: await pngOf(canvas) })));
  while (faces.length) {
    const some = []; let size = 0;
    while (faces.length && some.length < 32 && (!size || size + faces[0].png.length < 200000)) { size += faces[0].png.length + 200; some.push(faces.shift()); }
    await api('pictures', 'PUT', { faces: some }); for (const { look } of some) known.add(look);
  }
}
/* The style behind the values. `dressed` is the one that the engine has, with everything that belongs to it. */
let dressed = '', step = null;
const dressKey = () => `${currentArt()}|${JSON.stringify(config.ai_figures || {})}`;
async function dressUp() {
  const key = dressKey(); if (dressed === key) return;
  const figures = config.ai_figures || {}, own = Object.values(figures).filter(name => name !== 'none' && !images.get(name));
  for (const name of own) { try { images.set(name, await canvasFrom((await api(`pictures/${name}`)).png)); } catch { /* the usual figure is drawn */ } }
  $('panel').classList.add('dressing');
  try { if (await dress(currentArt(), figures, name => images.get(name) || null, api) && key === dressKey()) { dressed = key; dialWords.clear(); valueData.clear(); lastWords = null; await loadValues(); paintDeck(); } }
  finally { $('panel').classList.remove('dressing'); }
}
const quiet = () => !!config?.key_art_still;
/* What the engine writes over the background of the dial, by what it is about. */
const dialWords = new Map(); let lastWords = null;
/** What to ask the engine for, to show the same as `reading`. */
function dialName(reading) {
  if (flash?.reading && reading === flash.reading) return `${flash.level}=${reading.level}`;
  const shown = dialPages(page())[dialNow()]; if (!shown || shown.face === 'now_playing') return '';
  if (trying() && shown.face === 'volume') return `${pc.muted[T('電腦')] ? 'muted' : 'volume'}=${reading.level}`;
  return `${shown.face}${shown.account !== undefined ? `:${shown.account}` : ''}${reading.calling && reading.lit ? '!' : ''}`;
}
function dialLook(reading) {
  if (!reading || dressed !== dressKey()) return '';
  const name = dialName(reading), key = `${name}~${JSON.stringify(reading)}`; if (!name) return '';
  if (!dialWords.has(key)) {
    dialWords.set(key, null); if (dialWords.size > 60) dialWords.delete(dialWords.keys().next().value);
    api(`dial-words/${name}`).then(words => { if (words) { dialWords.set(key, words); paintDeck(); } else dialWords.delete(key); }, () => dialWords.delete(key));
  }
  // Until the new one is there, the one before stays.
  const words = dialWords.get(key) || lastWords; if (!words) return '';
  if (dialWords.get(key)) lastWords = words;
  return dialLayers(currentArt(), words, stepNow(), quiet(), paintDeck);
}
/** What the latest movement brings, as long as it lasts. */
const stepNow = () => step && moves(currentArt()) && !quiet() && performance.now() - step.from < MOVE_MS * MOVE_FRAMES ? step : null;
function begin(way) { if (stepNow()?.way === way) return; step = { way, from: Math.round(performance.now()) }; const mine = step; setTimeout(() => { if (step === mine) { step = null; paintDeck(); } }, MOVE_MS * MOVE_FRAMES + 20); }
/* The keys that move, by their look: the address of all pictures side by side. */
const reels = new Map();
const STATEFUL = /^(play|mute|mic)$|-(start|toggle)_(stream|record)$/;
function reelOf(id, slot) {
  const b = faceFor(id), art = currentArt(); if (!b || !moves(art) || quiet() || shownOf(slot) || pictureOf(id)) return '';
  if (!trying() && liveState.timers?.some(t => t.model === 'M4315' && t.control_index === slot) || trying() && (STATEFUL.test(blockOf(b.action).id) || b.action.payload?.scene)) return '';
  const look = lookOf(b, art);
  if (!reels.has(look)) {
    reels.set(look, ''); drawReel(b).then(canvas => new Promise(done => canvas.toBlob(done))).then(file => { reels.set(look, URL.createObjectURL(file)); clearTimeout(reelOf.timer); reelOf.timer = setTimeout(paintDeck, 30); }, () => reels.delete(look));
    for (const [old, url] of reels) if (url && !old.startsWith(`2-${art}`)) { URL.revokeObjectURL(url); reels.delete(old); }
  }
  const url = reels.get(look); return url && `<image class="reel f${KEY_FRAMES}" href="${url}" width="${KEY_FRAMES * 72}" height="72" data-ms="${KEY_FRAMES * motionOf(art).keyDelay}"/>`;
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
  if (dirty || sending || cut?.id === id && cut.busy) return T('正在存…');
  if (way) return T('已經存好，{0}的時候就會出現在裝置上。', wayName(model, way));
  const { name } = MODULES[model], panel = panelsNow().find(p => p.model === model); if (!panel) return devicesKnown ? T('{0}沒接上。圖示已經存好，接上後會自動送過去。', name) : T('圖示已經存好。');
  return { sent: panel.simulated ? T('已送出到模擬的螢幕。虛擬體驗不會寫入任何裝置。') : T('已送出，請看裝置確認。'), sending: T('正在送到裝置…'), wall: T('已經存好。現在在播拼圖牆，按任一顆鍵就會看到。'), official_software: T('官方軟體正在用這個螢幕，等它結束後會自動送出。') }[panel.keys[index]] || T('送不出去。請確認{0}已接好，再按「再送一次」。', name);
}
function showSent() {
  // The screen that needs the most attention decides what is said.
  const place = $('sent'), panels = connected ? panelsNow() : [], state = ['failed', 'official_software', 'sending', 'wall', 'sent'].find(s => panels.some(p => p.state === s)), which = panels.filter(p => p.state === state), on = which.map(p => MODULES[p.model].name).join(T('、'));
  const text = activity.dark && state ? T('裝置的螢幕和燈現在關著，碰任何一顆就會回來。') : !state ? T('接上 15 鍵螢幕或螢幕旋鈕後，圖示和名字會自動出現在上面。') : { sent: which[0].simulated ? T('圖示已送出到模擬的{0}。', on) : T('圖示已送出到{0}。', on), sending: T('正在把圖示送到{0}…', on), wall: T('{0}正在播拼圖牆，按任一顆鍵就會回到圖示。', on), official_software: T('官方軟體正在用{0}，等它結束後會自動送出圖示。', on), failed: T('圖示送不到{0}。請確認接線後，點圖上的那個模組，再按「再送一次」。', on) }[state];
  if ($('picture-note').textContent !== text) $('picture-note').textContent = text;
  if (!place) return;
  const own = sentText(pictured()), failed = own.startsWith(T('送不出去')); if (place.textContent !== own) place.textContent = own;
  $('resend').hidden = !failed;
}
function renderPicture(box, b, id, movement) {
  const { model, way } = parseCid(id), dial = model === 'M131E', part = make('div', { className: 'block', id: 'picture' }), editing = cut?.id === id && cut.page === pageId();
  const file = make('input', { type: 'file', accept: '.png,.jpg,.jpeg,.webp,.gif,.bmp,image/png,image/jpeg,image/webp,image/gif,image/bmp', hidden: true, id: 'picture-file' });
  file.onchange = () => choosePicture(file.files[0], id);
  const choice = (whole, text) => `<button data-do="fit:${whole ? 'whole' : 'fill'}" aria-pressed="${cut?.whole === whole}">${text}</button>`;
  part.innerHTML = `<h3>${dial ? T('螢幕上的圖') : T('按鍵上的圖')}</h3>${dial ? `<div class="seg" role="group" aria-label="${T('哪個時候的圖')}"><button data-do="moment:" aria-pressed="${!way}">${T('平常顯示')}</button><button data-do="moment:on" aria-pressed="${!!way}">${T('{0}的時候', movement)}</button></div>` : ''}<p>${way ? movedLevel(page().bindings, way) ? T('{0}的時候，螢幕會直接顯示目前的數字，例如 45%。選自己的圖片，就改成顯示那張圖。', movement) : T('{0}的時候換成這張，停 1.5 秒就回到平常的圖。', movement) : dial && page().dial ? T('平常顯示的是「{0}」，所以下面這張圖現在看不到。', DIAL_FACES.find(([face]) => face === dialPages(page())[dialNow()]?.face)?.[1]) : ''}${way && !b.picture && !editing && movedLevel(page().bindings, way) ? '' : b.picture || editing ? T('現在用的是你自己的圖片。') : T('現在是預設圖示，會跟著動作和名字自動更新。')}</p>${editing ? `
  <canvas id="cut" class="${model === 'M131E' ? 'round' : ''}" width="240" height="240" tabindex="0" role="img" aria-label="${T('裁切預覽。用方向鍵移動圖片，加號放大，減號縮小')}"></canvas><div class="seg" role="group" aria-label="${T('怎麼放')}">${choice(false, T('填滿裁切'))}${choice(true, T('完整放入'))}</div>
  <label class="field">${T('放大')}<input id="zoom" data-field="zoom" type="range" min="100" max="500" value="${Math.round(cut.zoom * 100)}"></label><p class="soft">${T('在圖上拖曳可以移動，滾輪可以縮放。用鍵盤也行：方向鍵移動，＋、－縮放。{0}', cut.holes ? T('透明的地方已補上底色。') : '')}</p>` : ''}
  <div class="row-buttons"><button data-do="picture">${b.picture || editing ? T('換一張圖片') : T('選自己的圖片')}</button>${editing ? `<button data-do="centre">${T('擺回中間')}</button>` : ''}${b.picture || editing ? `<button data-do="usual">${T('換回預設圖示')}</button>` : ''}</div>
  <p class="soft">${T('{0}圖片只存在這台電腦，匯出乾淨設定檔時不會包含（整套備份會包含）。', b.picture && !editing ? T('想重新裁切，請再選一次原圖。') : T('支援靜態圖片（最大 {0} MB）與單鍵動圖 GIF（最大 1.5 MB，會直接在按鍵上播放動畫）。', MAX_FILE_MB))}</p><p id="sent" role="status"></p><div class="row-buttons"><button id="resend" data-do="resend" hidden>${T('再送一次')}</button></div>`;
  part.append(file); box.append(part); if (!way) renderStyle(box, b, id);
  if (editing) { showCut(); wireCut($('cut'), () => cut, cutChanged); $('zoom').oninput = event => { zoomCut(cut, event.target.value / 100); cutChanged(); }; }
  showSent();
}
const BACKS = [['', T('自動')], ['b3261e', T('紅')], ['c2570c', T('橘')], ['a37500', T('黃')], ['2e7d32', T('綠')], ['00798a', T('青')], ['1e55b3', T('藍')], ['6a35b8', T('紫')], ['ad1f66', T('粉紅')], ['4a4d57', T('灰')], ['000000', T('黑')]];
/** The icon, the colour behind it and how the name is written. */
function renderStyle(box, b, id) {
  const { icon: own, back = '', size = '', place = '' } = b.style || {}, part = make('details', { className: 'block', id: 'style', open: hasStyle(b.style) || renderStyle.open === id });
  const row = (key, now, title, choices) => `<h3>${title}</h3><div class="seg" role="group" aria-label="${title}">${choices.map(([value, text]) => `<button data-do="style:${key}:${value}" aria-pressed="${now === value}">${text}</button>`).join('')}</div>`;
  part.innerHTML = `<summary>${T('圖示、底色和文字')}</summary>${b.picture ? '' : `<h3>${T('底色')}</h3><div class="swatches" role="group" aria-label="${T('底色')}">${BACKS.map(([color, text]) => `<button data-do="style:back:${color}" aria-pressed="${back === color}" aria-label="${text}" title="${text}"><svg width="30" height="30" aria-hidden="true"><circle cx="15" cy="15" r="13" fill="${color ? `#${color}` : 'url(#g-rainbow)'}" stroke="#fff5"/></svg></button>`).join('')}<label title="${T('自己選')}">${T('自己選')}<input id="style-back" type="color" value="#${back || '1e55b3'}"></label></div>`}
    ${row('place', place, T('名字放哪裡？'), [['', T('下面')], ['top', T('上面')], ['only', b.picture ? T('正中間') : T('只有字')]])}${row('size', size, T('字多大？'), [['small', T('小')], ['', T('適中')], ['large', T('大')]])}
    ${nameOn(b) ? '' : `<p class="soft">${T('現在沒有顯示名字；要顯示，請勾選上面的「在圖上顯示名字」。')}</p>`}${b.picture || place === 'only' ? '' : `<h3>${T('圖示')}</h3><div class="icons" role="group" aria-label="${T('圖示')}"><button data-do="style:icon:" aria-pressed="${!own}">${T('自動')}</button>${Object.keys(ICONS).map(name => `<button data-do="style:icon:${name}" aria-pressed="${own === name}" aria-label="${name}" title="${name}">${iconChip(name, back ? 'white' : blockOf(b.action)?.color || 'white', 34)}</button>`).join('')}</div>`}
    <div class="row-buttons">${hasStyle(b.style) ? `<button data-do="unstyle">${T('全部回到自動')}</button>` : ''}${parseCid(id).model === 'M4315' ? `<button data-do="styleall">${T('這一頁每顆都用這個底色和字')}</button>` : ''}</div>`;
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
const contentOf = (p, id) => { const { model, index } = parseCid(id); return structuredClone({ model, bindings: p.bindings.filter(b => b.model === model && b.control_index === index), face: model === 'M4315' && p.key_faces?.find(f => f.slot === index)?.face || '', account: model === 'M4315' ? p.key_faces?.find(f => f.slot === index)?.account : undefined }); };
const isEmpty = content => !content.bindings.length && !content.face;
function putContent(p, id, content) {
  const { model, index } = parseCid(id);
  p.bindings = [...p.bindings.filter(b => b.model !== model || b.control_index !== index), ...content.bindings.map(b => ({ ...structuredClone(b), control_index: index }))];
  if (model === 'M4315') { const faces = withFace(p.key_faces, index, content.face, content.account); if (faces.length) p.key_faces = faces; else delete p.key_faces; }
}
function moveKey(from, to, copies) {
  change(next => { const p = pageOf(next), one = contentOf(p, from), other = contentOf(p, to); putContent(p, to, one); if (!copies) putContent(p, from, other); }, { raw: true });
  if (ui.view === 'control') { ui.sel = to; renderPanel(); } refreshValues();
  toast(copies ? T('{0}複製到{1}了，按「復原」可以改回來', controlName(from), controlName(to)) : T('{0}和{1}互換了，按「復原」可以改回來', controlName(from), controlName(to)));
}
function copyControl(id) { const content = contentOf(page(), id); if (isEmpty(content)) return toast(T('這顆還沒有設定，沒有東西可以複製')); clip = content; toast(T('複製了「{0}」，點另一顆再按「貼上」；也可以換到別頁或別組再貼', content.bindings[0]?.label || controlName(id))); renderPanel(); }
function pasteControl(id) {
  if (!clip) return toast(T('還沒有複製任何一顆')); if (clip.model !== parseCid(id).model) return toast(T('這是從{0}複製的，只能貼到同一種模組', MODULES[clip.model].name));
  change(next => putContent(pageOf(next), id, clip), { raw: true }); renderPanel(); refreshValues(); toast(T('貼到{0}了', controlName(id)));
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
      if (id === 'M131E:0' && page().dial) change(next => { setDialPages(pageOf(next), []); });
      change(next => editBinding(next, id, b => { b[parseCid(id).way ? 'moved_picture' : 'picture'] = name; }), { always: true });
      lastDeck = ''; refresh(); renderPanel();
      toast(T('已上傳單鍵動圖（GIF），會在按鍵上自動播放！'));
      return;
    } catch (error) { return toast(T('動圖上傳失敗：{0}', error.detail || error.message)); }
  }
  try { const opened = await openPicture(file); if (pictured() !== id || !find(id)) return; cut = Object.assign(opened, { id, page: pageId(), step: `picture:${++choosePicture.count}` }); }
  catch (error) { return toast(error.message); }
  // Whoever chooses a picture for the dial wants to see it.
  if (id === 'M131E:0' && page().dial) change(next => { setDialPages(pageOf(next), []); });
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
  mine.saving = work().catch(error => { mine.busy = false; mine.error = T('圖片沒有存成功。{0}', error.detail || error.message); }).finally(() => { mine.saving = null; if (mine.busy && cut === mine) saveCut(); showSent(); });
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
const LEDS = [['ff0000', T('紅色')], ['ff5a00', T('橘色')], ['ffc800', T('黃色')], ['00ff30', T('綠色')], ['00d8ff', T('青色')], ['0040ff', T('藍色')], ['7a00ff', T('紫色')], ['ff1478', T('粉紅色')], ['ffffff', T('白色')]];
const rgbOf = hex => [0, 2, 4].map(i => parseInt(hex.replace('#', '').slice(i, i + 2), 16));
const GLOWS = [['steady', T('固定一色')], ['breathing', T('呼吸')], ['cycling', T('慢慢變色')], ['rainbow', T('七彩')], ['by_temperature', T('跟溫度變色')], ['by_volume', T('跟音量變色')]];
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
  box.innerHTML = head(T('底座燈光'), T('選一個顏色，或讓它跟著電腦溫度、音量自動變色。點圖上底座邊緣的燈條，也會回到這裡。')) + '<div id="base-light-box" class="block"></div><div id="alerts" class="block"></div>';
  renderLight($('base-light-box'), 'M0064:0'); renderAlerts(); if (!alerts) quietly(loadAlerts());
}
/* What else the strip around the base can tell. */
let alerts;
async function loadAlerts() { [alerts, ai] = await Promise.all([api('alerts'), api('ai')]); renderAlerts(); }
function renderAlerts() {
  const box = $('alerts'); if (!box) return; if (!alerts) { box.innerHTML = `<h3>${T('用燈光提醒我')}</h3><p>${T('讀取中…')}</p>`; return; }
  const row = (name, title, what, color) => `<div class="alert"><label class="check"><input type="checkbox" data-alert="${name}" ${alerts[name] ? 'checked' : ''}><span><b>${title}</b><small>${what}</small></span></label>${color ? `<button class="small" data-do="alert:${name}" aria-label="${title}${T('：')}${T('試亮 5 秒')}">${T('試亮')}</button>` : ''}</div>`;
  const read = ai && Object.values(ai.on).some(Boolean), strip = lightOf('M0064', 0), off = strip && !manyColours(strip) && hexOf(strip) === '#000000';
  box.innerHTML = `<h3>${T('用燈光提醒我')}</h3><p>${T('有事時底座的燈條會變色，慢慢一亮一暗；沒事就是你上面選的燈光。')}</p>${off ? `<p class="tip">${T('底座的燈現在是關的，所以不會亮起來提醒。')}</p>` : ''}
  ${row('waiting', T('Claude Code 在等我回答'), T('紫色，直到你回答為止'), 1)}
  ${row('finished', T('Claude Code 或 Codex 做完了'), T('綠色，亮 20 秒'), 1)}
  ${row('low', T('AI 額度快用完'), T('橘色，亮 1 分鐘；每個額度掉到門檻時提醒一次'), 1)}
  ${alerts.low ? `<label class="field">${T('剩多少時提醒？')}<select id="alert-below">${[...new Set([5, 10, 20, 30, alerts.below])].sort((a, b) => a - b).map(n => `<option value="${n}" ${n === alerts.below ? 'selected' : ''}>${n}%</option>`).join('')}</select></label>${read ? '' : `<p class="tip">${T('還沒開啟讀取 AI 額度，所以現在不會提醒。')}</p><div class="row-buttons"><button data-do="view:ai">${T('去開啟 AI 額度')}</button></div>`}` : ''}
  ${row('timer', T('倒數計時結束'), T('紅色閃爍，所有模組的燈一起閃'))}
  <p class="soft">${T('Codex 在等你核准時，它的紀錄裡看不出來，所以只能提醒做完了。裝置的燈關掉時不會提醒。')}</p>`;
  const save = async more => { try { alerts = await api('alerts', 'PUT', { ...alerts, ...more }); } catch (error) { toast(error.detail || error.message); } renderAlerts(); };
  for (const input of box.querySelectorAll('[data-alert]')) input.onchange = async () => { await save({ [input.dataset.alert]: input.checked }); box.querySelector(`[data-alert="${input.dataset.alert}"]`)?.focus(); };
  if ($('alert-below')) $('alert-below').onchange = event => save({ below: Number(event.target.value) });
}
function renderLight(box, id) {
  const { model, index } = parseCid(id), light = lightOf(model, index), many = manyColours(light), now = many ? '' : hexOf(light), effect = light?.effect || 'steady', off = now === '#000000', own = now && !off && !LEDS.some(([hex]) => `#${hex}` === now);
  const dot = (hex, ring) => `<svg width="30" height="30" viewBox="0 0 30 30" aria-hidden="true"><circle cx="15" cy="15" r="12" fill="#${hex}"${ring ? ' stroke="#fff" stroke-width="2.5"' : ''}/></svg>`;
  const hint = !light
    ? T('「不指定」就是不去管它，燈照模組自己的方式亮，剛接上電時通常就是七彩變化。想確定是七彩，請選「七彩」。')
    : effect === 'by_temperature'
      ? T('跟著 CPU／GPU 最高溫度自動變色：低溫藍色 → 正常綠色 → 偏熱橘色 → 高溫紅色。')
      : effect === 'by_volume'
        ? T('跟著電腦音量自動變色：靜音紅色、低音量綠色、中音量青色、高音量橘紅色。')
        : many
          ? T('顏色由模組自己輪流變，不用選。')
          : T('每一組按鍵可以有自己的燈光，換組時會跟著變。');
  box.innerHTML = `<h3 id="light-title">${T('燈光')}</h3><div class="tiles faces" role="group" aria-labelledby="light-title"><button class="tile" data-do="led:none" aria-pressed="${!light}">${T('不指定')}</button>${GLOWS.map(([name, text]) => `<button class="tile" data-do="glow:${name}" aria-pressed="${!!light && !off && effect === name}">${text}</button>`).join('')}<button class="tile" data-do="led:off" aria-pressed="${off}">${T('關燈')}</button></div>
  ${many ? '' : `<div class="leds" role="group" aria-label="${T('燈光顏色')}">${LEDS.map(([hex, name]) => `<button data-do="led:${hex}" aria-label="${name}" title="${name}" aria-pressed="${now === `#${hex}`}">${dot(hex, now === `#${hex}`)}</button>`).join('')}<label class="${own ? 'on' : ''}" title="${T('自己調顏色')}"><input id="led-pick" type="color" aria-label="${T('自己調顏色')}" value="${now && !off ? now : '#ffb057'}"></label></div>`}
  <p class="soft">${hint}</p>${model === 'M0064' ? '' : `<div class="row-buttons"><button data-do="leds">${model === 'M005S' ? T('{0} 根都一樣', MODULES[model].count) : T('{0} 顆都一樣', MODULES[model].count)}</button></div>`}`;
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
const secondsText = seconds => T('{0} 秒', Math.round(seconds * 10) / 10);
function renderWall(box) {
  const all = wall?.walls || [], full = all.length >= (wall?.limits.walls ?? 8), panel = wallPanel(), choice = (whole, text) => `<button data-do="wallfit:${whole ? 'whole' : 'fill'}" aria-pressed="${film?.whole === whole}">${text}</button>`, times = [[10, T('10 秒')], [30, T('30 秒')], [60, T('1 分鐘')], [300, T('5 分鐘')], [1800, T('30 分鐘')]];
  const pick = (id, text, now, never) => `<label class="field">${text}<select id="${id}">${[...times, ...(now && !times.some(([n]) => n === now) ? [[now, T('{0} 秒', now)]] : []), ['', never]].map(([n, words]) => `<option value="${n}" ${n === (now ?? '') ? 'selected' : ''}>${words}</option>`).join('')}</select></label>`;
  const follow = item => `<label class="field">${T('什麼時候播？')}<select data-wallpage="${item.id}"><option value="">${T('每一組按鍵都播')}</option>${setsOf(config).map(p => `<option value="${esc(p.id)}" ${p.id === item.page ? 'selected' : ''}>${T('只在「{0}」這組', esc(pageName(p)))}</option>`).join('')}${item.page && !config.profiles.some(p => p.id === item.page) ? `<option value="${esc(item.page)}" selected>${T('那一組已經刪掉了，不會播')}</option>` : ''}</select></label>`;
  box.innerHTML = head(T('十五屏拼圖牆'), T('圖片或影片拼滿 15 個按鍵螢幕，最多放 8 面，會輪流播。按任一顆鍵，就回到平常的按鍵圖示。')) +
    (panel ? '' : `<p class="tip">${T('15 鍵螢幕還沒接上。可以先做好，接上後就會出現。')}</p>`) +
    (making ? `<div class="block"><h3 id="making-text" role="status">${esc(making.text)}</h3><progress id="making" max="1" value="${making.part}" aria-label="${T('進度')}"></progress><div class="row-buttons"><button data-do="wallstop">${T('停止')}</button></div><p class="soft">${T('做好之前請不要關掉這個畫面。')}</p></div>`
      : film ? `<div class="block"><h3>${T('怎麼裁？')}</h3><canvas id="wall" tabindex="0" role="img" aria-label="${T('拼圖牆預覽。用方向鍵移動，加號放大，減號縮小')}"></canvas><div class="seg" role="group" aria-label="${T('怎麼放')}">${choice(false, T('填滿裁切'))}${choice(true, T('完整放入'))}</div>
      <label class="field">${T('放大')}<input id="wall-zoom" type="range" min="100" max="500" value="${Math.round(film.zoom * 100)}"></label>${film.seconds > MAX_SECONDS ? `<label class="field">${T('從第')} <span id="wall-from">${secondsText(film.start)}</span>${T('開始')}<input id="wall-start" type="range" min="0" max="${Math.floor(film.seconds - 1)}" step="0.5" value="${film.start}"></label>` : ''}
      ${film.seconds ? `<h3 id="wall-speed">${T('每秒幾張？')}</h3><div class="seg" role="group" aria-labelledby="wall-speed">${SPEEDS.map(n => `<button data-do="wallspeed:${n}" aria-pressed="${film.speed === n}">${T('{0} 張', n)}</button>`).join('')}</div><p class="soft">${T('張數越多越順，電腦也要多做一點事。一般用 15 張就好。')}</p>` : ''}
      <p class="soft">${T('已經自動置中裁好，可以在圖上拖曳調整。{0}{1}{2}', film.seconds ? T('會放 {0}，然後重複。', secondsText(framesOf(film) * delayOf(film) / 1000)) : '', film.converted ? T('這段影片已自動轉換格式。') : '', film.stuck ? T('這個瀏覽器讀不了會動的圖，只用第一張畫面。') : '')}</p>
      <div class="row-buttons"><button class="main" data-do="wallput" ${connected ? '' : 'disabled'}>${T('放到 15 個螢幕')}</button><button data-do="wallcentre">${T('擺回中間')}</button><button data-do="wallfile">${T('換一個檔案')}</button><button data-do="wallclose">${T('取消')}</button></div></div>`
        : `${all.length ? `<div class="block"><p role="status">${wall.showing ? T('正在播放「{0}」。', esc(all.find(w => w.id === wall.showing)?.name)) : wall.on ? wall.idle_seconds ? T('現在顯示按鍵圖示，停手一會兒就會自動播放。') : T('現在顯示按鍵圖示。') : T('已停用，螢幕只顯示按鍵圖示。')}</p><div class="row-buttons">${wall.showing ? `<button class="main" data-do="wall:icons">${T('回到按鍵圖示')}</button>` : ''}<button data-do="wall:settings">${wall.on ? T('全部停用') : T('重新啟用')}</button></div>
      ${pick('wall-idle', T('按過按鍵後，多久再播？'), wall.idle_seconds, T('不要自動播'))}${all.length > 1 ? pick('wall-change', T('多久換下一面？'), wall.change_seconds, T('不要自動換')) : ''}</div>
      ${all.map(item => `<div class="card"><h3>${esc(item.name)}</h3><canvas class="wall-cover" data-cover="${item.id}" role="img" aria-label="${esc(item.name)}"></canvas><p>${wall.showing === item.id ? T('正在播放。') : ''}${item.frames > 1 ? T('長度 {0}，每秒 {1} 張。', secondsText(item.frames * item.delay_ms / 1000), Math.round(1000 / item.delay_ms)) : T('一張圖片。')}</p>${panel && item.turns !== panel.turns ? `<p class="tip warn">${T('15 鍵螢幕後來轉了方向，這一面會是歪的。請移除後重新選一次檔案。')}</p>` : ''}${follow(item)}<div class="row-buttons">${wall.showing === item.id ? '' : `<button data-do="wall:show:${item.id}">${T('現在播放')}</button>`}<button class="danger" data-do="wall:remove:${item.id}">${T('移除')}</button></div></div>`).join('')}` : ''}
      <div class="block"><h3>${all.length ? T('再加一面') : T('選圖片或影片')}</h3>${full ? `<p>${T('已經放滿了，請先移除一面。')}</p>` : ''}<div class="row-buttons"><button ${all.length ? '' : 'class="main"'} data-do="wallfile" ${connected && !full ? '' : 'disabled'}>${T('選圖片或影片')}</button></div>
      <ul class="bullets soft"><li>${T('會自動裁成螢幕的比例，也可以自己調整位置。')}</li><li>${T('影片最長 {0} 秒、沒有聲音，會一直重複。每秒可選 {1} 張；以前放的影片要重新選一次檔案才會變順。', MAX_SECONDS, SPEEDS.join(T('、')))}</li><li>${T('MP4、MOV、WebM、GIF 直接可用；WMV、AVI 等會自動轉換。少數沒有解碼器的影片轉不了，會告訴你。')}</li><li>${T('第一下按鍵只會叫回圖示，再按一次才執行動作。旋鈕和滾輪不受影響。')}</li><li>${T('每個螢幕只有 72 × 72 點，字太小會看不清楚。')}</li></ul></div>`) +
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
const stopped = () => Object.assign(Error(T('已停止')), { stopped: true });
/** Has Windows make an MP4 of a film that the browser cannot play. */
async function convertFilm(file, mine) {
  const piece = 2 * 1048576, go = () => { if (making !== mine) throw stopped(); };
  try {
    const { source } = await api('wall/source', 'POST', { name: file.name, size: file.size });
    for (let at = 0; at < file.size; at += piece) {
      go(); progress(mine, T('正在把影片交給 Windows 轉換…'), at / file.size / 2);
      const response = await fetch(`${API_BASE}/api/wall/source/${source}/${at}`, { method: 'PUT', headers: { 'Content-Type': 'application/octet-stream' }, body: file.slice(at, at + piece) });
      if (!response.ok) throw Object.assign(Error(), { detail: (await response.json()).error });
    }
    progress(mine, T('正在自動轉換格式…'), .6);
    for (;;) {
      go(); const { state, error } = await api(`wall/source/${source}`); if (state === 'failed') throw Object.assign(Error(), { detail: error }); if (state === 'ready') break;
      await new Promise(done => setTimeout(done, 400));
    }
    return await (await fetch(`${API_BASE}/api/wall/source/${source}/film`)).blob();
  } finally { quietly(api('wall/source/done', 'POST', {})); }
}
async function chooseWall(file) {
  if (!file || !connected || making) return;
  closeFilm(); const mine = making = { text: T('正在打開…'), part: 0 }; renderPanel(true);
  try { const opened = await openWall(file, wallTurns(), one => convertFilm(one, mine)); if (making !== mine) return opened.close(); film = opened; }
  catch (error) { if (!error.stopped) toast(error.detail || error.message || T('這個檔案打不開')); }
  finally { if (making === mine) making = null; if (ui.view === 'wall') renderPanel(true); }
  playFilm();
}
async function putWall() {
  if (!film || making || !connected) return;
  const mine = making = { text: T('正在切成 15 格…'), part: 0 }, source = film; clearInterval(source.timer); source.video?.pause(); renderPanel(true);
  try {
    const { upload } = await api('wall/begin', 'POST', { name: source.name, frames: framesOf(source), delay_ms: delayOf(source), turns: source.turns });
    const done = await makeWall(source, { draw: canvas => drawCut(canvas, source), send: tiles => api('wall/tiles', 'POST', { upload, tiles }), progress: (n, all) => progress(mine, T('正在切成 15 格…{0}', all > 1 ? T('第 {0} 張，共 {1} 張', n, all) : ''), n / all), go: () => making === mine });
    if (!done) return;
    wall = await api('wall/finish', 'POST', { upload }); making = null; closeFilm(); covers.delete(wall.showing); await loadWall(true); toast(T('放好了，請看 15 鍵螢幕'));
  } catch (error) { toast(T('沒有放成功。{0}', error.detail || error.message)); }
  finally { if (making === mine) making = null; if (film) playFilm(); if (ui.view === 'wall') renderPanel(true); }
}

/* ---------- how bright the screens are ---------- */
async function loadBright() { bright = await api('brightness'); if (ui.view === 'bright' && !trying()) renderPanel(); }
function renderBright(box) {
  if (!bright) { box.innerHTML = head(T('螢幕亮度'), T('正在問螢幕…')); return; }
  const now = bright.modules || { keys: 100, dial: 100, dim_after_seconds: null, dim_to: 10 }, level = bright.computer.length ? Math.round(bright.computer.reduce((sum, n) => sum + n, 0) / bright.computer.length) : null, slider = (id, text, value, min) => `<label class="field">${text}&emsp;<output id="${id}-text">${value}%</output><input class="slider" id="${id}" type="range" min="${min}" max="100" value="${value}"></label>`;
  const waits = [['', T('不要自動變暗')], [60, T('1 分鐘')], [300, T('5 分鐘')], [600, T('10 分鐘')], [1800, T('30 分鐘')], [3600, T('1 小時')]]; if (now.dim_after_seconds && !waits.some(([n]) => n === now.dim_after_seconds)) waits.push([now.dim_after_seconds, T('{0} 秒', now.dim_after_seconds)]);
  box.innerHTML = head(T('螢幕亮度和方向'), T('每一組按鍵都一樣。')) + `<div class="card"><h3>${T('MasterHUB 的螢幕')}</h3>${slider('light-keys', T('15 鍵螢幕'), now.keys, 1)}${slider('light-dial', T('螢幕旋鈕'), now.dial, 1)}
    <label class="field">${T('多久沒用就變暗？')}<select id="light-after">${waits.map(([n, text]) => `<option value="${n}" ${n === (now.dim_after_seconds ?? '') ? 'selected' : ''}>${text}</option>`).join('')}</select></label>${now.dim_after_seconds ? slider('light-dim', T('變暗到'), now.dim_to, 1) + `<p class="soft">${T('碰任何一顆按鍵、旋鈕、滾輪或推桿就會亮回來，那一下也照樣有作用。')}</p>` : ''}<label class="check"><input id="light-away" type="checkbox" ${bright.dark_when_away ? 'checked' : ''}>${T('電腦鎖定、睡眠或螢幕關掉時，裝置的螢幕和燈也關掉')}</label><p class="soft">${T('回來就自動恢復。想自己關，可以把「關掉裝置的螢幕和燈」放到一顆按鍵上，碰任何一顆就回來。')}</p>${bright.modules ? '' : `<p class="soft">${T('還沒設定過，現在是裝置自己的亮度。你一調整，之後就照這裡的。')}</p>`}</div>
    <div class="card"><h3>${T('電腦的螢幕')}</h3>${level === null ? `<p>${T('這台電腦的螢幕不讓程式調亮度，請用螢幕上的按鈕。')}</p>` : slider('light-computer', bright.computer.length > 1 ? T('{0} 個螢幕一起', bright.computer.length) : T('亮度'), Math.max(5, level), 5)}<p class="soft">${T('也可以讓旋鈕、滾輪、推桿或按鍵來調：點圖上的那一顆，選「電腦螢幕亮度」。')}</p></div>${HAS_SCREEN.map(turnBox).join('')}`;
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
const heardAt = ({ kind, value, model }) => kind === 'press' ? T('按下') : kind === 'long_press' ? T('長按') : kind === 'double_press' ? T('連按兩下') : kind === 'hold_turn' ? value > 0 ? T('按住右轉') : T('按住左轉') : kind === 'slide' ? T('推到 {0}%', value) : model === 'M032LE' ? value > 0 ? T('往上滾') : T('往下滾') : value > 0 ? T('往右轉') : T('往左轉');
function showHeard() {
  const last = activity.events[0], { volume } = activity, fresh = last && last.ago_ms < 20000, parts = [];
  if (fresh) {
    const id = cid(last.model, last.control_index), text = last.text.startsWith('switched profile to ') ? T('已換到「{0}」', pageName(config.profiles.find(p => p.id === config.active_profile_id))) : last.text;
    parts.push(`${native ? T('剛才收到') : T('虛擬引擎剛才收到')}${T('：')}${MODULES[last.model]?.name || ''}${controlName(id) === MODULES[last.model]?.name ? '' : T('的{0}', controlName(id))}${heardAt(last)}${T('。')}${last.label ? last.label + T('：') : ''}${text}`);
  }
  if (volume && !(fresh && last.text.includes(T('電腦音量 {0}%', volume.percent)))) parts.push(T('電腦音量 {0}%{1}', volume.percent, volume.muted ? T('（靜音）') : ''));
  const text = parts.join('\u2003|\u2003'), box = $('heard'); if (box.textContent !== text) box.textContent = text;
  box.hidden = !text; box.classList.toggle('bad', !!fresh && !last.ok);
  if (fresh && last.number !== showHeard.last) { showHeard.last = last.number; if (last.text.startsWith('switched profile to ')) look(false); }
}
/** A sequence that the engine runs on its own can be stopped here too. */
function showPlaying() {
  const { playing, ended } = activity, box = $('playing'), text = playing ? T('正在執行「{0}」', playing.name) : '';
  if (box.dataset.text !== text) { box.dataset.text = text; box.innerHTML = text ? `<span>${esc(text)}</span><button data-do="halt">${T('停止')}</button>` : ''; box.hidden = !text; }
  if (ended && showPlaying.last !== undefined && ended.number !== showPlaying.last) toast(`${T('「{0}」', ended.name)}${ended.text}`);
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
  if (way && model === 'M131E') begin(way);
  if (way && model === 'M131E' && b) { const mine = flash = { id: cid(model, 0), way, level }; setTimeout(() => { if (flash === mine) { flash = null; paintDeck(); } }, 1500); }
  if (way === 'press' && several(id)) { const { index } = parseCid(id), p = rawPage(); (pc.uses ??= {})[useKey(p.id, model, index)] = (usesOn(p)(model, index) + 1) % modesOf(p.bindings, model, index); return done(T('旋鈕現在是「{0}」', find(cid(model, index))?.label || '')); }
  if (looping?.id === id) { looping = null; return done(T('停下來了')); }
  if (!b) return done(way ? T('{0}還沒設定', wayName(model, way)) : T('這顆還沒設定'));
  if (awaiting(b)) return done(T('匯入的設定還沒允許，不會執行'));
  pc.page = pageId();
  let whole = b.action; if (whole.type === 'alternate') { const turn = `${pageId()}|${id}`; pc.second ??= {}; whole = (pc.second[turn] = !pc.second[turn]) ? whole.first : whole.second; }
  const act = action => { const result = simulate(action, pc, config, at); if (level && flash) { const number = Number(result.text.match(/(\d+)%$/)?.[1]); if (!Number.isNaN(number)) flash.reading = levelReading(level === 'volume' ? T('音量') : T('亮度'), number); } if (result.page && trying()) pc.page = ui.tryPage = result.page; done(result.text); return result; }, home = () => { const p = page(); if (trying() && mine === run && model === 'M4315' && p?.page_of && p.back_to_first && !actionsIn(b.action, config.snippets).some(a => /^(switch_profile|key_page)$/.test(a.type))) { ui.tryPage = p.page_of; refresh(); } };
  if (!b.action.steps) { act(whole); return home(); }
  if (!b.action.steps.length) return done(T('還沒有步驟'));
  const me = looping = { id }, over = () => mine !== run || looping !== me, steps = unpack(b.action.steps, config.snippets), rounds = [{ first: 0, left: b.action.repeat ?? 1 }];
  for (let at = 0; ; at++) {
    const step = steps[at];
    if (!step || step.repeat_end) {
      const round = rounds.at(-1); if (round.left !== 1) { if (round.left) round.left--; at = round.first - 1; } else { rounds.pop(); if (!step) break; }
      if (round.left !== 1 || step) await new Promise(go => setTimeout(go, 10));
    } else if (step.repeat !== undefined) rounds.push({ first: at + 1, left: step.repeat });
    else if (step.action) { if (act(step.action).stop) break; await new Promise(go => setTimeout(go, 350)); }
    else if (step.input) { done(T('{0}（只是示範）', stepText(step, config))); await new Promise(go => setTimeout(go, 350)); }
    else { done(waitText(step.delay_ms)); await new Promise(go => setTimeout(go, step.delay_ms)); }
    if (over()) return;
  }
  looping = null;
  home();
}
function renderTry(box) {
  const meters = Object.entries(pc.volumes).map(([name, value]) => `<div class="meter">${icon(name === T('螢幕亮度') ? 'brightness-set' : name === T('麥克風') ? (pc.muted[name] ? 'mic-off' : 'mic') : pc.muted[name] ? 'volume-x' : 'volume-2', 19)}<span>${esc(name)}</span><progress max="100" value="${value}" aria-label="${esc(name)}${name === T('螢幕亮度') ? '' : T('音量')}"></progress><em>${pc.muted[name] ? T('靜音') : `${value}%`}</em></div>`).join('');
  const flag = (on, yes, no) => `<span class="${on ? 'on' : ''}">${on ? yes : no}</span>`;
  box.innerHTML = head(T('試按中'), T('左邊的按鍵可以按、旋鈕可以轉。下面是模擬的電腦，不會動到你真正的電腦。'), '') + (trayPaused || protectedMode ? `<p class="tip warn">${T('現在真的按下按鍵不會有反應，因為控制暫停了或開著編輯保護。這裡先當作可以用。')}</p>` : '') +
    `<div class="pc">${meters}<div class="flags">${flag(pc.playing, T('正在播放'), T('沒在播放'))}${flag(pc.live, T('直播中'), T('沒在直播'))}${flag(pc.record, T('錄影中'), T('沒在錄影'))}${pc.scene ? `<span>${T('場景：{0}', esc(pc.scene))}</span>` : ''}${pc.output ? `<span>${T('聲音從：{0}', esc(pc.output))}</span>` : ''}</div>${pc.note ? `<p class="note">${esc(pc.note)}</p>` : ''}</div>
    <div class="block"><h3>${T('剛剛發生')}</h3><ul class="log" aria-live="polite">${log.map(l => `<li><b>${esc(l.who)}</b>${esc(l.text)}</li>`).join('') || `<li>${T('<b>按鍵</b>點一下')}</li><li>${T('<b>旋鈕、滾輪</b>上下拖曳，或停在上面滾滑鼠')}</li><li>${T('<b>按住再轉</b>按著 Shift 再拖曳')}</li><li>${T('<b>推桿</b>上下拖曳')}</li>`}</ul></div><button class="main wide" data-do="mode:edit">${icon('pen-line', 18)}${T('回去改設定')}</button>`;
}
function turn(id, step, held) { if (held && !find(`${id}:hold_increase`) && !find(`${id}:hold_decrease`)) held = false; turns[id] = (turns[id] || 0) + step; paintDeck(); runBinding(`${id}:${held ? 'hold_' : ''}${step > 0 ? 'increase' : 'decrease'}`); }
/** A click on a control. Rollers cannot be pressed. */
function press(id) { const ways = WAYS[parseCid(id).model]; if (!ways) runBinding(id); else if (ways.includes('press')) runBinding(`${id}:press`); else toast(T('滾輪要上下拖曳，或停在上面滾滑鼠')); }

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
    if (!drag) return; const { id, model, started, spare, moved, at, key, to } = drag; drag = null; document.body.classList.remove('dragging'); $('ghost').hidden = true; delete $('say').dataset.seat;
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
    const id = hitAt(event), target = event.target, enter = event.key === 'Enter' || event.key === ' ', rotate = event.key.toLowerCase() === 'r' && !event.ctrlKey && !event.metaKey && !event.altKey;
    if (target.dataset?.off && enter) { event.preventDefault(); return takeOff(target.dataset.off); }
    if (target.dataset?.do && enter && target.closest('.strip')) { event.preventDefault(); return DO.view('base-light'); }
    if (target.dataset?.do && enter && target.closest('.usb')) { event.preventDefault(); return DO.usb(target.dataset.do.split(':')[1]); }
    if (target.dataset?.turn && enter) { event.preventDefault(); return DO.rotate(target.dataset.turn); }
    const way = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[event.key];
    if (target.dataset?.hold) {
      const model = target.dataset.hold;
      if (event.key === 'Delete' || event.key === 'Backspace') { event.preventDefault(); takeOff(model); }
      if (rotate) { event.preventDefault(); DO.rotate(model); }
      if (way || enter) { event.preventDefault(); DO.place(model); if (way) stepPlace(way); }
      return;
    }
    if (target.id === 'placer') { if (way) { event.preventDefault(); stepPlace(way); } if (enter) { event.preventDefault(); putDown(ui.placing, place); } if (rotate) { event.preventDefault(); DO.rotate(ui.placing); } return; }
    if (!id) return;
    const letter = (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !trying() && event.key.toLowerCase();
    if (letter === 'c') { event.preventDefault(); return copyControl(id); }
    if (letter === 'v') { event.preventDefault(); return pasteControl(id); }
    if (enter) { event.preventDefault(); if (trying()) { if (!event.repeat) press(id); } else DO.select(id); }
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
const names = models => models.map(m => MODULES[m].name).join(T('、'));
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
  if (ui.view !== 'arrange') return;
  const seat = checkSeat(model, [left, top, turn], layout.standing);
  if (drag.at !== 'off') $('landing').innerHTML += drawSeat(model, seat, drag.at);
  $('say').textContent = drag.at === 'off' ? T('放開就是把{0}拿下來', MODULES[model].name) : seatText(seat, drag.at); $('say').dataset.seat = drag.at === 'off' ? '' : seat.state;
}
/** Says what would happen to a module here, and what to do about it. */
const seatText = ({ state, seat }, to) => state === 'ok' ? T('卡得進去，也會通電') : state === 'dry' ? T('卡得進去，但沒通電。{0}就對了，放開會幫你移過去', wayText(wayBetween(seat, to))) : state === 'blocked' ? T('卡不進去，底座的定位柱擋住了。放開會移到最近的正確位置') : T('伸出底座了。放開會移到最近的正確位置');
/** A way between two places in words. */
function wayText({ right, down, turn }) {
  return [turn ? turn === 180 ? T('轉 180 度') : turn === 90 ? T('向右轉 90 度') : T('向左轉 90 度') : '', right ? right > 0 ? T('往右移 {0} 格', right) : T('往左移 {0} 格', -right) : '', down ? down > 0 ? T('往下移 {0} 格', down) : T('往上移 {0} 格', -down) : ''].filter(Boolean).join(T('、'));
}
const placeNote = () => {
  const blocked = inTheWay(layout, ui.placing, place);
  return T('{0}，第 {1} 排、左邊數來第 {2} 格：{3}', turnName(place[2]), place[1] + 1, place[0] + 1, blocked.length ? T('有{0}，放下時會問你要不要交換', names(blocked)) : T('可以放'));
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
  if (!to) return toast(T('{0}現在轉不了：換個方向後，接得上的位置都有別的模組。先拿下旁邊的模組再轉，或按「換位置」，選好方向後和它們交換', name));
  layout.at[model] = to; if (ui.ask) closeAsk();
  layoutChanged(T('{0}現在是{1}{2}', name, turnName(to[2]), to[0] === from[0] && to[1] === from[1] ? '' : T('。原本的位置接不上，已移到最近的空位')));
}
/** Where choosing a place starts: where it is, a free place, or the nearest one that is taken. */
const startPlace = model => layout.shown.includes(model) ? [...layout.at[model]] : freePlace(layout, model) || nearestPlace(layout, model, layout.at[model] || [0, 0, 0]);
function layoutChanged(text) { layoutStored = saveLayout(layout); lastDeck = ''; ui.ask = null; refresh(); renderPanel(); if (text) toast(text); }
/** Puts a module down when the place is free; otherwise says why not and offers to exchange. */
function putDown(model, at) {
  if (inTheWay(layout, model, at).length) { ui.ask = { model, at }; lastDeck = ''; refresh(); $('ask').querySelector('button')?.focus(); return; }
  putOnBase(layout, model, at, connectedModels()); if (ui.placing === model) ui.placing = null;
  layoutChanged(T('{0}放好了{1}', MODULES[model].name, connectedModels().has(model) || !devicesKnown ? '' : T('，只是預覽'))); focusModule(model);
}
function focusModule(model) { $('deckbox').querySelector(ui.view === 'arrange' ? `[data-hold="${model}"]` : `#m-${model} .hit`)?.focus({ preventScroll: true }); }
function takeOff(model) { takeOffBase(layout, model, connectedModels()); if (ui.view === 'module') { ui.placing = ui.module; place = startPlace(ui.module); } layoutChanged(T('{0}拿下來了，收在旁邊', MODULES[model].name)); $('spare').querySelector(`[data-spare="${model}"]`)?.focus({ preventScroll: true }); }
function renderAsk() {
  const box = $('ask'), { ask } = ui; box.hidden = !ask; if (!ask) return;
  const { model, at } = ask, { name } = MODULES[model], { w, h } = sizeOf(model, at[2]), blocked = inTheWay(layout, model, at), trial = exchange(structuredClone(layout), model, at, connectedModels()), room = freePlace(layout, model);
  const html = `<h2>${T('這裡放不下{0}', name)}</h2><p>${T('它要佔 {0} × {1} 格，這個位置已經有「{2}」。{3}', w, h, names(blocked), [trial.moved.length ? T('交換後，{0}會移到別的空位，必要時會轉方向。', names(trial.moved)) : '', trial.off.length ? T('交換後，{0}會先收到旁邊。', names(trial.off)) : ''].join(''))}</p><div class="row-buttons"><button class="main" data-do="exchange">${T('交換')}</button>${room ? `<button data-do="room">${T('放到空位')}</button>` : ''}<button data-do="cancel">${T('不換')}</button></div>`;
  if (box.drawn !== html) { box.innerHTML = html; box.drawn = html; }
}
function closeAsk() { ui.ask = null; $('ask').hidden = true; }
/** Follows what is plugged in and out. Returns what to tell the user. */
function follow(before) {
  const old = JSON.stringify(layout), real = followBase(layout, places, standing, connectedModels()), { placed, noRoom, gone } = settle(layout, connectedModels());
  if (JSON.stringify(layout) !== old) { layoutStored = saveLayout(layout); ui.ask = null; if (ui.placing && layout.shown.includes(ui.placing)) ui.placing = null; }
  const found = [real.changed ? real.moved.length ? T('{0}已照實際的位置和方向擺好', names(real.moved)) : T('底座現在是{0}', layout.standing ? T('直放') : T('橫放')) : '', real.outside.length ? T('{0}伸出底座邊緣，畫面先放在最近的位置', names(real.outside)) : ''];
  if (!before) return found.filter(Boolean).join(T('；'));
  const fresh = list => list.filter(m => !before.has(m)), left = Object.keys(MODULES).filter(m => before.has(m) && !connectedModels().has(m)), joined = Object.keys(MODULES).filter(m => connectedModels().has(m) && !before.has(m) && layout.shown.includes(m));
  return [joined.length ? T('{0}接上了{1}', names(joined), fresh(placed).length ? T('，已放到底座的空位') : '') : '', fresh(noRoom).length ? T('{0}接上了，底座沒有空位，先收在旁邊', names(fresh(noRoom))) : '', left.length ? T('{0}拔掉了{1}', names(left), gone.length ? T('，先收在旁邊') : '') : '', ...found].filter(Boolean).join(T('；'));
}

/* ---------- pages ---------- */
function newPage() {
  let number = config.profiles.length + 1;
  while (config.profiles.some(p => p.id === `page-${number}`)) number++;
  change(next => { next.profiles.push({ id: `page-${number}`, name: T('新的一組 {0}', number), match_process: null, bindings: [] }); next.active_profile_id = `page-${number}`; }, { select: true });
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
  renderPanel(); toast(free ? T('加好了，已放上換頁用的按鍵') : T('加好了。第 {0} 頁的右下角已經有別的功能，請自己放一顆「下一頁」。', pages.length));
}
function dropLeaf() {
  const gone = config.active_profile_id, pages = pagesOf(config, gone), at = pages.findIndex(p => p.id === gone); if (at < 1) return;
  change(next => { next.profiles = next.profiles.filter(p => p.id !== gone); next.active_profile_id = pages[at - 1].id; }, { select: true });
  renderPanel(); toast(T('已刪除第 {0} 頁，按「復原」可以拿回來', at + 1));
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
  $('leaf-tools').innerHTML = `<div class="row-buttons">${pages.length < MAX_PAGES ? `<button data-do="leafadd">${icon('plus', 16)}${T('加一頁')}</button>` : ''}${at > 0 ? `<button class="danger" data-do="leafdrop">${T('刪除第 {0} 頁', at + 1)}</button>` : ''}</div>${pages.length > 1 ? `<label class="check"><input id="leaf-back" type="checkbox" ${page().back_to_first ? 'checked' : ''}>${T('在別頁按完一顆鍵，就自動回第 1 頁')}</label><p class="soft">${T('現在是第 {0} 頁，共 {1} 頁。用畫面上方的數字換頁，裝置會一起換；在裝置上換頁要用「上一頁」「下一頁」的按鍵。', at + 1, pages.length)}</p>` : ''}`;
  if ($('leaf-back')) $('leaf-back').onchange = event => { change(next => { if (event.target.checked) pageOf(next).back_to_first = true; else delete pageOf(next).back_to_first; }); };
  $('page-title').textContent = pageName(p);
  if (document.activeElement !== $('page-name')) $('page-name').value = pageName(p);
  if (document.activeElement !== $('match-process')) $('match-process').value = p.match_process || '';
  $('rule-error').textContent = ''; $('clear-rule').disabled = !p.match_process;
  $('rule-list').replaceChildren(...config.profiles.filter(q => q.match_process).map(q => make('li', {}, make('b', { textContent: q.match_process }), '→', pageName(q))));
  $('page-delete').disabled = only; $('page-delete-note').textContent = only ? T('這是最後一組，不能刪除。') : T('刪掉後，可以按「復原」拿回來。');
  $('test-foreground').disabled = $('leave-foreground').disabled = $('foreground-process').disabled = native || !connected;
}
function saveRule(value) {
  const name = value.trim();
  if (name && !/^[^\\/:*?"<>|]+\.exe$/i.test(name)) return void ($('rule-error').textContent = T('請只填程式的檔名，結尾是 .exe，例如 obs64.exe。'));
  const taken = name && config.profiles.find(p => p.id !== setOf(config, config.active_profile_id) && p.match_process?.toLowerCase() === name.toLowerCase());
  if (taken) return void ($('rule-error').textContent = T('「{0}」已經用了這個程式。請先到那一組取消。', pageName(taken)));
  change(next => { next.profiles.find(p => p.id === setOf(next, next.active_profile_id)).match_process = name || null; }); renderPanel();
}
$('page-name').onchange = () => { const name = $('page-name').value.trim(); if (name) change(next => { next.profiles.find(p => p.id === setOf(next, next.active_profile_id)).name = name === T('我的日常') ? 'Default' : name; }); renderPanel(); };
function dropSet() {
  ui.clearing = null; if (setsOf(config).length < 2) return refresh();
  const gone = setOf(config, config.active_profile_id), name = pageName(config.profiles.find(p => p.id === gone)), used = config.profiles.some(p => setOf(config, p.id) !== gone && p.bindings.some(b => actionsIn(b.action, config.snippets).some(a => a.type === 'switch_profile' && a.profile_id === gone)));
  change(next => { next.profiles = next.profiles.filter(p => p.id !== gone && p.page_of !== gone); next.active_profile_id = next.profiles[0].id; }, { select: true });
  renderPanel(); toast(T('已刪除「{0}」。{1}', name, used ? T('有按鍵原本會換到這一組，現在不會有作用。') : T('按「復原」可以拿回來。')));
}
$('page-delete').onclick = dropSet;
$('match-process').onchange = () => saveRule($('match-process').value);
$('use-obs').onclick = () => saveRule('obs64.exe');
$('use-chrome').onclick = () => saveRule('chrome.exe');
$('clear-rule').onclick = () => saveRule('');
async function foreground(process_name) {
  if (native || busy || !connected) return;
  await settled(); lock(true);
  try { await api('simulate/foreground', 'POST', { process_name }); adopt(await api('config')); $('foreground-result').textContent = T('現在用的是「{0}」', pageName(page())); }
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
  const old = repaired.length && detected ? T('{0}原本的位置接口對不上，已移到最近可用的位置', names(repaired)) : ''; if (old) { repaired = []; layoutStored = saveLayout(layout); }
  const news = follow(before), text = [old, devicesKnown ? news : ''].filter(Boolean).join(T('；')); if (text) toast(text); if (text || news) renderPanel();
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
    $('about-version').textContent = T('版本 {0}，{1}', version, native ? T('實機探索模式') : T('虛擬體驗模式'));
    $('foreground-note').textContent = native ? T('這個功能只有虛擬體驗能用。實機模式會自己看你正在用哪個程式。') : T('假裝換到某個程式，看看會換成哪一組。');
    adopt(data); status(lost ? T('剛才最後一步沒有存到，請再做一次。') : T('設定已載入'), lost); lock(false);
    ({ on_close: onClose } = await api('window')); showRunning();
    await Promise.all([refreshAudio(), refreshIntegrations(), refreshAutostart()]); renderPanel();
  } catch { connected = false; } finally { refresh.started = true; connect.running = false; refresh(); lock(false); }
}
$('reload').onclick = async () => { await settled(); await connect(); if (connected) toast(T('已重新連線。')); };
async function refreshTray() {
  const { summary, device_discovery_available } = await api('tray/state'); trayPaused = summary.paused; refresh.official = summary.official_software_running;
  $('tray-modules').textContent = device_discovery_available ? T('引擎找到 {0} 個裝置（包含底座）', summary.modules_detected) : T('暫時無法確認模組，仍可暫停控制');
  $('tray-official').textContent = summary.official_software_running ? T('官方軟體也在執行，按鍵可能重複反應。') : T('官方軟體沒有在執行。');
  $('tray-toggle').innerHTML = icon(trayPaused ? 'play' : 'pause', 16); $('tray-toggle').append(trayPaused ? T('恢復控制') : T('暫停控制'));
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
  try { await api('tray/command', 'POST', { command: trayPaused ? 'resume' : 'pause' }); await refreshTray(); toast(trayPaused ? T('控制已暫停，所有按鍵已放開。') : T('控制已恢復。')); }
  catch (error) { toast(error.message); } finally { lock(false); refresh(); }
};
$('preview').onchange = async () => {
  const enabled = $('preview').checked; lock(true);
  try { await api('mode', 'POST', { mode: enabled ? 'editing_preview' : 'active' }); protectedMode = enabled; toast(enabled ? T('編輯保護已開啟') : T('編輯保護已關閉，按鍵會執行動作')); }
  catch (error) { $('preview').checked = !enabled; toast(error.message); } finally { lock(false); refresh(); }
};
function renderTest() {
  $('test').disabled = busy || !connected || native || !ui.sel;
  $('test-note').textContent = native ? T('只有虛擬體驗能用。實機模式請直接按裝置上的按鍵。') : ui.sel ? T('把「{0}{1}」送給虛擬引擎處理一次，看它收到什麼。不會動到你的電腦，但可能會切換按鍵組。', controlName(ui.sel), ui.way ? wayName(parseCid(ui.sel).model, ui.way) : '') : T('先在圖上點一顆，再回來測試。不會動到你的電腦。');
}
$('test').onclick = async () => {
  if (native || busy || !connected || !ui.sel) return;
  await settled(); if (!find(acting())) return void ($('result').textContent = T('這顆還沒設定動作。'));
  lock(true);
  const { model, index: control_index } = parseCid(ui.sel), kind = model === 'M005S' ? 'move' : ui.way && ui.way !== 'press' ? 'rotate' : 'press';
  try {
    const result = await api('simulate/event', 'POST', { model, control_index, kind, value: kind === 'move' ? 50 : ui.way === 'decrease' ? -1 : 1 });
    if (result.active_profile_id !== config.active_profile_id) adopt(await api('config'));
    $('result').textContent = result.paused ? T('控制已暫停，按鍵不會執行動作。') : result.preview ? T('已收到。編輯保護中，不執行動作。') : T('{0}\n按鍵已安全釋放。', [...result.outcomes, ...(result.steps || []).map(s => ({ summary: T('第 {0} 步：{1}', s.index + 1, s.summary) }))].map(o => o.summary.startsWith('switched profile to ') ? T('已切換到「{0}」', pageName(page())) : o.summary).join('\n') || T('這顆還沒設定動作'));
  } catch (error) { $('result').textContent = error.detail || error.message; } finally { lock(false); }
};

/* ---------- sharing ---------- */
let importReviewId = null, importGeneration = 0, importSaving = false;
function clearImportReview() { importReviewId = null; $('import-review').hidden = true; $('import-risks').replaceChildren(); }
$('import-open').onclick = () => { if (busy || !connected) return; clearImportReview(); $('import-file').value = ''; $('import-status').textContent = T('尚未選擇設定檔。'); $('import-dialog').showModal(); };
$('import-close').onclick = () => $('import-dialog').close();
$('import-dialog').addEventListener('cancel', event => { if (importSaving) event.preventDefault(); });
$('import-dialog').addEventListener('close', () => { importGeneration++; clearImportReview(); });
$('import-file').onchange = async () => {
  const generation = ++importGeneration;
  clearImportReview();
  const file = $('import-file').files[0];
  if (!file) return;
  if (file.size > 262144) { $('import-status').textContent = T('設定檔太大，請選擇小於 256 KB 的檔案。'); return; }
  $('import-status').textContent = T('正在檢查每顆按鍵…');
  try {
    const data = JSON.parse((await file.text()).replace(/^\uFEFF/, ''));
    const review = await api('profiles/import/inspect', 'POST', data);
    if (generation !== importGeneration || !$('import-dialog').open) return;
    importReviewId = review.review_id;
    const report = review.report;
    $('import-summary').textContent = T('{0} 顆安全按鍵可直接使用；{1} 顆涉及開啟外部程式或控制其他軟體，需要你確認。', report.safe_everyday_count, report.requires_consent_items.length);
    for (const item of report.requires_consent_items) $('import-risks').append(make('li', { textContent: T('「{0}」{1}「{2}」：', item.profile_name, item.position.text, item.label) + item.risks.map(risk => `${risk.step ? T('第 {0} 步：', risk.step) : ''}${risk.action.text}${risk.target ? T('（{0}）', risk.target) : ''}`).join(T('；')) }));
    $('import-ignored').textContent = report.ignored_items.length ? T('{0} 顆重複或無法使用的按鍵會略過。', report.ignored_items.length) : '';
    $('import-status').textContent = T('檢查完成，請在十分鐘內選擇匯入方式。');
    $('import-review').hidden = false;
  } catch { if (generation === importGeneration) $('import-status').textContent = T('無法檢查設定檔，請確認是本程式支援的設定檔後重新選擇。'); }
};
async function commitImport(decision) {
  if (!importReviewId || importSaving || busy || !connected) return;
  const review_id = importReviewId, parts = ['import-safe', 'import-all', 'import-file', 'import-close'];
  importSaving = true; lock(true);
  for (const id of parts) $(id).disabled = true;
  $('import-status').textContent = T('正在加入按鍵組…');
  try {
    await settled();
    const before = snapshot(), result = await api('profiles/import/commit', 'POST', { review_id, decision, conflict_policy: 'rename_on_conflict' });
    confirmed = result.config; config = structuredClone(confirmed); undoStack.push(before); typingKey = null; refresh(); renderPanel(); quietly(sendFaces(config.profiles));
    $('sharing-status').textContent = T('已加入 {0} 組，略過 {1} 顆需確認的按鍵。原本的都還在，可以從按鍵組切換。', result.profiles.length, result.skipped_count);
    $('import-dialog').close();
  } catch { clearImportReview(); $('import-status').textContent = T('未能完成匯入。請重新選擇檔案檢查，再試一次。'); }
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
  try { const result = await api('config/export'); download(result.config, 'masterhub-clean.json'); $('sharing-status').textContent = T('已匯出乾淨設定檔，自動清理 {0} 處不適合分享的內容。自己的圖片不包含在內，別人匯入後會看到預設圖示。分享前請再確認檔案內容。', result.cleaned_count); }
  catch { $('sharing-status').textContent = T('無法產生乾淨設定檔，請重新連線後再試。'); }
  finally { lock(false); }
};
$('backup-export').onclick = async () => {
  if (busy || !connected) return;
  await settled(); lock(true);
  try {
    const res = await api('backup/export');
    const stamp = new Date().toISOString().slice(0, 10);
    download(res.bundle, `masterhub-full-backup-${stamp}.mhbackup`);
    $('backup-status').textContent = T('已匯出整套備份（含 {0} 組按鍵、{1} 張圖片、{2} 個拼圖牆檔）。', res.summary?.profiles || 0, res.summary?.pictures || 0, res.summary?.walls || 0);
  } catch (error) { $('backup-status').textContent = T('整套備份匯出失敗：{0}', error.detail || error.message); }
  finally { lock(false); }
};
$('backup-restore').onclick = () => { if (!busy && connected) { $('backup-restore-file').value = ''; $('backup-restore-file').click(); } };
$('backup-restore-file').onchange = async () => {
  const file = $('backup-restore-file').files[0];
  if (!file || busy || !connected) return;
  if (file.size > 34 * 1024 * 1024) { $('backup-status').textContent = T('備份檔太大（上限 32 MB）。'); return; }
  lock(true); $('backup-status').textContent = T('正在驗證並還原整套備份…');
  try {
    await settled();
    const raw = (await file.text()).replace(/^\uFEFF/, '');
    const result = await api('backup/restore', 'POST', raw);
    images.clear(); covers.clear();
    adopt(result.config);
    await loadImages();
    quietly(loadWall(true));
    const s = result.summary || {};
    $('backup-status').textContent = T('已還原整套備份（{0} 組按鍵、{1} 張圖片、{2} 個拼圖牆檔）。', s.profiles || 0, s.pictures || 0, s.walls || 0);
    toast(T('整套備份已還原完成！'));
  } catch (error) { $('backup-status').textContent = T('還原失敗：{0}', error.detail || error.message); }
  finally { lock(false); }
};

/* ---------- other programs ---------- */
const secrets = [['obs', 'password'], ['discord', 'token'], ['streamlabs', 'token']];
const connectionTexts = {
  obs: { ready: T('已連接 OBS，可以使用直播按鍵。'), connecting: T('正在連接 OBS…'), disconnected: T('尚未連接 OBS。'), auth_failed: T('密碼不符，請重新填入 OBS 顯示的密碼。') },
  discord: { ready: T('已連接 Discord，可以使用語音按鍵。'), connecting: T('正在連接 Discord…'), disconnected: T('尚未連接 Discord。'), auth_failed: '' },
  streamlabs: { ready: T('已連接 Streamlabs，可以使用直播按鍵。'), connecting: T('正在連接 Streamlabs…'), disconnected: T('尚未連接 Streamlabs。'), auth_failed: '' }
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
      const { state, last_error, token_configured, enabled } = result[app], noun = secret === 'password' ? T('密碼') : T('權杖');
      $(`${app}-vault`).textContent = token_configured ? T('已保存於 Windows 憑證保管庫') : app === 'streamlabs' ? T('沒有保存權杖，本機連線通常不需要') : T('尚未保存{0}', noun);
      const text = enabled === false ? T('目前沒有開啟這項連線。') : app === 'discord' && !token_configured ? T('還沒有權杖，所以不會連接 Discord。') : connectionTexts[app][state] ?? T('請重新查看連線狀態。');
      $(`${app}-status`).textContent = [text, last_error].filter(Boolean).join(' ');
    }
    if (checks > 0 && secrets.some(([app]) => result[app].state === 'connecting')) connectionTimer = setTimeout(() => { if (connected && !trying()) refreshIntegrations(checks - 1); }, 1500);
  } catch { for (const [app] of secrets) $(`${app}-vault`).textContent = T('無法讀取憑證保管庫，請確認 Windows 權限。'); }
}
async function saveConnection(app, body, failed) {
  lock(true); $(`${app}-status`).textContent = T('正在保存…');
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
    await saveConnection(app, body, T('未能完成保存，請確認設定內容與憑證保管庫權限後再試。'));
    delete body[secret];
  };
}
for (const app of ['discord', 'streamlabs']) $(`${app}-off`).onclick = () => { if (!busy && connected) saveConnection(app, { enabled: false }, T('未能停止連線，請重新連線後再試。')); };

/* ---------- closing the window, and ending everything ---------- */
// Only in the window of Starlatch, not in a browser.
const ownWindow = window.masterhubWindow;
let onClose = 'ask', sure = 0, insists = 0;
const atMost = (work, ms) => Promise.race([work, new Promise(done => setTimeout(done, ms))]);
function showRunning() {
  const off = !connected, keeps = !ownWindow || onClose !== 'quit';
  $('running').textContent = off ? '' : keeps ? T('正在背景執行，關掉視窗後按鍵照樣能用。') : T('按視窗的 X 會完全結束，按鍵也會停用。');
  $('running-note').textContent = off ? T('背景引擎沒有在執行') : T('Starlatch 正在背景執行，按鍵可以用。');
  $('on-close').value = onClose;
  for (const button of document.querySelectorAll('[data-do=quit]')) { button.textContent = sure ? T('再按一次，確定完全結束') : T('完全結束'); button.hidden = off; }
}
async function setOnClose(choice) { ({ on_close: onClose } = await api('window', 'PUT', { on_close: choice })); showRunning(); }
$('on-close').onchange = async () => { try { await setOnClose($('on-close').value); toast(T('已自動存好')); } catch (error) { showRunning(); toast(error.detail || error.message); } };
async function endAll() {
  await atMost(settled(), 3000);
  try { await api('tray/command', 'POST', { command: 'shutdown' }); } catch (error) { if (!error.offline) return toast(error.detail || error.message); }
  ownWindow?.tell('close'); connected = false; refresh();
}
if (ownWindow) ownWindow.closing = async () => {
  ownWindow.tell('busy');
  if ($('close-dialog').open) return;
  if (!connected) return ownWindow.tell('close');
  const unfinished = recording || cut?.busy || making;
  if (unfinished && !insists) { insists = setTimeout(() => { insists = 0; }, 6000); return toast(T('還有東西沒做完。再按一次 X 就直接關掉。')); }
  await atMost(settled(), 3000);
  // Nobody would stop it any more.
  if (recording) await atMost(api('record/stop', 'POST', {}).catch(() => {}), 1000);
  if (onClose === 'ask' && !unfinished) return $('close-dialog').showModal();
  if (onClose === 'quit') return endAll();
  ownWindow.tell('close');
};
/* ---------- this computer ---------- */
// Shows what Windows has, which can differ from what was asked for.
function showAutostart(state) {
  const input = $('autostart');
  input.checked = state === 'enabled';
  // `lock` leaves a control with a boundary switched off.
  input.dataset.boundary = String(state === 'unsupported' || state === 'unknown'); input.disabled = busy || !connected || input.dataset.boundary === 'true';
  $('autostart-status').textContent = ({
    enabled: T('已開啟。下次登入時會在背景啟動，不需要保留任何視窗；要結束時，請用右下角的系統匣圖示。'),
    disabled: T('目前關閉，需要時再自己開啟程式。'),
    outdated: T('程式更新過，或程式與設定檔換過位置，之前的設定已經不適用。請重新開啟一次；不想使用的話，開啟後再關閉。'),
    unsupported: T('這台電腦不支援開機自動啟動。')
  })[state] || T('暫時無法確認目前狀態，請按「重新連線」再試。');
}
async function refreshAutostart() {
  try { showAutostart((await api('autostart/status')).status); }
  catch (error) { showAutostart('unknown'); if (error.detail) $('autostart-status').textContent = error.detail; }
}
$('autostart').onchange = async () => {
  const enabled = $('autostart').checked;
  if (busy || !connected) { $('autostart').checked = !enabled; return; }
  lock(true); $('autostart-status').textContent = T('正在儲存…');
  try { showAutostart((await api('autostart', 'PUT', { enabled })).status); }
  catch (error) { await refreshAutostart(); $('autostart-status').textContent = T('沒有變更成功。{0}', error.detail || T('請確認程式仍在執行，再試一次。')); }
  finally { lock(false); }
};
const permissionTexts = {
  network: T('使用網路：可以把資料傳出去或下載內容'), launch_process: T('啟動程式：可以執行這台電腦上的其他程式'),
  read_files: T('讀取檔案：可以看到這台電腦上的檔案內容'), write_files: T('寫入檔案：可以新增、修改或刪除檔案')
};
function clearPluginReport() { $('plugin-report').replaceChildren(); $('plugin-status').textContent = ''; }
$('plugin-manifest').oninput = clearPluginReport;
$('plugin-inspect').onclick = async () => {
  if (busy || !connected) return;
  clearPluginReport();
  const text = $('plugin-manifest').value.replace(/^\uFEFF/, '').trim();
  if (!text) { $('plugin-status').textContent = T('請先貼上外掛清單。'); return; }
  if (new TextEncoder().encode(text).length > 65536) { $('plugin-status').textContent = T('外掛清單太大，上限為 64 KB。'); return; }
  lock(true); $('plugin-status').textContent = T('正在檢查…');
  try {
    const plugin = await api('plugins/inspect', 'POST', text);
    $('plugin-status').textContent = plugin.high_risk ? T('這是高風險外掛。只有認識並信任作者時才考慮使用。') : T('這個外掛沒有要求敏感權限，但仍要確認來源可信。');
    // Everything from the manifest is untrusted, so it is only ever added as text.
    for (const line of [
      T('名稱：{0}（版本 {1}）', plugin.name, plugin.version), T('提供 {0} 個動作', plugin.action_count),
      ...plugin.permissions.map(permission => T('要求權限－{0}', permissionTexts[permission] || permission)),
      ...(plugin.permissions.length ? [] : [T('沒有要求任何權限')]),
      ...(plugin.requires_user_approval ? [T('使用前需要你同意一次；外掛不能替自己同意')] : []),
      T('以上是作者自己的說明，不保證外掛實際的行為')
    ]) $('plugin-report').append(make('li', { textContent: line }));
  } catch (error) { $('plugin-status').textContent = T('未通過檢查。{0}', error.detail || T('請確認程式仍在執行，再試一次。')); }
  finally { lock(false); }
};
$('diagnostics').onclick = async () => {
  if (busy || !connected) return;
  lock(true);
  try { download(await api('diagnostics/bundle'), 'masterhub-diagnostics.json'); $('diagnostics-status').textContent = T('報告已下載，可以附在問題回報裡。'); }
  catch { $('diagnostics-status').textContent = T('無法產生報告，請按「重新連線」後再試。'); }
  finally { lock(false); }
};
/** The states of the settings that the engine has kept. */
async function loadStates() {
  const list = $('states');
  try {
    await settled(); const { states } = await api('history'), when = time => { const at = new Date(time), days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(time).setHours(0, 0, 0, 0)) / 86400000); return `${days === 0 ? T('今天') : days === 1 ? T('昨天') : `${at.getMonth() + 1}/${at.getDate()}`} ${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`; };
    list.innerHTML = states.map(s => `<li><span>${T('<b>{0} 改之前</b>', when(s.time))}<small>${T('{0} 組按鍵（{1}{2}），設定了 {3} 個動作', s.names.length, esc(s.names.slice(0, 3).map(name => pageName({ name })).join(T('、'))), s.names.length > 3 ? '…' : '', s.bindings)}</small></span><span class="gap"></span>${s.same ? `<small>${T('和現在一樣')}</small>` : `<button class="line" data-do="goback:${s.time}">${T('回到這時候')}</button>`}</li>`).join('') || `<li>${T('還沒有。改過設定以後，這裡就會出現。')}</li>`;
  } catch { list.innerHTML = `<li>${T('現在讀不到，請稍後再試。')}</li>`; }
}
async function loadNotice() {
  try { const response = await fetch(`${API_BASE}/notice.txt`); if (!response.ok) throw new Error(); $('notice-text').textContent = await response.text(); }
  catch { $('notice-text').textContent = T('讀不到授權聲明。同樣的內容放在安裝資料夾的 THIRD_PARTY_NOTICES.md。'); }
}

/* ---------- buttons ---------- */
function goTo(view) {
  if (ui.view === 'arrange' && view !== 'arrange') { layoutBefore = null; board.target = null; board.naming = null; }
  if (view === 'arrange') layoutBefore ||= structuredClone(layout);
  if (trying()) setMode('edit');
  closeCut();
  // The limits of the AI and the services are also opened from a key; the way back leads there again.
  const from = ui.view === 'control' && ui.sel && ['ai', 'links'].includes(view) ? `select:${ui.sel}` : null;
  Object.assign(ui, { view, from, cat: null, picking: false, placing: null, ask: null, pending: null, step: null, swap: null, query: '', clearing: null, trial: null, naming: null });
  refresh(); renderPanel(true); if (view === 'control') quietly(freshChoices()); if (view === 'sets') loadValues(true).then(() => { if (ui.view === 'sets' && !ui.trial && document.activeElement?.id !== 'panel-name') renderPanel(); }).catch(() => {}); if (view === 'about') loadNotice(); if (view === 'ai') quietly(loadAi()); if (view === 'share') loadStates(); if (view === 'wall') quietly(loadWall()); if (view === 'bright') quietly(loadBright());
}
const DO = {
  view: view => { goTo(view); ($('tools').hidden ? $('dynamic') : $('tools')).querySelector('section:not([hidden]) h2, header h2')?.focus({ preventScroll: true }); },
  select: id => { if (starting()) return toast(T('先選一個用途，再點按鍵來改')); if (id !== ui.sel || ui.view !== 'control') { ui.way = WAYS[parseCid(id).model]?.[0] ?? null; Object.assign(ui, { moment: false, side: 'do', fold: '' }); } ui.sel = id; goTo('control'); },
  use: mode => { closeCut(); Object.assign(ui, { picking: false, pending: null, step: null }); showUse(ui.sel, Number(mode)); },
  useadd: () => {
    const id = ui.sel, { model, index: control_index } = parseCid(id), all = rawPage().bindings, mode = modesOf(all, model, control_index), used = all.filter(b => b.model === model && b.control_index === control_index && (!b.gesture || b.gesture === 'increase')).map(b => blockOf(b.action).id);
    const ways = USES.map(make => make()).find(([up]) => !used.includes(blockOf(up.action).id)) || USES[0](); closeCut();
    if (!change(next => { const { bindings } = pageOf(next); editControl(bindings, id, next, () => {}); bindings.push(...ways.map(way => ({ model, control_index, ...way, mode, awaiting_import_consent: false }))); }, { raw: true })) return;
    Object.assign(ui, { way: 'increase', picking: false, pending: null, step: null }); showUse(id, mode); toast(T('多了第 {0} 種用途，先設成「{1}」，可以換成別的', mode + 1, ways[0].label));
  },
  usedrop: () => {
    const id = ui.sel, { model, index } = parseCid(id), gone = usesOn(rawPage())(model, index), turning = b => b.model === model && b.control_index === index && WAYS.M032LE.includes(b.gesture); closeCut();
    if (!change(next => { const p = pageOf(next); p.bindings = p.bindings.filter(b => !turning(b) || (b.mode || 0) !== gone); for (const b of p.bindings) if (turning(b) && b.mode > gone) { b.mode--; if (!b.mode) delete b.mode; } }, { raw: true })) return;
    Object.assign(ui, { picking: false, pending: null, step: null }); showUse(id, 0); toast(T('刪掉了，按「復原」可以拿回來'));
  },
  moment: on => { closeCut(); ui.moment = !!on; renderPanel(); },
  led: how => setLight([parseCid(lightTarget()).index], how === 'none' ? null : coloured(how === 'off' ? [0, 0, 0] : rgbOf(how))),
  glow: effect => { const { model, index } = parseCid(lightTarget()), color = lightOf(model, index)?.color; setLight([index], { effect, color: ['rainbow', 'cycling', 'by_temperature', 'by_volume'].includes(effect) || !color?.some(Boolean) ? [255, 90, 0] : color }); },
  leds: () => { const { model, index } = parseCid(lightTarget()); setLight([...Array(MODULES[model].count).keys()], lightOf(model, index) || null); toast(T('每一顆的燈光都一樣了，按「復原」可以拿回來')); },
  whole: what => bindWhole(ui.sel, what), fader: bindFader,
  dialpick: i => { ui.dialAt = Number(i); renderPanel(); quietly(showDial(ui.dialAt)); },
  dialadd: () => { const used = dialPages(page()).map(p => p.face), face = ['clock', 'claude_usage', 'codex_usage', 'cpu_temperature', 'now_playing', 'weather', 'memory', 'cpu_load', 'date', 'disk_free'].find(face => !used.includes(face)) || 'clock'; changeDial(pages => pages.push({ face }), used.length); },
  dialdrop: () => { const at = ui.dialAt || 0; changeDial(pages => pages.splice(at, 1), at); },
  dialmove: by => { const at = ui.dialAt || 0, to = at + Number(by); changeDial(pages => pages.splice(to, 0, ...pages.splice(at, 1)), to); },
  dialaccount: account => { const at = ui.dialAt || 0; changeDial(pages => { pages[at].account = account === '' ? undefined : Number(account); }, at); },
  usb: id => { const now = config.usb_port === id ? undefined : id; change(next => { if (now) next.usb_port = now; else delete next.usb_port; }); refresh(); if (ui.view === 'arrange') renderPanel(); toast(now ? T('記住了，線插在{0}。換孔時再點新的那一孔', portName(id, layout.standing)) : T('取消標記了')); },
  dial: kind => {
    const face = find('M131E:0'); if (kind === 'own' && !face) return toast(T('先幫右轉、左轉或按下選一個動作，才能放自己的圖片')); if (kind === 'own') ui.fold = 'more';
    if (kind !== 'own') { clearTimeout(cutTimer); cut = null; }
    change(next => { const p = pageOf(next), pages = dialPages(p), at = Math.min(ui.dialAt || 0, Math.max(0, pages.length - 1)), was = pages[at]; if (kind === 'icon' || kind === 'own') setDialPages(p, []); else { pages[at] = { face: kind, account: was && accountOf(was.face) === accountOf(kind) ? was.account : undefined }; setDialPages(p, pages); } if (kind === 'icon') editBinding(next, 'M131E:0', b => { delete b.picture; }); });
    if (kind !== 'own' || face.picture) { renderPanel(); return pollActivity(); }
    Object.assign(ui, { moment: false, way: face.gesture || ui.way, picking: false, pending: null, step: null }); renderPanel(); $('picture-file')?.click();
  },
  marquee: speed => { change(next => { const p = pageOf(next); if (speed === 'normal') delete p.marquee_speed; else p.marquee_speed = speed; }); renderPanel(); },
  leaf: id => { if (trying()) { ui.tryPage = id; refresh(); } else if (id !== config.active_profile_id) { closeCut(); ui.pending = null; ui.step = null; ui.picking = false; config.active_profile_id = id; manualPage = true; typingKey = null; queueSave(); refresh(); renderPanel(); refreshValues(); } }, leafadd: addLeaf, leafdrop: dropLeaf,
  picturn: (model, turns) => { change(next => { const others = (next.picture_turns || []).filter(t => t.model !== model); next.picture_turns = turns === 'auto' ? others : [...others, { model, turns: Number(turns) }]; if (!next.picture_turns.length) delete next.picture_turns; }); renderPanel(); toast(turns === 'auto' ? T('圖片的方向改回自動了') : T('裝置上的圖改成轉 {0} 度了', turns * 90)); },
  airefresh: async () => { if (await askAi('ai/refresh', 'POST')) toast(T('正在更新，幾秒後就會顯示')); },
  aiadd: service => { aiAdding = service; aiNaming = null; renderPanel(); $('ai-name')?.focus(); }, aicancel: () => { aiAdding = aiNaming = null; renderPanel(); },
  ainame: (service, id) => { aiNaming = `${service}:${id}`; aiAdding = aiDropping = null; renderPanel(); $('ai-name')?.focus(); },
  aishow: (service, id) => askAi('ai', 'PUT', { shown: { [service]: Number(id) } }),
  aisignin: (service, id) => askAi('ai/accounts/sign-in', 'POST', { service, id: Number(id) }),
  aidrop: (service, id) => { aiDropping = `${service}:${id}`; renderPanel(); $('dynamic').querySelector('[data-do^="aidropnow"]')?.focus(); }, aikeep: () => { aiDropping = null; renderPanel(); },
  aidropnow: async (service, id) => { aiDropping = null; if (await askAi('ai/accounts/remove', 'POST', { service, id: Number(id) })) toast(T('移除了')); renderPanel(); },
  weatherfind: async () => { const name = $('weather-name').value.trim(); if (!name) return; try { found = (await api('weather/search', 'POST', { name })).places; } catch (error) { toast(error.detail || error.message); } renderPanel(); if ($('weather-name')) $('weather-name').value = name; },
  weatherpick: i => { const { name, latitude, longitude } = found[i]; setWeather({ name, latitude, longitude }); },
  style: (key, value) => setStyle(key, value), unstyle: () => { change(next => editBinding(next, ui.sel, b => { delete b.style; })); renderPanel(); },
  styleall: () => { const { back, size, place } = find(ui.sel)?.style || {}; change(next => { for (const b of pageOf(next).bindings) if (b.model === 'M4315') { const style = { ...b.style?.icon ? { icon: b.style.icon } : {}, ...back ? { back } : {}, ...size ? { size } : {}, ...place ? { place } : {} }; if (hasStyle(style)) b.style = style; else delete b.style; } }); renderPanel(); toast(T('這一頁每顆都一樣了，按「復原」可以改回來')); },
  side: side => { closeCut(); Object.assign(ui, { side, cat: null, way: WAYS[parseCid(ui.sel).model]?.[0] ?? null, picking: false, pending: null, step: null, swap: null, query: '' }); renderPanel(); quietly(freshChoices()); },
  face: async face => {
    const id = ui.sel, { index } = parseCid(id), use = face && !page().bindings.some(b => b.model === 'M4315' && b.control_index === index) && faceAction(face);
    closeCut(); change(next => { const p = pageOf(next), faces = withFace(p.key_faces, index, face, accountOf(face) === accountOf(valueOf(id)) ? accountAt(id) : undefined); if (faces.length) p.key_faces = faces; else delete p.key_faces; if (use) p.bindings.push({ model: 'M4315', control_index: index, ...use, awaiting_import_consent: false }); });
    renderPanel(); refreshValues(); if (use) toast(T('按下去會做「{0}」，不喜歡就點「換一個」', use.label));
  },
  faceaccount: account => { const id = ui.sel, { index } = parseCid(id); change(next => { const p = pageOf(next); p.key_faces = withFace(p.key_faces, index, valueOf(id), account === '' ? undefined : Number(account)); }); renderPanel(); refreshValues(); },
  copykey: () => copyControl(ui.sel), pastekey: () => pasteControl(ui.sel),
  goback: async time => {
    await settled(); const before = snapshot();
    try { const { config: next } = await api('history/restore', 'POST', { time: Number(time) }); confirmed = next; config = structuredClone(next); saves += 1; undoStack.push(before); typingKey = null; await loadImages(); refresh(); quietly(sendFaces(config.profiles)); refreshValues(); toast(T('已經回到那時候的設定。想反悔，按「復原」就好')); } catch (error) { toast(error.detail || error.message); }
    loadStates();
  },
  restfill: () => { change(next => { pageOf(next).resting.faces = restFaces(); }); renderPanel(); refreshValues(); },
  restall: () => { const { resting: rest } = page(); change(next => { for (const p of next.profiles) p.resting = structuredClone(rest); }); toast(T('每一組按鍵都改成這樣了')); },
  dialall: () => { const from = page(); change(next => { for (const p of next.profiles) for (const name of DIAL_FIELDS) if (from[name] === undefined) delete p[name]; else p[name] = structuredClone(from[name]); }); toast(T('每一組都這樣顯示了，按「復原」可以拿回來')); },
  wallfile: () => $('wall-file').click(), wallspeed: speed => { film.speed = Number(speed); clearInterval(film.timer); renderPanel(); playFilm(); }, wallfit: how => { Object.assign(film, { whole: how === 'whole', zoom: 1, x: 0, y: 0 }); renderPanel(); }, wallcentre: () => { Object.assign(film, { zoom: 1, x: 0, y: 0 }); renderPanel(); },
  wallput: putWall, wallstop: () => { making = null; renderPanel(); }, wallclose: () => { closeFilm(); renderPanel(); },
  wall: (what, id) => tellWall(what, what === 'settings' ? { on: !wall.on, idle_seconds: wall.idle_seconds, change_seconds: wall.change_seconds } : { id: Number(id) }),
  way: way => { closeCut(); Object.assign(ui, { way, picking: false, pending: null, step: null, swap: null, query: '', cat: null }); const key = ui.sel?.startsWith('M4315'); renderPanel(key); renderTest(); $('dynamic').querySelector(key ? 'h2' : `[data-do="way:${way}"]`)?.focus({ preventScroll: key }); }, module: model => { ui.module = model; if (layout.shown.includes(model)) goTo('module'); else DO.place(model); },
  place: model => { ui.module = model; goTo('module'); ui.placing = model; place = startPlace(model); refresh(); renderPanel(true); $('placer')?.focus({ preventScroll: true }); },
  room: () => { const model = ui.ask?.model || ui.placing, near = ui.ask?.at || place; ui.ask = null; putDown(model, freePlace(layout, model, near)); },
  exchange: () => { const { model, at } = ui.ask, { off } = exchange(layout, model, at, connectedModels()); if (ui.placing === model) ui.placing = null; layoutChanged(T('{0}放好了{1}', MODULES[model].name, off.length ? T('，{0}收在旁邊', names(off)) : '')); focusModule(model); },
  cancel: () => { if (ui.ask) { closeAsk(); if (ui.placing) $('placer')?.focus(); } else { ui.placing = null; refresh(); renderPanel(); } },
  alert: async about => { try { await api('alerts/try', 'POST', { about }); await pollActivity(); } catch (error) { toast(error.detail || error.message); } },
  links: () => DO.view('links'), kind: id => { ui.cat = ui.cat === id || $('dynamic').querySelector(`[data-do="kind:${id}"]`)?.getAttribute('aria-expanded') === 'true' ? '' : id; renderPanel(); quietly(freshChoices()); }, fold: name => { ui.fold = ui.fold === name ? '' : name; renderPanel(); },
  start: i => { ui.start = Number(i); lastDeck = ''; refresh(); renderPanel(); quietly(loadValues().then(paintDeck)); },
  begin: () => {
    const panel = startPanel(), { bindings, key_faces } = panel ? panelKeys(panel) : {}; ui.started = true; try { localStorage.setItem(STARTED, '1'); } catch { /* it is asked again next time */ }
    if (panel) { change(next => { const p = pageOf(next); p.bindings = structuredClone(bindings); if (key_faces.length) p.key_faces = structuredClone(key_faces); }, { raw: true }); toast(T('排好了。點左邊任何一顆就能改')); }
    goTo('home'); refreshValues();
  },
  reconnect: connect, engine: () => { ownWindow.tell('start'); toast(T('正在啟動…')); }, mode: setMode,
  quit: () => { if (!sure) { sure = setTimeout(() => { sure = 0; showRunning(); }, 4000); return showRunning(); } clearTimeout(sure); sure = 0; endAll(); },
  closing: async choice => { $('close-dialog').close(); if (!choice) return; try { await setOnClose(choice); } catch { /* it is asked again next time */ } if (choice === 'quit') endAll(); else ownWindow.tell('close'); }, page: selectPage, undo,
  choose: id => choose(ACTIONS[id]), repick: () => { ui.picking = true; ui.query = ''; ui.cat = null; renderPanel(true); }, unpick: () => { ui.picking = false; ui.step = null; renderPanel(true); }, unpend: () => { ui.pending = null; renderPanel(true); },
  accept: () => { const { action, adding } = ui.pending, wrong = problem(action, config); if (wrong) return void ($('field-error').textContent = wrong); accept(action, adding); },
  allow: () => { change(next => editBinding(next, acting(), b => { b.awaiting_import_consent = false; if (b.action.steps) b.action.awaiting_import_consent = false; })); renderPanel(); },
  picture: () => $('picture-file').click(), centre: () => { Object.assign(cut, { zoom: 1, x: 0, y: 0 }); cutChanged(); },
  fit: how => { Object.assign(cut, { whole: how === 'whole', zoom: 1, x: 0, y: 0 }); cutChanged(); renderPanel(); },
  usual: () => { clearTimeout(cutTimer); cut = null; change(next => editBinding(next, pictured(), b => { delete b[parseCid(pictured()).way ? 'moved_picture' : 'picture']; })); renderPanel(); toast(T('換回預設圖示了，按「復原」可以拿回來')); },
  resend: async () => { try { await api('pictures/resend', 'POST', {}); } catch (error) { return toast(error.message); } setTimeout(pollActivity, 350); },
  once: () => { if (looping?.id !== acting()) { run++; looping = null; pc = newComputer(); } runBinding(acting()); },
  swap: i => { ui.swap = Number(i); ui.step = 'add'; ui.query = ''; renderPanel(true); },
  step: which => { ui.swap = null; ui.after = which === 'add' && typeof ui.step === 'number' ? ui.step + 1 : null; ui.step = which === 'add' ? 'add' : ui.step === Number(which) ? null : Number(which); ui.query = ''; renderPanel(which === 'add'); },
  move: (i, by) => {
    const from = Number(i), steps = stepsNow(), next = moved(steps, from, Number(by) < 0 ? from - 1 : (steps[from].repeat !== undefined ? endOf(steps, from) : from) + 2); ui.step = null;
    if (!next || next.length !== steps.length) return renderPanel(); editSteps(all => all.splice(0, all.length, ...next));
  },
  drop: i => { ui.step = null; editSteps(steps => steps.splice(0, steps.length, ...without(steps, Number(i)))); }, delay: () => addSteps({ delay_ms: 500 }),
  template: id => { const [, , name, , steps] = TEMPLATES.find(one => one[0] === id), before = stepsNow().length; ui.step = null; ui.after = before; ui.fold = ''; if (editSteps(all => all.push(...structuredClone(steps)))) toast(before ? T('已加進「{0}」，接在原本的步驟後面。', name) : T('已加進「{0}」。', name)); },
  addstep: kind => addSteps(...{ key: [{ input: { key_down: 'Shift' } }], mouse: [{ input: { click: { button: 'left', count: 1 } } }], repeat: [{ repeat: 3 }, { repeat_end: {} }] }[kind]),
  again: i => { const from = Number(i), steps = stepsNow(), end = steps[from].repeat !== undefined ? endOf(steps, from) : from; ui.step = end; addSteps(...structuredClone(steps.slice(from, end + 1))); },
  wrap: i => { const at = Number(i); editSteps(steps => steps.splice(at, 1, { repeat: 3 }, steps[at], { repeat_end: {} })); },
  unpack: i => { const at = Number(i); ui.step = null; editSteps(steps => steps.splice(at, 1, ...unpack([steps[at]], config.snippets))); },
  partput: id => addSteps({ snippet: id }), partopen: id => { ui.part = { id, at: placeNow() }; ui.step = null; renderPanel(true); }, partdone: () => { ui.part = null; ui.step = null; renderPanel(true); }, partdrop: dropPart,
  halt: async () => { try { await api('play/stop', 'POST', {}); } catch { /* engineDown has said so */ } pollActivity(); },
  single: () => { const first = find(acting()).action.steps.find(s => s.action)?.action; ui.step = null; if (!first) return DO.repick(); const keep = awaiting(find(acting())); bind(acting(), first); if (keep) editBinding(config, acting(), b => { b.awaiting_import_consent = true; }); renderPanel(); },
  set: i => tryOn({ ...SETS[i], bindings: setBindings(SETS[i]), key_faces: SETS[i].faces || [] }),
  panel: i => tryOn({ ...PANELS[i], ...panelKeys(PANELS[i]) }),
  mine: id => { const own = config.panels.find(p => p.id === id); tryOn({ ...structuredClone(own), hint: T('你自己存的面板'), key_faces: own.key_faces || [] }); },
  trialback: () => { ui.trial = null; ui.naming = null; renderPanel(true); }, trialover: () => putPanel(false), trialadd: () => putPanel(true), panelsave: savePanel,
  panelname: id => { const own = config.panels.find(p => p.id === id), name = $('panel-name').value.trim(); if (!name) return; change(next => { next.panels.find(p => p.id === id).name = name; }); ui.trial.name = name; ui.naming = null; renderPanel(); toast(T('改名成「{0}」了', own.name)); },
  paneldrop: id => { const { name } = config.panels.find(p => p.id === id); change(next => { next.panels = next.panels.filter(p => p.id !== id); if (!next.panels.length) delete next.panels; }); ui.trial = null; ui.naming = null; renderPanel(true); toast(T('刪掉「{0}」了，已經套用的按鍵不受影響。按「復原」可以拿回來', name)); },
  clear: () => { if (isBlank()) { goTo('empty'); return toast(T('這一頁本來就是空的')); } ui.clearing = { page: pageId() }; refresh(); $('leaves').querySelector('[data-do="clearno"]')?.focus(); },
  setdrop: () => { ui.clearing = { page: pageId(), set: true }; refresh(); $('leaves').querySelector('[data-do="clearno"]')?.focus(); }, setyes: () => { if (ui.clearing?.set) dropSet(); },
  clearno: () => { ui.clearing = null; refresh(); }, clearyes: clearKeys, leafkeys: () => { change(next => { const p = pageOf(next); wayTo(p, 10, 'previous'); wayTo(p, 14, 'next'); }); renderPanel(); toast(T('換頁用的鍵放回左下角和右下角了')); },
  put: model => { const room = freePlace(layout, model); if (room) putDown(model, room); else DO.place(model); }, off: takeOff, rotate,
  boardtab: tab => { board.tab = tab; board.naming = null; lastDeck = ''; refresh(); renderPanel(true); },
  boarduse: model => { const models = boardModels(); board.models = Object.keys(MODULES).filter(m => m === model ? !models.includes(m) : models.includes(m)); board.shown = 6; renderPanel(); },
  boardgroup: models => { board.models = Object.keys(MODULES).filter(m => models.split(',').includes(m)); board.shown = 6; renderPanel(); },
  boardway: way => { board.standing = way === 'standing'; board.shown = 6; renderPanel(); },
  boardonly: name => { const { only } = board; if (name === 'left' || name === 'right') only.side = only.side === name ? '' : name; else only[name] = !only[name]; board.shown = 6; renderPanel(); },
  boardmore: () => { board.shown += 24; renderPanel(); },
  boardgo: index => { const b = board.list?.[index]; if (b) startGuide(b.at, boardStands()); },
  boardbuild: id => { const b = config.boards.find(one => one.id === id); startGuide(fromModules(b.modules, !!b.standing), !!b.standing); },
  boardput: () => { const { step } = guiding(); if (step.do === 'lift') delete board.seats[step.model]; else board.seats[step.model] = step.at; refresh(); renderPanel(); },
  boarddry: () => { board.dry = true; renderPanel(); },
  boardquit: () => { board.target = null; board.naming = null; lastDeck = ''; refresh(); renderPanel(true); },
  boarddone: () => {
    const { at, standing: stands } = board.target; board.target = null; board.naming = null;
    // Where the engine sees the modules, the picture has followed them already.
    if (!knowsPlaces()) { if (layout.standing !== stands) turnBase(layout); for (const m of [...layout.shown]) takeOffBase(layout, m, connectedModels()); for (const m of Object.keys(at)) putOnBase(layout, m, at[m], connectedModels()); }
    layoutChanged(T('圖上已經排成這個樣子')); goTo('home');
  },
  figure: (service, what) => { if (what !== 'own') return setFigure(service, what); $('figure-file').dataset.service = service; $('figure-file').value = ''; $('figure-file').click(); },
  keyart: id => { change(next => { if (id === USUAL_ART) delete next.key_art; else next.key_art = id; }, { raw: true }); refresh(); renderPanel(); },
  boardsave: saveBoard,
  boarddrop: id => { const { name } = config.boards.find(b => b.id === id); change(next => { next.boards = next.boards.filter(b => b.id !== id); if (!next.boards.length) delete next.boards; }, { raw: true }); renderPanel(); toast(T('刪掉「{0}」了，按「復原」可以拿回來', name)); },
  contacts: () => { showContacts = !showContacts; refresh(); renderPanel(); },
  base: way => { if (layout.standing !== (way === 'standing')) { turnBase(layout); layoutChanged(T('模組跟著底座一起轉了。{0}', knowsPlaces() ? '' : T('想全部擺正，按「回到預設」'))); } },
  layout: what => { layout = what === 'back' ? structuredClone(layoutBefore) : defaultLayout(layout.standing); if (detected) { followBase(layout, places, standing, connectedModels()); settle(layout, connectedModels()); } layoutChanged(what === 'back' ? T('已回到調整前的樣子') : knowsPlaces() ? T('已照實際的位置和方向擺好') : T('已回到預設的位置')); }
};
document.addEventListener('click', event => { const button = event.target.closest('[data-do]'); if (!button || button.disabled) return; const [name, ...rest] = button.dataset.do.split(':'); if (recording && name !== 'closing') return; if (!['reconnect', 'engine', 'closing', 'quit'].includes(name) && !config) return; if (['select', 'page', 'view'].includes(name)) DO[name](rest.join(':')); else DO[name](...rest); });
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
// The first one is the language of Windows. Every language is called what it calls itself.
$('language-icon').innerHTML = icon('language', 18); $('language').append(new Option(T('跟著 Windows'), 'auto'), ...language.languages.map(({ code, name }) => new Option(name, code))); $('language').value = language.chosen;
$('language').onchange = async () => {
  const wanted = $('language').value; $('language').disabled = true;
  // The names on the keys change with it, so what is still being typed has to be saved before.
  try { await settled(); await chooseLanguage(wanted); location.replace(location.pathname); }
  catch { $('language').disabled = false; $('language').value = language.chosen; toast(T('語言沒有換成功，請再試一次')); }
};
$('undo').onclick = undo; $('profiles').onchange = () => selectPage($('profiles').value);
$('settings').innerHTML = `${icon('settings', 18)}${T('設定')}`; for (const [id, name] of [['links', 'cable'], ['share', 'download'], ['computer', 'monitor'], ['about', 'check']]) $('go-' + id).insertAdjacentHTML('afterbegin', `<span class="pic">${icon(name, 26)}</span>`);
$('undo').innerHTML = `${icon('undo-2', 17)}${T('復原')}`; $('tool-back').innerHTML = `${icon('arrow-left', 18)}${T('返回')}`;
document.body.insertAdjacentHTML('afterbegin', definitions());
wireStage(); wireSteps(); lock(false); refresh(); connect().then(pollActivity);
