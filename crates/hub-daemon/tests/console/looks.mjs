// Prints bindings with what the console thinks their picture depends on. Run by tests/console.rs.
import { pathToFileURL } from 'node:url';
const { ACTIONS, OTHER, UNKNOWN, SETS, lookOf, setBindings } = await import(pathToFileURL(`${process.argv[2]}/model.js`).href);
const step = { type: 'media', command: 'PlayPause' }, actions = [
  ...Object.values(ACTIONS).map(a => a.make ? a.make() : { name: 'x', steps: [{ action: step }], awaiting_import_consent: false }),
  { type: 'launch_app', program: 'a.exe', args: [] }, { type: 'set_brightness', level: 5 }, { type: 'external_plugin', plugin_id: 'obs', action: 'nothing', payload: {} },
  { type: 'hotkey', keys: ['ctrl', 'c'] }, { type: 'hotkey', keys: ['Ctrl', 'C', 'V'] },
  ...['DefaultOutput', 'DefaultInput', 'ForegroundApp', { NamedApp: 'a.exe' }].flatMap(target => ['ToggleMute', { StepPercent: 5 }, { StepPercent: -5 }, { StepPercent: 6 }, { SetPercent: 5 }].map(op => ({ type: 'audio', target, op })))
];
const bindings = [...SETS.flatMap(setBindings), ...actions.map((action, i) => ({ model: 'M4315', control_index: 0, label: ['', '播放', 'a|b', '一二三四五六七八九十一二三四五六七八', '👍👍'][i % 5], action }))];
console.log(JSON.stringify({ blocks: [...Object.values(ACTIONS), ...Object.values(OTHER), UNKNOWN].map(b => [b.id, b.short || b.name]), bindings: bindings.map(b => [b, lookOf(b)]) }));
