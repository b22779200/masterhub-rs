// Original clean-room primitives. No image inputs, tracing, hardware commands or third-party art.
import SPEC from './device-spec.json' with { type: 'json' };
import { T } from './lang.js';
export { SPEC };
const range = n => Array.from({ length: n }, (_, i) => i);
const unit = mm => mm * 100 / SPEC.coordinate_system.cell_pitch_mm;
export const controlsOf = model => SPEC.modules[model].controls.map(c => ({ ...c, x: unit(c.center_mm[0]), y: unit(c.center_mm[1]), w: unit(c.size_mm[0]), h: unit(c.size_mm[1]) }));
export const controlAt = (model, index) => controlsOf(model)[index];
const rect = (x, y, w, h, r, attributes = '') => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" ${attributes}/>`;
const circle = (x, y, r, attributes = '') => `<circle cx="${x}" cy="${y}" r="${r}" ${attributes}/>`;
// All materials are authored here. The frame and circular parts face the viewer's
// light even when the module is turned. Only the roller's axis follows the mount.
const fill = name => `fill="url(#hw-${name})"`;
const group = (x, y, angle, html) => `<g transform="translate(${x} ${y}) rotate(${angle})">${html}</g>`;
const gradient = (name, stops, direction = 'x2="0" y2="1"') =>
  `<linearGradient id="hw-${name}" ${direction}>${stops.map(([offset, color, alpha = 1]) =>
    `<stop offset="${offset}%" stop-color="#${color}" stop-opacity="${alpha}"/>`).join('')}</linearGradient>`;
const diagonal = 'x2=".4" y2="1"', across = 'x2="1" y2="0"';
const blur = (n, opacity = 1) => `fill="#000" filter="url(#hw-soft${n})" opacity="${opacity}"`;
const round = (r, material) => circle(0, 0, r, fill(material));
const black = 'fill="#060709"';
const edge = (color, width) => `fill="none" stroke="#${color}" stroke-width="${width}"`;

// A lathe finish has alternating bright and dark fans under a softbox.
// Paint in overlapping sectors to avoid antialiasing seams on the cap.
function spunMetal() {
  const point = a => `${(24 * Math.cos(a)).toFixed(3)} ${(24 * Math.sin(a)).toFixed(3)}`;
  return range(180).map(i => {
    const a = i * Math.PI / 90, lobe = Math.cos(3*a - .42);
    const value = Math.round(24 + 62 * Math.pow(lobe, 8) + 12 * Math.cos(2*a + 1) + 5 * Math.sin(i*13));
    return `<path d="M0 0L${point(a)} ${point(a+.043)}Z" fill="rgb(${value},${value+2},${value+6})"/>`;
  }).join('');
}
export const hardwareDefinitions = () => [
  gradient('roll-sheen', [[0,'000',.68],[3,'000',.15],[14,'c1d8ff',.06],[47,'000',.1],[71,'8191a7',.035],[97,'000',.2],[100,'000',.78]], across),
  gradient('shell', [[0,'121318'],[.7,'444753'],[2,'2c2e38'],[12,'181a20'],[50,'0e0f14'],[93,'0a0a0e'],[99,'17191e'],[100,'050507']]),
  gradient('purple', [[0,'692571'],[26,'a63eaf'],[57,'d078d0'],[85,'993796'],[100,'511e60']], 'x1="0" y1="1" x2="1" y2="0"'),
  gradient('edge', [[0,'777985'],[5,'333540'],[27,'18191e'],[68,'0a0b0e'],[94,'282932'],[100,'060709']], diagonal),
  gradient('lip', [[0,'18191f'],[18,'494b55'],[52,'282a32'],[87,'15161c'],[100,'07080b']], diagonal),
  gradient('recess', [[0,'07080b'],[54,'121319'],[93,'30323b'],[100,'575962']], diagonal),
  gradient('panel', [[0,'34363f'],[60,'262830'],[100,'1c1d23']], 'x2=".65" y2=".94"'),
  gradient('metal', [[0,'15161c'],[8,'373943'],[14,'70727b'],[25,'34363d'],[53,'121318'],[79,'08090b'],[91,'36383e'],[100,'121315']], across),
  gradient('cylinder', [[0,'090a0d'],[8,'1b1d24'],[23,'535865'],[33,'30333b'],[48,'17181d'],[70,'090a0c'],[90,'101115'],[100,'030406']]),
  gradient('bearing', [[0,'040507'],[12,'191a1f'],[22,'818694'],[28,'b6b7bf'],[32,'555761'],[49,'17181d'],[82,'050609'],[95,'393a41'],[100,'0d0e10']]),
  gradient('rubber', [[0,'0e1013'],[11,'33353a'],[27,'494a50'],[44,'2e2e33'],[82,'131418'],[100,'090a0c']]),
  gradient('glass', [[0,'cddfff',.21],[28,'cddfff',.072],[46,'e6eeff',.043],[47,'cddfff',.012],[87,'fff',0],[100,'bad4ff',.06]], 'x2=".44" y2="1"'),
  gradient('bezel', [[0,'a5a7b2'],[5,'343640'],[16,'08090d'],[55,'121318'],[89,'030408'],[98,'50535b'],[100,'17181c']], diagonal),
  gradient('track', [[0,'07080a'],[.8,'0e0e12'],[97,'121318'],[100,'51535c']]),
  ...[1, 3, 6].map(n => `<filter id="hw-soft${n}" x="-70%" y="-80%" width="260%" height="290%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="${n}"/></filter>`),
  `<filter id="hw-noise"><feTurbulence type="fractalNoise" baseFrequency=".87" numOctaves="2" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/></filter>
  <pattern id="hw-grain" width="64" height="64" patternUnits="userSpaceOnUse"><rect width="64" height="64" filter="url(#hw-noise)" opacity=".13"/></pattern>
  <pattern id="hw-mesh" width="3" height="3" patternUnits="userSpaceOnUse"><path d="M0 3L3 0" stroke="#737681" stroke-width=".65"/></pattern>
  <g id="hw-spun">${spunMetal()}${range(36).map(i => circle(0,0,1+i*.63,edge('ffffff',.12)+' opacity=".11"')).join('')}</g>
  <mask id="knobled"><circle cx="50" cy="50" r="29" fill="none" stroke="white" stroke-width="8"/><circle cx="50" cy="43" r="26.2" fill="black"/><circle cx="50" cy="50" r="26" fill="black"/></mask>
  <mask id="faderled"><rect x="25" y="26" width="10" height="146" rx="2" fill="white"/></mask>`
].join('');

