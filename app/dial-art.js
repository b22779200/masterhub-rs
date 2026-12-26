// Static screen art. The renderer owns the readings, tracks and live progress.
import { MOTION, dialMotion } from './motion-art.js';
// Gaps are measured in degrees on the arc and in screen units on the bar.
const cool = {cyan:'#55e3ff',green:'#66eb91',amber:'#ffbd48',red:'#ff716d'};
const warm = {cyan:'#74e5eb',green:'#a3ef74',amber:'#ffb057',red:'#ff7161'};
const dark = {cyan:'#006375',green:'#136431',amber:'#964700',red:'#ac1535'};
function skin(ink,soft,track,tones,width,segments=0,gap=0,blocks=0,cap='round') {
  return {ink,soft,track,tones:{...tones},
    ring:{r:104,width,cap:segments?'butt':cap,segments,gap},
    bar:{height:width>=12?10:8,radius:blocks?1:cap==='butt'?0:4,segments:blocks,gap:blocks?2:0}};
}
const night = (...args)=>skin('#f8fbff','#c7dbea','#374256',cool,...args);
const amber = (...args)=>skin('#fff9eb','#f1d9bd','#55404a',warm,...args);
const day = (...args)=>skin('#171a28','#333b4b','#c3c4be',dark,...args);
export const DIAL_SKINS = {
  circuit:night(7,27,2,16), steel:night(13,15,2,10),
  twokey:amber(12), titanium:night(8), arcade:night(12,30,2,20),
  compass:day(10,0,0,0,'butt'), critter:amber(14), gale:night(10,9,3,8),
  gauge:night(13,54,1,24), fold:night(10,12,2,12),
  starlatch:skin('#f4f2f7','#ebdfe1','#514951',warm,12,0,0,0,'butt'),
  folio:day(6), sashiko:night(8,36,3,18), diner:day(13,9,2,9),
  plasma:night(6), pudding:day(14), seal:amber(11,0,0,0,'butt'),
  summit:amber(8,18,2,12), marquee:amber(10,24,3,16), vinyl:night(7),
  latchlive:amber(12,32,1,16), tide:night(10), equalizer:night(12,25,2,20),
  escapement:amber(12,40,1,16), bloom:day(10,24,2,12), starpath:night(7,30,1,15),
  reel:amber(10,30,1,20), surge:night(12,32,1,16), iris:night(9,24,1,12), flight:day(9,36,2,18)
};

const field = {
  circuit:'#071c24',steel:'#182431',twokey:'#191821',titanium:'#151d2c',
  arcade:'#181135',compass:'#dcf4f2',critter:'#361c38',gale:'#121528',
  gauge:'#101e25',fold:'#151834',starlatch:'#232228',folio:'#fbfaf5',
  sashiko:'#13284a',diner:'#fff5dc',plasma:'#180d30',pudding:'#ffe2ea',
  seal:'#521513',summit:'#181d38',marquee:'#360e20',vinyl:'#121217'
};
const group=(attrs,h)=>'<g '+attrs+'>'+h+'</g>';
const rect=(x,y,w,h,f,rx=0)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${f}"/>`;
const dot=(x,y,r,f)=>`<circle cx="${x}" cy="${y}" r="${r}" fill="${f}"/>`;
const path=(d,f)=>`<path d="${d}" fill="${f}"/>`;
const line=(d,w,f)=>`<path d="${d}" fill="none" stroke="${f}" stroke-width="${w}" stroke-linecap="round"/>`;
const repeat=(n,fn)=>Array.from({length:n},(_,k)=>fn(k)).join('');
const spin=(n,body)=>repeat(n,k=>group(`transform="rotate(${360*k/n} 36 36)"`,body));

