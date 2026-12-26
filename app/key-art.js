// Original MasterHUB artwork. All face coordinates are in a 72-unit square.
export const KEY_STYLES = [
  { id: 'circuit' },
  { id: 'steel' },
  { id: 'twokey' },
  { id: 'titanium' },
  { id: 'arcade' },
  { id: 'compass' },
  { id: 'critter' },
  { id: 'gale' },
  { id: 'gauge' },
  { id: 'fold' },
  { id: 'starlatch' },
  { id: 'folio' },
  { id: 'sashiko' },
  { id: 'diner' },
  { id: 'plasma' },
  { id: 'pudding' },
  { id: 'seal' },
  { id: 'summit' },
  { id: 'marquee' },
  { id: 'vinyl' },
  { id: 'latchlive' },
  { id: 'tide' },
  { id: 'equalizer' },
  { id: 'escapement' },
  { id: 'bloom' },
  { id: 'starpath' },
  { id: 'reel' },
  { id: 'surge' },
  { id: 'iris' },
  { id: 'flight' }
];

const colors={red:'#ff514e',cyan:'#2ad2e4',green:'#35dd87',violet:'#ab77ff',amber:'#ffac30',blue:'#5295ff',pink:'#fa6aac',white:'#d5d8e0'};
const rgb=h=>h.match(/[a-f0-9]{2}/gi).map(x=>parseInt(x,16));
const mix=(a,b,t)=>'#'+rgb(a).map((x,i)=>Math.round(x*(1-t)+rgb(b)[i]*t).toString(16).padStart(2,'0')).join('');
const white='#ffffff',black='#090c13',orange='#ffb257';
const shift=(x,y,h)=>g('translate('+x+' '+y+')',h);
const rot=(a,h,x=36,y=36)=>g('rotate('+a+' '+x+' '+y+')',h);
const op=(a,h)=>'<g opacity="'+a+'">'+h+'</g>';
const square=(d,w,f)=>s(d,w,f,'butt');
// Paint slots are resolved after the caller selects a colour.
const W='@W',A='@A',D='#15151d',B='@B',L='@L',M='@M';
const p=(d,f=W)=>'<path fill="'+f+'" fill-rule="evenodd" d="'+d+'"/>';
const c=(x,y,r,f=W)=>'<circle cx="'+x+'" cy="'+y+'" r="'+r+'" fill="'+f+'"/>';
const r=(x,y,w,h,t=0,f=W)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="'+t+'" fill="'+f+'"/>';
const g=(t,h)=>'<g transform="'+t+'">'+h+'</g>';
const s=(d,w=2.8,f=W,cap='round',join=cap==='round'?'round':'miter')=>'<path fill="none" stroke="'+f+'" stroke-width="'+w+'" stroke-linecap="'+cap+'" stroke-linejoin="'+join+'" d="'+d+'"/>';
const ring=(x,y,R,w=3,f=W)=>'<circle cx="'+x+'" cy="'+y+'" r="'+R+'" fill="none" stroke="'+f+'" stroke-width="'+w+'"/>';
const repeat=(n,fn)=>Array.from({length:n},(_,i)=>fn(i)).join('');
const sun=(n,h)=>repeat(n,i=>g('rotate('+i*360/n+' 18 18)',h));
const star=(x,y,k,f=W)=>g('translate('+x+' '+y+') scale('+k+')',p('M0-11Q2-2 10 0Q2 2 0 11Q-2 2-10 0Q-2-2 0-11',f));
const all=[];
const pixelIcon = rows => '<g shape-rendering="crispEdges">' + rows.split(' ').map((row,y) =>
  repeat(11,x => parseInt(row,16) & (1024 >> x) ? r(1.5 + 3*x,1.5 + 3*y,3,3) : '')).join('') + '</g>';
const loop='M17 28Q11 23 8 23H6Q3 23 3 18T6 13H9L17 7V22';
all.push([
  s('M12 9H17M12 14H16M12 15V9A6 6 0 0 1 24 9V15A6 6 0 0 1 12 15M6 15Q6 26 18 26Q30 26 30 14M18 26V32H25M12 32H18')+c(6,15,2.3),
  s(loop+'M23 13L32 23M32 13L23 23')+c(17,28,2.2),
  s(loop+'M23 14Q27 18 23 22')+c(17,28,2.2),
  s(loop+'M23 14Q27 18 23 22M28 9Q36 18 28 27')+c(17,28,2.2),
  s('M8 21V8Q8 3 13 6L30 16Q33 18 30 20L12 30Q8 32 8 28')+c(8,21,2.5),
  s('M7 24V9A3.5 3.5 0 0 1 14 9V27Q14 31 10 31M29 12V27A3.5 3.5 0 0 1 22 27V9Q22 5 26 5')+c(7,24,2.2)+c(29,12,2.2),
  s('M5 21V6L24 18L5 30M29 6V30')+c(5,21,2.4)+c(29,30,2.4),
  s('M3 14V7H12M24 7H33V14M3 22V29H12M24 29H33V22M22 14A6 6 0 1 0 24 19')+c(22,14,2.2),
  s('M7 23Q4 23 4 19V8Q4 4 8 4H19Q23 4 23 7M12 22V15Q12 12 16 12H28Q32 12 32 16V28Q32 32 28 32H16Q12 32 12 28')+c(12,22,2.2),
  s('M10 7Q6 7 6 11V28Q6 32 10 32H26Q30 32 30 28V11Q30 7 26 7M13 8V4H23V8ZM18 14V25L13 20M18 25L23 20')+c(18,14,2.1),
  s('M13 6L4 15L13 24M5 15H23A8 8 0 0 1 23 31H18')+c(18,31,2.4),
  s('M4 26V9Q4 6 7 6H14L19 11H29Q32 11 32 14V26Q32 30 28 30H8Q4 30 4 26L9 17H25')+c(25,17,2.3),
  ring(18,18,14,2.6)+s('M4 17H31M18 4C8 10 10 27 18 32Q24 28 24 23M21 6L24 11',2.5)+c(24,23,2.3),
  s('M6 26A14 14 0 1 1 30 26M11 30H20')+star(18,17,.92)+c(25,30,2.2),
  s('M12 20V8A5 5 0 0 1 22 8V20A7.5 7.5 0 1 1 12 20M17 14V25M27 8H31M27 14H29')+c(17,25,3.4),
  s('M14 26C14 20 7 20 7 12A11 10 0 0 1 29 12C29 19 22 21 22 25H18V15L14 12M18 15L22 12M14 31H22')+c(22,31,2.1)
]);
const steel=p('M2 13H8L18 5V31L8 23H2ZM7 15H5V21H7Z');
all.push([
  p('M10 8L15 3H26V16L21 21H10ZM10 9V12H18V9ZM10 15V17H16V15Z')+p('M4 15H8V23H23L28 18V14H32V21L25 27H21V30H26V33H10V30H15V27H4Z'),
  steel+p('M21 14L24 11L27 15L31 11L34 14L30 18L34 22L31 25L27 21L24 25L21 22L25 18Z'),
  steel+p('M22 16H32V21H22Z'),steel+p('M21 16H25V11H30V16H34V21H30V26H25V21H21Z'),
  p('M6 4H11L33 17V20L11 32H6ZM10 10V24L14 22V12Z'),
  p('M5 10L11 5H15V26L9 31H5ZM21 10L27 5H31V26L25 31H21Z'),
  p('M3 5H7L24 16V20L7 31H3ZM26 9L32 5V31H26Z'),
  p('M2 12L7 7H14L16 4H25L27 8H34V25L29 30H2ZM11 19A7 7 0 1 0 25 19A7 7 0 1 0 11 19M5 11V14H10V11Z')+c(18,19,3.6),
  p('M3 9L9 3H24V8H9V24H3ZM12 16L17 11H33V28L28 33H12ZM16 18H27V15H19ZM16 24H25V21H16Z'),
  p('M5 7H11V11H25V7H31V27L26 33H5ZM10 16V28H20L26 22V16ZM13 3H23V8H13Z'),
  p('M2 15L16 3V11H25L33 19V30H22L26 26V21L23 18H16V26Z'),
  p('M2 6H14L18 10H31V14H7L2 24ZM9 17H35L30 30H2Z'),
  p('M2 10L7 5H34V25L29 31H2ZM7 9V12H11V9ZM14 9V12H29V9ZM7 16V26H14V16ZM17 16V26H29V16Z'),
  p('M4 8L9 3H32V25H4ZM18 5L15 11L9 14L15 16L18 22L21 16L27 14L21 11ZM4 28H12V33H4ZM15 28H23V33H15ZM26 28H32V33H26Z'),
  p('M10 6L14 2H21V19L25 23V29L20 34H10L6 30V23L10 19ZM14 8V25H17V8ZM24 5H32V9H24ZM24 12H29V16H24Z'),
  p('M6 9L12 3H25L31 9V16L24 24H12L6 16ZM11 11V15L16 20H19V17L15 13V9ZM12 27H25L21 33H15Z')
]);
const horn=r(2,12,6,12,2)+p('M10 12L17 6Q20 4 20 8V28Q20 32 17 30L10 24Z');
all.push([
  r(11,2,14,20,7)+s('M12 9H17M12 14H16',2.3,D)+s('M6 15Q6 26 18 26T30 15M18 26V32M12 32H24',3.6,A),
  horn+s('M24 14L32 22M32 14L24 22',4,A),
  horn+r(23,14,4,8,2,A),horn+r(23,12,4,12,2,A)+r(30,7,4,22,2,A),
  p('M6 8Q6 3 11 5L23 12V24L11 31Q6 33 6 28Z')+p('M25 13L32 17Q34 18 32 19L25 23Z',A),
  r(6,5,10,26,4)+r(20,5,10,26,4,A),
  p('M4 7Q4 3 8 5L23 15Q26 18 23 21L8 31Q4 33 4 29Z')+r(27,5,6,26,3,A),
  r(2,8,32,22,5)+r(11,4,14,9,3)+c(19,19,9,D)+c(19,19,6,A)+c(7,13,1.7,D),
  r(3,3,21,21,4,A)+r(9,9,26,26,6,D)+r(12,12,21,21,4)+r(16,17,12,3,1.5,D)+r(16,23,8,3,1.5,D),
  r(5,6,26,27,4)+r(10,3,16,10,3,D)+r(12,2,12,8,2,A)+p('M16 15H20V21H25L18 29L11 21H16Z',D),
  s('M12 14H22Q31 14 31 22T22 30H18',5)+p('M3 16Q1 14 3 12L13 4Q16 2 16 6V22Q16 26 13 24Z',A),
  p('M3 26V8Q3 5 6 5H14L19 10H29Q32 10 32 13V26Z',A)+r(3,14,30,17,4)+r(8,19,10,3,1.5,D),
  r(2,5,32,26,5)+r(6,9,24,4,2,D)+p('M15 16L32 23L25 25L22 33Z',A)+c(9,20,2.7,D),
  star(18,13,1.17)+star(29,7,.41,A)+r(4,26,28,6,3,'#525464')+r(4,26,18,6,3,A),
  s('M10 22V8A5 5 0 0 1 20 8V22',3.5)+c(15,25,9)+c(15,25,5,A)+r(13,12,4,14,2,A)+r(25,6,7,3,1.5)+r(25,12,5,3,1.5),
  p('M9 18A11 11 0 1 1 27 18L23 24H13Z')+s('M14 14L18 18L22 14M18 18V23',2.7,D)+r(12,27,12,6,3,A)
]);
const metal=(h,detail='')=>g('translate(0 -1.5)',g('translate(0 4)',h.replaceAll(W,B))+g('translate(0 2)',h.replaceAll(W,M))+h.replaceAll(W,'url(#@id)')+detail);
const cone=metal(r(2,11,11,13,4)+p('M8 11L17 5Q20 3 20 7V27Q20 30 17 29L8 24Z'),s('M15 10V23',2,'#ffffffbd'));
all.push([
  metal(r(9,3,18,21,8)+r(16,22,4,7)+r(9,28,18,3,1.5),s('M13 10H23M13 15H23M15 20H21',2.1,D)+c(14,6,1.2,'#fff')),
  cone+metal(s('M25 13L32 21M32 13L25 21',3.8)),
  cone+metal(s('M25 13Q29 17 25 21',3.5)),
  cone+metal(s('M24 13Q27 17 24 21M29 9Q36 17 29 25',3)),
  metal(p('M6 8Q6 2 12 5L30 14Q35 17 30 20L12 30Q6 33 6 27Z'),s('M9 17V9L22 15',1.8,'#fff')),
  metal(r(6,4,9,25,3)+r(21,4,9,25,3),s('M9 13V7H12M24 13V7H27',1.7,'white')),
  metal(p('M3 7Q3 3 7 5L21 14Q25 17 21 20L7 29Q3 31 3 27Z')+r(25,4,7,25,2),s('M6 14V9L13 13M28 8V15',1.6,'white')),
  metal(r(2,8,32,20,5)+r(10,4,16,10,3),c(18,18,9,D)+ring(18,18,6.3,2,M)+c(16,16,2,'white')+r(5,11,4,2,1,D)),
  g('rotate(-13 14 14)',metal(r(4,4,18,21,3)))+g('rotate(9 22 20)',metal(r(13,9,18,21,3),s('M17 15H27M17 20H25',2.3,D))),
  metal(r(5,6,26,25,4),r(10,11,16,16,2,'#15151daa')+s('M18 13V23L14 19M18 23L22 19',2.7,'white'))+metal(r(11,2,14,6,3)),
  metal(p('M3 14L16 3V10C30 10 34 16 31 29C26 21 23 19 16 19V25Z'),s('M8 13L13 9M19 13Q26 13 28 18',1.7,'white')),
  metal(p('M3 26V7Q3 4 6 4H14L18 8H30V26Z'))+metal(p('M3 28L8 13H34L30 28Z'),s('M9 16H30',1.7,'white')),
  metal(c(18,17,14),g('rotate(35 18 17)',p('M18 5L23 17H13Z',D)+p('M18 29L23 17H13Z','white')+c(18,17,2,M))+s('M7 15Q8 9 14 7',1.7,'white')),
  metal(r(4,23,28,7,3))+metal(r(6,14,24,7,3))+metal(r(8,3,20,17,7),star(18,11,.74,D)),
  metal(r(9,2,12,24,6)+c(15,23,8)+c(28,8,4),c(15,23,5,D)+s('M15 9V22',3,D)+c(13,21,1.6,'white')+c(28,8,1.8,D)),
  metal(c(18,13,11)+r(12,19,12,7,3),s('M11 13Q11 7 17 6',2.4,'white')+s('M15 16L18 19L21 16',2.4,D))+metal(r(13,27,10,4,2))
]);
// Each hex value describes one 11-pixel row.
const px=[
  '0f8 0b8 0f8 2ba 2fa 202 104 0f8 020 020 0f8',
  '020 060 0e0 1f1 7ea 7e4 7ea 1f1 0e0 060 020',
  '020 060 0e0 1e0 7ec 7ec 7ec 1e0 0e0 060 020',
  '020 062 0e1 1e9 7e5 7e5 7e5 1e9 0e1 062 020',
  '300 380 3c0 3e0 3f0 3fc 3f0 3e0 3c0 380 300',
  '000 39c 39c 39c 39c 39c 39c 39c 39c 39c 000',
  '606 706 786 7c6 7e6 7f6 7e6 7c6 786 706 606',
  '000 0f0 1f8 7ff 71f 6ef 6ef 6ef 71f 7ff 000',
  '3f8 208 208 27f 241 241 279 041 041 041 07f',
  '0e0 7ff 401 421 421 4f9 471 421 401 401 7ff',
  '000 080 180 3fc 7fe 3c7 183 087 00e 03c 000',
  '000 380 7c0 7fe 400 5ff 5ff 5ff 5ff 3fe 000',
  '000 7ff 57f 7ff 401 411 419 41d 411 7ff 000',
  '040 0e0 1f0 3f8 1f0 0e0 040 000 7ff 7c1 7ff',
  '1c0 140 15c 140 158 140 360 3e0 3e0 3e0 1c0',
  '040 444 0e0 1f0 5f4 1f0 0e0 0e0 000 0e0 040'];