function housing(w, h) {
  const layer = (d, r, style, dy = 0) => rect(-w/2+d, -h/2+d+dy, w-2*d, h-2*d, r, style);
  return layer(1, 21, black, 1) + layer(2, 20, fill('edge')) +
    layer(3.4, 19, fill('shell')) +
    layer(4.5, 18, edge('8e94a1',1.6)+' opacity=".41" filter="url(#hw-soft1)"') +
    layer(10, 13, edge('464957',6)+' opacity=".47" filter="url(#hw-soft3)"') +
    layer(14, 8, fill('recess')) + layer(16, 6, fill('panel')) +
    layer(16, 6, fill('grain')) +
    layer(16, 6, edge('000000', 4)+' filter="url(#hw-soft3)" opacity=".48"');
}

function keyCap() {
  const box = (d, r, style, dy = 0) => rect(-d, -d+dy, 2*d, 2*d, r, style);
  return box(29, 9, blur(3,.82), 4) + box(30, 9, fill('recess'), 1) +
    box(29.6, 8.8, black) + box(28.6, 8, fill('bezel'), -1) +
    box(27.3, 7, black) + box(26, 6, fill('panel')) +
    '<path d="M-28 -17V-20Q-28-29-19-29H-16" fill="none" stroke="#c7d2df" stroke-opacity=".44" stroke-width=".95" stroke-linecap="round"/>';
}
export function coverGlass(model, turn) {
  if (model === 'M4315') return controlsOf(model).map(c => group(c.x,c.y,-turn,
    rect(-26.5,-26.5,53,53,6,fill('glass')) + rect(-26.5,-26.5,53,53,6,edge('050507',1.4)))).join('');
  if (model === 'M131E') return group(100,100,-turn,round(74,'glass'));
  return '';
}

