// 假資料與「模擬的電腦」。todo 表示現有背景引擎還做不到，正式版要先補。

const COLORS = {
  red: ['#ffb3a8', '#ff5d55', '#a81f2c'], amber: ['#ffe2a6', '#ffa92e', '#a85a00'],
  green: ['#c0f5c9', '#3fce78', '#0d7a47'], cyan: ['#b8f3f5', '#2fc4d6', '#0b6f8a'],
  blue: ['#c3d9ff', '#4b8dff', '#1d45b5'], violet: ['#e0cfff', '#9a6bff', '#5327b8'],
  pink: ['#ffd0e6', '#ff6aae', '#a81e6a'], white: ['#ffffff', '#d5d8e0', '#878c9a']
};
const COLOR_NAMES = { red: '紅', amber: '琥珀', green: '綠', cyan: '青', blue: '藍', violet: '紫', pink: '粉', white: '白' };
const LAMPS = { 琥珀: '#ffb057', 珊瑚: '#ff7d6b', 薄荷: '#5fe0b0', 天藍: '#6cb8ff', 薰衣草: '#b79bff', 月白: '#e9edf5' };

// 按一下的動作
const PRESS = {
  play: { name: '播放或暫停', short: '播放', icon: 'play', color: 'green', group: '音樂' },
  next: { name: '下一首', short: '下一首', icon: 'skip-forward', color: 'green', group: '音樂' },
  prev: { name: '上一首', short: '上一首', icon: 'skip-back', color: 'green', group: '音樂' },
  mute: { name: '靜音', short: '靜音', icon: 'volume-x', color: 'cyan', group: '聲音' },
  mic: { name: '麥克風開或關', short: '麥克風', icon: 'mic', color: 'red', group: '聲音' },
  out: { name: '換耳機或喇叭', short: '換耳機', icon: 'headphones', color: 'cyan', group: '聲音', param: 'out' },
  web: { name: '打開網站', short: '網站', icon: 'globe', color: 'blue', group: '打開東西', param: 'web' },
  app: { name: '打開程式', short: '程式', icon: 'app-window', color: 'blue', group: '打開東西', param: 'app' },
  copy: { name: '複製', short: '複製', icon: 'copy', color: 'violet', group: '電腦操作' },
  paste: { name: '貼上', short: '貼上', icon: 'clipboard-paste', color: 'violet', group: '電腦操作' },
  undo: { name: '復原上一步', short: '復原', icon: 'undo-2', color: 'violet', group: '電腦操作' },
  shot: { name: '螢幕截圖', short: '截圖', icon: 'camera', color: 'violet', group: '電腦操作' },
  keys: { name: '自己錄一組按鍵', short: '按鍵', icon: 'keyboard', color: 'violet', group: '電腦操作', param: 'keys' },
  live: { name: '開始或停止直播', short: '直播', icon: 'radio', color: 'red', group: '直播與通話', needs: 'OBS' },
  rec: { name: '開始或停止錄影', short: '錄影', icon: 'circle-dot', color: 'red', group: '直播與通話', needs: 'OBS' },
  scene: { name: '換直播場景', short: '換場景', icon: 'video', color: 'pink', group: '直播與通話', param: 'scene', needs: 'OBS' },
  page: { name: '換一整組按鍵', short: '換組', icon: 'layers', color: 'amber', group: '更多', param: 'page' },
  multi: { name: '一次做好幾件事', short: '連續動作', icon: 'list-ordered', color: 'amber', group: '更多', param: 'multi' }
};
// 轉、滾、推的動作；全部待補：引擎目前不分方向，也不看推到哪裡
const TURN = {
  vol: { name: '電腦音量', short: '音量', icon: 'volume-2', color: 'cyan', range: 1 },
  micVol: { name: '麥克風音量', short: '麥克風', icon: 'mic', color: 'red', range: 1 },
  spotify: { name: 'Spotify 音量', short: 'Spotify', icon: 'music', color: 'green', range: 1 },
  game: { name: '遊戲音量', short: '遊戲', icon: 'gamepad-2', color: 'violet', range: 1 },
  chat: { name: '通話音量', short: '通話', icon: 'message-square', color: 'blue', range: 1 },
  bright: { name: '螢幕亮度', short: '亮度', icon: 'sun', color: 'amber', range: 1 },
  scroll: { name: '上下捲動', short: '捲動', icon: 'arrow-up-down', color: 'white' },
  hscroll: { name: '左右捲動', short: '左右', icon: 'move-horizontal', color: 'white' },
  zoom: { name: '放大縮小', short: '縮放', icon: 'zoom-in', color: 'blue' },
  track: { name: '換歌', short: '換歌', icon: 'music', color: 'green' }
};
const APPS = ['Spotify', 'Chrome', '檔案總管', '小算盤', 'OBS', 'Discord'];
const WEBS = [['YouTube', 'https://www.youtube.com'], ['Gmail', 'https://mail.google.com'], ['Google 地圖', 'https://maps.google.com']];
const OUTS = ['桌上喇叭', '無線耳機'];
const OBS_SCENES = ['遊戲畫面', '聊天鏡頭', '馬上回來'];
const SONGS = [['夜車', '示範樂團'], ['海邊的下午', '示範樂團'], ['雨停之後', '示範歌手']];