// Draw on a common 72-unit grid. The outer trim can be bright at the poles.
// Its subdued impression continues through the corners of the reading area.
function surface(style,uid,key,gauge) {
  if(!Object.hasOwn(field,style)) return {defs:'',back:''};
  const base=field[style],id=String(uid??'dial').replace(/[^a-z0-9_-]/gi,'_')+(key?'-key':gauge?'-arc':'-open');
  const gold='#ffb057',ice='#f4f2f7',blue='#51defa',pink='#ff92b3';
  let defs='',trim='',wash='';
  const rim=(r,w,f)=>`<circle cx="36" cy="36" r="${r}" fill="none" stroke="${f}" stroke-width="${w}"/>`;
  const gradient=(colors)=>{
    defs+=`<linearGradient id="${id}-paint" x2=".8" y2=".65">${colors.map((f,k)=>`<stop offset="${k/(colors.length-1)}" stop-color="${f}"/>`).join('')}</linearGradient>`;
    return 'url(#'+id+'-paint)';
  };
  switch(style){
    case 'circuit':
      trim=spin(4,line('M15 8H24L28 4H38L41 7H48M30 8H35',1,blue)+dot(48,7,1.6,ice)+dot(35,8,1.2,blue));
      wash=repeat(9,j=>repeat(9,k=>dot(j*8+4,k*8+4,.45,blue)));break;
    case 'steel':
      trim=spin(4,path('M17 8L22 2H30L25 8ZM28 8L33 2H41L36 8ZM39 8L44 2H52L47 8Z','#9abeda')+dot(54,8,2,ice)+line('M53 9L55 7',1,base));break;
    case 'twokey':
      trim=rim(33,6,'#817584')+spin(2,rect(32,0,8,9,base,4)+rect(34,1,4,6,gold,2));break;
    case 'titanium':
      trim=rim(32.5,6,gradient([ice,'#445576',ice,'#839ecb',base,ice]))+rim(28.8,.65,ice);break;
    case 'arcade':
      trim=spin(4,rect(21,5,7,4,blue)+rect(28,3,6,4,pink)+rect(34,1,6,4,ice)+rect(40,3,6,4,pink)+rect(46,5,6,4,blue));
      wash=repeat(18,k=>rect(0,k*4,72,1,blue));break;
    case 'compass':
      trim=spin(4,dot(36,-6,14,'#127b83')+dot(36,4,1.6,base));break;
    case 'critter':
      trim=spin(4,dot(27,-1,9,pink)+dot(39,-3,10,'#cea1ff')+path('M51 3L52 7L56 8L52 9L51 13L50 9L46 8L50 7Z','#ffe794'));break;
    case 'gale':
      trim=spin(2,path('M11 11L25 0H42L34 7ZM38 7L46 0H52L45 7Z','#ff5363')+path('M49 7L56 0H59L52 7Z',ice));break;
    case 'gauge':
      trim=spin(48,rect(35.6,1,.8,3,blue))+spin(12,rect(35.3,1,1.4,6,ice));break;
    case 'fold':
      trim=spin(4,path('M13 8L31 0L43 9Z','#8784ff')+path('M31 0L58 8L43 9Z','#49cde4'));break;
    case 'starlatch': {
      const jaw=key?'M0 0H72V2H53V4H38L36 1L34 4H0Z':
        'M1 34A35 35 0 0 1 67 20H60V17H54Q50 9 42 8H38L36 3L34 8Q18 8 10 24H7V30H5V34Z';
      trim=path(jaw,gold)+group('transform="rotate(180 36 36)"',path(jaw,ice));
      break;
    }
    case 'folio':
      trim=spin(2,rect(18,1,12,5,'#0d5963',1)+rect(31,1,11,5,'#53b0ad',1)+rect(43,1,8,5,'#ef8250',1));
      wash=repeat(8,k=>rect(0,k*10,72,.45,'#223454'));break;
    case 'sashiko':
      trim=spin(32,line('M35 3H37',1.2,ice))+spin(4,line('M33 2L39 8M33 8L39 2',1.6,gold));
      wash=repeat(14,k=>line('M'+(k*11-72)+' 72l72 -72',1.5,ice));break;
    case 'diner':
      trim=spin(2,rect(0,0,72,4,'#dc492c')+rect(0,5,72,2,'#118b82'))+dot(0,36,6,'#dc492c')+dot(72,36,6,'#dc492c');break;
    case 'plasma': {
      const rail='M3 38A33 33 0 0 1 38 3';
      trim=line(rail,2,blue)+group('transform="rotate(180 36 36)"',line(rail,2,'#f776ff'));
      wash=rim(32,9,gradient([blue,'#f776ff']));break;
    }
    case 'pudding':
      trim=rim(34,6,'#fa9cb1')+line('M16 11Q23 5 31 5',2.5,ice)+dot(36,5,1.5,ice)+dot(61,57,4,'#ffa958')+dot(56,62,2,pink);break;
    case 'seal':
      trim=group('transform="rotate(-5 36 36)"',spin(4,path('M0 1L72 0V5L55 4L47 6L0 4Z','#fff1d8')+line('M17 7H51',.8,'#fff1d8')));
      wash=repeat(15,k=>rect(k*5,k*19%72,3,1,ice));break;
    case 'summit':
      trim=dot(36,7,6,'#ffe19c')+path('M0 67L19 65L30 67L45 63L72 68V72H0Z','#fb9864')+path('M0 65L26 65L40 69L55 64L72 68V72H0Z','#a85463');
      wash=path('M0 49L15 36L42 56L55 43L72 50V72H0Z','#fb9864');break;
    case 'marquee':
      trim=spin(24,dot(36,3.8,1.9,'#c87729')+dot(36,3.5,1.3,'#fff1a9'))+rim(29.8,.6,gold);
      wash=repeat(6,k=>rect(12*k,0,5,72,pink));break;
    case 'vinyl':
      trim=repeat(4,k=>rim(35-1.7*k,.7,'#9f9caf'))+rim(27,1.8,blue);
      wash=path('M36 36L8 16L24 4ZM36 36L64 56L48 68Z',ice);break;
  }
  const quiet=key?rect(4,4,64,64,base):rect(7,8,58,56,base);
  const body=rect(0,0,72,72,base)+group(`opacity="${gauge ? .58 : 1}"`,trim)
    +group('opacity=".93"',quiet)+group('opacity=".045"',wash);
  if(key) return {defs,back:body};
  // Bleed past the visible radius so the renderer clips the bezel only once.
  defs+=`<clipPath id="${id}">${dot(120,120,119,ice)}</clipPath>`;
  return {defs,back:group(`clip-path="url(#${id})"`,group('transform="scale(3.3333333333)"',body))};
}
export const dialArt=({style,kind,uid})=>Object.hasOwn(MOTION,style)
  ?dialMotion({style,kind,uid,frame:0}):surface(style,uid,false,kind==='gauge');