function knob() {
  return circle(7,11,31,blur(6,.9)) + circle(1,3,34,blur(3,.95)) +
    circle(0,0,34,black) + circle(0,0,32.5,'fill="#696971"') + circle(0,0,29,blur(3,.84)) +
    circle(0,0,26,fill('metal')) + circle(0,-5,26,fill('metal')) +
    rect(-26,-6,52,7,0,fill('metal')) +
    range(27).map(i => {
      const x = 25.8*Math.sin((i-13)*.113), y = Math.sqrt(26*26-x*x);
      return rect(x,y-8,1.12,8,.5,'fill="#020305" opacity=".7"');
    }).join('') + group(0,-7,0, round(26,'edge') + round(25.1,'bezel') +
      '<use href="#hw-spun"/>' + circle(0,0,24,edge('0b0c10',.65)));
}

function dial() {
  return circle(4,6,88,blur(6,.9)) + circle(0,3,88,black) +
    round(88,'metal') + range(60).map(i =>
      group(0,0,i*6, rect(-2.85,-89,5.7,7,.9,fill('metal')))).join('') +
    round(85,'edge') + round(83.5,'bezel') + round(81,'panel') +
    round(78,'recess') + circle(0,0,75,black) + circle(0,0,74,edge('42444f',.7));
}

// The two fluted cylinders share a deep pocket. Project equal angular steps
// onto the visible half, so ridges crowd together at the silhouette.
export function flutes(c, phase, turn) {
  const r = c.h/2, left = c.x-c.w/2, sign = turn >= 180 ? -1 : 1;
  return range(11).map(i => {
    const a = ((i+phase)/11-.5)*Math.PI, y = c.y+r*Math.sin(a), pitch = Math.cos(a)*r*Math.PI/11;
    const shine = .07+.33*Math.pow(Math.max(0,Math.cos(a+.55*sign)),6);
    return rect(left,y-pitch*.26,c.w,pitch*.52,.4,'fill="#010205" opacity=".88"') +
      rect(left,y-sign*pitch*.32-.35,c.w,Math.min(.85,pitch*.18),.25,`fill="#c6d6ed" opacity="${shine}"`);
  }).join('') + rect(left,c.y-r,c.w,2*r,1,fill('roll-sheen'));
}
function roller(c, turn) {
  const width = c.w, r = c.h/2;
  const collar = (x, side) => group(x,0,0,
    rect(-9.4,-r,18.8,2*r,2,fill('rubber')) + rect(-9.4,-r,18.8,2*r,2,fill('grain')) +
    rect(-9.4,-r,18.8,2*r,2,fill('roll-sheen')) +
    rect(-side*7-1.5,-r+.5,3,2*r-1,.7,fill('cylinder')) +
    rect(side*5.8-1,-r,2,2*r,.45,fill('bearing')) +
    rect(side*7-2,-r,4,2*r,1,fill('cylinder')) + rect(side*9,-r,1,2*r,0,'fill="#acadb3" opacity=".48"'));
  return group(c.x,c.y,turn >= 180 ? 180 : 0,
    rect(-width/2-18,-r+4,width+36,2*r,4,blur(3)) +
    collar(-width/2-8.7,1) + collar(width/2+8.7,-1) +
    rect(-width/2,-r,width,2*r,1,fill('cylinder')));
}
function track() {
  return rect(-7,24,14,150,2,fill('recess')) + rect(-6,25,12,148,1,black) +
    rect(-5,26,10,146,1,fill('track'));
}
export function faderCap(turn = 0) {
  return group(25,18,-turn,circle(4,7,22,blur(6,.9))) +
    rect(0,0,50,36,14,black) + rect(1,0,48,33,13,fill('rubber')) +
    rect(1,12,48,22,11,fill('edge')) + rect(2,13,46,20,10,black) +
    rect(4,14,42,17,8,fill('mesh'));
}

// The sidewall insert belongs to the module, outside the counter-rotated lighting group.
function cornerInsert({ position, visible_mm, ribs }) {
  if (position !== 'top-left') return '';
  const width = unit(visible_mm), radius = 22;
  const arc = (d, thickness, color) => `<path d="M${d} 25V22A${radius-d} ${radius-d} 0 0 1 22 ${d}H25" fill="none" stroke="${color}" stroke-width="${thickness}"/>`;
  return `<g class="corner-insert">${arc(width/2+.4,width,'url(#hw-purple)')}${range(ribs).map(i =>
    arc(.5 + width*.56*i/ribs,width*.045,'#47174e')).join('')}${arc(width+.5,.8,'#111017')}</g>`;
}