all.push(px.map(pixelIcon));
const geo=p('M2 18A13 13 0 0 1 15 5V31A13 13 0 0 1 2 18Z');
all.push([
  r(13,2,10,19,5)+p('M5 14A13 13 0 0 0 31 14H27A9 9 0 0 1 9 14ZM10 33A8 4 0 0 1 26 33Z'),
  geo+g('rotate(-45 25 18)',r(23,8,4,20)+r(15,16,20,4)),
  geo+c(23,18,4),geo+p('M25 5A16 16 0 0 1 25 31L22 27A11 11 0 0 0 22 9Z')+p('M19 13A5 5 0 0 1 19 23Z'),
  p('M6 3L33 18L6 33Z')+c(11,18,3,D),
  p('M15 4A14 14 0 0 0 15 32ZM21 4A14 14 0 0 1 21 32Z'),
  p('M2 4L22 18L2 32ZM25 4H32V32H25Z'),
  p('M2 9H12L15 5H23L26 9H34V30H2ZM10 19A8 8 0 1 0 26 19A8 8 0 1 0 10 19')+c(18,19,4),
  r(3,3,21,21)+c(22,22,13,D)+c(22,22,10),
  p('M5 12H10V27H26V12H31V32H5ZM15 3H21V14H27L18 23L9 14H15Z'),
  p('M2 13L16 3V10A14 12 0 0 1 16 34V28A8 6 0 0 0 16 16V23Z'),
  p('M3 5H14L20 11H3ZM3 14H33A16 16 0 0 1 17 30H3Z'),
  c(18,18,15)+g('rotate(35 18 18)',p('M18 5L25 24L18 21L11 24Z',D)),
  p('M3 20A15 15 0 0 1 33 20H27A9 9 0 0 0 9 20Z')+p('M15 24L24 13L21 26Z')+c(18,26,4),
  r(10,3,7,20,3.5)+c(13.5,25,8)+ring(26,9,4,3),
  c(18,18,8)+sun(8,p('M15 2H21L18 8Z'))
]);
const eyes=(x,y,k=1)=>g('translate('+x+' '+y+') scale('+k+')',r(-5,-2,3,5,1.5,D)+r(2,-2,3,5,1.5,D)),
toy=(d,extra='')=>s(d,2.7,W)+p(d)+extra;
const cheek=(x,y)=>s('M'+x+' '+y+'l2 -.5',2,A),
yell=toy('M2 15Q2 12 7 12Q19-1 19 9L20 27Q20 34 8 24Q2 25 2 21Z',eyes(11,18,.84)+cheek(14,22));
all.push([
  g('rotate(12 18 18)',toy('M9 13Q8 2 18 3Q28 3 26 15Q26 21 18 21Q9 21 9 13Z',eyes(18,13)+s('M15 7H21',2,D))+s('M5 15Q6 27 18 26Q30 26 31 14M18 26L17 32M11 33L24 31',3.1)),
  yell+s('M24 14L32 23M32 13L24 24',3.4,A),
  yell+s('M25 15Q31 18 25 21',3.6,A),
  yell+s('M25 12L29 7M26 18L33 17M25 24L30 28',3.6,A),
  toy('M6 9Q6 2 14 6L30 16Q35 20 26 23L11 31Q4 33 5 24Z',eyes(15,18)+cheek(18,22)),
  g('rotate(-8 10 18)',r(5,5,11,26,5)+eyes(10,15,.69))+g('rotate(9 26 18)',r(20,7,11,24,5)+eyes(26,17,.69))+star(26,4,.36,A),
  toy('M4 9Q4 3 11 8L22 17Q26 20 19 23L8 30Q3 32 3 26Z',eyes(11,19,.79))+s('M29 7L28 30',6)+cheek(29,10),
  toy('M4 14Q3 9 11 10L14 5L23 6L25 10Q33 9 32 15L31 27Q30 31 5 29Z',c(18,20,8,D)+c(18,20,5,A)+c(16,18,2,'white')+c(27,14,2,D))+star(5,6,.49,A),
  g('rotate(-12 14 14)',r(4,4,19,21,5)+eyes(13,10,.78))+g('rotate(10 23 21)',r(10,10,25,25,7,D)+r(13,13,19,19,5)+eyes(22,21)+s('M20 26Q22 29 25 26',2,D)),
  g('rotate(-6 18 18)',r(5,6,26,27,6)+r(10,2,16,9,4,D)+r(12,3,12,6,3,A)+eyes(18,16)+s('M14 23L18 28L23 22M18 20V27',2.6,D)),
  toy('M4 15L14 5Q17 3 16 12C33 9 36 28 24 31Q27 20 15 20Q17 30 12 25Z',eyes(11,16,.77))+star(29,7,.51,A),
  toy('M3 10Q2 3 13 6L19 12L30 11Q34 11 31 25Q30 32 6 30Z',eyes(18,21)+cheek(9,24)+cheek(25,24)+s('M5 14L14 13',2,D)),
  g('rotate(9 18 18)',r(3,6,30,25,6)+s('M5 14H31',2.5,D)+c(9,10,1.6,D)+c(14,10,1.6,D)+eyes(18,22)+cheek(23,26))+star(30,5,.46,A),
  toy('M17 4Q19 1 22 10L31 14Q35 16 24 20L20 25Q18 29 13 20Q-5 16 12 11Z',eyes(18,15,.9))+s('M6 31L17 30',4,A)+c(24,30,2)+c(30,30,2),
  g('rotate(10 15 17)',r(10,2,11,25,6)+c(15,24,10)+eyes(15,24)+s('M15 8V15',3,A))+ring(29,7,3.5,2.7),
  toy('M10 19Q1 5 17 4Q34 4 25 19L22 24L14 25Z',eyes(18,14)+cheek(21,18))+s('M14 30L22 29M17 33H20',3)+s('M3 7L5 9M30 9L33 6M30 20L33 22',2.7,A)
]);
const speed=(h,tail='M2 12H9M-1 18H6M1 24H7')=>g('translate(6.8 1.5) skewX(-15) scale(.91 .91)',s(tail,2.6,W,'butt')+h),blast=p('M9 13H14L22 5V31L14 23H9Z');
all.push([
  speed(p('M14 3H26V16L22 20H14ZM16 7V10H24V7Z')+s('M10 16V24H25L30 19V14M20 24V31H27M14 31H21',3.4,W,'butt'),'M3 8H11M1 13H8'),
  speed(blast+s('M25 13L34 23M34 13L25 23',3.6,W,'butt')),
  speed(blast+r(25,14,4,8)),speed(blast+r(25,12,3,12)+r(31,8,3,20)),
  speed(p('M10 4L34 18L10 32V21H19L23 18L19 15H10Z')),
  speed(r(10,5,8,26)+r(23,5,8,26)),
  speed(p('M8 5L25 18L8 31V23L15 18L8 13ZM27 5H33V31H27Z')),
  speed(s('M9 14V7H18M24 7H31V14M9 22V29H18M24 29H31V22',3.5,W,'butt')+ring(21,18,5,3.5),'M2 11H5M-1 18H12M2 25H5'),
  speed(p('M7 4H25V8H12V23H7ZM15 11H32V32H15ZM19 15V18H29V15ZM19 22V25H26V22Z'),'M0 11H5M1 17H5M2 28H12'),
  speed(p('M8 7H13V12H26V7H31V32H8ZM15 3H24V9H15ZM18 15V21H13L20 28L27 21H22V15Z')),
  speed(p('M2 16L18 4V11H32V29H19V24H25V19H18V26Z'),'M4 29H15M2 33H10'),
  speed(p('M7 6H17L21 10H30V14H7ZM7 17H35L30 30H7Z'),'M1 11H5M0 19H5M1 25H5'),
  speed(ring(20,18,13,4)+p('M12 22L27 10L22 25L19 20Z'),'M1 10H8M-1 18H14M2 26H8'),
  speed(star(21,14,1.16)+r(7,27,7,5)+r(16,27,7,5)+r(25,27,6,5)),
  speed(c(17,25,8)+r(13,3,8,22)+r(24,5,7,3)+r(24,11,5,3)+c(17,25,3,D)),
  speed(p('M9 6H32L29 17L23 24H14L9 17ZM14 10L16 16H20L18 10ZM14 27H24V32H14Z'))
]);
const speaker=p('M4 13H11L18 7V29L11 23H4Z');
all.push([
  r(13,5,10,17,5)+s('M9 15Q9 25 18 25T27 15M18 25V30',3.2),
  speaker+s('M22 14L30 22M30 14L22 22',3.5,A),speaker+c(24,18,3.4,A),speaker+s('M23 14Q26 18 23 22M28 10Q34 18 28 26',3,A),
  p('M10 5L31 18L10 31Z'),r(9,7,7,22,2)+r(20,7,7,22,2),p('M6 7L23 18L6 29Z')+r(25,7,5,22,1),
  r(5,10,26,18,4)+r(12,6,12,6,2)+c(18,19,7,D)+c(18,19,4,A),
  r(6,6,17,17,3)+r(11,11,20,20,3,D)+r(14,14,15,15,2),
  r(8,8,20,22,3)+r(12,4,12,7,2,D)+r(14,4,8,5,1,A)+p('M16 13H20V19H25L18 26L11 19H16Z',D),
  s('M11 14H21A7 7 0 0 1 21 28H16',4)+p('M4 14L16 4V24Z'),
  p('M5 9H15L19 13H30V26H5ZM5 14V17H22V14Z'),
  g('rotate(41 18 18)',p('M18 3L24 18H12Z')+p('M18 33L24 18H12Z',A)+c(18,18,2.5,D)),
  star(18,18,1.28)+star(28,8,.44,A),
  r(11,5,8,20,4)+c(15,23,7)+c(15,23,3.2,D)+ring(25,10,3.3,2.8,A),
  c(18,18,6)+sun(8,r(16.5,5,3,5,1))
]);
const fold=(a,b,d='',e='')=>p(a)+p(b,A)+(d?p(d,B):'')+(e?p(e,L):''), fan=fold('M2 13L10 12L19 4V31L10 24L2 23Z','M2 13L10 12L19 31L10 24Z','M2 13L10 24L2 23Z','M10 12L19 4L19 17Z');
all.push([
  fold('M10 6L18 2L26 6V17L18 22L10 17Z','M10 6L18 11V22L10 17Z','M18 11L26 6V17L18 22Z','M10 6L18 2L26 6L18 11Z')
    + fold('M3 13L18 26L33 13L27 25L18 29L9 25Z','M18 26L33 13L27 25L18 29ZM18 29L27 33H9Z')
    + s('M12 10L16 12M12 14L16 16',1.7,D,'butt'),
  fan+fold('M22 11L34 22L31 25L22 15Z','M22 22L32 11L34 15L24 25Z'),
  fan+p('M23 13L30 18L23 23Z',A),fan+fold('M22 12L28 18L22 24Z','M26 6L35 18L26 30L31 18Z'),
  fold('M4 3L34 18L4 33L10 18Z','M10 18H34L4 33Z','M4 33L10 18L17 25Z','M4 3L17 11L10 18Z'),
  fold('M5 4L15 8V32L5 28ZM21 8L31 4V28L21 32Z','M5 4L15 18V32L5 28ZM21 18L31 4V28L21 32Z','M5 28L15 18V32ZM21 18L31 28L21 32Z'),
  fold('M2 5L23 18L2 31L7 18ZM25 8L33 4V28L25 32Z','M7 18H23L2 31ZM25 8L33 28L25 32Z','M25 20L33 28L25 32Z'),
  fold('M2 10L12 9L16 4H24L28 9L34 11V29L18 32L2 29Z','M2 10L18 19V32L2 29Z','M18 19L34 11V29L18 32Z')+p('M10 19L18 11L26 19L18 27Z',D)+p('M14 19L18 15L22 19L18 23Z'),
  fold('M2 9L18 2L29 7L13 15Z','M2 9L13 15V29L2 22Z','M13 15L29 7V22L13 29Z')+fold('M10 17L25 10L34 15L19 23Z','M10 17L19 23V34L10 28Z','M19 23L34 15V27L19 34Z'),
  fold('M4 8L18 3L32 8V29L18 33L4 29Z','M4 8L18 13V33L4 29Z','M18 13L32 8V29L18 33Z')+p('M15 6H21V17H26L18 26L10 17H15Z',D)+p('M17 8H19V19H22L18 23L14 19H17Z'),
  fold('M2 15L17 3V10L31 14L34 31L17 20V27Z','M2 15L17 15V27Z','M17 15L31 14L34 31L17 20Z','M17 10L31 14L17 15Z'),
  fold('M2 6H14L19 11H31V28L4 31Z','M4 31L10 16L35 13L30 28Z','M4 31L21 21L35 13L30 28Z','M2 6L14 6L19 11L4 16Z'),
  fold('M4 10L18 2L32 10V26L18 34L4 26Z','M4 10L18 18V34L4 26Z','M18 18L32 10V26L18 34Z')+p('M9 24L26 8L22 26L17 21Z',D)+p('M9 24L26 8L17 21Z'),
  fold('M18 2L23 10L32 14L23 18L18 26L13 18L4 14L13 10Z','M4 14H18V26L13 18Z','M18 14L32 14L23 18L18 26Z','M18 2L23 10L32 14H18Z')+p('M4 29H24L20 33H4Z')+p('M26 29H32V33H22Z',A),
  fold('M10 5L16 2L22 5V19L27 24L23 32L14 34L6 28L10 19Z','M10 5L16 8V24L6 28L10 19Z','M6 28L16 24L27 24L23 32L14 34Z','M16 24L22 19L27 24Z')+p('M25 8L29 4L33 8L29 12Z'),
  fold('M5 11L12 3H24L31 11L24 24H12Z','M5 11L18 15L12 24Z','M18 15L31 11L24 24H12Z','M12 3H24L18 15Z')+fold('M12 26H24L21 33H15Z','M12 26L21 33H15Z')
]);

// Additional controls share parts within each family.
const extraNames = 'headphones keyboard layers list-ordered radio circle-dot history video message-square app-window timer chevron-right chevron-left chevrons-left arrow-left-right repeat moon zap'.split(' ');
const flip = h => g('translate(36 0) scale(-1 1)', h);
const turn = (angle, h) => g('rotate(' + angle + ' 18 18)', h);
const cuts = (d, w = 2.5) => s(d, w, D);
const pixelControls = [
  '0f8 306 603 401 401 70f 70f 70f 70f 70f 000',
  '000 000 7ff 401 555 401 555 401 4f9 7ff 000',
  '020 0f8 3fe 0f8 421 30e 0f8 421 30e 0f8 020',
  '000 6ff 6ff 000 6fe 6fe 000 6fc 6fc 000 000',
  '104 202 489 509 529 579 529 509 489 202 104',
  '0f8 104 202 471 4f9 4f9 4f9 471 202 104 0f8',
  '0f8 104 602 721 7a1 021 039 002 202 104 0f8',
  '000 000 7e1 7e3 7e7 7ef 7e7 7e3 7e1 000 000',
  '000 7ff 7ff 401 555 401 7ff 7ff 1c0 180 100',
  '000 7ff 57f 7ff 401 45d 44d 455 481 7ff 000',
  '070 020 0f9 106 222 421 421 401 202 104 0f8',
  '180 0c0 060 030 018 00c 018 030 060 0c0 180',
  '00c 018 030 060 0c0 180 0c0 060 030 018 00c',
  '063 0c6 18c 318 630 420 630 318 18c 0c6 063',
  '008 00c 7fe 7ff 00c 000 180 7ff 3ff 180 080',
  '008 00c 3fe 60c 408 000 081 183 3fe 180 080',
  '038 0f0 1e0 3c0 3c0 3e1 3f3 1ff 0fe 07c 000',
  '01c 038 070 0e0 1fc 3f8 070 0e0 0c0 180 100'
].map(pixelIcon);

function wireControls() {
  const terminal = (d,x,y) => s(d,2.9) + c(x,y,2.3);
  const next = terminal('M10 5L26 18L10 31',10,5);
  return [
    terminal('M4 21V17A14 14 0 0 1 32 17V25Q32 30 25 30V19H31M4 19H11V30Q4 30 4 25',4,21),
    terminal('M8 29H4V7H32V29H14M9 13H10M17 13H18M25 13H26M9 18H10M17 18H18M25 18H26M12 23H24',8,29),
    terminal('M4 11L18 4L32 11L18 18L4 11M4 18L18 25L32 18M4 25L18 32L32 25',32,25),
    s('M14 7H32M14 18H29M14 29H25') + c(6,7,3) + c(6,18,3) + c(6,29,3),
    s('M8 6Q-3 18 8 30M13 11Q6 18 13 25M28 6Q39 18 28 30M23 11Q30 18 23 25') + c(18,18,3.6),
    s('M24 5A14 14 0 1 0 31 13') + c(24,5,2.3) + c(18,18,7),
    terminal('M4 7V16H13M5 15A13.5 13.5 0 1 1 8 27M18 10V19L24 22',8,27),
    terminal('M14 8H4V28H22V8H20M22 15L32 9V27L22 21',14,8),
    terminal('M15 26L7 32V26Q3 26 3 21V10Q3 5 8 5H28Q33 5 33 10V21Q33 26 28 26H21M11 15H24',15,26),
    terminal('M10 30H4V6H32V30H17M4 13H32M16 23L24 17M18 17H24V23',10,30),
    s('M18 8V3M13 3H23M28 11L31 8M18 20L24 14M13 9A12 12 0 1 0 19 8') + c(18,20,2.5) + c(13,9,2.2),
    next, flip(next), terminal('M17 7L5 18L17 29M31 7L19 18L31 29',31,7),
    terminal('M4 11H32L25 4M32 11L25 18M32 25H4L11 18M4 25L11 32',4,11),
    terminal('M4 17Q4 9 12 9H30L24 3M30 9L24 15M32 19Q32 27 24 27H6L12 21M6 27L12 33',4,17),
    terminal('M17 4A14 14 0 1 0 32 21Q15 26 15 10',15,10) + star(26,11,.47),
    terminal('M21 3L5 21H15L12 33L31 14H20L23 8',21,3)
  ];
}

