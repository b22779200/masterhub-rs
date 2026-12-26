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
  { id: 'fold' }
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
const speed=(h,tail='M2 12H9M-1 18H6M1 24H7')=>g('translate(5 1) skewX(-15) scale(.96 .94)',s(tail,2.6,W,'butt')+h),blast=p('M9 13H14L22 5V31L14 23H9Z');
all.push([
  speed(p('M14 3H26V16L22 20H14ZM16 7V10H24V7Z')+s('M10 16V24H25L30 19V14M20 24V31H27M14 31H21',3.4,W,'butt'),'M3 8H11M1 13H8'),
  speed(blast+s('M25 13L34 23M34 13L25 23',3.6,W,'butt')),
  speed(blast+r(25,14,4,8)),speed(blast+r(25,12,3,12)+r(31,8,3,20)),
  speed(p('M10 4L34 18L10 32V21H19L23 18L19 15H10Z')),
  speed(r(10,5,8,26)+r(23,5,8,26)),
  speed(p('M8 5L25 18L8 31V23L15 18L8 13ZM27 5H33V31H27Z')),
  speed(s('M9 14V7H18M24 7H32V14M9 22V29H18M24 29H32V22',3.5,W,'butt')+ring(21,18,5,3.5),'M2 11H5M-1 18H12M2 25H5'),
  speed(p('M7 4H25V8H12V23H7ZM15 11H32V32H15ZM19 15V18H29V15ZM19 22V25H26V22Z'),'M0 11H5M1 17H5M2 28H12'),
  speed(p('M8 7H13V12H26V7H31V32H8ZM15 3H24V9H15ZM18 15V21H13L20 28L27 21H22V15Z')),
  speed(p('M2 16L18 4V11H32V29H19V24H25V19H18V26Z'),'M4 29H15M1 33H10'),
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

function prefix(uid) {
  return String(uid??'key').replace(/[^a-zA-Z0-9_-]/g, ch=>'_'+ch.charCodeAt(0).toString(16)+'_')+'-';
}
function fallbackIcon(body,i,fg,id) {
  const weight=[1.9,2.9,2.6,2.5,2.7,2.7,2.6,2.5,2.3,2.4][i];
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
    const stopsXML=stops.map((f,k)=>'<stop offset="'+k/(stops.length-1)+'" stop-color="'+f+'"/>').join('');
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
  if(full){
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
    let shape=glyphs[i][icon];
    if(shape){
      if(i===5)shape=shape.replaceAll(D,light(.68));
      if(i===3)shape=shape.replaceAll('url(#@id)',grad([white,hi,a,hi]));
      if(i===9)shape=shape.replaceAll(B,tone(.83)).replaceAll(L,light(.82));
      shape=shape.replaceAll('@K',i===5?light(.68):ink).replaceAll(W,fg).replaceAll(A,accent).replaceAll(B,tone(.48)).replaceAll(M,a).replaceAll(L,white);
    }else shape=fallbackIcon(fallback,i,fg,n);
    art=clipped(g('translate('+(36-sz/2)+' '+(iconY-sz/2)+') scale('+sz/36+')',shape));
  }
  const maxWidth=full?(dial?48:52):dial?38:[42,43,52,51,61,48,44,40,50,42][i];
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