export const valueBack=({style,uid})=>Object.hasOwn(MOTION,style)
  ?dialMotion({style,kind:'key',uid,frame:0}):surface(style,uid,true,false);

// A writing bubble, a command window and a block lifting off its shadow.
const mark=d=>`<path fill="currentColor" fill-rule="evenodd" d="${d}"/>`;
export const AI_MARKS={
  claude:mark('M1 9Q1 2 9 2H14Q17 2 18 3L15 6H9Q5 6 5 10V12Q5 15 9 15H15Q19 15 19 12V11L23 7V12Q23 19 15 19H12L5 23V18Q1 16 1 12ZM9 13L10 10L19 1Q20 0 22 2L23 3L13 13L9 14Z'),
  codex:mark('M1 3H23V21H1ZM4 8V18H20V8ZM5 10L7 9L11 13L7 17L5 15L8 13ZM12 15H18V17H12Z'),
  antigravity:mark('M12 0L22 5L12 10L2 5ZM2 7L11 12V18L2 13ZM13 12L22 7V13L13 18ZM1 15H4V20H1ZM20 15H23V20H20ZM6 22Q12 19 18 22Q12 25 6 22Z')
};
export function aiMark({service,style,size}) {
  if(!Object.hasOwn(AI_MARKS,service)) return {defs:'',back:''};
  const ink=DIAL_SKINS[style]?.ink??'#f4f1ec';
  const transform=size===72?'translate(6 6) scale(2.5)':'translate(36 36) scale(7)';
  return {defs:'',back:group(`color="${ink}" opacity="${size===72 ? .16 : .13}" transform="${transform}"`,AI_MARKS[service])};
}
