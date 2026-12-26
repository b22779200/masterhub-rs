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
// The sign of the program with its name, around 0, 0. The letters are outlines of the typeface Sora.
const LOGO = `<g id="hw-logo"><g transform="translate(-50.39 -10) scale(0.3571) translate(-4 -4)"><path fill="#ffb057" d="M4 17A13 13 0 0 1 17 4L47 4A13 13 0 0 1 60 17L60 18.5A1.5 1.5 0 0 1 58.5 20L45.5 20L45.5 30L43.42 30L37.1 26.9L32 10.5L26.9 26.9L20.58 30L14.5 30L14.5 38.5A1.5 1.5 0 0 1 13 40L5.5 40A1.5 1.5 0 0 1 4 38.5Z"/><path fill="#f4f2f7" d="M60 47A13 13 0 0 1 47 60L17 60A13 13 0 0 1 4 47L4 45.5A1.5 1.5 0 0 1 5.5 44L18.5 44L18.5 34L20.58 34L26.9 37.1L32 53.5L37.1 37.1L43.42 34L49.5 34L49.5 25.5A1.5 1.5 0 0 1 51 24L58.5 24A1.5 1.5 0 0 1 60 25.5Z"/></g><path fill="#f4f2f7" d="M-17.6 6Q-19.11 6 -20.15 5.51Q-21.19 5.03 -21.73 4.18Q-22.28 3.33 -22.28 2.25H-20.11Q-20.11 2.71 -19.86 3.13Q-19.61 3.56 -19.06 3.83Q-18.51 4.09 -17.6 4.09Q-16.78 4.09 -16.24 3.86Q-15.69 3.63 -15.43 3.24Q-15.16 2.86 -15.16 2.37Q-15.16 1.77 -15.67 1.41Q-16.19 1.04 -17.27 0.94L-18.27 0.86Q-19.91 0.72 -20.89 -0.16Q-21.86 -1.05 -21.86 -2.5Q-21.86 -3.58 -21.35 -4.37Q-20.83 -5.16 -19.9 -5.59Q-18.97 -6.03 -17.72 -6.03Q-16.43 -6.03 -15.49 -5.58Q-14.55 -5.12 -14.04 -4.3Q-13.52 -3.48 -13.52 -2.37H-15.69Q-15.69 -2.83 -15.92 -3.23Q-16.14 -3.63 -16.59 -3.88Q-17.04 -4.12 -17.72 -4.12Q-18.38 -4.12 -18.82 -3.9Q-19.26 -3.68 -19.47 -3.31Q-19.69 -2.94 -19.69 -2.5Q-19.69 -1.97 -19.3 -1.57Q-18.91 -1.17 -18.07 -1.1L-17.07 -1.02Q-15.84 -0.91 -14.93 -0.49Q-14.01 -0.07 -13.5 0.64Q-12.99 1.36 -12.99 2.37Q-12.99 3.45 -13.55 4.27Q-14.12 5.09 -15.15 5.54Q-16.19 6 -17.6 6ZM-7.45 5.81Q-8.62 5.81 -9.38 5.5Q-10.14 5.2 -10.51 4.48Q-10.88 3.76 -10.88 2.52L-10.87 -5.17H-8.84L-8.85 2.65Q-8.85 3.28 -8.51 3.62Q-8.18 3.95 -7.55 3.95H-6.22V5.81ZM-12.22 -1.19V-2.78H-6.22V-1.19ZM0.73 5.7V3.19H0.37V0.39Q0.37 -0.34 0.02 -0.7Q-0.34 -1.06 -1.09 -1.06Q-1.48 -1.06 -2.02 -1.05Q-2.57 -1.03 -3.12 -1.01Q-3.68 -0.98 -4.12 -0.95V-2.8Q-3.76 -2.83 -3.31 -2.85Q-2.86 -2.88 -2.38 -2.89Q-1.9 -2.9 -1.48 -2.9Q-0.17 -2.9 0.7 -2.56Q1.57 -2.21 2.01 -1.48Q2.45 -0.74 2.45 0.45V5.7ZM-2 5.92Q-2.92 5.92 -3.61 5.59Q-4.3 5.27 -4.69 4.66Q-5.07 4.04 -5.07 3.19Q-5.07 2.26 -4.61 1.66Q-4.15 1.06 -3.32 0.77Q-2.48 0.48 -1.36 0.48H0.61V1.77H-1.39Q-2.13 1.77 -2.53 2.14Q-2.93 2.5 -2.93 3.08Q-2.93 3.66 -2.53 4.02Q-2.13 4.37 -1.39 4.37Q-0.94 4.37 -0.55 4.21Q-0.16 4.04 0.09 3.65Q0.34 3.26 0.37 2.56L0.91 3.17Q0.83 4.06 0.48 4.67Q0.12 5.28 -0.49 5.6Q-1.11 5.92 -2 5.92ZM4.79 5.7V-2.78H6.5V0.81H6.46Q6.46 -1.01 7.24 -1.95Q8.02 -2.89 9.53 -2.89H9.85V-1H9.25Q8.15 -1 7.55 -0.41Q6.96 0.18 6.96 1.29V5.7ZM11.41 5.7V-5.7H13.58V5.7ZM10.35 -4.08V-5.7H13.58V-4.08ZM21.19 5.7V3.19H20.83V0.39Q20.83 -0.34 20.47 -0.7Q20.11 -1.06 19.37 -1.06Q18.98 -1.06 18.43 -1.05Q17.89 -1.03 17.33 -1.01Q16.78 -0.98 16.34 -0.95V-2.8Q16.7 -2.83 17.15 -2.85Q17.6 -2.88 18.08 -2.89Q18.56 -2.9 18.98 -2.9Q20.29 -2.9 21.16 -2.56Q22.03 -2.21 22.47 -1.48Q22.91 -0.74 22.91 0.45V5.7ZM18.46 5.92Q17.54 5.92 16.85 5.59Q16.15 5.27 15.77 4.66Q15.39 4.04 15.39 3.19Q15.39 2.26 15.85 1.66Q16.3 1.06 17.14 0.77Q17.97 0.48 19.1 0.48H21.07V1.77H19.07Q18.33 1.77 17.93 2.14Q17.53 2.5 17.53 3.08Q17.53 3.66 17.93 4.02Q18.33 4.37 19.07 4.37Q19.52 4.37 19.91 4.21Q20.29 4.04 20.55 3.65Q20.8 3.26 20.83 2.56L21.36 3.17Q21.28 4.06 20.93 4.67Q20.58 5.28 19.97 5.6Q19.35 5.92 18.46 5.92ZM28.92 5.81Q27.75 5.81 26.99 5.5Q26.24 5.2 25.86 4.48Q25.49 3.76 25.49 2.52L25.5 -5.17H27.53L27.52 2.65Q27.52 3.28 27.86 3.62Q28.2 3.95 28.82 3.95H30.15V5.81ZM24.15 -1.19V-2.78H30.15V-1.19ZM35.73 6Q34.63 6 33.82 5.63Q33.01 5.25 32.48 4.63Q31.94 4 31.68 3.22Q31.41 2.44 31.41 1.62V1.33Q31.41 0.48 31.69 -0.31Q31.96 -1.1 32.5 -1.72Q33.04 -2.34 33.85 -2.71Q34.65 -3.08 35.71 -3.08Q36.83 -3.08 37.7 -2.65Q38.57 -2.22 39.1 -1.45Q39.62 -0.69 39.68 0.33H37.57Q37.49 -0.32 37.02 -0.76Q36.55 -1.2 35.71 -1.2Q35 -1.2 34.52 -0.86Q34.05 -0.52 33.82 0.09Q33.58 0.69 33.58 1.48Q33.58 2.23 33.81 2.83Q34.03 3.44 34.5 3.78Q34.98 4.12 35.73 4.12Q36.3 4.12 36.71 3.92Q37.11 3.72 37.35 3.36Q37.6 3.01 37.65 2.55H39.76Q39.7 3.58 39.17 4.36Q38.63 5.13 37.74 5.56Q36.85 6 35.73 6ZM41.5 5.7V-5.7H43.67V0.95H43.3Q43.3 -0.32 43.62 -1.21Q43.94 -2.11 44.6 -2.58Q45.25 -3.05 46.24 -3.05H46.33Q47.79 -3.05 48.54 -2.04Q49.29 -1.04 49.29 0.87V5.7H47.12V0.66Q47.12 -0.15 46.66 -0.62Q46.19 -1.09 45.44 -1.09Q44.65 -1.09 44.16 -0.57Q43.67 -0.05 43.67 0.8V5.7Z"/></g>`;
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
  gradient('strip', [[0,'0a0b0e',0],[16,'0a0b0e'],[84,'0a0b0e'],[100,'0a0b0e',0]], across),
  gradient('track', [[0,'07080a'],[.8,'0e0e12'],[97,'121318'],[100,'51535c']]),
  ...[1, 3, 6].map(n => `<filter id="hw-soft${n}" x="-70%" y="-80%" width="260%" height="290%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="${n}"/></filter>`),
  `<filter id="hw-noise"><feTurbulence type="fractalNoise" baseFrequency=".87" numOctaves="2" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/></filter>
  <pattern id="hw-grain" width="64" height="64" patternUnits="userSpaceOnUse"><rect width="64" height="64" filter="url(#hw-noise)" opacity=".13"/></pattern>
  <pattern id="hw-mesh" width="3" height="3" patternUnits="userSpaceOnUse"><path d="M0 3L3 0" stroke="#737681" stroke-width=".65"/></pattern>
  <g id="hw-spun">${spunMetal()}${range(36).map(i => circle(0,0,1+i*.63,edge('ffffff',.12)+' opacity=".11"')).join('')}</g>
  <mask id="knobled"><circle cx="50" cy="50" r="29" fill="none" stroke="white" stroke-width="8"/><circle cx="50" cy="43" r="26.2" fill="black"/><circle cx="50" cy="50" r="26" fill="black"/></mask>
  <mask id="faderled"><rect x="25" y="26" width="10" height="146" rx="2" fill="white"/></mask>
  ${LOGO}`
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
    rect(48,239,304,25,2,fill('metal')) + rect(52,241,296,21,1,fill('mesh')) +
    // Along the strip, but never upside down.
    group(200,252.5,turn === 180 ? 180 : 0, rect(-88,-12.5,176,25,0,fill('strip')) + '<use href="#hw-logo"/>');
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