function controls(i) {
  if(i===0) return wireControls();
  if(i===4) return pixelControls;
  const dual=i===2 || i===6 || i===8, angular=i===1 || i===7;
  const accent=dual ? A : W, round=i===5, kid=i===6;
  const bar=(x,y,w,h,f=W)=>r(x,y,w,h,angular?0:Math.min(3,w/2,h/2),f);
  const board=(x,y,w,h,f=W)=>angular ? shift(x,y,p('M0 5L5 0H'+w+'V'+(h-5)+'L'+(w-5)+' '+h+'H0Z',f)) : r(x,y,w,h,round?8:5,f);
  const line=(d,w=4,col=W)=>s(d,w,col,angular?'butt':'round',angular?'bevel':'round');
  const face=(x,y,z=1)=>kid?eyes(x,y,z):'';
  const right=round?p('M8 3Q23 5 28 18Q23 31 8 33L18 18Z') :
    angular?p('M5 4H16L31 18L16 32H5L20 18Z') : line('M11 6L25 18L11 30',7);
  const chev=right+(dual?c(10,18,3.1,A):'');
  const arrow=(x,y,f)=>shift(x,y,p('M0 0H22V-5L31 3L22 11V6H0Z',f));
  const ind=shift(2,8,arrow(0,0,W));
  const dot=(x,y,rad,f)=>angular?r(x-rad,y-rad,2*rad,2*rad,0,f):c(x,y,rad,f);
  const buttons=repeat(3,k=>dot(10+k*8,15,1.8,D)+dot(10+k*8,20,1.6,D));
  const layer=p('M2 11L18 3L34 11L18 19Z');
  const wave=d=>line(d,3.5);
  const lunar=p('M21 3C13 15 22 27 33 22C27 39 1 34 3 17Q5 5 21 3Z');
  const parts=[
    line(angular?'M5 23V11L12 4H24L31 11V23':'M5 23V16A13 13 0 0 1 31 16V23',4)+bar(2,17,10,14,accent)+bar(24,17,10,14,accent)+(kid?c(18,14,5.5,W)+face(18,14,.72):''),
    board(2,6,32,24)+buttons+bar(10,24,16,3,D)+bar(7,8,11,3,dual?A:D),
    layer+line('M4 18L18 25L32 18',4,accent)+line('M4 25L18 32L32 25',4)+face(18,11,.78),
    repeat(3,k=>dot(6,8+k*10,3,accent)+bar(13,5+k*10,20-k*3,6)),
    wave('M8 6Q-2 18 8 30M28 6Q38 18 28 30')+wave('M13 11Q7 18 13 25M23 11Q29 18 23 25')+c(18,18,4,accent),
    ring(18,18,13,3.6)+c(18,18,8,accent)+face(18,18,.85),
    line('M6 15A13 13 0 1 1 9 28',4.5)+p('M2 5L14 17H2Z',accent)+line('M18 11V19L24 22',3.6,accent),
    board(2,7,20,22)+p('M24 14L34 8V28L24 22Z',accent)+(kid?face(12,18):c(9,14,3,D)),
    board(2,5,32,22)+p('M7 24V34L19 25Z')+(kid?face(18,16):repeat(3,k=>c(10+k*8,16,2.2,D))),
    board(2,5,32,26)+bar(6,9,24,3,D)+p('M11 25L19 17H14V14H26V25H22V20L15 27Z',D),
    ring(18,21,11.7,4)+bar(12,2,12,4,accent)+bar(16,4,4,5,accent)+line('M27 12L31 8',3.8)+line('M18 21L23 15',3.8,accent)+c(18,21,2.6,accent),
    chev, flip(chev),
    line('M17 7L6 18L17 29',5.5)+line('M30 7L19 18L30 29',5.5,accent),
    ind+turn(180,ind.replaceAll(W,accent)),
    line('M5 18V14Q5 9 10 9H26',4.4)+p('M23 2L33 9L23 16Z')+line('M31 18V22Q31 27 26 27H10',4.4,accent)+p('M13 20L3 27L13 34Z',accent),
    lunar+star(26,10,.58,accent)+face(12,21,.74),
    p('M17 3H30L20 15H32L9 34L15 21H4Z')+(dual?p('M15 21L20 15H32L9 34Z',A):'')+face(18,14,.67)
  ];
  return parts.map((h,k)=>{
    if(i===3) return g('translate(1.44 .7) scale(.92)',metal(h));
    if(i===7) return speed(g('translate(6 2.5) scale(.8 .86)',h),'M2 11H8M0 17H6M1 23H7');
    if(kid) return turn(k%2?7:-7,g('translate(.9 .9) scale(.95)',h))+
      ([3,5,11,12,13].includes(k)?star(29,5,.32,A):'');

    return h;
  });
}

// Angled panels are built as separate faces, without masks.
function foldedControls() {
  const right=fold('M7 3L31 18L7 33L16 18Z','M7 33L16 18H31Z','M7 3L20 18H16Z');
  const arrow=fold('M2 7L23 6V2L34 10L22 16V12H5Z','M2 7L34 10L22 16V12H5Z');
  return [
    fold('M3 28V12L12 4L23 2L33 12V28L24 31V17H29L22 7L13 9L7 18H12V31Z','M3 12L12 4L7 18L12 31L3 28ZM24 17L33 12L24 31Z','M22 7L23 2L33 12L29 17Z'),
    fold('M2 9L32 5L35 26L5 31Z','M2 9L35 26L5 31Z','M5 31L14 23L35 26Z')+g('rotate(-7 18 18)',cuts('M8 13H10M15 13H17M22 13H24M9 18H11M16 18H18M23 18H25M12 23H24',2.6)),
    fold('M2 10L19 2L34 11L18 19Z','M2 10L19 2L18 19Z','M2 10L18 14L18 19Z')+p('M2 17L18 22L34 17L18 27Z',A)+p('M2 24L18 30L34 24L18 34Z'),
    repeat(3,k=>shift(0,k*10,fold('M3 3L10 6L3 10ZM13 4H33L28 9H13Z','M13 4L28 9H13Z'))),
    fold('M10 4L2 18L10 32L7 18ZM26 4L34 18L26 32L29 18Z','M2 18L10 32L7 18ZM26 32L29 18H34Z')+p('M10 18L18 9L26 18L18 27Z')+p('M10 18H26L18 27Z',A),
    fold('M18 2L32 10V26L18 34L4 26V10Z','M4 10L18 18L32 10V26L18 34L4 26Z','M18 18L32 10V26L18 34Z')+c(18,18,9,D)+c(18,18,6),
    fold('M3 5L8 9L18 2L31 9L34 23L23 33L8 30L5 23L16 28L27 24L28 13L19 8L12 13L17 17L3 18Z','M34 23L23 33L8 30L5 23L16 28L27 24Z')+s('M19 12V19L23 21',3,W),
    fold('M2 6L23 9V30L2 27Z','M2 6L23 22V30L2 27Z','M2 27L23 22V30Z')+fold('M25 14L34 7V29L25 22Z','M25 14L34 29L25 22Z'),
    fold('M2 7L31 4L34 23L18 25L8 33L9 26L2 27Z','M2 7L18 25L8 33L9 26L2 27Z','M18 25L31 4L34 23Z')+cuts('M10 15L24 13'),
    fold('M3 8L33 4V28L3 32Z','M3 8L33 28L3 32Z','M3 32L18 18L33 28Z')+p('M11 24L20 14H15V11L27 10V21H23V16L15 26Z',D),
    fold('M18 7L30 13L32 26L21 34L7 30L4 16Z','M4 16L21 34L7 30Z','M21 34L30 13L32 26Z')+p('M11 2H25L19 6ZM26 8L31 5L33 10Z')+p('M17 24L15 20L25 13Z',D),
    right,flip(right),shift(1,0,g('scale(.65 1)',flip(right)))+shift(15,0,g('scale(.65 1)',flip(right))),
    arrow+turn(180,arrow),
    fold('M3 18V9L11 6H22V2L33 9L22 16V12H10Z','M3 9L22 6L10 12L3 18Z')+turn(180,fold('M3 18V9L11 6H22V2L33 9L22 16V12H10Z','M3 9L22 6L10 12L3 18Z')),
    fold('M19 2L15 13L22 22L34 21L26 31L13 33L3 23L4 10Z','M4 10L15 13L13 33L3 23Z','M13 33L22 22L34 21L26 31Z')+p('M26 4L30 9L26 14L22 9Z'),
    fold('M17 2H31L20 14L32 17L7 34L14 22L3 19Z','M3 19L20 14L32 17L7 34L14 22Z','M14 22L32 17L7 34Z')
  ];
}


// Each trace starts at its solder pad. Use open contours at the pad where
// possible so the break stays visible even on the smaller labelled faces.
function traces(t) {
  const wire=(d,detail='')=>{
    const [,x,y]=d.match(/^M(\d+) (\d+)/);
    return s(d,2.8)+c(x,y,2.35)+detail;
  };
  const wheel=ring(18,18,14,2.8);
  const screen='M4 25V7H32V29H9';
  const headset='M4 20V17A14 14 0 0 1 32 17V24';
  const beam='M9 5Q-2 18 9 31M27 5Q38 18 27 31';
  const cam='M5 26V8H24V28H10M24 15L33 10V26L24 21';
  const solar='M11 6V3M11 30V33M3 10L5 12M3 26L5 24M18 11L20 9M18 25L20 27';
  const macro='M5 14V5H14V14H10M20 9H27V13M9 19V27H14';
  const dial='M6 26A14 14 0 1 1 30 26M12 31H24M18 4V7';
  const sheet='M4 27V10H32V31H10M9 5H27';
  const doc='M6 29V3H21L30 12M20 4V13H29';
  const forward='M4 8L17 18L4 29V14M19 7L33 18L19 29V13';
  const slots='M4 4H13V13H4V9M23 4H32V13H23V4M4 23H13V32H4V23';
  const L1='M15 11L24 18L15 25';
  return {
    sun:repeat(8,k=>turn(45*k,s('M18 3V7',2.8)))+ring(18,18,7.5,2.8)+c(18,7,2.1),
    'rotate-cw':wire('M29 26A14 14 0 1 1 31 13M31 4V13H22'),
    search:wire('M8 14Q8 8 14 8M22 22L32 32',ring(14,14,11,2.9)),
    settings:wire('M4 10H12M20 10H32M4 26H19M27 26H32',ring(16,10,4)+ring(23,26,4)),
    cable:wire('M5 5V10M11 5V10M3 10H13V17H3V10M8 17V24Q8 31 18 31T28 24V21M23 21V14H33V21H23M25 14V9M31 14V9'),
    check:wire('M4 17L14 27L32 8'),
    x:wire('M6 6L30 30M6 30L30 6'),
    plus:wire('M18 4V32M4 18H32'),
    calendar:wire('M4 26V8H32V32H9M4 15H32M11 4V10M25 4V10M12 23L16 27L24 19'),
    mail:wire(screen+'M4 9L18 20L32 9M23 20L30 27'),
    download:wire('M18 4V23L10 15M18 23L26 15M4 22V31H32V22'),
    shield:wire('M18 32Q4 25 5 9L18 3L31 9Q31 22 23 28M12 17L17 22L24 13'),
    hand:wire('M11 17V8Q11 4 16 6V16M16 6Q16 1 21 4V16M21 7Q26 4 26 9V17M26 12Q31 10 31 15V24L27 32H14L4 19Q3 15 7 16'),
    'pen-line':wire('M6 30L8 21L25 4L32 11L15 28L6 30M20 9L27 16M20 32H32'),
    'trash-2':wire('M8 9L10 32H26L28 9M4 9H32M12 8V4H24V8M15 15V25M21 15V25'),
    'arrow-left':wire('M32 18H4L16 6M4 18L16 30'),
    'arrow-right':wire('M4 18H32L20 6M32 18L20 30'),
    image:wire(screen+'M4 26L14 16L19 21L26 14L32 20',c(11,12,2)),
    'refresh-cw':wire('M4 14Q7 4 18 4Q27 4 31 14M31 5V14H22M32 22Q29 32 18 32Q9 32 5 22M5 31V22H14'),
    'move-horizontal':wire('M18 18H3L11 10M3 18L11 26M18 18H33L25 10M33 18L25 26'),
    'layout-grid':wire(slots+'M23 23H32V32H23V23'),
    monitor:wire('M4 20V5H32V25H4M18 25V31M10 31H26'),
    'align-left':wire('M4 6H32M4 14H21M4 22H28M4 30H17'),
    bell:wire('M18 4Q7 4 7 16V20L3 26H33L29 20V16Q29 6 24 6M14 30Q18 35 22 30'),
    'book-open':wire('M18 30Q11 26 3 27V6Q12 5 18 10Q24 5 33 6V27Q28 26 24 28M18 10V30'),
    bookmark:wire('M8 27V4H28V32L18 24L8 32M13 11H23'),
    bot:wire('M7 25V11H29V30H7M18 11V4M3 17V23M33 17V23M13 18V22M23 18V22'),
    bug:wire('M18 12V24M8 12H28V22A10 10 0 0 1 8 22V12M12 9Q18 -2 24 9M3 8L8 13M28 13L33 8M3 20H8M28 20H33M4 31L9 26M27 26L32 31'),
    calculator:wire('M6 26V3H30V33H6M12 10H24M12 18H13M12 25H13M21 18H24M21 25H24'),
    captions:wire(screen+'M15 14Q9 11 9 18Q9 25 15 22M27 14Q21 11 21 18Q21 25 27 22'),
    'circle-play':wire(L1+'V16',wheel),
    'cloud-sun':wire('M9 30Q-2 26 7 18Q12 17 14 15Q23 8 27 19Q38 23 29 30H15M6 14Q6 5 17 8M11 3V4M3 6L4 7'),
    code:wire('M10 10L3 18L10 26M26 10L33 18L26 26M21 4L15 32'),
    coffee:wire('M4 15V24Q4 31 12 31H18Q25 31 25 24V15H4M25 16Q34 14 33 20Q33 25 25 25M10 10L13 4M17 10L20 4'),
    command:wire('M12 12H8A4.5 4.5 0 1 1 12 8V28A4.5 4.5 0 1 1 8 24H28A4.5 4.5 0 1 1 24 28V8A4.5 4.5 0 1 1 28 12H18'),
    eraser:wire('M4 21L21 4L32 15L17 30H13L4 21M11 14L22 25M24 30H32'),
    'fast-forward':wire(forward),
    'file-search':wire(doc+'M6 33H15M28 28L33 33',ring(23,23,7)),
    'file-text':wire(doc+'M30 18V33H6M12 19H22M12 25H19'),
    film:wire(screen+'M10 7V29M26 7V29M4 14H10M26 14H32M4 22H10M26 22H32'),
    flag:wire('M5 32V5H17L21 9H32L27 16L32 23H19L16 19H10'),
    'gamepad-2':wire('M13 9H23Q30 6 33 24Q34 33 23 24H13Q1 33 3 23Q5 9 9 10M8 17H16M12 13V21M24 19H25M27 15H28'),
    hash:wire('M14 4L9 32M27 4L22 32M5 13H32M4 23H31'),
    heart:wire('M18 31C-13 10 12 -2 18 11C26 -3 45 12 23 27'),
    house:wire('M4 16L18 4L32 16M8 17V31H28V17M15 31V22H21V31'),
    lightbulb:wire('M14 25Q14 22 9 16A10 9 0 1 1 27 16Q22 22 22 25M13 31H23M18 24V16L14 12M18 16L22 12'),
    lock:wire('M6 26V14H30V32H6M10 14V10A8 7 0 0 1 26 10V14M18 21V25'),
    'log-in':wire('M4 18H22L15 11M22 18L15 25M14 5H31V31H14'),
    'log-out':wire('M14 18H32L25 11M32 18L25 25M19 5H5V31H19'),
    'map-pin':wire('M18 32Q6 20 6 14A12 11 0 0 1 30 14Q30 20 22 28',ring(18,14,4.5)),
    maximize:wire('M4 4H14M4 4V14M22 4H32V14M4 22V32H14M32 22V32H22M4 4L13 13M32 32L23 23'),
    minimize:wire('M14 14H4M14 14V4M22 4V14H32M4 22H14V32M32 22H22V32M4 4L14 14M32 32L22 22'),
    music:wire('M12 26V9L30 4V22M12 15L30 10',ring(8,26,4.5)+ring(26,22,4.5)),
    phone:wire('M5 7L13 4L17 13L12 17Q14 22 20 24L24 19L33 23L30 31Q12 35 5 13'),
    pointer:wire('M5 5L32 16L21 20L29 28L24 33L16 24L12 32L7 11'),
    power:wire('M18 4V17M11 7A13.5 13.5 0 1 0 25 7'),
    presentation:wire('M4 5H32M7 5V24H29V5M18 24V28L11 32M18 28L25 32M12 18V15M18 18V10M24 18V13'),
    printer:wire('M7 25H3V11H33V25H29M9 11V4H27V11M10 31V20H26V31H10M25 15H28'),
    'redo-2':flip(t['undo-2']), rewind:flip(wire(forward)),
    save:wire('M4 26V4H24L32 12V32H4M11 4V14H23V4M11 32V21H25V32'),
    scissors:wire('M18 18L32 5M18 18L13 23M13 13L32 31',ring(9,9,5.5)+ring(9,27,5.5)),
    'shopping-cart':wire('M4 5H8L12 24H28L33 10H10M15 16H25',c(14,30,2.6)+c(26,30,2.6)),
    skull:wire('M10 28V24Q4 23 4 15A14 12 0 0 1 32 15Q32 23 26 24V32H10M18 28V32',c(12,17,3)+c(24,17,3)),
    smile:wire('M10 21Q18 32 26 20M12 12V14M23 12V14',wheel),
    sparkles:wire('M14 8Q16 19 26 20Q16 22 14 33Q12 22 3 20Q12 18 14 8M27 3V13M22 8H32'),
    'square-terminal':wire(screen+'M10 13L16 18L10 23M20 23H26'),
    square:wire('M4 26V4H32V32H4'),
    star:wire('M18 4L23 13L33 15L26 22L27 32L18 27L9 32L10 22L3 15L13 13L15 9'),
    'step-forward':wire('M7 6L20 18L7 30M28 5V31'),
    'thumbs-up':wire('M4 15H11L18 4Q24 1 21 13H32L29 27L25 31H4V20M11 15V31'),
    tv:wire('M4 24V9H32V28H4M12 4L18 9L24 4M23 9V28M27 15V17M9 28V32M27 28V32'),
    upload:wire('M18 23V4L10 12M18 4L26 12M4 22V31H32V22'),
    users:wire('M4 30Q4 20 14 20T24 30H10M24 5Q33 10 24 15M26 20Q33 22 33 30',ring(14,10,6)),
    wifi:wire('M4 12Q18 0 32 12M8 18Q18 9 28 18M12 24Q18 18 24 24',c(18,29,2.6)),
    'grip-vertical':repeat(3,j=>ring(11,6+j*12,3,2.4)+c(25,6+j*12,3.8)),
    mouse:wire('M8 17V13A10 10 0 0 1 28 13V23A10 10 0 0 1 8 23M18 4V12M9 17H27'),
    puzzle:wire('M4 32V23Q13 25 11 19Q10 16 4 17V9H13Q11 1 17 3Q21 3 20 9H28V16Q35 14 33 20Q33 23 28 22V32H21Q23 25 17 25Q12 25 14 32H9'),
    'media-stop':wire('M7 23V7H29V29H7',r(12,12,12,12,1)),
    'volume-set':wire(loop+'M28 4V32',c(28,20,4.6)),
    'output-switch':wire('M4 11H8L16 5V28L8 22H4V16M21 17H33L27 11M33 17L27 23'),
    'speaker-headphones':wire('M4 26V6H15V30H4M20 20V15Q20 7 26 7T32 15V20M20 20H23V27H20V20M32 20H29V27H32V20',ring(9.5,21,2.6,2.4)),
    'source-mute':wire('M4 13V23M10 6V29M16 3V20M22 7V14M28 9V13M21 20L32 31M21 31L32 20'),
    'headphones-off':wire('M4 4L32 32M4 22V15L5 12M12 5Q31 -1 32 18V23M4 19H11V30H4V21'),
    'push-to-talk':wire('M10 31V25M3 16Q3 25 10 25T17 16M27 6V21L21 15M27 21L33 15M21 27H33',r(6.5,4,7,16,3.5)),
    'stream-start':wire(beam,p('M12 8L26 18L12 28Z')),
    'stream-stop':wire(beam,r(11,11,14,14)),
    'record-start':wire(cam,c(14,18,5.7)),
    'record-stop':wire(cam,r(8,12,12,12,0,D)+s('M8 12H20V24H8Z',2.8)),
    'replay-save':wire('M4 15A14 14 0 0 1 31 12M4 6V15H13M5 23Q8 30 15 31M25 17V32L18 25M25 32L32 25'),
    'scene-switch':wire('M16 19H4V5H20V11M20 17H32V31H16V25M25 4L31 9L25 13M10 23L4 27L10 32'),
    'brightness-set':wire(solar+'M29 5V31',ring(11,18,6.5)+c(29,14,4.5)),
    'brightness-up':wire(solar+'M22 18H33M28 12V24',ring(11,18,6.5)),
    'brightness-down':wire(solar+'M22 18H33',ring(11,18,6.5)),
    'type-text':wire('M4 12V7H21V12M12 7V29M7 29H17M25 4H33M29 4V32M25 32H33'),
    'macro-record':wire(macro,ring(25,25,7)+c(25,25,3)),
    'macro-play':wire(macro,p('M20 17L33 25L20 33Z')),
    pomodoro:wire('M18 10C-6 0 3 36 18 31C33 36 42 0 18 10M12 4L18 10L24 4M18 15V21L24 24'),
    alternate:wire('M4 9H9L26 27H32L26 33M32 27L26 21M4 27H9L14 22M22 13L26 9H32L26 3M32 9L26 15'),
    'device-screens-off':wire('M4 4L32 32M4 12V25H18M12 6H32V24M11 31H25'),
    'dial-next':wire(dial+L1), 'dial-prev':flip(wire(dial+L1)),
    'dial-views':wire(dial,repeat(4,j=>c(14+j%2*8,14+8*(j>>1),2.5))),
    'page-next':wire(sheet+'M15 15L23 21L15 27'), 'page-prev':flip(wire(sheet+'M15 15L23 21L15 27')),
    'page-first':wire(sheet+'M24 15L17 21L24 27M12 15V27'),
    'key-set':wire(slots+'M19 27H33L27 21M33 27L27 33'),
    'board-builder':wire('M4 26V5H16V31H4M22 5H32V15H22V5M21 26H33M27 20V32M9 12H11M9 18H11'),
    'usb-port':wire(screen+'M10 13H26V23H10V13M15 14V18M21 14V18'),
    'light-ring':wire('M18 4A14 14 0 1 0 32 17M9 19Q10 26 17 27',star(27,8,.7)),
    'video-wall':wire(screen+'M4 18H10M26 18H32M10 7V29M26 7V29',p('M15 12L23 18L15 24Z')),
    processor:wire('M8 23V8H28V28H8M13 3V8M23 3V8M13 28V33M23 28V33M3 13H8M3 23H8M28 13H33M28 23H33M14 14H22V22H14V14'),
    memory:wire('M4 19V9H32V24H4M9 14V19M15 14V19M21 14V19M27 14V19M9 25V29M15 25V29M24 25V29M30 25V29'),
    disk:wire('M4 19L10 6H26L32 19V29H4V19H27M9 24H14M14 12H22'),
    'ai-limits':wire('M4 25H32V32H4V25M17 25V32',star(15,12,.98)+star(27,7,.39)),
    'limit-reset':wire('M4 16A14 14 0 1 1 6 25M4 7V16H12M15 11H24L15 25H24L15 11'),
    'accounts-compare':s('M5 11H30M5 25H19',4.5)+c(30,11,4.5)+c(19,25,4.5),
    language:wire('M4 9H20M12 4V9M17 9Q16 20 4 26M7 14Q10 20 16 22M18 32L25 13L33 32M21 26H30'),
    'icon-style':wire('M4 25V4H25M10 11H32V32H10V11',star(21,21,.74))
  };
}