const p = (a, more = {}) => ({ press: { a, ...(more.param !== undefined ? { param: more.param } : {}) }, ...more, param: undefined });
const DIAL = { turn: { a: 'vol' }, press: { a: 'play' }, screen: 'clock' };
const FADERS = { f0: { turn: { a: 'vol' }, color: 'cyan' }, f1: { turn: { a: 'micVol' }, color: 'red' }, f2: { turn: { a: 'spotify' }, color: 'green' }, f3: { turn: { a: 'game' }, color: 'violet' }, f4: { turn: { a: 'chat' }, color: 'blue' } };
const keyset = list => Object.fromEntries(list.map((c, i) => [`k${i}`, c]).filter(([, c]) => c));
const SETS = {
  daily: { name: '日常', hint: '音樂、截圖、常用網站', keys: () => keyset([
    p('mic'), p('mute'), p('out', { param: '無線耳機' }), p('shot'), p('app', { param: 'Spotify', label: 'Spotify', icon: 'music', color: 'green' }),
    p('copy'), p('paste'), p('undo'), p('web', { param: 'https://www.youtube.com', label: 'YouTube', icon: 'play', color: 'red' }), p('app', { param: '小算盤', label: '小算盤', icon: 'calculator' }),
    p('prev'), p('play'), p('next'), null, p('page', { param: 'stream', label: '直播組' })]) },
  stream: { name: '直播', hint: '開播、換場景、靜音', keys: () => keyset([
    p('live'), p('rec'), p('mic'), p('mute'), p('shot'),
    p('scene', { param: '遊戲畫面', label: '遊戲', icon: 'gamepad-2', color: 'violet' }), p('scene', { param: '聊天鏡頭', label: '聊天', icon: 'video' }), p('scene', { param: '馬上回來', label: '休息', icon: 'moon', color: 'blue' }), null, p('app', { param: 'OBS', label: 'OBS', icon: 'monitor' }),
    p('prev'), p('play'), p('next'), { press: { a: 'mute' }, label: '音波', anim: 'wave', color: 'pink' }, p('page', { param: 'daily', label: '回日常', icon: 'home' })]) },
  meeting: { name: '開會', hint: '麥克風、耳機、行事曆', keys: () => keyset([
    p('mic', { label: '我的麥' }), p('mute'), p('out', { param: '無線耳機' }), p('shot'), p('keys', { param: 'Alt + Tab', label: '換視窗', icon: 'app-window' }),
    p('web', { param: 'https://calendar.google.com', label: '行事曆', icon: 'calendar' }), p('web', { param: 'https://mail.google.com', label: '信箱', icon: 'mail', color: 'red' }), p('copy'), p('paste'), null,
    null, null, null, null, p('page', { param: 'daily', label: '回日常', icon: 'home' })]) }
};
const makePage = (set, prog, scene, lamp) => ({ name: SETS[set].name, prog, scene, lamp, ctl: { ...SETS[set].keys(),
  n0: { turn: { a: 'spotify' }, press: { a: 'play' }, color: 'green' }, n1: { turn: { a: 'bright' }, press: { a: 'shot' }, color: 'amber' }, n2: { turn: { a: 'vol' }, press: { a: 'mute' }, color: 'cyan' },
  r0: { turn: { a: 'hscroll' } }, r1: { turn: { a: 'scroll' } }, d0: { ...DIAL }, ...structuredClone(FADERS) } });