export function moduleBody(model, turn = 0) {
  const [cols, rows] = SPEC.modules[model].cells, w = cols*100, h = rows*100;
  const controls = controlsOf(model);
  let body = group(w/2,h/2,-turn,turn%180 ? housing(h,w) : housing(w,h));
  if (model === 'M4315') body += rect(44,238,312,29,3,black) +
    rect(48,239,304,25,2,fill('metal')) + rect(52,241,296,21,1,fill('mesh'));
  if (model === 'M032LE') body += rect(19,23,w-38,54,8,fill('recess')) + rect(20,24,w-40,51,7,black) +
    rect(w/2-8,32,16,36,1,fill('bearing')) + rect(w/2-1,32,2,36,0,black);
  if (model === 'M003K') body += '<path d="M100 52V107L52 139M100 107L148 139" stroke="#111216" fill="none" stroke-width="10"/><path d="M100 52V107L52 139M100 107L148 139" stroke="#30323a" fill="none" stroke-width="6"/>';
  for (const c of controls) {
    if (c.kind === 'roller') body += roller(c,turn);
    else if (c.kind === 'fader') body += group(c.x,0,0,track());
    else body += group(c.x,c.y,-turn,c.kind === 'key' ? keyCap() : c.kind === 'dial' ? dial() : knob());
  }
  return body + cornerInsert(SPEC.modules[model].corner);
}