// Independent 11 by 11 bitmaps. Read from the high bit on the left.
function sprites(t) {
  const rows = {
    globe:'0f8 154 28a 7ff 489 489 489 7ff 28a 154 0f8',
    sun:'020 222 020 0f8 0f8 6fb 0f8 0f8 020 222 020',
    'rotate-cw':'0f8 1fc 306 601 401 00f 407 602 306 1fc 0f8',
    'search':'0f0 198 30c 204 204 30c 19c 0fe 007 003 001',
    'settings':'000 0e0 7ff 0e0 000 000 01c 7ff 01c 000 000',
    'cable':'280 280 7c0 7ca 38a 11f 11f 10e 104 18c 0f8',
    'check':'000 001 003 007 00e 41c 638 370 1e0 0c0 000',
    'x':'000 303 387 1ce 0fc 078 0fc 1ce 387 303 000',
    'plus':'000 070 070 070 3fe 3fe 3fe 070 070 070 000',
    'calendar':'104 7ff 505 7ff 401 4e1 4e1 401 401 7ff 000',
    'mail':'000 000 7ff 603 707 58d 4f9 471 401 7ff 000',
    'download':'070 070 070 070 1fc 0f8 070 421 401 7ff 7ff',
    'shield':'020 0f8 3fe 3de 3de 3de 3fe 1fc 0f8 070 020',
    'hand':'040 150 154 154 1fc 5fc 7fc 3fc 1fc 0f8 0f8',
    'pen-line':'006 00f 01f 03e 07c 0f8 1f0 3e0 3c0 300 07f',
    'trash-2':'0f8 7ff 000 3fe 356 356 356 356 356 3fe 1fc',
    'arrow-left':'020 060 0e0 1c0 3ff 7ff 3ff 1c0 0e0 060 020',
    'image':'000 7ff 401 581 583 40f 51f 7bf 7ff 7ff 000',
    'refresh-cw':'0f9 18f 307 60f 400 000 001 783 706 78c 4f8',
    'move-horizontal':'000 000 088 18c 306 7ff 306 18c 088 000 000',
    'layout-grid':'7df 7df 7df 7df 7df 000 7df 7df 7df 7df 7df',
    'monitor':'7ff 401 401 401 401 401 7ff 7ff 070 1fc 000',
    'align-left':'000 7ff 7ff 000 7e0 7e0 000 7fc 7fc 000 000',
    'bell':'020 070 0f8 1fc 1fc 1fc 3fe 7ff 000 070 020',
    'book-open':'000 606 7df 7df 7df 7df 7df 7df 7df 1dc 070',
    'bookmark':'1fc 1fc 1fc 1fc 1fc 1fc 1fc 1dc 18c 104 000',
    'bot':'070 020 3fe 7ff 673 673 7ff 71f 3fe 000 000',
    'bug':'104 0f8 000 5f5 3fe 1dc 7df 1dc 3fe 4f9 070',
    'calculator':'3fe 202 202 3fe 2aa 3fe 2aa 3fe 2aa 3fe 000',
    'captions':'000 7ff 401 401 5dd 511 5dd 401 401 7ff 000',
    'circle-play':'0f8 104 282 4c1 4e1 4f1 4e1 4c1 282 104 0f8',
    'cloud-sun':'080 2a0 1c0 5c8 0bc 0fe 3ff 7ff 7ff 3fe 000',
    'code':'010 010 114 222 421 421 421 242 144 040 040',
    'coffee':'140 280 140 000 7fc 7e2 7e2 7fc 3c0 000 7fe',
    'command':'71c 514 514 7fc 110 110 110 7fc 514 514 71c',
    'eraser':'000 01c 03e 07f 0fe 1dc 388 310 1e0 0ff 000',
    'fast-forward':'000 420 630 738 7bc 7fe 7bc 738 630 420 000',
    'file-search':'3f0 318 31c 3fe 200 23c 242 242 23c 3c6 003',
    'file-text':'3f0 318 31c 3fe 202 2fa 202 2e2 202 3fe 000',
    'film':'000 7ff 603 7ff 611 631 611 7ff 603 7ff 000',
    'flag':'7c0 7ff 7fe 7fc 7fe 7ff 43f 400 400 400 400',
    'gamepad-2':'000 000 38e 6ff 45b 6ef 7ff 71f 603 000 000',
    'hash':'088 088 3fe 3fe 110 110 110 7fc 7fc 220 220',
    'heart':'000 18c 3de 7ff 7ff 7ff 3fe 1fc 0f8 070 020',
    'house':'020 070 0f8 1fc 3fe 7ff 1fc 1dc 1dc 1dc 1dc',
    'lightbulb':'0f8 1fc 3fe 376 3ae 1dc 0d8 0f8 000 0f8 070',
    'lock':'070 0f8 18c 18c 3fe 3fe 38e 3de 3de 3fe 3fe',
    'log-in':'03f 003 043 063 7f3 7fb 7f3 063 043 003 03f',
    'log-out':'7c0 600 608 60c 6fe 6ff 6fe 60c 608 600 7c0',
    'map-pin':'0f8 1fc 38e 38e 38e 1fc 1fc 0f8 070 070 020',
    'maximize':'78f 707 78f 4d9 0d8 000 0d8 4d9 78f 707 78f',
    'minimize':'451 252 154 0d8 7df 000 7df 0d8 154 252 451',
    'music':'00f 07f 1f3 183 183 183 18f 19f 79e 780 700',
    'phone':'300 780 7c0 7c0 380 18c 0de 07f 03f 01e 000',
    'pointer':'400 600 780 7c0 7f0 7fc 7c0 6e0 470 038 010',
    'power':'020 124 326 621 621 621 603 703 387 1fe 0f8',
    'presentation':'7ff 202 222 22a 2aa 2aa 202 7ff 020 050 088',
    'printer':'1fc 104 1fc 7ff 7f3 7ff 601 7ff 104 104 1fc',
    'save':'7fc 506 506 5fe 7fe 7fe 406 406 406 7fe 000',
    'scissors':'380 581 58e 39c 0f0 060 0f0 39c 58e 581 380',
    'shopping-cart':'600 300 3ff 1fe 1fe 0fc 080 0fe 000 0cc 0cc',
    'skull':'0f8 3fe 7ff 7ff 673 673 7df 3fe 0f8 0a8 0a8',
    'smile':'0f8 104 202 489 489 401 505 489 272 104 0f8',
    'sparkles':'008 088 0be 1c8 3e8 7f0 3e0 1c4 08e 084 000',
    'square-terminal':'000 7ff 401 501 481 441 481 53d 401 7ff 000',
    'square':'7ff 7ff 603 603 603 603 603 603 603 7ff 7ff',
    'star':'020 070 070 7ff 3fe 1fc 0f8 1fc 1dc 30e 202',
    'step-forward':'002 302 182 0c2 062 032 062 0c2 182 302 002',
    'thumbs-up':'020 030 030 070 0ff 6ff 6ff 6fe 6fe 6fc 000',
    'tv':'104 088 7ff 40f 40b 40f 40b 40f 7ff 104 000',
    'upload':'020 070 0f8 1fc 070 070 070 471 401 7ff 7ff',
    'users':'000 1ce 1ce 1ce 000 1cf 3e7 7f3 7f3 000 000',
    'wifi':'000 0f8 3fe 707 1fc 38e 070 0d8 020 070 020',
    'grip-vertical':'1dc 1dc 1dc 000 1dc 1dc 1dc 000 1dc 1dc 1dc',
    'mouse':'0f8 1dc 3de 3de 3fe 202 3fe 3fe 3fe 1fc 0f8',
    'puzzle':'070 070 7fc 7fc 3ff 1ff 3ff 7fc 78c 78c 000',
    'media-stop':'000 3fe 3fe 3fe 3fe 3fe 3fe 3fe 3fe 3fe 000',
    'volume-set':'020 064 0e4 1e4 7e4 7e4 7ee 1ee 0e4 064 020',
    'output-switch':'000 040 0c4 1c6 7df 7df 7df 1c6 0c4 040 000',
    'speaker-headphones':'000 78e 491 791 791 791 49b 49b 79b 000 000',
    'source-mute':'080 0a0 2a8 2aa 6a0 685 68a 694 2aa 085 080',
    'headphones-off':'4f8 306 383 4c1 461 731 719 70d 707 003 001',
    'push-to-talk':'384 384 384 395 38e 444 440 39f 100 100 380',
    'stream-start':'000 104 242 461 471 479 471 461 242 104 000',
    'stream-stop':'000 104 202 4f9 4f9 4f9 4f9 4f9 202 104 000',
    'record-start':'000 7f0 411 413 497 5d7 497 413 411 7f0 000',
    'record-stop':'000 7f0 411 5d3 557 557 557 5d3 411 7f0 000',
    'replay-save':'0f8 18c 302 600 7c0 780 408 21c 13e 088 008',
    'scene-switch':'000 7c4 446 44f 7c4 000 11f 391 791 11f 000',
    'brightness-set':'000 082 222 082 1c2 5d2 1c2 087 227 082 000',
    'brightness-up':'000 080 220 082 1c2 5cf 1c2 082 220 080 000',
    'brightness-down':'000 080 220 080 1c0 5cf 1c0 080 220 080 000',
    'type-text':'007 7f2 492 082 082 082 082 082 1c2 002 007',
    'macro-record':'700 51e 702 002 000 43c 47e 67e 07e 03c 000',
    'macro-play':'700 51e 702 002 040 460 478 67e 078 060 040',
    'pomodoro':'088 070 1fc 3fe 7df 7df 7cf 7ff 3fe 1dc 000',
    'alternate':'004 706 18f 0c6 064 030 06c 0c6 18f 706 004',
    'device-screens-off':'400 3ff 181 4c1 461 431 419 7fd 026 1fb 001',
    'dial-next':'0f8 104 202 441 461 471 461 442 204 000 0f8',
    'dial-views':'0f8 104 202 4d9 4d9 401 4d9 4d9 202 000 0f8',
    'page-next':'1fc 000 7ff 401 441 461 471 461 441 401 7ff',
    'page-first':'1fc 000 7ff 401 489 499 4b9 499 489 401 7ff',
    'key-set':'78f 78f 78f 78f 000 004 786 79f 786 784 000',
    'board-builder':'79f 79f 79f 79f 780 784 784 79f 784 784 000',
    'usb-port':'000 000 7ff 401 5fd 555 501 5fd 401 7ff 000',
    'light-ring':'0e4 18e 31f 60e 604 603 603 306 38e 1fc 070',
    'video-wall':'000 7ff 511 551 571 77f 571 551 511 7ff 000',
    'processor':'154 3fe 603 2fa 6fb 2fa 6fb 2fa 603 3fe 154',
    'memory':'000 000 7ff 401 555 555 555 7ff 36d 000 000',
    'disk':'000 1fc 104 272 202 401 7ff 581 7ff 000 000',
    'ai-limits':'080 1c4 3ee 7f4 3e0 1c0 080 000 7ff 7c1 7ff',
    'limit-reset':'0f8 104 602 779 721 021 051 079 202 104 0f8',
    'accounts-compare':'000 000 7ff 7ff 7ff 000 000 7f0 7f0 7f0 000',
    'language':'080 7f0 040 240 184 184 24a 40a 01f 011 011',
    'icon-style':'3fc 200 2ff 281 291 2b9 2fd 0b9 091 081 0ff'
  };
  const art=Object.fromEntries(Object.entries(rows).map(([key,bits])=>[key,pixelIcon(bits)]));
  art['arrow-right']=flip(art['arrow-left']);
  art['redo-2']=flip(t['undo-2']);
  art.rewind=flip(art['fast-forward']);
  art['dial-prev']=flip(art['dial-next']);
  art['page-prev']=flip(art['page-next']);
  return art;
}