const freshConfig = () => ({ page: 'daily', pages: {
  daily: makePage('daily', '', 'dusk', '#ffb057'), stream: makePage('stream', 'OBS', 'neon', '#ff7d6b'), meeting: makePage('meeting', 'Zoom', 'sea', '#6cb8ff') } });
const freshPc = () => ({ vol: 45, muted: false, mic: true, micVol: 70, spotify: 60, game: 80, chat: 65, bright: 75, playing: false, song: 0, out: '桌上喇叭', live: false, rec: false, scene: '遊戲畫面', scroll: 0, hscroll: 0, zoom: 100, track: 0, note: '' });

const MODULES = {
  base: { code: 'M0064', name: '底座', kind: '' }, keys: { code: 'M4315', name: '15 鍵螢幕', kind: '按鍵' }, rollers: { code: 'M032LE', name: '雙滾輪', kind: '滾輪' },
  knobs: { code: 'M003K', name: '三旋鈕', kind: '旋鈕' }, dial: { code: 'M131E', name: '螢幕旋鈕', kind: '螢幕旋鈕' }, faders: { code: 'M005S', name: '五推桿', kind: '推桿' } };
const SCENARIOS = {
  typical: { name: '五個接上，推桿沒接', off: ['faders'] }, all: { name: '六個全部接上', off: [] },
  few: { name: '只接按鍵和滾輪', off: ['knobs', 'dial', 'faders'] }, none: { name: '什麼都沒接', off: Object.keys(MODULES) }, engine: { name: '背景引擎沒開', off: ['faders'] } };

// 按鍵背景：自己畫的 299×177 圖，跨 15 顆鍵
const hills = (y, amp, seed) => { let d = `M0 177V${y}`; for (let x = 0; x <= 300; x += 15) d += `L${x} ${(y + Math.sin(x / 31 + seed) * amp + Math.sin(x / 13 + seed * 2) * amp * .35).toFixed(1)}`; return d + 'V177z'; };
const stars = Array.from({ length: 46 }, (_, i) => `<circle cx="${(i * 73.7) % 299}" cy="${(i * 37.3) % 90}" r="${.4 + (i % 3) * .3}" fill="#fff" opacity="${.35 + (i % 4) * .15}"/>`).join('');
const SCENES = {
  dusk: { name: '暮色山稜', art: `<rect width="299" height="177" fill="url(#sc-dusk)"/>${stars}<path d="${hills(98, 14, 1)}" fill="#7c4668"/><path d="${hills(120, 12, 3.2)}" fill="#4b2d55"/><path d="${hills(146, 9, 5)}" fill="#26193a"/>` },
  sea: { name: '深海藍', art: `<rect width="299" height="177" fill="url(#sc-sea)"/><path d="${hills(60, 9, 2)}" fill="#1b6f9c" opacity=".7"/><path d="${hills(92, 9, 4)}" fill="#125782" opacity=".85"/><path d="${hills(126, 9, .6)}" fill="#0b3a62"/>` },
  neon: { name: '霓虹光暈', art: '<rect width="299" height="177" fill="#160f26"/><circle cx="50" cy="40" r="120" fill="url(#sc-n1)"/><circle cx="250" cy="150" r="140" fill="url(#sc-n2)"/><circle cx="170" cy="20" r="80" fill="url(#sc-n3)"/>' },
  plain: { name: '純黑', art: '<rect width="299" height="177" fill="#0e0f12"/>' }
};
const ANIMS = {
  wave: { name: '音波', art: [0, 1, 2, 3, 4].map(i => `<rect class="an-bar" style="animation-delay:${-i * .23}s" x="${16 + i * 9}" y="12" width="5" height="32" rx="2.5"/>`).join('') },
  radar: { name: '水波', art: [0, 1, 2].map(i => `<circle class="an-ring" style="animation-delay:${-i * .7}s" cx="36" cy="28" r="17"/>`).join('') + '<circle cx="36" cy="28" r="4"/>' },
  beat: { name: '心跳', art: `<g class="an-beat"><path transform="translate(18 11) scale(1.5)" d="M12 20C5 15 2 12 2 8a5 5 0 0 1 10-1.500A5 5 0 0 1 22 8c0 4-3 7-10 12z"/></g>` }
};