/** Stable SDK cell/side identity. The authored pad artwork is never used for placement math. */
export function contactFor(model, at, standing = false) {
  if (!at || !SPEC.modules[model]) return null;
  let [x, y, turn] = at, [w, h] = SPEC.modules[model].cells;
  if (standing) {
    const height = turn % 180 ? w : h;
    [x, y, turn] = [SPEC.base.cells[0]-y-height, x, (turn+90)%360];
  }
  let cx = w-1, cy = h-1, side = SPEC.modules[model].contact_side;
  for (let t=0; t<turn; t+=90) {
    [cx, cy, w, h] = [h-1-cy, cx, h, w];
    side = { bottom:'left', left:'top', top:'right', right:'bottom' }[side];
  }
  return SPEC.contacts.find(p => p.column === x+cx+1 && p.row === y+cy+1 && p.side === side) || null;
}
export function compareContacts(layout, actual) {
  return layout.shown.map(model => {
    const expected = contactFor(model, layout.at[model], layout.standing);
    // The engine reports SDK cells in the canonical lying-base frame even when standing is true.
    const reported = actual?.[model] ? contactFor(model, actual[model], false) : null;
    return { model, expected: expected?.id || null, reported: reported?.id || null,
      status: !actual?.[model] ? 'unavailable' : !reported || !expected ? 'invalid' : expected.id === reported.id ? 'match' : 'mismatch' };
  });
}
export function contactsPanel(layout, actual, showContacts) {
  const status = { unavailable:T('尚無實機位置'), invalid:T('接點無法對應'), match:T('接點相符'), mismatch:T('接點不同') };
  return `${showContacts ? contactOverlay(layout) : ''}<details class="contact-check"${showContacts ? ' open' : ''}><summary>${T('接點核對')}</summary><p>${T('金色代表已占用的接點。另有一組用途未知的 12 針接點。USB 位置依照片估計，尚未用實機確認。')}</p><table><thead><tr><th>${T('模組')}</th><th>${T('畫面／引擎')}</th><th>${T('核對結果')}</th></tr></thead><tbody>${compareContacts(layout, actual).map(r => `<tr><td>${r.model}</td><td>${r.expected || '—'} / ${r.reported || '—'}</td><td>${status[r.status]}</td></tr>`).join('')}</tbody></table></details>`;
}
const onBase = point => point.map((n, i) => unit(n - SPEC.coordinate_system.grid_origin_mm[i]));
const baseTurn = standing => standing ? `translate(0 ${SPEC.base.cells[0]*100}) rotate(-90)` : '';
export function baseHardware(standing) {
  const pad = ({ center_mm, pins }) => {
    const cols = pins/2, width = cols*7+4;
    return group(...onBase(center_mm),0,rect(-width/2,-9,width,18,2,black) +
      range(pins).map(i => circle((i%cols-(cols-1)/2)*7,i<cols ? -3.5 : 3.5,1.9,'fill="#d2b267"')).join(''));
  };
  return `<g transform="${baseTurn(standing)}" pointer-events="none">${SPEC.contacts.map(pad).join('')}${pad(SPEC.base.auxiliary_contact)}${SPEC.base.alignment_posts_mm.map(point =>
    group(...onBase(point),0,circle(1,2,6,black)+round(5,'edge'))).join('')}</g>`;
}
/** Where a port is on the base as it stands there, for people. */
export const portName = (id, standing) => (standing ? { U1: T('左邊，下面那一孔'), U2: T('左邊，上面那一孔'), U3: T('下邊，右邊那一孔'), U4: T('下邊，左邊那一孔') } : { U1: T('上邊，左邊那一孔'), U2: T('上邊，右邊那一孔'), U3: T('左邊，下面那一孔'), U4: T('左邊，上面那一孔') })[id];
/** `usb`: { now, may }: the port with the cable as the user has said, and whether that can be changed here. */
export function basePorts(standing, usb = {}) {
  const transform = baseTurn(standing);
  return `<g class="usb-ports" transform="${transform}">${SPEC.usb_ports.map(p => {
    const [cx,cy] = onBase(p.center_mm), [dx,dy] = p.exit_direction;
    const x = dx ? -9 : cx, y = dy ? -9 : cy, angle = dx * 90;
    const label = p.estimated_label || '';
    const sideways = (angle + (standing ? -90 : 0)) % 180;
    const offset = (sideways ? 19 + label.length * 2.6 : 21) + (usb.now === p.id ? 26 : 0);
    const here = usb.now === p.id, name = T('USB 孔：{0}', portName(p.id, standing));
    return `<g transform="translate(${x} ${y}) rotate(${angle})" class="usb${here ? ' here' : ''}" ${usb.may ? `data-do="usb:${p.id}" role="button" tabindex="0" aria-pressed="${here}" aria-label="${name}"` : 'pointer-events="none"'}>${usb.may ? `<title>${here ? T('線插在這一孔。再點一次取消標記') : T('線插在這一孔？點一下標記')}</title>${rect(-24,-34,48,46,8,'fill="#000" fill-opacity="0"')}` : ''}${here ? `<path d="M0 -4v-34" stroke="#ffa92e" stroke-width="7" stroke-linecap="round"/>${rect(-9,-17,18,14,4,'fill="#ffa92e"')}` : ''}${rect(-15,-5,30,10,5,here ? 'fill="#3a2506" stroke="#ffa92e" stroke-width="2.5"' : 'fill="#080c10" stroke="#8a959f" stroke-width="1.5"')}${rect(-10,-1,20,2,1,'fill="#75828e"')}${here ? '' : '<path d="M0 -7v-8m-3 3 3-3 3 3" stroke="#b6c3d0" fill="none"/>'}<text transform="translate(0 ${-offset}) rotate(${(standing ? 90 : 0)-angle})" y="2" text-anchor="middle" fill="#b6c3d0" font-size="9">${label}</text></g>`;
  }).join('')}</g>`;
}
// A separate schematic keeps every label clear of keys, handles and live text.
// Slots are inset from the pad edge so neighbours never share a label box.
export function contactOverlay(layout) {
  const occupied = new Map(layout.shown.map(m => [contactFor(m, layout.at[m], layout.standing)?.id, m]));
  const [cols, rows] = SPEC.base.cells, width = cols*100, height = rows*100;
  const [w,h] = layout.standing ? [height,width] : [width,height];
  const slots = { left:[25,34], right:[75,34], bottom:[50,75] };
  const cells = range(cols*rows).map(i => rect(i*100%w+1, Math.floor(i*100/w)*100+1,98,98,7,'fill="#191a20" stroke="#51515e"')).join('');
  return `<svg class="contact-overlay" viewBox="0 0 ${w} ${h}" role="img" aria-label="${T('顯示 27 個接點')}">${cells}${SPEC.contacts.map(p => {
    const [dx,dy] = slots[p.side];
    let x = (p.column-1)*100+dx, y = (p.row-1)*100+dy;
    if (layout.standing) [x,y] = [y,width-x];
    const model = occupied.get(p.id);
    return `<g data-pad="${p.id}" data-occupant="${model || ''}" transform="translate(${x} ${y})"><title>${p.id}${model ? ` · ${model}` : ''}</title><rect x="-20" y="-15" width="40" height="30" rx="5" fill="${model ? '#f6c663' : '#122631'}" stroke="${model ? '#fff3c5' : '#8cc4da'}"/><text y="6" text-anchor="middle" font-size="18" font-weight="700" fill="${model ? '#171c22' : '#e5f6ff'}">${p.id}</text></g>`;
  }).join('')}</svg>`;
}