// Parts are drawn in local coordinates. Each material cuts its own profiles.
// Paper facets meet at a ridge inside the part, never at the edge of the key.
function sculpt(i,t) {
  const die=i===1, pair=i===2, chrome=i===3, compass=i===5, pet=i===6,
    wind=i===7, dial=i===8, paper=i===9, bevel=die||wind;
  const accent=pair||pet||dial||paper?A:W;
  const edge=bevel||compass||paper?'butt':'round';
  const line=(d,w=4,f=W)=>s(d,w,f,edge,bevel||compass||paper?'bevel':'round');
  const stroke=(d,w=4,f=W)=>line(d,w+(die?1:pet?.6:0),f);
  const ink=(d,w=3)=>line(d,w,D);
  const cut=(x,y,w,h)=>r(x,y,w,h,bevel||compass||paper?0:Math.min(1.5,h/2),D);
  const light=(d)=>chrome?s(d,1.6,'#ffffffc0'):'';
  const face=(x,y,z=1)=>pet?eyes(x,y,z)+cheek(x-6*z,y+4*z):'';
  const plane=(coords,f=W)=>p('M'+coords+'Z',f);
  const plate=(x,y,w,h,f=W)=>{
    const k=Math.min(w*.32,h*.32,die?5:3.6);
    if(paper)return g('translate('+x+' '+y+') scale('+w/20+' '+h/20+')',
      fold('M0 3L17 0L20 17L2 20Z','M0 3L20 17L2 20Z','M2 20L9 11L20 17Z','M0 3L17 0L9 11Z'));
    if(bevel)return shift(x,y,plane('0 '+k+'L'+k+' 0H'+w+'V'+(h-k)+'L'+(w-k)+' '+h+'H0',f));
    const radius=compass?0:dial?2:pet?8:chrome?5:4;
    return r(x,y,w,h,radius,f)+light('M'+(x+3)+' '+(y+6)+'v-2q0-1 2-1h'+w*.34);
  };
  const bar=(x,y,w,h,f=W)=>{
    if(paper)return shift(x,y,g('scale('+w/10+' '+h/10+')',fold('M0 0L10 1V10L0 9Z','M0 0L10 10L0 9Z')));
    if(die&&Math.max(w,h)>9)return plate(x,y,w,h,f);
    if(compass&&h>w*2)return r(x,y,w,h,w/2,f);
    return r(x,y,w,h,bevel||compass?0:Math.min(w,h,dial?3:9)/2,f);
  };
  const bead=(x,y,q,f=W)=>{
    if(paper)return g('translate('+x+' '+y+') scale('+q/10+')',
      fold('M-10 0L-6 -8L3 -10L10 -3L8 6L0 10L-9 6Z','M-10 0L1 -1L0 10L-9 6Z','M1 -1L10 -3L8 6L0 10Z','M-10 0L-6 -8L3 -10L1 -1Z'));
    if(die)return shift(x,y,plane(-q+' 0L0 '+(-q)+'L'+q+' 0L0 '+q,f));
    return c(x,y,q,f)+light('M'+(x-q*.6)+' '+y+'q0 '+(-q*.57)+' '+q*.6+' '+(-q*.57));
  };
  const tri=(x,y,w,h,f=accent)=>{
    const body=paper?fold('M0 0L12 8L0 16L3 8Z','M3 8H12L0 16Z','M3 8L0 16L6 12Z'):
      bevel?plane('0 0H2L12 7V9L2 16H0'+(wind?'L4 8':''),f):
      pet||pair||chrome?p('M0 2Q0 -1 3 1L11 6Q14 8 11 10L3 15Q0 17 0 14Z',f):plane('0 0L12 8L0 16',f);
    return g('translate('+x+' '+y+') scale('+w/12+' '+h/16+')',body);
  };
  const rim=(x,y,q,w=4,f=W)=>paper?g('translate('+x+' '+y+') scale('+q/14+')',
    fold('M-14 0L-10 -10L0 -14L10 -10L14 0L10 10L0 14L-10 10ZM-10 0L0 10L10 0L0 -10Z','M-14 0L0 14L-10 10ZM0 14L14 0L10 10Z','M10 -10L14 0L10 0L0 -10Z')):
    ring(x,y,q,w,f);
  const bolt=(x,y,q=2)=>bevel?cut(x-q,y-q,q*2,q*2):c(x,y,q,D);
  const arrow=paper?fold('M2 14L17 14L17 4L34 18L17 32V22L2 23Z','M2 14L34 18L17 32V22L2 23Z','M2 23L17 18V22Z'):
    bar(3,14,19,8)+tri(16,4,17,28)+face(11,18,.67);
  const pane=plate(2,6,32,24);
  const lens=bead(15,15,12)+c(15,15,7.5,D)+(pet?c(13,13,3,A):c(13,13,2.5,W));
  const document=plate(5,2,26,32)+plane('20 2L31 13H20',D);
  const shaft=bar(15,3,6,14)+turn(90,tri(15,7,11,22));
  const tray=stroke('M4 23V31H32V23',4.5);
  const stem=bar(15,21,6,9,accent)+bar(8,29,20,4);
  const braces=repeat(4,j=>turn(j*90,stroke('M4 14V4H14',5,j%2?accent:W)));
  const glasses=pet?face(18,17,1.3):bolt(12,17,2.8)+bolt(24,17,2.8);
  const frame=plate(3,3,30,30);
  const forward=tri(2,5,15,26,W)+tri(18,5,16,26)+face(8,18,.55);
  const tack=(x,y)=>bar(x,y,6,6,accent);
  const box=plate(3,4,30,28);
  const lights=bar(4,5,28,6)+bar(4,15,17,6,accent)+bar(4,25,24,6);
  const chevron=paper?fold('M6 4L23 18L6 32L14 18Z','M14 18H23L6 32Z'):
    stroke('M8 7L20 18L8 29',6);
  const block=plate(4,10,28,22);
  const leaf=paper?fold('M2 5L17 9V33L2 27Z','M2 5L17 22V33L2 27Z','M2 27L17 22V33Z'):
    compass?plane('2 4Q17 4 17 19V32Q11 27 2 27'):
    bevel?plane('2 5H11L16.5 9V32L10 28H2'):p('M2 9Q2 2 16.5 9V32Q12 28 2 28Z');
  const arc=bevel?'M5 17V11L12 4H24L31 11V16':'M5 17A13 13 0 0 1 31 17';
  const pod=plate(2,17,10,14,accent);
  const can=stroke(arc,4)+pod+flip(pod);
  const waves=stroke(bevel||paper?'M9 4L3 12V24L9 32M27 4L33 12V24L27 32':
    'M9 4Q-2 18 9 32M27 4Q38 18 27 32',4);
  const camera=plate(2,6,22,24)+plane('26 14L34 9V27L26 22',accent);
  const dialFace=rim(18,17,13,3.6)+bar(13,31,10,3,accent);
  const book=bar(7,3,22,3,accent)+plate(2,9,32,23);
  const darkPlay=plane('14 13L25 20L14 27',D);
  const toggle=bar(26,3,4,30)+bar(22,10,12,8,accent)+(accent===W?cut(25,13,6,2):'');
  const arrays=plate(3,3,13,13)+plate(20,3,13,13,accent)+plate(3,20,13,13,accent);
  const chain=plate(3,4,12,12)+cut(7,8,4,4)+stroke('M20 10H27V14M9 21V27H13',4);
  const drop=c(10,18,5.6)+shift(10,18,repeat(6,k=>rot(k*60,bar(-1.5,-12,3,3.5),0,0)));
  const plus=bar(3,14,30,8)+bar(14,3,8,30,accent)+face(18,18,.8);
  const mute=stroke('M4 4L32 32',7,'@K')+stroke('M4 4L32 32',3.6,accent);
  const bust=(x,y,z)=>g('translate('+x+' '+y+') scale('+z+')',bead(10,7,6)+
    (bevel?plane('0 26V20L5 15H15L20 20V26'):p('M0 26Q0 15 10 15Q20 15 20 26Z',accent))+face(10,7,.64));
  const heart=paper?fold('M2 9L10 3L18 9L26 3L34 9L31 20L18 33L4 20Z','M2 9L18 15V33L4 20Z','M18 15L34 9L31 20L18 33Z','M10 3L18 9V15L2 9Z'):
    bevel?plane('2 9L7 4H13L18 9L23 4H29L34 9V17L18 33L2 17'):
    p('M18 32C-16 9 13 -4 18 11C25 -4 51 10 18 32Z');
  const starBody=paper?fold('M18 2L23 12L34 14L26 22L28 33L18 28L8 33L10 22L2 14L13 12Z','M2 14L18 18L8 33L10 22Z','M18 18L34 14L26 22L28 33Z','M18 2V18L13 12Z'):
    plane('18 2L23 12L34 14L26 22L28 33L18 28L8 33L10 22L2 14L13 12');
  const shield=paper?fold('M18 2L32 8V21L18 34L4 21V8Z','M4 8L18 14V34L4 21Z','M18 14L32 8V21L18 34Z'):
    bevel?plane('4 7L18 2L32 7V21L18 34L4 21'):
    p('M4 8L18 2L32 8Q33 26 18 34Q3 26 4 8Z');
  const boltMark=paper?fold('M2 14L13 25L30 5L34 10L13 33Z','M2 14L13 25V33Z','M13 25L34 10L13 33Z'):
    stroke('M5 17L14 27L31 7',6.5);
  const ringArrow=stroke(bevel?'M5 17V12L12 5H23L29 11':'M5 17Q7 2 22 6L28 10',4.2)+
    plane('19 15L33 4V15',accent);
  const sparkle=(x,y,k)=>paper?g('translate('+x+' '+y+') scale('+k+')',fold('M0 -11L4 -4L11 0L4 4L0 11L-4 4L-11 0L-4 -4Z','M-11 0H0V11L-4 4Z','M0 0H11L4 4L0 11Z')):
    bevel?g('translate('+x+' '+y+') scale('+k+')',plane('0 -11L4 -4L11 0L4 4L0 11L-4 4L-11 0L-4 -4')):star(x,y,k);
  const phone=bevel?plane('3 5L11 2L17 11L12 17L19 24L25 19L34 25L31 33H21L3 15'):
    p('M3 7Q4 3 12 3L17 12L12 17Q14 22 20 24L25 19L34 25Q34 33 27 33Q6 31 3 7Z');
  const motif={
    'rotate-cw':stroke('M29 26A13 13 0 1 1 29 11',5)+plane('19 14L33 3V15',accent)+face(17,18,.75),
    search:stroke('M22 22L31 31',6,accent)+lens,
    settings:bar(3,7,30,5)+bar(3,24,30,5)+bead(12,9.5,6,accent)+bead(24,26.5,6,accent)+bolt(12,9.5)+bolt(24,26.5),
    cable:stroke('M8 14V24Q8 31 18 31T28 24V19',4)+plate(2,9,12,10,accent)+plate(22,14,12,10,accent)+
      stroke('M5 4V9M11 4V9M25 9V14M31 9V14',3)+face(8,14,.64),
    check:boltMark+(pet?star(8,8,.42,A):''),
    x:turn(45,plus),
    plus,
    calendar:block+bar(4,6,28,6,accent)+cut(4,12,28,2.6)+bar(9,2,4,8)+bar(23,2,4,8)+(pet?face(18,22):ink('M12 23L16 27L24 19',3.6)),
    mail:pane+ink('M4 10L18 21L32 10',3.6)+(pet?face(18,25,.65):bead(18,20,3,accent)),
    download:tray+shaft,
    shield:shield+(pet?face(18,16):ink('M11 16L16 21L25 12',3.8)),
    hand:plate(9,14,22,19)+stroke('M11 20V8M17 20V4M23 20V6M29 21V10M13 29L4 19',4.5)+
      (pet?face(20,23):ink('M13 18Q21 19 19 26',2.6)),
    'pen-line':turn(45,plate(13,1,10,25)+cut(13,7,10,3)+plane('13 27H23L18 34',accent),18,18)+bar(18,29,15,4,accent),
    'trash-2':plate(7,12,22,21)+bar(3,6,30,4.5,accent)+bar(12,2,12,5,accent)+(pet?face(18,21):ink('M14 17V27M22 17V27')),
    'arrow-left':flip(arrow),'arrow-right':arrow,
    image:pane+bolt(11,13,3)+plane('4 26L13 18L18 22L25 13L32 26',D)+face(23,10,.61),
    'refresh-cw':ringArrow+turn(180,ringArrow)+face(18,18,.78),
    'move-horizontal':flip(tri(23,7,11,22,W))+tri(23,7,11,22)+bar(10,15,16,6),
    'layout-grid':arrays+plate(20,20,13,13)+face(10,9,.65),
    monitor:stem+plate(2,4,32,21)+(pet?face(18,14):cut(6,8,24,12))+bar(14,21,8,2,accent),
    'align-left':lights,
    bell:bead(18,28,6,accent)+bar(15,2,6,7,accent)+(bevel?plane('2 26L7 20V11L12 6H24L29 11V20L34 26'):
      p('M3 26Q7 20 7 16A11 11 0 0 1 29 16Q29 21 33 26Z'))+(pet?face(18,17):ink('M11 18Q11 11 16 10',2.5)),
    'book-open':leaf+flip(leaf)+(pet?face(10,18,.8)+face(26,18,.8):ink('M6 13L12 15M6 19L12 21')),
    bookmark:(paper?fold('M6 3H30V33L18 24L6 33Z','M6 3L18 24L6 33Z','M18 24L30 3V33Z'):
      plane('6 4H30V33L18 24L6 33'))+(pet?face(18,15):cut(11,10,14,4)),
    bot:bar(16,4,4,9)+bead(18,5,3,accent)+bar(1,15,34,10,accent)+plate(5,10,26,21)+cut(9,14,18,12)+
      bar(12,17,4,6,accent)+bar(20,17,4,6,accent),
    bug:stroke('M4 9L11 15M4 20H32M4 31L11 24M32 9L25 15M32 31L25 24',3.6,accent)+bead(18,10,7)+
      plate(8,12,20,21)+cut(8,11,20,2.5)+(pet?face(18,21):cut(16.5,13,3,16)),
    calculator:plate(5,2,26,32)+cut(9,6,18,7)+repeat(6,j=>bolt(12+6*(j%3),19+7*(j>=3?1:0),2.1)),
    captions:pane+ink('M15 14Q8 11 8 18Q8 25 15 22M28 14Q21 11 21 18Q21 25 28 22',3.7),
    'circle-play':rim(18,18,13.6,3.8)+tri(14,10,12,16),
    'cloud-sun':bevel?c(10,10,5.7)+s('M3 3L5 5M20 3L18 5M2 18L4 16',3,W,'butt')+
      p('M8 32L3 28V24Q5 18 13 20Q16 12 23 13Q29 13 30 21Q35 22 34 28L30 32Z'):
      bead(12,12,8,accent)+stroke('M3 4L6 7M14 2V4M22 6L24 4',3,accent)+
      bar(2,17,32,14)+bead(21,19,10)+(pet?face(19,22):cut(7,25,12,2.7)),
    code:stroke('M10 10L3 18L10 26M26 10L33 18L26 26',4.3)+stroke('M21 5L15 31',4,accent),
    coffee:rim(26,19,6,4,accent)+plate(4,12,22,17)+bar(5,30,23,3,accent)+stroke('M11 7L14 3M19 7L22 3',3,accent)+face(15,20),
    command:repeat(4,j=>turn(j*90,rim(8,8,4.8,3.6,j%2?accent:W)+bar(12,6,3.5,17))),
    eraser:turn(43,plate(10,3,16,27)+cut(10,17,16,3.5)+face(18,11,.89))+bar(17,29,16,4,accent),
    'fast-forward':forward,
    'file-search':document+c(22,23,10,D)+rim(22,23,6.2,3,accent)+stroke('M26 27L32 33',4,accent),
    'file-text':document+ink('M11 17H24M11 23H21M11 28H17',2.8),
    film:pane+cut(10,9,16,18)+repeat(3,j=>cut(4,10+j*6,4,4)+cut(28,10+j*6,4,4)),
    flag:bar(3,3,4,31,accent)+(paper?fold('M7 4H18L22 8H34L29 16L34 24H20L16 20H7Z','M7 4L16 20H7Z','M18 4L22 8L20 24L16 20Z'):
      plane('7 4H18L22 8H34L29 16L34 24H20L16 20H7'))+face(14,12,.75),
    'gamepad-2':(bevel?plane('2 27L6 10L11 7H25L30 10L34 27L29 30L23 24H13L7 30'):
      p('M2 24Q3 5 12 7H24Q32 5 34 24Q34 34 23 24H13Q2 34 2 24Z'))+
      ink('M8 16H16M12 12V20')+bolt(23,18)+bolt(27,14),
    hash:stroke('M14 4L9 32M27 4L22 32',4.6)+stroke('M6 13H32M4 23H30',4.6,accent),
    heart:heart+face(18,18)+light('M7 14Q8 7 13 9'),
    house:plate(7,13,22,19)+turn(-90,tri(18,2,15,32),18,18)+(pet?face(18,21):cut(14,21,8,12)),
    lightbulb:bead(18,13,11)+bar(12,20,12,6)+bar(12,28,12,5,accent)+(pet?face(18,13):ink('M13 12L18 17L23 12M18 17V23')),
    lock:rim(18,13,8,4.5,accent)+plate(5,14,26,19)+(pet?face(18,22):bolt(18,22,3.7)+cut(16,22,4,7)),
    'log-in':stroke('M14 5H30V31H14',4)+bar(2,15,13,6)+tri(12,9,11,18),
    'log-out':stroke('M20 5H5V31H20',4)+bar(12,15,13,6)+tri(23,9,11,18),
    'map-pin':bead(18,14,12)+plane('7 19H29L18 34',accent)+(pet?face(18,14):bolt(18,14,5.5)),
    maximize:braces+stroke('M4 4L12 12M24 24L32 32',4),
    minimize:repeat(4,j=>turn(j*90,stroke('M4 13H13V4',4.5,j%2?accent:W))),
    music:stroke('M13 25V9L30 5V22',4)+plane('11 6L32 2V10L11 14')+bead(9,26,7,accent)+bead(26,23,7,accent)+face(9,26,.7),
    phone:phone+face(10,10,.68)+(pair||dial||paper?plane('20 24L25 19L34 25L30 31',accent):''),
    pointer:(paper?fold('M3 3L33 16L21 20L30 28L24 34L15 24L11 33Z','M3 3L21 20L15 24L11 33Z','M15 24L21 20L24 34Z'):
      plane('3 3L33 16L21 20L30 28L24 34L15 24L11 33'))+face(15,15,.83),
    power:stroke('M10 8A13 13 0 1 0 26 8',5)+bar(15,2,6,18,accent),
    presentation:stroke('M10 32L18 26L26 32M18 26V20',4,accent)+plate(4,5,28,19)+bar(2,3,32,4,accent)+ink('M11 19V15M18 19V10M25 19V13',3.5),
    printer:plate(8,3,20,10,accent)+plate(2,10,32,16)+cut(6,17,24,12)+plate(9,20,18,13,accent)+cut(12,24,12,2.6)+bolt(27,14),
    'redo-2':wind?stroke('M8 30V14H21',6)+tri(18,4,15,21):flip(t['undo-2']), rewind:flip(forward),
    save:box+cut(9,4,17,10)+bar(19,5,4,7,accent)+cut(10,20,16,12)+bar(13,23,10,2.5,accent),
    scissors:stroke('M12 12L31 31M12 24L31 5',4)+rim(9,9,5,4,accent)+rim(9,27,5,4,accent),
    'shopping-cart':stroke('M3 5H8L12 24H28',3.5)+plane('8 10H34L29 22H11')+cut(15,14,12,3)+bead(14,30,3.5,accent)+bead(26,30,3.5,accent),
    skull:bead(18,16,14)+plate(9,22,18,11)+bolt(12,16,4)+bolt(24,16,4)+cut(16,27,4,6),
    smile:bead(18,18,15)+glasses+ink('M11 23Q18 30 25 23'),
    sparkles:sparkle(14,20,1.23)+shift(27,8,star(0,0,.61,accent))+face(14,20,.8),
    'square-terminal':pane+ink('M8 12L14 18L8 24M19 24H27',3.5),
    square:frame+cut(9,9,18,18),
    star:starBody+face(18,18,.9),
    'step-forward':chevron+bar(26,4,6,28,accent),
    'thumbs-up':bar(2,14,7,18,accent)+plane('11 14L18 3H23V13H34L31 28L26 32H11')+face(21,21),
    tv:pane+stroke('M11 3L18 8L25 3M9 29V32M27 29V32',3.5,accent)+cut(5,10,18,16)+bolt(28,14)+bolt(28,21),
    upload:tray+turn(180,shaft,18,14),
    users:bust(18,7,.8)+bust(2,5,1),
    wifi:stroke('M4 11Q18 0 32 11M9 18Q18 10 27 18M13 24Q18 20 23 24',4)+bead(18,30,3.5,accent),
    'grip-vertical':repeat(3,k=>bead(11,7+11*k,4)+bead(25,7+11*k,4,accent)),
    mouse:plate(6,2,24,32)+cut(6,15,24,3)+cut(16,5,4,8)+face(18,24),
    puzzle:plate(3,8,25,24)+bead(15,8,6)+bead(28,19,6)+bolt(5,19,4.5)+bolt(15,30,4.5)+face(17,18),
    'media-stop':plate(6,6,24,24)+face(18,17),
    'volume-set':plane('2 13H8L17 5V31L8 23H2')+toggle,
    'output-switch':plane('2 13H7L15 6V30L7 23H2')+bar(18,16,10,4,accent)+tri(24,10,10,16),
    'speaker-headphones':plate(2,5,13,26)+bolt(8.5,22,4)+bolt(8.5,11,2)+stroke('M19 20V15Q19 8 26 8T33 15V20',3)+
      bar(17,17,6,12,accent)+bar(29,17,6,12,accent),
    'source-mute':stroke('M4 13V23M10 6V30M16 3V20M22 7V14M28 9V13',3.6)+stroke('M22 21L32 31M22 31L32 21',4.2,accent),
    'headphones-off':can+mute,
    'push-to-talk':(bevel||paper?plate(6,3,9,16):r(6,3,9,16,4.5))+
      line(bevel||paper?'M3 14V20L7 24H14L18 20V14':'M3 15Q3 24 10.5 24T18 15',3.4)+
      bar(8.5,24,4,8)+bar(25.5,5,5,12,accent)+plane('21 14H35L28 23',accent)+bar(21,26,13,4,accent),
    'stream-start':waves+tri(12,8,15,20),
    'stream-stop':waves+r(11,11,14,14,0,accent),
    'record-start':camera+c(13,18,8,D)+c(13,18,4.5,accent),
    'record-stop':camera+r(6,11,14,14,0,D),
    'replay-save':stroke('M5 15A13 13 0 0 1 30 11M5 22Q7 29 14 30',4.5)+plane('2 5L14 17H2')+
      bar(21,14,6,12,accent)+plane('14 23H34L24 34',accent),
    'scene-switch':plate(2,4,19,15)+cut(12,13,12,10)+plate(15,16,19,15,accent)+tri(24,3,9,11)+flip(tri(24,22,9,11,W)),
    'brightness-set':shift(2,0,drop)+toggle,
    'brightness-up':shift(2,0,drop)+r(22,16,13,4,1,accent)+r(26.5,11.5,4,13,1,accent),
    'brightness-down':shift(2,0,drop)+r(22,16,13,4,1,accent),
    'type-text':bar(2,6,20,6)+bar(9,8,6,22)+bar(5,26,14,5)+stroke('M25 4H33M29 4V32M25 32H33',3.2,accent),
    'macro-record':chain+bead(25,25,8,accent)+bolt(25,25,3),
    'macro-play':chain+tri(19,15,15,19),
    pomodoro:(bevel?plane('3 15L9 9H27L33 15V24L26 32H10L3 24'):
      bead(14,20,12)+bead(22,20,12))+
      plane('8 3L16 6L18 1L20 6L28 3L23 10H13',accent)+
      ink('M17 13V21L24 25',3.8)+(pet?eyes(10,20,.55):''),
    alternate:stroke('M3 9H10L25 27H29M3 27H10L14 22M22 13L25 9H30',4)+tri(24,2,10,14)+tri(24,20,10,14),
    'device-screens-off':stem+plate(3,5,30,20)+cut(7,9,22,11)+mute,
    'dial-next':dialFace+tri(14,10,11,14),
    'dial-prev':dialFace+flip(tri(14,10,11,14)),
    'dial-views':dialFace+repeat(4,j=>tack(10+j%2*9,9+(j>>1)*9)),
    'page-next':book+darkPlay,
    'page-prev':book+flip(darkPlay),
    'page-first':book+cut(9,14,3.5,13)+plane('25 13L15 20L25 27',D),
    'key-set':arrays+tri(24,19,10,15)+bar(19,24,9,5),
    'board-builder':plate(3,3,13,30)+plate(20,3,13,13)+bar(19,24,15,5,accent)+bar(24,19,5,15,accent)+bolt(9,10)+bolt(9,17),
    'usb-port':pane+cut(6,11,24,14)+bar(9,13,18,5,accent)+cut(12,13,2,3)+cut(21,13,2,3),
    'light-ring':(paper?fold('M18 2L18 7L10 10L7 18L10 26L18 29L26 26L29 18H34L29 29L18 34L7 29L2 18L7 7Z',
      'M2 18L10 26L18 34L7 29Z','M18 34L26 26L34 18L29 29Z'):line('M17 5A13 13 0 1 0 31 18',bevel?6:5))+
      (paper?sparkle(27,8,.72):star(27,8,.74,accent))+light('M8 17Q9 10 15 9'),
    'video-wall':pane+cut(8,6,2.5,24)+cut(25.5,6,2.5,24)+cut(2,16,8,3)+cut(26,16,8,3)+plane('14 11L24 18L14 25',D),
    processor:repeat(4,j=>turn(j*90,bar(10,1,4,9,accent)+bar(22,1,4,9,accent)))+plate(6,6,24,24)+
      (pet?face(18,18):cut(11,11,14,14)+bar(14,14,8,8,accent)),
    memory:plate(2,7,32,19)+repeat(4,j=>cut(6+j*7,11,3.5,10)+bar(5+j*7,25,4,5,accent)),
    disk:plane('2 19L8 6H28L34 19')+plate(2,19,32,12,accent)+cut(2,18,32,2.5)+cut(7,24,7,3)+face(18,12,.82),
    'ai-limits':sparkle(15,12,.99)+star(27,7,.45,accent)+bar(3,25,30,8)+cut(6,27,24,4)+bar(6,27,13,4,accent),
    'limit-reset':stroke('M5 15A13.5 13.5 0 1 1 7 26',4)+plane('2 6L13 17H2')+
      plane('13 11H25L19 19L25 26H13L19 19',accent),
    'accounts-compare':bar(3,7,30,8)+bar(3,21,18,8,accent),
    language:stroke('M3 9H20M12 4V9M17 10Q15 20 4 26M7 14Q10 19 16 22',3.6)+
      stroke('M18 31L25 14L33 31M21 26H30',3.6,accent),
    'icon-style':stroke('M4 24V4H25',4,accent)+plate(9,9,24,24)+(pet?face(21,21):star(21,21,.86,D))
  };
  // Keep the sun distinct from the lightbulb on older faces.
  if(!compass&&!dial) motif.sun=bead(18,18,8)+
    repeat(8,k=>turn(k*45,bar(16.5,2,3,5,accent)))+face(18,18,.8);
  if(die||pair||pet||wind) motif.globe=ring(18,18,14,3.5)+
    stroke('M5 14H31M5 22H31',2.8,accent)+
    stroke(die||wind?'M18 4L12 14V22L18 32L24 22V14Z':'M18 4Q6 18 18 32Q30 18 18 4',2.8);
  // The compass uses circles, chords and negative space in place of panels.
  if(compass) Object.assign(motif,{
    check:plane('2 15L13 22L34 4L14 32'),
    x:turn(45,r(15,2,6,32)+r(2,15,32,6)), plus:r(15,2,6,32)+r(2,15,32,6),
    search:rim(14,14,10,5)+plane('19 24L24 19L34 34'),
    shield:plane('3 4H33V12Q33 27 18 34Q3 27 3 12')+plane('18 4H33L18 25',D),
    bell:plane('3 25A15 21 0 0 1 33 25')+plane('12 28A6 5 0 0 0 24 28'),
    heart:shift(0,3,turn(45,r(9,9,18,18)+c(18,9,9)+c(9,18,9))),
    'map-pin':plane('5 14A13 12 0 1 1 31 14L18 34')+bolt(18,14,5),
    'cloud-sun':c(12,12,9)+c(22,22,13,D)+c(22,22,10)+r(3,21,19,11),
    'align-left':repeat(3,k=>r(3,5+k*10,29-k*6,6)+c(32-k*6,8+k*10,3)),
    'book-open':leaf+flip(leaf),
    mail:r(2,6,32,24)+plane('2 6H34L18 23',D)+plane('7 6H29L18 17'),
    'log-in':plane('18 3A15 15 0 0 1 18 33')+r(2,15,17,6)+tri(16,9,10,18,D),
    'log-out':plane('17 3A15 15 0 0 0 17 33')+r(17,15,10,6)+tri(24,9,10,18),
    'circle-play':c(18,18,15)+tri(13,9,14,18,D),
    lock:rim(18,13,8,5)+plane('3 14H33V18A15 15 0 0 1 3 18')+bolt(18,22,4),
    power:rim(18,19,12,5)+plane('5 3H31L18 18',D)+r(15,2,6,16),
    star:repeat(5,k=>turn(k*72,plane('18 2L24 20H12'))),
    'media-stop':r(6,6,24,24)+plane('6 6H17L6 17',D),
    'volume-set':geo+toggle, 'output-switch':geo+tri(20,8,14,20),
    'macro-record':chain+c(25,25,8), 'dial-views':c(18,18,15)+cut(16,2,4,32)+cut(2,16,32,4),
    'ai-limits':c(18,14,11)+plane('18 3L29 14L18 14',D)+r(4,28,28,4)
  });

  // Split the two inks at working joints. The gauge uses short indicator
  // needles and lit segments, leaving room around the dial markings.
  if(pair) Object.assign(motif,{
    check:stroke('M5 17L14 27',7)+stroke('M14 27L31 7',7,A),
    heart:heart+p('M18 11C25 -4 51 10 18 32Z',A),
    'pen-line':turn(45,plate(13,2,10,23)+bar(13,2,10,7,A)+plane('13 27H23L18 34',A)),
    'book-open':leaf+flip(leaf.replaceAll(W,A))+ink('M6 13L12 15M6 19L12 21'),
    bookmark:plane('6 4H30V33L18 24L6 33')+bar(11,7,14,6,A),
    'media-stop':r(5,5,26,26,6)+r(10,10,16,16,3,A),
    'cloud-sun':bead(11,11,9,A)+bead(21,19,10)+bar(2,18,32,13),
    star:starBody+plane('18 2L23 12L34 14L26 22L28 33L18 28',A)
  });
  if(dial) Object.assign(motif,{
    plus:bar(3,15,30,6)+bar(15,3,6,30)+c(18,18,4,A),
    x:stroke('M7 7L29 29M7 29L29 7',5)+c(18,18,4,A),
    check:stroke('M5 18L14 27L31 7',5)+c(31,7,3.5,A),
    search:ring(14,14,10,4)+stroke('M22 22L31 31',6,A),
    settings:repeat(3,k=>bar(6+10*k,4,4,28)+c(8+10*k,10+k*7,4.5,A)),
    monitor:plate(2,5,32,21)+cut(5,8,26,15)+bar(9,29,18,4,A)+c(18,16,3,A),
    heart:heart+ink('M5 16H12L16 11L20 22L24 16H31',2.5),
    'layout-grid':plate(4,4,12,12)+plate(20,4,12,12)+plate(4,20,12,12)+c(26,26,6,A),
    'align-left':repeat(3,k=>bar(4,6+10*k,28,4)+c([27,13,20][k],8+10*k,4,A)),
    'media-stop':r(7,7,22,22,2)+bar(11,23,14,3,A),
    'dial-next':ring(18,18,13,4)+stroke('M15 11L22 18L15 25',4,A),
    'dial-prev':ring(18,18,13,4)+stroke('M21 11L14 18L21 25',4,A),
    'ai-limits':stroke('M5 25A14 14 0 1 1 31 25',4)+plane('15 24L29 11L21 26',A)+c(18,25,4,A)
  });

  if(paper) {
    const fin=fold('M3 13L14 3V10L5 19Z','M3 13L5 19L14 10Z');
    const crest=fold('M4 24L18 4L32 24Z','M4 24L18 4V24Z','M18 4L32 24L18 18Z');
    const hook=fold('M5 4L14 3L17 12L11 17L19 24L25 19L34 25L30 33L16 30L3 15Z',
      'M5 4L11 17L3 15ZM11 17L30 33L16 30Z','M19 24L25 19L30 33Z','M5 4L17 12L11 17Z');
    Object.assign(motif,{
      'dial-next':bead(18,17,16)+plane('6 14H17V8L30 17L17 26V20H6',D)+bar(13,32,10,3),
      'dial-prev':bead(18,17,16)+plane('30 14H19V8L6 17L19 26V20H30',D)+bar(13,32,10,3),
      'rotate-cw':fold('M31 14L17 13L22 8L13 7L6 17L11 27L24 30L31 22L26 32L10 32L2 17L10 4L24 3L28 7L33 3Z',
        'M2 17L13 7L10 4ZM11 27L24 30L10 32ZM17 13L31 14L28 7Z','M2 17L11 27L10 32ZM22 8L10 4L24 3Z'),
      bell:crest+fold('M4 24L18 19L32 24L18 28Z','M4 24L18 28V19Z')+bead(18,30,4),
      hand:repeat(4,j=>bar(8+6*j,[8,3,5,10][j],5,18))+plate(8,15,23,18)+shift(0,7,fin),
      phone:hook,
      'map-pin':fold('M5 10L18 2L31 10V19L18 34L5 19Z','M5 10L18 18V34L5 19Z','M18 18L31 10V19L18 34Z')+plane('12 13L18 8L24 13L18 18',D),
      'thumbs-up':bar(3,14,6,18)+fold('M10 14L18 3H23V13H34L27 32H10Z','M10 14L34 13L10 32Z','M10 32L34 13L27 32Z'),
      'gamepad-2':fold('M2 28L7 8L28 6L34 28L24 23H12Z','M2 28L7 8L12 23ZM7 8L28 6L18 19Z','M28 6L34 28L24 23Z')+ink('M8 16H16M12 12V20')+bolt(23,18)+bolt(26,13),
      'cloud-sun':bead(11,12,9)+fold('M2 24L10 16L14 18L22 10L34 21L30 30H7Z','M2 24L22 20L7 30Z','M22 20L34 21L30 30L7 30Z'),
      power:fold('M11 5L7 16L11 26L18 29L27 23L29 15L25 5L34 14L31 27L18 34L5 27L2 14Z','M2 14L11 26L5 27ZM18 29L31 27L18 34Z','M29 15L34 14L31 27L27 23Z')+bar(15,2,6,17),
      wifi:repeat(3,k=>g('translate(18 '+(4+8*k)+') scale('+(1-k*.24)+' 1)',fold('M-16 8L0 0L16 8L0 5Z','M0 0L16 8L0 5Z')))+bead(18,31,3),
      'stream-stop':waves+plate(11,11,14,14),
      'headphones-off':t.headphones+mute,
      'volume-set':fan+toggle,
      'output-switch':fan+tri(21,9,13,18)
    });
  }
  for(const [name,h] of Object.entries(motif)) {
    if(name==='redo-2'&&!wind) continue;
    if(chrome) motif[name]=g('translate(1.8 1.8) scale(.9)',metal(h));
    if(wind) motif[name]=speed(g('translate(6 3) scale(.77 .83)',h),'M2 10H9M0 17H7M1 24H10');
    if(pet) motif[name]=turn(name.length%2?6:-6,g('translate(1.44 1.44) scale(.92)',h))+
      (h.includes(D)?'':star(29,6,.38,A));
    if(dial) motif[name]=g('translate(2.16 2.16) scale(.88)',h);
  }
  return motif;
}

const original = ['mic','volume-x','volume-1','volume-2','play','pause','skip-forward','camera','copy','clipboard-paste','undo-2','folder','globe','ai-quota','temperature','sun'];
const glyphs = all.map((row,i)=>{
  const table=Object.create(null);
  original.forEach((name,k)=>{ table[name]=row[k] });
  const added=i===9?foldedControls():controls(i);
  extraNames.forEach((name,k)=>{ table[name]=added[k] });
  table['skip-back']=flip(table['skip-forward']);
  const slash='M4 4L32 32';
  table['mic-off']=table.mic+s(slash,6.5,'@K')+s(slash,3.6,[2,6,8,9].includes(i)?A:W);
  if(i===4) table['mic-off']=table.mic+repeat(11,k=>r(k*3,k*3,6,6,0,'@K'))+repeat(11,k=>r(k*3+1.5,k*3+1.5,3,3));
  Object.assign(table,i===0?traces(table):i===4?sprites(table):sculpt(i,table));
  return table;
});


// A full face has no empty caption strip. The dial reserves a quiet centre.
function fullFace(i, dial, value, t) {
  const {ink,hi,mid,hot,shade,a,light,grad}=t;
  const fill=i===5&&!value?light(.68):ink;
  const edge=(h,n=4)=>repeat(n,k=>rot(k*360/n,h));
  const rim=(radius,width,col)=>ring(36,36,radius,width,col);
  const ticks=(n,rad,height,col)=>edge(r(35.35,36-rad,1.3,height,.3,col),n);
  let h=r(0,0,72,72,0,fill);
  if(dial){
    switch(i){
      case 0: h+=rim(35,1,hot)+edge(s('M28 3H35L38 7H43',1.3,a)+c(43,7,1.7,mid));break;
      case 1: h+=rim(32,7,shade)+edge(p('M27 2H34L29 8H22Z',hot)+p('M37 2H43L38 8H32Z',a));break;
      case 2: h+=rim(33,6,mid)+edge(r(33,0,6,8,3,ink)+r(34,1,4,6,2,orange),2);break;
      case 3: h+=rim(32.5,6.8,grad([hi,shade,mid,ink,hi,hot],'d'))+rim(29,.8,mid);break;
      case 4: h+=edge(r(24,3,7,4,0,hot)+r(33,1,6,5,0,a)+r(41,3,7,4,0,mid));break;
      case 5: h+=edge(c(36,-8,15,a)+c(36,4,1.7,fill));break;
      case 6: h+=edge(c(27,-3,9,hot)+c(38,-2,10,a)+star(50,7,.43,'#ffe594'));break;
      case 7: h+=edge(p('M16 9L25 0H37L29 8ZM33 7L41 0H46L39 6Z',a));break;
      case 8: h+=ticks(48,35,3.8,mid)+ticks(12,35,6.1,hi);break;
      case 9: h+=edge(p('M16 5L36 0L45 8Z',hot)+p('M36 0L56 5L45 8Z',mid));break;
    }
    return h+c(36,36,28.5,fill);
  }
  switch(i){
    case 0: return h+edge(square('M0 16H6L15 7H25M5 24V19L11 13',1.5,hot)+c(25,7,2.2,mid)+c(11,13,1.8,a));
    case 1: return h+edge(p('M0 13L13 0H53L46 6H14L0 20Z',hot)+c(12,11,2.4,mid)+square('M11 12L13 10',1,ink));
    case 2: return r(0,0,72,72,0,mid)+r(4,4,64,64,17,ink)+edge(r(32,0,8,10,4,ink)+r(34,1,4,7,2,orange),2);
    case 3: return h+edge(p('M0 0H33L20 4L4 20V33L0 29Z',hot))+rim(31,5,grad([hi,shade,a,ink,mid],'d'))+rim(28,.9,hi);
    case 4: return h+edge(p('M0 0H27V4H15V8H9V14H5V23H0Z',hot)+r(4,4,4,4,0,mid));
    case 5: return h+edge(c(0,0,19,a)+c(10,10,3,ink));
    case 6: return h+edge(p('M0 19Q6 20 9 12Q21 10 21 0H0Z',a)+star(29,6,.41,'#ffe692'));
    case 7: return h+edge(p('M0 0H16L0 26ZM0 31L19 0H23L0 37Z',a),2);
    case 8: return h+ticks(40,35,4,mid)+ticks(8,35,6,hi)+rim(28,1,hot);
    case 9: return h+edge(p('M0 0H35L9 10Z',mid)+p('M0 0L9 10L0 35Z',hot));
  }
}

// New faces use the same 36-unit construction drawings as the first series.
// Keep the material passes inside the glyph box, including offset impressions.
function edition(style, t) {
  const {a, ink, light, tone, grad, full, dial, only, icon, custom} = t;
  const face = f => r(0,0,72,72,0,f);
  const around = (count,body) => repeat(count,k=>rot(k*360/count,body));
  const inset = (k,body) => g('translate('+18*(1-k)+' '+18*(1-k)+') scale('+k+')',body);
  let y=full?36:dial?25:26;
  const paper='#fff5dc', gold='#ffb057', chalk='#f4f2f7', carbon='#232228';
  let h='', text=chalk, size=full?44:dial?31:36, labelY=full?41:dial?54:61;
  const tint=(base,k)=>mix(base,a,custom?Math.min(.75,k*2):k);
  const drawing=(i,main,second=main,cut=ink)=> (glyphs[i][icon]||'')
    .replaceAll(W,main).replaceAll(A,second).replaceAll(D,cut).replaceAll('@K',cut);
  let shape='';
  switch(style){
    case 'starlatch': {
      const base=tint(carbon,.07), amber=tint(gold,.16);
      const latch=dial?'M3 32A33 33 0 0 1 65 20H58A28 28 0 0 0 10 31V34H3Z':
        'M3 34V17Q3 3 17 3H55Q69 3 69 16V21H62V16Q62 10 55 10H17Q10 10 10 17V29H7V34Z';
      h=face(base)+p(latch,amber)+rot(180,p(latch,chalk));
      if(!full&&!dial) h+=r(12,60,48,9,4,base)+r(14,66,44,3,1.5,chalk);
      const split=grad([amber,amber,chalk,chalk],'split');
      shape=drawing(2,split,chalk,base);
      if(icon==='play') shape=p('M5 16V7Q5 1 11 4L30 15H23V18H16L13 12L11 16Z',amber)
        +p('M5 19H10V18H11L13 24L16 20H25V18H33Q34 20 30 22L11 33Q5 36 5 29Z',chalk);
      if(icon==='mic') shape=r(11,2,14,20,6,amber)+s('M11 9H16M11 14H16',2.3,base)
        +s('M5 15V18H7Q8 26 18 26T29 18H31V15M18 26V32M12 32H24',3.6,chalk);
      if(icon==='volume-2') shape=p('M2 14Q2 11 5 11H9L18 4V16H10V18H2Z',amber)
        +p('M2 20H12V18H18V32L9 25H5Q2 25 2 22Z',chalk)
        +r(22,11,4,14,2,amber)+r(29,6,4,24,2,chalk);
      if(icon==='camera') shape=p('M2 17V13Q2 8 7 8H11L13 4H23L25 8H29Q34 8 34 13V15H27A10 10 0 0 0 8 17Z',amber)
        +p('M2 19H8A10 10 0 0 0 28 17H34V25Q34 31 28 31H8Q2 31 2 25Z',chalk)
        +c(18,18,6,split)+c(6,12,1.6,base);
      if(icon==='globe') shape=ring(18,18,14,3.8,split)+s('M18 4Q6 18 18 32Q30 18 18 4M5 19H12V17H31',3,split);
      if(icon==='timer') shape=ring(18,20,12.5,4,split)+s('M14 3H22M18 3V6M28 10L31 7',3.6,amber)
        +p('M16 18L25 13L20 22L16 23Z',chalk)+c(18,20,3,chalk);
      if(icon==='settings') shape=s('M4 10H32',4,amber)+s('M4 26H32',4,chalk)
        +r(7,4,11,12,4,amber)+r(18,20,11,12,4,chalk)+r(11,8,3,4,1,base)+r(22,24,3,4,1,base);
      size=full?43:dial?28:33;
      y=full?36:dial?26:29;
      labelY=full?41:dial?54:61;
      break;
    }
    case 'folio': {
      const stock=tint('#fbfaf5',.11), pen=tone(.31);
      h=face(stock)+r(0,0,8,72,0,tone(.58))+r(0,10,8,19,2,a)
        +r(0,31,8,13,2,light(.45))+r(10,0,1,72,0,light(.55));
      if(dial) h+=rot(60,p('M19 8Q36 -3 53 8L50 12Q36 3 22 12Z',a));
      if(!full) h+=r(dial?18:16,dial?42:47,dial?36:46,1,0,tone(.58));
      text=pen;
      shape=drawing(0,pen).replaceAll('stroke-width="2.8"','stroke-width="2.35"')
        .replace(/<circle ([^>]+)fill="#[a-f0-9]+"/g,'<circle $1fill="'+tone(.58)+'"');
      break;
    }
    case 'sashiko': {
      const denim=tint('#13284a',.13),thread=light(.58);
      h=face(denim)+op(.11,repeat(14,k=>square('M'+(k*11-72)+' 72l72 -72',2,thread)));
      const seam=dial?ring(36,36,32,1.6,thread):s('M6 6H66V66H6Z',1.6,thread);
      h+='<g stroke-dasharray="3 4">'+seam+'</g>';
      h+=around(4,dial?s('M32 3l8 6M32 9l8 -6',2,'#ffac69'):s('M6 6l7 7M6 13l7 -7',2,'#ffac69'));
      const yarn=grad(Array.from({length:12},(_,k)=>k%2?thread:light(.34)),'d');
      shape=shift(0,1.4,inset(.9,drawing(2,ink)))+inset(.9,drawing(2,yarn,'#ffbc80',denim));
      if(!full&&!dial) h+=r(15,48,42,2,1,tone(.66));
      break;
    }
    case 'diner': {
      const soda=tint('#118b82',.38), cherry=tint('#dc492c',.18);
      h=face(tint(paper,.1));
      const stripe=r(0,0,72,4,0,cherry)+r(0,6,72,2,0,soda);
      h+=stripe+rot(180,stripe)+c(0,36,10,cherry)+c(72,36,10,cherry);
      if(!full) h+=r(dial?13:8,dial?42:47,dial?46:56,17,8,'#163b40');
      text=full?'#163b40':paper;
      shape=turn(-5,inset(.81,shift(2,2.8,drawing(5,cherry,cherry,paper))+drawing(5,'#163b40',soda,paper)));
      size+=3;
      break;
    }
    case 'plasma': {
      const tube=light(.26),uv='#f776ff';
      h=face(grad([tint('#2c1250',.14),'#10091e'],'r'));
      const rail=dial?'M6 38A30 30 0 0 1 38 6':'M6 40V20Q6 6 20 6H35';
      const neon=(d,f)=>op(.14,s(d,8,f))+op(.36,s(d,4,f))+s(d,1.8,f);
      h+=neon(rail,tube)+rot(180,neon(rail,uv));
      if(!full&&!dial) h+=neon('M22 47H50',uv);
      shape=inset(.87,op(.25,drawing(0,tube).replaceAll('stroke-width="2.8"','stroke-width="6"'))
        +shift(1.2,1.4,drawing(0,uv))+drawing(0,tube).replaceAll('stroke-width="2.8"','stroke-width="2.25"'));
      size+=2;
      break;
    }
    case 'pudding': {
      const cocoa='#482841',jelly=grad([light(.89),light(.54),light(.17)]);
      h=face(tint('#ef9294',.31))+r(3,4,66,65,29,cocoa)+r(4,3,64,62,28,jelly)
        +s('M12 20Q14 13 22 11',4,white)+c(27,9,1.7,white)
        +c(61,39,4,'#fff0ba')+c(57,45,1.8,white)+c(10,40,3,'#ff91aa');
      text=cocoa;
      shape=turn(6,inset(.85,shift(0,2.1,drawing(6,white,white,white))+drawing(6,cocoa,'#982852',paper)));
      size+=3;
      break;
    }
    case 'seal': {
      const vermilion=mix('#ad261e',tone(.65),custom?.48:.29),stock='#fff1d8';
      h=face(stock)+rot(-4,r(5,5,62,62,5,vermilion)+s('M8 8L63 9L64 63L9 64Z',1.6,stock)
        +repeat(10,k=>r(5+k*6,6+k%3,1+k%4,1.6,0,stock)+r(64-k*6,63-k%3,2,1,0,stock)));
      if(!full&&!dial) { labelY=58; y=28; size=33; }
      shape=turn(-4,inset(.9,drawing(1,stock,stock,vermilion)));
      break;
    }
    case 'summit': {
      const sky=tint('#fb9864',.35), alpine='#181d38';
      h=face(grad([tint('#924967',.24),sky,'#ffe19c']))+c(36,y,full?26:21,'#fff0bf')
        +p('M0 30L12 22L24 40L46 44L63 26L72 33V72H0Z',tint('#bd6066',.25))
        +p('M0 36L13 41L20 38L42 51L60 37L72 40V72H0Z',tint('#583958',.2))
        +p('M0 41L17 49L32 46L42 49L62 42L72 44V72H0Z',alpine);
      if(full) h+=c(36,36,25,'#fff0bf');
      if(only) text=alpine;
      shape=drawing(5,alpine,alpine,'#fff0bf');
      size=full?39:dial?29:32;
      break;
    }
    case 'marquee': {
      const velvet=tint('#571427',.13), brass='#ffc569';
      h=face(grad([velvet,'#260d1c',velvet,'#260d1c',velvet],'x'));
      const bulb=c(36,5,2.4,'#b76329')+c(36,4.6,1.7,'#fff0a6');
      h+=dial?around(20,bulb):around(4,repeat(7,k=>shift(-30+9*k,0,bulb)));
      h+=dial?ring(36,36,27,.9,brass):s('M9 9H63V63H9Z',1,brass);
      shape=inset(.91,shift(0,2,drawing(2,'#a44523'))+drawing(2,grad(['#fffbd2',brass,light(.62)]),brass,velvet));
      if(!full&&!dial) { labelY=59; y=28; size=34; }
      break;
    }
    case 'latchlive': {
      const base=tint('#232228',.09),amber=tint('#ffb057',.11);
      const clasp=p('M0 12Q0 1 12 1H27L24 7H13Q7 7 7 14V25H3V32H0Z',amber)
        +p('M46 1H60Q72 1 72 13V18H65V14Q65 7 59 7H49Z',amber);
      h=face(base)+clasp+rot(180,clasp.replaceAll(amber,chalk))+star(36,8,.52,amber);
      shape=drawing(2,grad([amber,amber,chalk,chalk],'split'),chalk,base);
      if(icon==='play')shape=p('M5 17V7Q5 2 10 4L31 16H19L15 10L12 17Z',amber)
        +p('M5 20H12L15 26L19 19H33L10 32Q5 34 5 29Z',chalk);
      y=full?36:29; size=full?40:dial?27:31;
      break;
    }
    case 'tide': {
      const sea=tint('#032233',.16);
      h=face(grad([sea,tint('#075269',.25)]))
        +p('M0 46Q9 40 18 46T36 46T54 46T72 46V72H0Z',tone(.54))
        +p('M0 51Q12 46 24 51T48 51T72 51V72H0Z',sea)
        +ring(62,16,4,1.6,light(.58))+c(58,9,1.8,light(.75));
      if(full)h+=c(36,36,25,sea);
      shape=drawing(0,light(.75),white,sea);
      break;
    }
    case 'equalizer': {
      const base=tint('#091f21',.13);
      h=face(base)+repeat(12,k=>r(0,6*k,72,.7,0,tone(.32)))
        +repeat(10,k=>r(7+k*6,4,4,3,0,k<7?a:'#ffe27b'));
      if(!full)h+=r(12,48,48,17,3,ink)+r(22,67,28,2,1,a);
      shape=drawing(1,light(.42),white,base);
      size=full?39:dial?30:36;
      break;
    }
    case 'escapement': {
      const base=tint('#291c18',.1),brass=grad(['#ffedb0',tint('#df9742',.3),'#ffde94'],'d');
      h=face(base)+ring(36,y,full?29:22,2,brass)
        +repeat(24,k=>rot(k*15,r(35,full?5:3,2,4,0,'#c6945a'),36,y))
        +c(63,60,5,brass)+square('M61 62L65 58',1.5,base);
      shape=drawing(8,brass,light(.6),base);
      size=full?44:34;
      break;
    }
    case 'bloom': {
      const stock=tint('#fff1ed',.1),berry=mix('#93234b',tone(.51),.37);
      h=face(stock)+around(2,p('M0 0H42Q28 4 20 12Q18 24 0 33Z',light(.58))
        +p('M0 22Q11 21 14 34Q3 34 0 22Z','#5a9988'));
      text=berry;
      if(!full)h+=r(12,47,48,18,9,stock);
      shape=drawing(2,berry,'#ae4225',stock);
      break;
    }
    case 'starpath': {
      const base=tint('#101332',.15);
      h=face(grad([base,'#0a0924'],'r'))+
        repeat(12,k=>c(3+(k*17)%66,4+(k*29)%64,.8,light(.63)))+
        s('M45 4L62 11L68 22M3 46L9 61L21 68',.9,light(.35))
        +star(62,11,.5,light(.9))+star(9,61,.35,a);
      shape=drawing(0,light(.8),a,base);
      break;
    }
    case 'reel': {
      const shell=tint('#482f38',.25),main='#fff1cc';
      h=face(shell)+r(0,y-12,72,24,0,ink)+around(2,repeat(8,k=>r(3+9*k,3,4,4,1,main)));
      if(!full)h+=r(9,48,54,16,2,'#241d26');
      shape=drawing(5,main,a,ink);
      size=full?39:dial?30:35;
      break;
    }
    case 'surge': {
      const base=tint('#1b0e32',.14);
      h=face(base)+p('M0 0H45L30 8H15L9 44H0ZM72 15L59 38L65 37L53 72H72Z',tone(.58))
        +p('M72 2L58 27H65L55 49L72 23H66Z',light(.45));
      shape=drawing(7,light(.69),a,base);
      break;
    }
    case 'iris': {
      const base='#111820';
      h=face(base)+around(8,p('M6 0H34L52 11L40 17L23 12Z',tone(.49)))
        +c(36,36,full?26:29,base)+ring(36,36,30,1.1,light(.43));
      if(!full)h+=r(10,46,52,18,6,base);
      shape=drawing(8,light(.82),a,base);
      size=full?43:36;
      break;
    }
    case 'flight': {
      const stock=tint('#e3f6ff',.1),navy=mix('#143f64',tone(.3),.35);
      h=face(stock)+p('M0 38L25 55L0 47ZM72 26L47 47L72 39Z',light(.33))
        +p('M0 52L22 63L0 58ZM72 46L54 57L72 51Z','#f5743c')
        +op(.45,s('M9 6Q38 0 56 9T68 26',1.2,navy));
      text=navy;
      if(!full)h+=r(13,48,46,16,5,stock);
      shape=drawing(9,navy,tone(.6),stock).replaceAll(B,tone(.44)).replaceAll(L,tone(.37));
      break;
    }
    case 'vinyl': {
      const label=light(.37);
      h=face(tint('#383440',.24))+c(36,y,35,'#101017')
        +repeat(6,k=>ring(36,y,34-2*k,.8,'#414150'))
        +op(.17,shift(0,y-36,p('M36 36L8 16Q13 8 24 4ZM36 36L64 56Q59 64 48 68Z',white)))
        +c(36,y,full?25:21,label);
      if(!full) h+=r(9,dial?42:47,54,18,4,'#101017');
      if(only) text=ink;
      shape=drawing(8,ink,tone(.39),label);
      size=full?40:dial?30:33;
      break;
    }
  }
  return {h,shape,text,sz:size,iconY:y,labelY};
}

function prefix(uid) {
  return String(uid??'key').replace(/[^a-zA-Z0-9_-]/g, ch=>'_'+ch.charCodeAt(0).toString(16)+'_')+'-';
}
function fallbackIcon(body,i,fg,id) {
  const weight=[1.9,2.9,2.6,2.5,2.7,2.7,2.6,2.5,2.3,2.4][i]??2.6;
  const cap=[1,4,7,9].includes(i)?'square':'round';
  const line=body?String(body).replace(/\bid=(["'])([^"']+)\1/g,(_,q,name)=>'id='+q+id+'user-'+name+q)
    .replace(/url\(#([^)]+)\)/g,'url(#'+id+'user-$1)').replace(/href=(["'])#/g,'href=$1#'+id+'user-')
    : '<circle cx="12" cy="12" r="8"/><path d="M8 12h8M12 8v8"/>';
  return '<g transform="translate(2 2) scale(1.333333)" fill="none" stroke="'+fg+'" color="'+fg+'" stroke-width="'+weight+'" stroke-linecap="'+cap+'" stroke-linejoin="'+(cap==='square'?'bevel':'round')+'">'+line+'</g>';
}

function renderArt({style,icon,color='white',back:custom=null,place='bottom',round:dial=false,on=false,fallback,uid}, value) {
  const i=Math.max(0,KEY_STYLES.findIndex(item=>item.id===style));
  const full=place==='only'||place==='none'||value;
  const n=prefix(uid);
  let defs='',u=0;

  function grad(stops,dir='y') {
    const id=n+u++;
    const radial=dir==='r';
    const tag=radial?'radialGradient':'linearGradient';
    const direction=radial?'cx=".48" cy=".39" r=".65"':dir==='x'?'x2="1" y2=".12"':dir==='d'?'x2=".75" y2=".82"':'x2="0" y2="1"';
    const stopsXML=stops.map((f,k)=>'<stop offset="'+(dir==='split'?[0,.5,.5,1][k]:k/(stops.length-1))+'" stop-color="'+f+'"/>').join('');
    defs+='<'+tag+' id="'+id+'" '+direction+'>'+stopsXML+'</'+tag+'>';
    return 'url(#'+id+')';
  }
  custom=/^#[a-f0-9]{6}$/i.test(custom)?custom:null;
  let a=custom||(Object.hasOwn(colors,color)?colors[color]:colors.white);
  const brightness=hex=>rgb(hex).reduce((v,x,k)=>v+x*[.21,.72,.07][k],0);
  if(custom){
    const y=brightness(a);
    if(y<88) a=mix(a,white,(88-y)/(255-y));
    if(y>213) a=mix(a,black,(y-213)/y);
  }
  const light=t=>mix(a,white,t), tone=t=>mix(black,a,t);
  const hi=light(.67), ink=tone(.075), back=tone(.255), shade=tone(.13), hot=tone(.67);
  let mid=light(.22), fg=hi, accent=orange, text=white;
  let h='', labelY=62, iconY=25, sz=36;
  const rect=f=>r(0,0,72,72,0,f),mirror=h=>h+g('translate(72 0) scale(-1 1)',h),quad=h=>mirror(h)+g('translate(0 72) scale(1 -1)',mirror(h));
  const ticks=(count,from,to,rr,w,z,col,cy=36)=>repeat(count,k=>rot(from+(to-from)*k/(count-1),r(36-w/2,cy-rr,w,z,.25,col),36,cy));
  const bolt=(x,y)=>c(x,y,2.6,ink)+c(x,y-.2,1.9,tone(.66))+square('M'+(x-1)+' '+(y+1)+'l2 -2',1,ink);
  const pix=(x,y,unit,pattern,col)=>pattern.split('/').map((row,y1)=>[...row].map((v,x1)=>v==='1'?r(x+x1*unit,y+y1*unit,unit,unit,0,col):'').join('')).join('');
  if (i===2||i===6||i===8) fg=white;
  if (i===5) fg=ink;
  if (i===6) accent='#ffd175';
  if (i===9) accent=mid;
  if (i===2&&brightness(mid)<151) mid=light(.49);
  if (!full && !dial) switch(i){
    case 0:{
      h=rect(tone(.195))+op(.4,repeat(9,k=>repeat(9,l=>c(k*8+4,l*8+4,.48,tone(.56)))));
      const trace=(d,x,y)=>square(d,1.35,tone(.65))+c(x,y,2.25,mid)+c(x,y,1,ink);
      h+=mirror(trace('M0 9H7L13 15V17',13,17)
        + trace('M0 23H6L12 29V38L6 44V51',6,51)
        + trace('M12 0V4L16 8H20',20,8)
        + trace('M0 66H8L14 60',14,60)
        + square('M0 15H5L10 20M19 72V68H29',1,tone(.48)))
        + p('M13 52L18 47H54L59 52V62L54 67H18L13 62Z',ink)
        + s('M13 58V53L18 48H25M59 58V53L54 48H47',1.25,a);
      break;
    }
    case 1:{
      h=rect(ink);let pat=repeat(6,k=>p('M'+(k*5)+' 0h3l-3 5h-3Z',a));
      h+=p('M0 10L10 0H72V62L62 72H0Z',grad([tone(.66),tone(.32),tone(.2)],'d'))
        + p('M2 11L11 2H60L54 8H14L2 20ZM65 15L72 8V53L65 60Z',tone(.48))
        + p('M0 40L10 30V38L0 48ZM72 35L62 45V37L72 27Z',ink)
        + shift(22,1,pat)
        + bolt(7,15)
        + bolt(64,9)
        + bolt(8,62)
        + bolt(64,57)
        + p('M12 54L18 48H60V60L54 66H12Z',ink)
        + square('M16 67H55L60 62',1.1,mid);
      break;
    }
    case 2:{
      h=rect(mid);text=ink;
      h+=p('M0 41V0H72V41Q72 51 61 51H11Q0 51 0 41Z',ink)+p('M0 0H72V15Q67 4 53 4H19Q5 4 0 15Z',a)+mirror(r(5,42,5,14,2.5,ink)+r(6,44,3,10,1.5,orange))+r(27,1.5,18,2.6,1.3,mid);
      labelY=65; iconY=26; sz=38;
      break;
    }
    case 3:{
      const steel=grad([shade,hi,tone(.56),light(.48),tone(.19),mid,tone(.28)],'x'),shell=grad([light(.12),tone(.24),ink,tone(.46),tone(.19)],'d'),rim=grad([white,tone(.42),ink,mid,hi]),deep=grad([tone(.37),tone(.16),ink],'r');
      h=rect(shell);
      h+=quad(square('M2 15V8L8 2H17',1.3,hi)+square('M5 18V10L10 5H18',.9,hot))+c(36,25,24,steel)+c(36,25,22.6,rim)+c(36,25,21,deep)+r(7,49,58,19,6,rim)+r(8,50,56,17,5,ink)+r(14,51,44,1,1,tone(.42));
      sz=34; labelY=63;
      break;
    }
    case 4:{
      h=rect(grad([ink,tone(.28),tone(.55)]))+op(.2,repeat(18,k=>r(0,k*4,72,1,0,ink)));
      const spark=(x,y)=>pix(x,y,1.25,'010/111/010',hi);
      h+=spark(7,18)
        + spark(61,30)
        + spark(54,6)
        + pix(4,4,1.7,'01010/11111/11111/01110/00100',mid)
        + repeat(3,k=>r(56+k*4,14-k*2,2,3+k*2,0,a))
        + mirror(p('M0 33H5V38H10V43H15V46H21V52H0Z',hot)
        + p('M0 42H4V46H9V49H16V53H0Z',a))
        + r(0,50,72,22,0,ink)
        + r(0,50,72,2,0,mid)
        + repeat(9,k=>r(k*8,67,7,5,0,hot)
        + r(k*8,67,7,1,0,mid));
      labelY=64;
      break;
    }

    case 5:{
      text=ink;h=rect(light(.68));
      h+=c(-2,0,23,a)+c(76,74,21,a)+c(72,0,12,ink)+c(0,72,10,ink)+r(13,47,46,1.4,0,ink)+c(8,48,2.2,ink)+c(64,48,2.2,ink);
      iconY=24; sz=35;
      break;
    }
    case 6:{
      h=rect(tone(.4));
      const tw=(x,y,q)=>star(x,y,q,'#ffe794');
      h+=p('M0 0H72V9Q66 12 60 7Q53 10 46 4Q34 7 27 3Q22 9 13 6Q6 13 0 9Z',light(.37))
        + tw(9,24,.41)
        + tw(59,17,.32)
        + tw(65,35,.21)
        + c(14,32,1.2,mid)
        + c(55,28,1.1,mid)
        + p('M0 35Q12 32 21 45Q37 58 47 45Q59 32 72 40V72H0Z',a)
        + p('M0 48Q8 42 16 49Q23 41 35 48Q47 42 55 50Q63 43 72 49V72H0Z',ink)
        + s('M4 55l2 2 3-4M62 64l3 2 2-4',1.6,mid)
        + tw(10,66,.22)
        + tw(62,54,.27);
      labelY=63; iconY=26; sz=35;
      break;
    }
    case 7:{
      h=rect(ink);
      const slash=(x,y,w,l,f)=>shift(x,y,p('M0 0h'+w+'l-'+l*.55+' '+l+'h-'+w+'Z',f));
      h+=slash(14,0,50,72,back)
        + slash(18,0,45,72,shade)
        + slash(4,0,11,31,a)
        + slash(18,0,4,36,mid)
        + slash(25,0,2,27,hot)
        + slash(80,0,16,72,a)
        + slash(76,0,2,72,mid)
        + p('M0 49L72 43V64L0 70Z',ink)
        + repeat(3,k=>slash(5+k*3.6,52,2,9,a))
        + repeat(3,k=>slash(62+k*3.6,51,2,9,a))
        + p('M0 69L46 66L39 69L0 72Z',a);
      iconY=24; labelY=62;
      break;
    }
    case 8:{
      h=rect(shade);
      h+=c(36,27,27,ink)
        + ring(36,27,24.6,1,hot)
        + ticks(23,-130,130,25,1.6,3.4,mid,27)
        + ticks(5,-120,120,25,2.1,4.7,hi,27)
        + r(8,49,56,17,4,ink)
        + mirror(r(5,8,3,8,1.5,hot)
        + r(5,19,3,3,1.5,mid)
        + r(5,25,3,3,1.5,hot))
        + repeat(3,k=>r(26+k*7,68,5,2,1,k<2?mid:hot));
      iconY=27; sz=35;
      break;
    }
    case 9:{
      h=rect(tone(.225));
      h+=p('M0 0H72L52 7L25 4L9 24Z',tone(.52))
        + p('M0 0L25 4L9 24Z',a)
        + p('M0 0L9 24L0 41Z',tone(.63))
        + p('M72 0L62 29L52 7Z',hot)
        + p('M72 0V40L62 29Z',mid)
        + p('M0 39L13 45L38 72H0Z',hot)
        + p('M72 24L59 45L45 72H72Z',tone(.6))
        + p('M0 39L21 48L53 46L72 37L72 72H0Z',ink)
        + p('M0 39L14 55L0 72ZM72 37L59 57L72 72Z',hot)
        + p('M0 72L14 55L17 72ZM72 72L59 57L55 72Z',a)
        + p('M21 72L39 67L52 72Z',hot);
      break;
    }
  }
  const theme={ink,hi,mid,hot,shade,a,light,grad};
  let editionShape;
  if(i>=10){
    ({h,shape:editionShape,text,sz,iconY,labelY}=edition(style,{...theme,tone,full,dial,only:place==='only',icon,custom}));
  } else if(full){
    h=fullFace(i,dial,value,theme);
    labelY=41;iconY=36;sz=dial?45:48;
    text=i===5?ink:white;
  } else if(dial){
    h=fullFace(i,true,false,theme);
    iconY=25.8;sz=33;labelY=54;

    text=(i===2||i===5)?ink:white;
    switch(i){
      case 0: h+=s('M11 46L15 42H57L61 46M16 57H56',1,hot);break;
      case 1: h+=p('M12 46L17 41H60L57 54L54 57H15Z',shade);break;
      case 2: h+=p('M5 42H67L54 61H18Z',mid)+mirror(r(11,39,3,8,1.5,orange));break;
      case 3: h+=r(13,41,46,17,5,grad([hi,ink,a]))+r(14,42,44,15,4,ink);break;
      case 4: h+=r(10,40,52,1.5,0,a)+repeat(8,k=>r(20+k*4,57,3,2,0,hot));break;
      case 5: h+=r(13,40,46,1.2,0,ink);break;
      case 6: h+=mirror(star(12,43,.36,orange));break;
      case 7: h+=p('M13 41L60 39L58 42L11 44Z',hot);break;
      case 8: h+=r(14,41,44,16,5,shade);break;
      case 9: h+=p('M9 40L36 43L63 40L52 57H20Z',shade);break;
    }
  }
  if(on&&i===2&&!dial&&!full)labelY=64;
  if(place==='top'){
    h=g('translate(0 72) scale(1 -1)',h);
    iconY=72-iconY;
    labelY=72-labelY+10;
  }
  if(on&&!value){
    const led=i===5?'#17151f':'#fff9c4';
    const signal=i===5?'#ff8529':'#ffd044';
    const rim=(w,f)=>dial?ring(36,36,33,w,f):'<rect x="3" y="3" width="66" height="66" rx="7" fill="none" stroke="'+f+'" stroke-width="'+w+'"/>';
    h+=rim(4.5,ink)+rim(3.1,signal);
    const x=dial?17:61;
    const y=dial?(place==='top'?59:13):(place==='top'?64:8);
    h+=c(x,y,4.65,ink)+c(x,y,3.4,signal)+c(x-.65,y-.65,1.7,led);
  }
  const clip=n+'face';
  defs+='<clipPath id="'+clip+'">'+(dial?c(36,36,36,white):r(0,0,72,72,0,white))+'</clipPath>';
  const clipped=body=>'<g clip-path="url(#'+clip+')">'+body+'</g>';
  if(value)return {defs,back:clipped(h),clear:24};
  let art='';
  if(place!=='only'){
    let shape=editionShape??glyphs[i][icon];
    if(shape){
      if(i===5)shape=shape.replaceAll(D,light(.68));
      if(i===3)shape=shape.replaceAll('url(#@id)',grad([white,hi,a,hi]));
      if(i===9)shape=shape.replaceAll(B,tone(.83)).replaceAll(L,light(.82));
      shape=shape.replaceAll('@K',i===5?light(.68):ink).replaceAll(W,fg).replaceAll(A,accent).replaceAll(B,tone(.48)).replaceAll(M,a).replaceAll(L,white);
    }else shape=fallbackIcon(fallback,i,fg,n);
    art=clipped(g('translate('+(36-sz/2)+' '+(iconY-sz/2)+') scale('+sz/36+')',shape));
  }
  const maxWidth=full?(dial?48:52):dial?38:[42,43,52,51,61,48,44,40,50,42][i]??44;
  return {defs,back:clipped(h),icon:art,text:{fill:text,outline:null,y:labelY,maxWidth}};
}

// The caller supplies trusted SVG for fallback and a unique prefix for each face.
export function keyArt(options) {
  return renderArt(options,false);
}

// clear is the safe text radius. Draw the progress ring at radius 26 with width <= 4.
export function dialBack({style,color,uid}) {
  return renderArt({style,color,uid,round:true,place:'only'},true);
}
