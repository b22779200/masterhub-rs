// All layers are deterministic SVG fragments {defs, back}, clipped by the host
// to a 240px circle. Give each composite a unique uid. Paint in this order:
// sceneBack({style,kind,frame,uid})   24 frames at MOTION[style].dialDelay ms
// sceneLevel({style,kind,value,muted,uid})   0..100, cache every 5, mute separately
// sceneMove({style,move,frame,uid})   8 frames at 66 ms, independent of kind/value
//   right, left, press, long, double, hold_right, hold_left
// For quota/reset (percentage remaining), composite aiMark over the art, then
// sceneText({style,kind,value}) -> {number,label}, both {x,y (baseline),
// maxWidth,size,anchor,fill}. Fit the font to maxWidth before painting.
// Kinds: volume, brightness, temperature, usage, quota, reset.
// dialMotion({style,kind,frame,uid}) -> {defs,back} for open/gauge/key surfaces.
// keyMotion({style,icon,color,back,place,on,frame}) -> {defs,under,over,transform}
// around the key glyph only. Frame indices are zero based.
// A frame is a complete snapshot. No clock, DOM, state or external assets.
const timing=(keyDelay,dialDelay)=>({keyFrames:12,keyDelay,dialFrames:24,dialDelay});
export const MOTION={
  latchlive:timing(220,102), tide:timing(235,112), equalizer:timing(170,83),
  escapement:timing(210,100), bloom:timing(265,130), starpath:timing(240,120),
  reel:timing(200,98), surge:timing(185,90), iris:timing(230,115), flight:timing(250,125)
};
const tau=Math.PI*2, sin=Math.sin, cos=Math.cos;
const num=n=>Math.round(n*100)/100;
const phase=(frame,n)=>tau*((frame%n+n)%n)/n;
const times=(n,fn)=>Array.from({length:n},(_,i)=>fn(i)).join('');
const group=(attrs,h)=>'<g '+attrs+'>'+h+'</g>';
const move=(x,y,h)=>group('transform="translate('+num(x)+' '+num(y)+')"',h);
const rotate=(deg,h,x=0,y=0)=>group('transform="rotate('+num(deg)+' '+x+' '+y+')"',h);
const fade=(opacity,h)=>group('opacity="'+num(opacity)+'"',h);
const rect=(x,y,w,h,f,rx=0)=>`<rect x="${num(x)}" y="${num(y)}" width="${num(w)}" height="${num(h)}" rx="${rx}" fill="${f}"/>`;
const dot=(x,y,r,f)=>`<circle cx="${num(x)}" cy="${num(y)}" r="${num(r)}" fill="${f}"/>`;
const ring=(x,y,r,w,f)=>`<circle cx="${x}" cy="${y}" r="${num(r)}" stroke="${f}" stroke-width="${w}" fill="none"/>`;
const path=(d,f)=>'<path fill="'+f+'" d="'+d+'"/>';
const line=(d,w,f)=>`<path fill="none" stroke="${f}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" d="${d}"/>`;
const xy=(x,y)=>num(x)+' '+num(y);
const polar=(a,r)=>xy(120+r*sin(a),120-r*cos(a));
const poly=points=>'M'+points.join('L')+'Z';
const ice='#f4f2f7',gold='#ffb057',mint='#66f8d9',sky='#65d9ff',pink='#ffa1ae';
const palette={
  latchlive:['#232228',gold,ice], tide:['#032233',sky,mint], equalizer:['#091f21',mint,'#ffe27b'],
  escapement:['#291c18','#efbc75','#ffe6b2'], bloom:['#fff1ed','#a32e56','#e76769'],
  starpath:['#101332','#a9a6ff',ice], reel:['#241d26','#ff8566','#f6e7c7'],
  surge:['#1b0e32','#c897ff',mint], iris:['#111820','#9dd4f4','#ecfafc'],
  flight:['#e3f6ff','#155882','#f5743c']
};
const light=style=>style==='bloom'||style==='flight';
function glint(x,y,r,f) {
  return move(x,y,path('M0 '+num(-r)+'Q1 -1 '+num(r)+' 0Q1 1 0 '+num(r)+'Q-1 1 '+num(-r)+' 0Q-1 -1 0 '+num(-r),f));
}
function gear(a,f,base){
  return rotate(a,times(8,i=>rotate(i*45,rect(-1.4,-7,2.8,4,f,.5)))+dot(0,0,5.5,f)+dot(0,0,3,base)+dot(0,0,1.1,f));
}
function spool(a,f,base){
  return rotate(a,dot(0,0,6,f)+times(3,i=>rotate(i*120,dot(0,-3.5,1.6,base)))+dot(0,0,1.3,base));
}
function flower(a,f,g){
  return times(5,i=>rotate(i*72+a,path('M0 0C-8 -9 8 -9 0 0',f)))+dot(0,0,1.8,g);
}
function lock(open,scale){
  const jaw=path('M-12 2V-6Q-12 -11 -6 -11H6Q12 -11 12 -5H6V-1H3L0 -8L-3 -1H-8V2Z',gold);
  return group('transform="scale('+num(scale)+')"',move(0,-open*4,jaw)+rotate(180,move(0,-open*4,jaw.replace(gold,ice)))+glint(0,0,2+open*5,ice));
}
function wave(y,a,width,f,w) {
  return line('M'+times(13,i=>xy(width*i/12,y+sin(i*Math.PI/3+a)*w)+(i<12?'L':'')),1.7,f);
}
const colors={red:'#ff8478',cyan:sky,green:mint,violet:'#c6aaff',amber:gold,blue:'#8bbcff',pink,white:ice};

// Apply transform to the glyph alone. The character of the key survives
// when a renderer omits the animation, and its caption never moves.
export function keyMotion({style,icon='',color,back,place='bottom',on,frame=0}) {
  if(!Object.hasOwn(MOTION,style))return {defs:'',under:'',over:''};
  const [base,f,g]=palette[style];
  const accent=light(style)?f:/^#[0-9a-f]{6}$/i.test(back)?ice:colors[color]||f;
  const offset=[...icon].reduce((n,c)=>n+c.charCodeAt(0),0)%12;
  const a=phase(frame+offset,MOTION[style].keyFrames), b=(1-cos(a))/2;
  const full=place==='only'||place==='none', y=full?36:26;
  let h='';
  switch(style){
    case 'latchlive':
      h=move(36,8,rect(-7,-7,14,15,base)+lock(b,.53));break;
    case 'tide':
      h=times(3,i=>{
        const u=((a/tau+i/3)%1);
        return fade(sin(u*Math.PI),ring(8+sin(a+i)*1.6,44-u*31,1.4+i*.45,1.2,accent));
      })+wave(full?66:46,a,72,accent,1.3);break;
    case 'equalizer':
      h=times(4,i=>{
        const z=5+8*(1+sin(a+i*1.7))/2;
        return rect(4+3*i,y+8-z,2,z,i===3?g:accent,1)+rect(66-3*i,y+8-z,2,z,i===3?g:accent,1);
      });break;
    case 'escapement':
      h=move(10,12,gear(45*a/tau,f,base))+move(20,6,gear(-45*a/tau,g,base));break;
    case 'bloom':
      h=move(10,13,flower(22*sin(a),f,g))+move(61,36+4*sin(a),rotate(30*cos(a),path('M0 -6Q8 2 0 5Q-5 -1 0 -6',g)));break;
    case 'starpath':
      h=line('M5 30L11 18L7 9L21 6',.8,f)+glint(8,10,3+2*b,ice)+glint(63,33,5-2*b,accent);break;
    case 'reel':
      h=move(10,y,spool(120*a/tau,g,base))+move(62,y,spool(-120*a/tau,g,base));break;
    case 'surge':
      h=times(4,i=>fade(.55+.4*cos(a-i*Math.PI/2),move(5,9+i*9,path('M0 0H7L4 5H-2Z',i%2?g:accent))));break;
    case 'iris':
      h=times(6,i=>rotate(i*60+12*sin(a),path('M32 5H43L39 8H31Z',accent),36,36));
      if(!full||place==='only')h=times(3,i=>rotate((i-1)*23+9*sin(a),path('M32 5H43L39 8H31Z',accent),36,36));break;
    case 'flight':
      h=move(10+3*cos(a),14+3*sin(a),rotate(15*sin(a),path('M-7 1L7 -5L2 6L0 1Z',f)+path('M0 1L7 -5L-1 4Z',g)));break;
  }
  if(place==='top')h=group('transform="translate(0 72) scale(1 -1)"',h);
  const cy=place==='top'?72-y:y;
  const pulse=b*b, sway=sin(a), dip=sin(2*a);
  // Offset the performance by glyph so a bank of keys does not jump together.
  const [x,dy,angle,z]={
    latchlive:[0,-pulse,0,1+.065*pulse],
    tide:[.6*sway,-1.45*sway,3*dip,1],
    equalizer:[0,-1.3*pulse,0,1+.06*pulse],
    escapement:[0,0,5*sin(a+.22*dip),1],
    bloom:[0,-.55*pulse,2*sway,1+.07*pulse],
    starpath:[sway,.7*dip,0,1],
    reel:[1.25*sway,0,-2*dip,1],
    surge:[.88*dip,-pulse,-2*pulse,1+.035*pulse],
    iris:[0,0,-2*sway,1-.085*pulse],
    flight:[1.35*sway,-1.2*sway,-3.2*sway,1]
  }[style];
  const transform='translate('+xy(36+x,cy+dy)+') rotate('+num(angle)+') scale('+num(z)+') translate(-36 -'+cy+')';
  return {defs:'',under:fade(on ? .98 : .82,h),over:'',transform};
}

// Clock and multi-line readings use a quieter version of the themed trim.

const cover=f=>rect(0,0,240,240,f);
const idOf=uid=>String(uid??'motion').replace(/[^a-z0-9_-]/gi,'_');
export function dialMotion({style,kind='gauge',frame=0,uid}) {
  if(!Object.hasOwn(MOTION,style))return {defs:'',back:''};
  const [base,f,g]=palette[style],a=phase(frame,MOTION[style].dialFrames),b=(1-cos(a))/2;
  const id=idOf(uid)+'-motion-'+idOf(kind);
  const scale=(k,h)=>group('transform="scale('+num(k)+')"',h);
  const spin=(n,h,start=0)=>times(n,i=>rotate(start+360*i/n,h,120,120));
  const dial=kind==='gauge';
  let h='';
  switch(style){
    case 'latchlive': {
      const top=path('M47 37L70 10H107V18H94L88 25H71Z',f);
      h=move(9*b,0,top)+group('transform="translate(240 0) scale(-1 1)"',move(9*b,0,top.replace(f,g)))
        +move(120,17,lock(b,.94))+move(120,222,glint(0,0,6+6*b,f))
        +spin(2,move(0,8*b,path('M5 137V95L16 85V123H11V137Z',ice)));break;
    }
    case 'tide':
      h=times(4,i=>wave(211+i*6,a+i*.72,240,i%2?f:g,3))+times(12,i=>{
        const u=(a/tau+i*.31)%1;
        return fade(sin(u*Math.PI),ring(120+sin(i*26)*106+cos(a+i)*4,236-226*u,2+i%5,2,f));
      });break;
    case 'equalizer':
      h=times(23,i=>{
        const z=5+15*(1+sin(i*2+a)*.65+cos(i*.8-a)*.35)/2;
        return rect(8+i*10,206-z,6,z,f,2)+rect(8+i*10,203-z,6,2,g)+rect(8+i*10,15,6,z*.8,g,2);
      })+spin(2,times(5,i=>rect(7,88+i*14,9+5*sin(a+i),8,i===0?g:f,1)));break;
    case 'escapement':
      h=spin(2,move(120,12,scale(2.1,gear(45*a/tau,f,base)))+move(145,21,scale(1.8,gear(-45*a/tau,g,base))))
        +spin(48,rect(119,5,2,5,f),7.5*a/tau);break;
    case 'bloom':
      h=spin(4,move(120,15,scale(1.6+.48*b,flower(18*sin(a),f,g)))+
        move(100,17,rotate(12+20*b,path('M0 0Q-18 -8 -24 3Q-12 9 0 0','#418576'))));break;
    case 'starpath':
      h=times(16,i=>{
        const q=tau*i/16, r=109-7*(i%2), p=polar(q,r);
        return line('M'+p+'L'+polar(q+tau/16,102+7*(i%2)),1.4,f)+move(r*sin(q)+120,120-r*cos(q),glint(0,0,5+3*cos(a-q),g));
      });break;
    case 'reel':
      h=spin(2,move(14,120,scale(2.5,spool(120*a/tau,g,base))))
        +spin(2,rect(45,9,150,13,f,2)+times(13,i=>rect(43+i*12+12*a/tau,12,6,6,base,1)));break;
    case 'surge':
      h=spin(2,times(8,i=>fade(.55+.4*cos(a-i*tau/8),move(64+i*14,9,path('M0 0H12L5 12H-7Z',i%2?g:f)))))
        +spin(2,path('M4 109L23 84L17 114H25L7 153L12 122H4Z',g));break;
    case 'iris':
      h=spin(12,move(0,b*7,path('M90 8L123 0L158 17L125 10L100 21Z',f)+line('M91 9L124 2',2,g)),10*sin(a));break;
    case 'flight':
      h=spin(2,move(120+18*sin(a),16+3*cos(a),rotate(13*cos(a),path('M-18 3L17 -8L3 10L-2 3Z',f)+path('M-2 3L17 -8L-4 7Z',g))))
        +spin(2,times(3,i=>move(10,100+i*19+3*sin(a),line('M0 5L6 0L12 5',3,f))));break;
  }
  if(kind==='key')return {defs:'',back:rect(0,0,72,72,base)+group('transform="scale(.3)"',h)+fade(.94,rect(4,4,64,64,base))};
  const defs='<clipPath id="'+id+'">'+dot(120,120,119,ice)+'</clipPath>';
  // The ornament itself loses intensity towards the reading area. No panel.
  const rim=id+'-rim';
  const mask='<mask id="'+rim+'-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="240" height="240">'+
    fade(.055,cover(snow))+path('M0 0H240V240H0ZM14 55Q37 120 14 185L55 224Q120 201 185 224L226 185Q203 120 226 55L185 16Q120 39 55 16Z',snow)+'</mask>';
  return {defs:defs+mask,back:group('clip-path="url(#'+id+')"',cover(base)+group('mask="url(#'+rim+'-mask)"',fade(dial ? .79 : 1,h)))};

}


// The caller clips the composite to the round display. Gradients belong to
// their own layer so that cached background and foreground frames can mix.
function paints(uid,layer) {
  let defs='',n=0;
  function grad(colors,radial=false,tilt=false){
    const name=idOf(uid)+'-'+layer+n++;
    const tag=radial?'radialGradient':'linearGradient';
    const dir=radial?'cx=".45" cy=".38" r=".62"':tilt?'x2=".82" y2=".55"':'x2="0" y2="1"';
    defs+='<'+tag+' id="'+name+'" '+dir+'>'+colors.map((c,k)=>'<stop offset="'+num(k/(colors.length-1))+'" stop-color="'+c+'"/>').join('')+'</'+tag+'>';
    return 'url(#'+name+')';
  }
  return {grad,finish:back=>({defs,back})};
}
const scale=(x,y,h)=>group('transform="scale('+num(x)+' '+num(y)+')"',h);
const oval=(x,y,w,h,f)=>move(x,y,scale(w,h,dot(0,0,1,f)));
const rays=(n,r,len,w,f,start=0)=>times(n,i=>rotate(start+i*360/n,rect(-w/2,-r-len,w,len,f,w/2)));
const cloud=(x,y,k,f)=>move(x,y,scale(k,k,path('M-43 0Q-43 -13 -26 -12C-24 -33 7 -34 10 -17Q27 -20 28 -10Q42 -10 43 0Z',f)));
const plane=(x,y,k,angle)=>move(x,y,rotate(angle,scale(k,k,
  path('M-42 -10L41 -19L-14 6Z','#fffdf2')+path('M-14 6L41 -19L-19 19Z','#e64a24')
  +path('M-9 2L41 -19L-19 19Z','#a02429')+path('M-9 2L41 -19L4 22Z','#ff9e34'))));
const deep='#10142a',cream='#fff6d9',snow='#ffffff';
function wheel(x,y,r,angle,f){
  return move(x,y,rotate(angle,scale(r/40,r/40,
    rays(16,30,10,8,f)+ring(0,0,30,8,f)+rays(8,4,24,6,f)+dot(0,0,12,f)
    +dot(0,0,7,'#442524')+dot(0,0,3,cream)+ring(0,0,32,1.5,cream))));
}
const bulb=(x,y,r,f)=>dot(x,y,r,f)+dot(x-r*.26,y-r*.28,r*.3,cream);
const petal=(radius,w,f,accent)=>scale(w/20,radius/65,
  path('M0 0C-11 -12 -36 -54 -9 -65L0 -58L9 -65C36 -54 11 -12 0 0Z',f)
  +path('M0 -5Q-18 -33 -12 -51Q-9 -26 0 -5',accent));
const volume=v=>Math.max(0,Math.min(100,Number(v)||0))/100;
const boatY=p=>158-87*p;
const stars=[[27,100],[50,87],[74,99],[88,68],[112,80],[130,48],[146,67],[172,61],[200,77],[218,110],[185,102],[160,128],[130,108],[108,136],[70,128],[50,87],[34,70],[64,51],[88,68],[112,80],[130,108],[146,67],[185,102],[200,77]];
const fieldColors={
  latchlive:['#0e1220','#533051','#191420'],tide:['#142052','#fc8075','#ffdc7e'],
  equalizer:['#32086d','#101134','#000d21'],escapement:['#341914','#100c15','#45241a'],
  bloom:['#ffe18b','#ffa685','#63334d'],starpath:['#100d37','#402276','#114b73'],
  reel:['#f46747','#ffce80','#472136'],surge:['#10082b','#421674','#ec317a'],
  iris:['#94fbff','#26409b','#130e21'],flight:['#184ca3','#72dbff','#fff4d0']
};

export function sceneBack({style,kind='volume',frame=0,uid}){
  const {grad,finish}=paints(uid,'sky');
  const a=phase(frame,MOTION[style].dialFrames),drift=sin(a),brass=grad(['#fff6c4','#f4a642','#964527','#f5bb69'],false,true);
  let h=cover(grad(fieldColors[style],style==='iris'));
  if(kind!=='volume'){
    const [base,f,g]=palette[style];
    const backing=light(style)?base:deep;
    const ai=kind==='quota'||kind==='reset';
    return finish(cover(grad([base,fieldColors[style][1],backing]))+
      fade(ai ? .83 : .28,cover(backing))+
      times(19,i=>fade(.23+.22*sin(a+i),dot(7+i*83%224,8+i*39%126+4*drift,1+i%4,i%2?f:g))));
  }
  switch(style){
    case 'latchlive':
      h+=move(120,91,fade(.4,rotate(7*drift,rays(20,37,96,2,gold))))+
        times(12,i=>glint(29+i*16,40+i*41%92,3+2*sin(a+i),i%2?gold:ice));break;
    case 'tide':
      h+=dot(160,68,38,'#ff9f55')+dot(160,68,30,'#fff9ba')+cloud(68+drift*8,51,.86,'#ffd7aa')
        +cloud(194-6*drift,84,.7,'#fff1c4')+path('M0 120L50 84L89 112L133 95L181 118L240 92V240H0Z','#704371')
        +path('M0 100L64 120L77 116L149 133L240 99V240H0Z','#174368')
        +times(3,i=>move(85+i*17,67-9*i+drift*2,line('M-6 0Q-2 -2 0 3Q1 -1 6 -1',2,deep)));break;
    case 'equalizer':
      h+=fade(.26,times(7,i=>rotate(18*i-54,path('M112 166L95 -12H144L127 166Z',i%2?'#9a2aff':'#00deff'),120,166)))
        +times(20,i=>fade(.6+.35*sin(a+i),dot(18+i*11,18+i*57%114,1.7,ice)))
        +times(22,i=>rect(10+i*10,148,5,8+5*sin(a+i),mint,2));break;
    case 'escapement':
      h+=wheel(52,178,51,22*drift,brass)+wheel(110,219,31,-34*drift,brass)
        +wheel(200,174,43,-22*drift,brass)+wheel(184,47,27,34*drift,brass)
        +path('M8 132A112 112 0 0 1 232 132L199 140A80 80 0 0 0 41 140Z',brass)
        +path('M17 128A103 103 0 0 1 223 128L206 132A86 86 0 0 0 34 132Z','#ffe8b6')
        +times(31,i=>rotate(-90+6*i,rect(118,27,i%5?2:4,i%5?9:18,'#412520'),120,130));break;
    case 'bloom':
      h+=times(15,i=>fade(.27+.15*sin(a+i),dot(10+i*17,15+i*71%189,4+i%6,cream)))+
        times(5,i=>move(14+i*54,181+22*sin(i),rotate(-35+i*16+4*drift,path('M0 48Q-40 -5 0 -60Q26 -4 0 48Z','#255d50'))));break;
    case 'starpath':
      h+=fade(.4,path('M-5 162Q70 28 240 19L240 74Q78 49 0 202Z',grad(['#e179cf','#4750c1','#6ee8fc'],false,true)))
        +times(58,i=>fade(.55+.4*sin(a+i*1.6),dot(6+i*79%230,7+i*41%214,.8+i%3*.4,snow)))
        +move(120,126,rotate(5*drift,fade(.24,scale(1,.47,ring(0,0,115,1,ice)))));break;
    case 'reel':
      h+=rect(0,69,240,107,'#271e32')+rect(0,73,240,98,'#571f30',25)
        +times(22,i=>rect(i*12+12*a/tau-12,181,7,6,cream,1))+times(6,i=>rect(44,193+i*6,152,3,'#281727'));break;
    case 'surge':
      h+=fade(.35,times(4,i=>cloud(24+i*62+6*drift,55+i%2*24,1.5,'#6d34ab')))
        +path('M0 206L18 161H34V183H49V140H72V173H93V240H0ZM160 240V176H180V144H198V153H212V134H240V240Z','#190c38')
        +times(18,i=>fade(.62+.3*sin(a+i),rect(i%2?182+i%4*8:26+i%5*9,163+8*(i%7),4,3,pink)));break;
    case 'iris':
      h=cover(grad(['#292393','#ed5999','#ffcb72','#172353']))
        +dot(143,69,34,'#ff985b')+dot(143,69,28,'#fff5a2')
        +cloud(59+drift*10,60,.74,'#ffa296')+cloud(190-drift*8,82,.85,cream)
        +mountains(101,'#8a4787')+mountains(119,'#3d327a')
        +rect(0,128,240,112,grad(['#ffbc74','#bd4187','#33235f']))
        +times(13,i=>rect(130-i*3+drift*sin(i)*7,129+i*5,12+i*5,2,cream,1))
        +times(4,i=>move(70+17*i,67-i*6+2*drift,line('M-7 0Q-3 -2 0 4Q3 -1 8 0',2,deep)));break;
    case 'flight':
      h+=dot(161,56,35,'#fff6b3')+cloud(42+drift*8,80,1,snow)+cloud(195-drift*8,119,1.4,ice)
        +times(4,i=>line('M'+xy(10+i*55+6*drift,39+i*22)+'h31',2.4,ice));break;
  }
  return finish(h);
}

export function sceneText({style,kind='volume',value}){
  const p=volume(value);
  const run=(x,y,maxWidth,size,fill,anchor='middle')=>({x,y:num(y),maxWidth,size,fill,anchor});
  if(kind!=='volume'){
    const day=light(style);
    const ink=day?deep:snow, soft=day?'#293049':'#ffedd9';
    const compact=['equalizer','starpath','surge'].includes(style);
    const x={escapement:131,flight:107,bloom:118,reel:124}[style]??120;
    if(compact)return {number:run(101,184,108,kind==='reset'?29:40,ink),label:run(177,183,40,16,soft)};
    return {number:run(x,182,132,kind==='reset'?34:42,ink),label:run(x,205,86,18,soft)};
  }
  const layout={
    latchlive:[run(120,184,132,47,cream),run(120,207,69,18,gold)],
    tide:[run(120,boatY(p)+6,108,38,deep),run(120,boatY(p)+26,65,16,deep)],
    equalizer:[run(46,191,104,41,snow,'start'),run(176,188,42,17,mint)],
    escapement:[run(139,176,102,36,cream),run(139,196,64,16,gold)],
    bloom:[run(120,181,108,40,cream),run(120,202,64,16,'#dbffdb')],
    starpath:[run(95,186,109,42,snow),run(175,181,42,16,sky)],
    reel:[run(120,60,104,34,deep),run(120,211,64,17,cream)],
    surge:[run(89,87,94,40,snow),run(92,108,68,17,'#ffb9ef')],
    iris:[run(120,184,128,42,snow),run(120,207,60,17,sky)],
    flight:[run(117,188,116,40,snow),run(118,209,70,17,'#c4f1ff')]
  };
  const [number,label]=layout[style];
  return {number,label};
}

function bolt(x,y,k,f){
  return move(x,y,scale(k,k,path('M-5 9L13 -22L8 -4L21 -8L-6 23L0 4Z',f)));
}
const mountains=(y,f)=>move(0,y,path('M0 35L29 6L62 21L112 -14L157 13L185 -6L240 25V160H0Z',f));
const moon=(x,y,r,f,base)=>dot(x,y,r,f)+dot(x+r*.45,y-r*.36,r*.8,base);
function cassette(x,y,r,angle,f){
  return move(x,y,dot(0,0,r+2,'#160f1f')+ring(0,0,r,2,f)
    +times(4,i=>ring(0,0,15+(r-15)*i/4,1,'#654252'))
    +rotate(angle,dot(0,0,15,cream)+times(6,i=>rotate(i*60,rect(-2,-13,4,6,'#372039',1)))+dot(0,0,6,deep)));
}
function blossom(p,grad){
  const color=grad(['#ff84b5','#df205c','#920d49','#5c1245']);
  const inner=grad(['#fff8ce','#ffae4b','#f34040']);
  // Fold the same petals around the stem. The outer sepals peel away first.
  const open=Math.min(1,p/.42), spread=20+160*open;
  const fold=(n,angle,r,w,f,detail)=>times(n,i=>rotate(angle*(i/n*2-1)+15*p,petal(r,w,f,detail)));
  return move(0,22*(1-open),
    fold(9,spread,47+39*p,14+13*p,color,'#ffaba7')+
    fold(7,spread*.98,32+22*p,11+11*p,inner,cream)+
    dot(0,0,3+p*16,'#8b2c39')+times(10,i=>rotate(i*36,dot(0,2+12*p,1+2*p,'#ffcf36')))+
    scale(1-open,1-open,path('M0 9Q-39 -5 -28 -32L0 -10L28 -32Q34 -3 0 9','#21603e')));
}
function shutter(r,angle,grad){
  const steel=grad(['#84f2fa','#3579a6','#192b58','#080e21'],false,true);
  return times(9,i=>rotate(i*40+angle,
    path(poly([polar(0,r),polar(.51,151),polar(1.23,151),polar(tau/9,r)]),steel)
    +line('M'+polar(0,r)+'L'+polar(.51,151),2,'#070f1f')
    +line('M'+polar(0,r)+'L'+polar(tau/9,r),2,mint),120,120));
}
function signal(p){
  return Array.from({length:20},(_,i)=>[i*12+2,Math.max(8,15+128*p*(.55+.28*cos(i*1.52)+.15*sin(i*3.7)))]);
}

// Each instrument has its own light source, heat/load response, reserve and
// countdown. Keep the centre of the last two free for the portrait's face.
function reading(style,kind,p,grad){
  const [base,f,g]=palette[style],day=light(style);
  const metal=grad([cream,gold,'#a1452b','#ffdf82'],false,true);
  const sea=grad([mint,'#068bcc','#15265f']);
  const hot=grad(['#fff796','#ff6c28','#cc1748']);
  const glass=grad([snow,sky,'#30479c'],false,true);
  const energy=p>.73?hot:sea, reserve=p<.26?'#ff573b':f;
  const lamp=grad([snow,'#ffe362','#ff754d'],true);
  const disc=(x,y,r)=>move(x,y,rays(12,r+4,3+11*p,3,cream,29*p)+dot(0,0,r,lamp));
  const fire=(x,y,z)=>move(x,y,scale(z,z,path('M0 0Q-28 -9 -13 -42L-8 -27Q7 -41 1 -65Q36 -17 12 -4Z',hot)+path('M0 0Q-11 -11 4 -31Q18 -9 0 0',cream)));
  const strain=Math.max(0,(p-.65)/.35);
  const steam=(x,y)=>times(3,i=>fade(strain,line('M'+xy(x+16*i,y)+'q-17 -15 0 -25t0 -22',4,cream)));
  const sparks=(x,y)=>move(x,y,rotate(23*p,rays(11,28,27*strain,3,gold)));
  const bank=(n,fn)=>times(n,i=>fn(i,Math.min(1,Math.max(0,n*p-i))));
  const minute=(x,y,r,a)=>move(x,y,ring(0,0,r,4,metal)+rays(12,r-6,5,2,gold)+rotate(a,line('M0 0V-'+num(r*.74),4,day?deep:cream))+dot(0,0,5,'#f15b4d'));
  const film=(y)=>rect(0,y,240,30,'#301e32')+times(17,i=>rect(15*i,y+3,9,4,cream)+rect(15*i,y+23,9,4,cream));
  const atEdge=(fn)=>[0,1].map(i=>move(i?193:47,99,fn(i))).join('');
  const split=(i)=>i<4?39:201;
  const spring=(n,r)=>times(n,i=>oval(120,45+i*r,45,4,i%2?gold:cream));
  const stage={
    latchlive:{
      brightness:()=>move(120,84,rotate(p*45,rays(8,17+34*p,14+19*p,7,metal)+glint(0,0,27+56*p,gold)+glint(0,0,14+44*p,cream))),
      temperature:()=>sparks(120,88)+move(120,93,lock(1-p,4))+fire(120,122,1.66*p),
      usage:()=>bank(7,(i,q)=>move(28+31*i,121-67*q,rotate((i%2?1:-1)*25*q,lock(1-q,1.44))))+glint(120,99,40*strain,cream),
      quota:()=>bank(8,(i,q)=>move(split(i),52+25*(i%4),rotate(45,rect(-10,-10,20,20,'#544160')+fade(q,rect(-10,-10,20,20,metal))))+glint(split(i),52+25*(i%4),4+9*q,reserve)),
      reset:()=>atEdge(i=>move(0,23-56*p,lock(i?p:1-p,2.3)))+move(120,24,glint(0,0,8+18*p,gold))
    },
    tide:{
      brightness:()=>moon(72,68,27,cream,'#48255a')+disc(164,114-61*p,12+25*p)+cloud(90,96,1,ice)+wave(123,5*p,240,mint,9),
      temperature:()=>rect(0,93,240,52,sea)+times(7,i=>move(22+32*i,98-54*p*(.5+.5*sin(i)),scale(1-p,1-p,rotate(i*18,rect(-17,-18,34,35,glass,5)))+ring(0,0,5+11*p,3,cream)))+times(4,i=>fade(p,line('M'+xy(58+43*i,74)+'q-19 -20 0 -43',5,snow))),
      usage:()=>times(4,i=>move(i*63,134,scale(1,.24+p*(i%2?1:1.35),path('M0 9Q-9 -88 54 -73Q22 -63 44 -28L73 10Z',sea)+line('M0 -33Q8 -86 54 -73',6,cream))))+move(124,99-54*p,rotate(-44*p,path('M-33 0H33L18 16H-21Z',gold)+path('M0 -40V-4H-23Z',cream))),
      quota:()=>atEdge(()=>rect(-11,-56,22,19,gold,3)+rect(-22,-40,44,80,glass,12)+rect(-18,-36,36,72,deep,9)+rect(-17,35-70*p,34,70*p,p<.26?hot:sea,6)+line('M-13 -28V9',2,ice)),
      reset:()=>path('M0 93Q111 172 240 89V154H0Z','#ffce8a')+wave(136-58*p,6*p,240,mint,9)+atEdge(()=>move(0,28-64*p,glint(0,0,20,gold)))
    },
    equalizer:{
      brightness:()=>times(5,i=>move(40+i*40,34,rotate((i-2)*26*p,fade(.36+.52*p,path('M-5 0L-31 115H31L5 0Z',i%2?mint:pink))+rect(-11,-8,22,16,cream,3)))),
      temperature:()=>times(5,i=>rect(46+i*32,39,19,100,deep,9)+rect(48+i*32,128-84*p,15,84*p+8,energy,7)+dot(55+i*32,128,12,energy))+steam(100,56),
      usage:()=>bank(36,(i,q)=>rect(44+i%9*17,123-20*Math.floor(i/9),14,16,q?energy:'#44335f',3))+times(9,i=>rect(44+i*17,51-23*strain,14,23*strain,hot,2)),
      quota:()=>atEdge(()=>bank(8,(i,q)=>rect(-18,34-i*11,36,8,q?reserve:'#374269',2))),
      reset:()=>atEdge(i=>rect(-4,-49,8,89,'#48517a')+times(8,j=>rect(9,33-j*11,6,2,gold))+rect(-18,23-70*(i?p:1-p),36,18,glass,4))
    },
    escapement:{
      brightness:()=>wheel(120,94,48+25*p,100*p,metal)+disc(120,94,10+24*p),
      temperature:()=>spring(9,10-6*p)+wheel(120,117-41*p,33,170*p,energy)+steam(55,96)+steam(162,96),
      usage:()=>bank(6,(i,q)=>wheel(51+i%3*69,60+60*Math.floor(i/3),16+24*q,p*177*(i%2?-1:1),q?metal:'#765045'))+sparks(84,86)+sparks(154,86),
      quota:()=>atEdge(()=>move(0,34,times(8,i=>oval(0,-i*(3+9*p),21,5,i%2?metal:reserve)))),
      reset:()=>atEdge(i=>minute(0,0,32,p*360*(i?1:5)))
    },
    bloom:{
      brightness:()=>disc(120,71,17+p*34)+times(5,i=>move(120,146,rotate((i-2)*(15+17*p),petal(72,17,'#2c8258','#a1e58c')))),
      temperature:()=>move(120,124,rotate(p*69,line('M0 0Q-14 -43 0 -60',7,'#215c42')+move(0,-60,scale(.7,.7,blossom(1-p*.9,grad)))))+times(4,i=>move(45+21*i,94+i*14,rotate(-51+i*25,petal(36*strain,12,'#c24140',gold)))),
      usage:()=>bank(7,(i,q)=>move(33+i*29,142,rotate((i-3)*7,petal(22+79*q,17,q?'#198564':'#526949',cream)+move(0,-22-79*q,flower(26*i,'#bb2450',gold)))))+times(5,i=>move(53+33*i,32+14*sin(i),scale(strain,strain,oval(0,0,9,5,'#722544')+oval(-4,-6,5,7,cream)+oval(4,-6,5,7,cream)))),
      quota:()=>atEdge(i=>rotate(i?17:-17,oval(0,0,21,52,'#226547')+bank(4,(j,q)=>dot(0,32-j*21,5+4*q,q?lamp:'#113a30')))),
      reset:()=>atEdge(i=>move(0,38-53*p,rotate((i?1:-1)*75*p,petal(51,22,'#bb154a',cream))))+times(4,i=>glint(61+i*38,31,8*p,'#a82d53'))
    },
    starpath:{
      brightness:()=>dot(120,87,56,lamp)+dot(121+112*p,86,54,'#211648')+glint(66,65,12+19*p,snow),
      temperature:()=>dot(120,82,19+40*p,energy)+move(120,82,rays(19,22+40*p,28*p,4,gold,36*p))+times(4,i=>rotate(90*i,move(120,79-38*p,ring(0,0,24*strain,4,pink)),120,82)),
      usage:()=>times(6,i=>move(120,83,rotate(i*30,scale(1,.46,ring(0,0,62,2,sky))+move(62*cos(p*11+i),29*sin(p*11+i),dot(0,0,4+10*p,energy)))))+glint(120,83,11+30*p,cream),
      quota:()=>bank(8,(i,q)=>glint(split(i)+sin(i*4)*9,54+i%4*24,4+14*q,q?cream:'#675989')),
      reset:()=>atEdge(i=>scale(i?-1:1,1,moon(0,0,32,cream,'#251649')+dot(29*cos(p*tau),37*sin(p*tau),7,gold)))
    },
    reel:{
      brightness:()=>cassette(68,88,35,90*p,gold)+rect(51,109,67,30,deep,5)+fade(.28+.71*p,path('M111 117L237 33V150L111 134Z',lamp)),
      temperature:()=>rotate(-21,film(71)+film(101)+times(5,i=>rect(26+i*39,79,34,13,glass,2)),120,86)
        +dot(120,88,8+41*p,hot)+dot(120,88,36*p*p,'#2f1127')
        +times(9,i=>rotate(40*i,move(120,88-25*p,fire(0,0,p*p*(.36+.36*sin(i)))),120,88)),
      usage:()=>times(3,i=>move(120,90,rotate(-19+19*i,move(-120,-90,film(76)))))+cassette(120,87,22+37*p,360*p,gold)+sparks(120,87),
      quota:()=>atEdge(()=>cassette(0,0,16+22*p,210*p,reserve)),
      reset:()=>atEdge(i=>move(0,0,rotate(i?12:-12,move(-16,-57,rect(0,0,32,109,deep)+times(5,j=>rect(4,3+j*21,24,17,j<5*p?gold:'#5f3850',2))))))
    },
    surge:{
      brightness:()=>times(8,i=>rect(i*31,134-i%4*16,30,90,deep)+times(5,j=>fade(p,rect(6+i*31,138-i%4*16+j*8,15,4,cream))))+disc(123,99-49*p,12+18*p),
      temperature:()=>oval(120,125,85,21,hot)+times(5,i=>fire(52+34*i,126,p*(i===2?1.63:1)))+bolt(113,88,1.3,snow),
      usage:()=>sideTowers(p)+times(1+Math.floor(5*p),i=>line('M44 67L'+xy(89,49+i*14)+'L124 86L'+xy(156,28+i*19)+'L196 67',4,i%2?mint:pink)),
      quota:()=>atEdge(()=>rect(-20,-39,40,82,glass,7)+rect(-9,-46,18,9,gold)+rect(-16,-35,32,74,deep)+rect(-16,39-74*p,32,74*p,p<.26?hot:sea)+bolt(-5,0,.9,cream)),
      reset:()=>atEdge(i=>line('M0 -46V42',3,mint)+move(0,32-66*(i?p:1-p),bolt(-8,0,1.4,gold)))
    },
    iris:{
      brightness:()=>disc(120,89,22+23*p)+shutter(27+74*p,42*p,grad),
      temperature:()=>dot(120,86,88,grad(['#451140','#ffba61']))
        +path('M19 141L101 75H139L217 141Z','#4e2248')
        +move(120,75,scale(p,p,path('M-18 0L-47 -41L-20 -24L0 -68L14 -20L41 -46L20 0L44 51L13 27L8 69L-12 18L-42 46Z',hot)))
        +times(14,i=>dot(120+sin(i*8)*64*p,76-(17+i*13%51)*p,1+3*p,cream))+shutter(95,-23*p,grad),
      usage:()=>times(4,i=>move(70+i%2*97,50+62*Math.floor(i/2),scale(.36,.26,move(-120,-120,shutter(90-71*p,95*p,grad))))),
      quota:()=>atEdge(()=>move(0,0,scale(.29,.29,move(-120,-120,dot(120,120,105,lamp)+shutter(9+93*p,75*p,grad))))),
      reset:()=>atEdge(()=>move(0,-37+65*p,ring(0,0,29,6,glass)+dot(0,0,23,deep)+glint(0,0,5+21*p,cream)))
    },
    flight:{
      brightness:()=>disc(121,108-53*p,14+31*p)+cloud(58,104,1.2,snow)+cloud(174,115,1.3,ice)+plane(145,119-67*p,.56,-15),
      temperature:()=>cloud(113,71,1.75,'#493c65')+times(5,i=>bolt(54+31*i,83+34*p,p+.24,'#ef4027'))+plane(104,114,.84,42*p),
      usage:()=>cloud(50,117,.93,snow)+cloud(170,60,1.25,snow)
        +bank(7,(i,q)=>move(123+(i%2?1:-1)*Math.ceil(i/2)*26,44+Math.ceil(i/2)*26,
          scale(q,q,line('M0 0L-21 49',4,'#5ab9e5')+plane(0,0,i?.62:1.1,-48)))),
      quota:()=>bank(6,(i,q)=>move(i<3?46:194,57+i%3*35,scale(.7,.7,rect(-24,-18,48,36,q?'#d3452c':'#9ea3c1',4)+line('M-23 -15L0 3L23 -15',4,cream)))),
      reset:()=>atEdge(i=>line('M0 -48V36',2,deep)+plane(0,31-65*(i?p:1-p),.87,i?70:-70))
    }
  };
  const foot=day?base:({tide:'#032339',reel:'#321828',escapement:'#231421',starpath:'#110f38'}[style]||deep);
  // When reserves run low the last fragments escape from each container.
  const low=kind==='quota'&&p<.25?atEdge(()=>times(3,i=>{
    const z=1-4*p;
    const fragment={
      latchlive:()=>glint(0,0,9,gold), tide:()=>ring(0,0,5,2,sky),
      equalizer:()=>rect(-6,-2,12,4,pink), escapement:()=>wheel(0,0,7,90*z,metal),
      bloom:()=>petal(13,6,'#c41a45',pink), starpath:()=>glint(0,0,8,snow),
      reel:()=>rect(-5,-4,10,8,gold), surge:()=>bolt(0,0,.43,gold),
      iris:()=>path('M-7 4L4 -9L8 6Z',mint), flight:()=>plane(0,0,.29,27)
    };
    return move(14*sin(i*4),-32-(13+14*i)*z,scale(z,z,fragment[style]()));
  })):'';
  return stage[style][kind]()+low+path('M0 134Q40 147 72 143T158 143Q207 149 240 128V240H0Z',foot)
    +({
      latchlive:()=>move(120,219,glint(0,0,11,gold)),
      tide:()=>wave(218,6*p,240,mint,4),
      equalizer:()=>times(13,i=>rect(60+10*i,205,6,5+9*Math.abs(sin(i*2+p)),f,2)),
      escapement:()=>wheel(43,177,19,122*p,metal),
      bloom:()=>move(120,221,flower(31*p,f,g)),
      starpath:()=>times(6,i=>glint(65+i*22,209+10*sin(i),3+i,cream)),
      reel:()=>times(13,i=>rect(56+i*10,214,6,6,g,1)),
      surge:()=>line('M60 211H99L113 201L119 217L125 211H180',3,mint),
      iris:()=>line('M71 217Q120 232 169 217',2,f),
      flight:()=>plane(177,203,.48,-38)
    })[style]();
}
function sideTowers(p){
  return [44,196].map(x=>rect(x-13,62,26,85,deep)+dot(x,65,11+13*p,mint)+times(5,i=>rect(x-18,79+i*12,36,5,pink))).join('');
}

export function sceneLevel({style,kind='volume',value=0,muted=false,uid}){
  const {grad,finish}=paints(uid,'level'), p=muted?0:volume(value);
  if(kind!=='volume')return finish(reading(style,kind,p,grad));
  const brass=grad(['#fff0b0','#f9a036','#87352c','#ffe477'],false,true);
  let h='';
  switch(style){
    case 'latchlive': {
      const jaw=path('M-28 40H119V53L106 74L83 84L106 94L119 118V129H-28Z',grad(['#fff2ac','#ffb057','#c65927'],false,true))
        +path('M-5 40H118L96 50H14Z',cream)+path('M0 113L77 99L102 129H0Z','#923641')
        +line('M11 58H68L78 68',3,'#ffe2a0');
      const gap=85*(1-p)**1.55;
      h=move(-gap,0,rotate(-24*(1-p),jaw,116,85))+move(gap,0,rotate(180-24*(1-p),jaw.replace(/url\(#[^)]+\)/g,grad([ice,'#b7cdf7','#7479ac'])),120,84))
        +move(120,85,rotate(90*(1-p),scale(.22+.78*p,.22+.78*p,glint(0,0,54,cream)+glint(0,0,34,gold))))
        +path('M28 135H212L199 191L157 215H83L41 191Z','#1b1729')
        +line('M57 135H183',2,gold);
      if(p>.78)h+=move(120,85,rays(12,36,20*(p-.78)/.22,3,cream,15));
      if(muted)h+=move(120,84,rotate(-25,rect(-35,-7,70,14,'#ff6b4d',5)));
      break;
    }
    case 'tide': {
      const y=boatY(p), surf=y+31;
      h=move(0,surf,path('M0 0Q32 -17 61 1T120 1T180 1T240 1V175H0Z',grad(['#37eddf','#006cb4','#08215f'])))
        +move(120,y,line('M-28 -31V-63',4,deep)+path('M-27 -62L7 -53L-27 -46Z','#ff5340')
        +rect(-60,-30,120,60,cream,13)+rect(-65,-35,130,7,'#af3237',3)
        +path('M-85 30H85L61 52H-62Z','#132c55')+path('M-79 34H71L64 40H-68Z','#ff8151'));
      h+=times(3,i=>wave(surf+14+i*16,i*2,240,i===0?snow:sky,3+7*p));
      if(p>.62)h+=times(2,i=>move(i*240,surf,scale((i?-1:1)*(p-.62)*2.65,1,path('M0 31V-30Q32 -61 53 -20Q20 -37 37 0L58 24Z','#65f8f2')+line('M0 -30Q32 -61 53 -20',5,snow))));
      if(muted)h+=move(120,y-46,moon(23,0,16,cream,'#924b68')+line('M37 -15H48L37 -3H48',3,snow));
      break;
    }
    case 'equalizer': {
      const spectrum=grad(['#ff357d','#ffcc52','#73ffba','#08b1ff']);
      h=signal(p).map(([x,z],i)=>rect(x,148-z,6+4*p,z,spectrum,3)+rect(x,141-z,6+4*p,4,cream,2)).join('')
        +times(11,i=>fade(.29,rect(0,34+i*11,240,2,deep)))
        +path('M0 152H240V240H0Z','#071327')+rect(25,151,190,3,mint)
        +times(11,i=>rect(51+i*13,204,9,4,i<11*p?mint:'#354260',1));
      if(muted)h+=line('M31 106H88L100 82L120 120L134 106H209',6,pink);
      break;
    }
    case 'escapement':
      h=rotate(-82+164*p,path('M112 142L118 37L122 37L128 142Z','#ff583b')+line('M120 44V123',2,cream),120,130)
        +dot(120,130,15,brass)+dot(120,130,7,deep)+rect(78,139,122,67,brass,12)+rect(82,143,114,59,'#241526',9)
        +wheel(42,158,28,150*p,brass);
      if(muted)h+=move(118,85,rect(-14,-16,9,32,cream,3)+rect(4,-16,9,32,cream,3));
      break;
    case 'bloom':
      h=line('M120 87Q128 155 99 204',9,'#377650')+move(120,91-10*p,blossom(p,grad))
        +path('M24 153Q120 105 215 156Q194 238 101 217Q38 214 24 153Z','#103e3d')
        +line('M40 152Q101 126 192 150',3,'#64bb7e');
      if(p>.7)h+=times(6,i=>move(120,83,rotate(i*42-105,move(0,-74-(p-.7)*67,petal(19,9,'#e51a5c','#ffa6a8')))));
      if(muted)h+=move(120,91,rotate(26,path('M0 20Q-43 -12 0 -59Q41 -20 0 20Z','#b22e62')+path('M0 20Q-37 -9 -16 -30Z','#ff9393')));
      break;
    case 'starpath': {
      const n=p*(stars.length-1);
      const haze=grad(['#fffbd6','#80e5ff','#7444dc'],true);
      h=fade(.41,move(120,96,rotate(-21,oval(0,0,95,34,haze))))+
        moon(155,48,25,cream,'#41246d')+
        times(24,i=>fade(.35+.65*p,glint(12+i*41%213,20+i*39%120,1+p*(i%5),sky)))+
        stars.map(([x,y],i)=>{
        if(i>n)return dot(x,y,1.8,'#9c92e6');
        const [u,v]=stars[i+1]||[x,y],k=Math.min(1,n-i);
        const d='M'+xy(x,y)+'L'+xy(x+(u-x)*k,y+(v-y)*k);
        return fade(.29,line(d,8,sky))+line(d,2.7,snow)+dot(x,y,i%3?4:7,haze)+glint(x,y,i%3?8:14,cream);
      }).join('')+path('M0 168Q38 138 77 142H173Q207 142 240 171V242H0Z','#0d1439')
        +path('M0 175Q99 223 240 194L240 240H0Z','#26285a');
      if(muted)h+=moon(122,82,43,cream,'#201949');break;
    }
    case 'reel':
      h=rect(49,26,142,42,cream,8)+rect(59,190,122,32,deep,6)
        +line('M25 127L52 163H188L215 127',4,cream)
        +cassette(66,118,48-29*p,440*p,'#ffc680')+cassette(174,118,19+29*p,-440*p,'#ffd489')
        +dot(51,160,8,cream)+dot(189,160,8,cream)+rect(82,155,76,14,'#12101c',5);
      if(muted)h+=path('M92 148Q132 214 156 146L178 158Q121 235 69 146Z','#301831');break;
    case 'surge': {
      const spine=[[113,215],[132,189],[104,176],[158,133],[132,125],[189,83],[166,72],[179,46],[142,12]];
      const n=1+p*7;
      const d='M'+spine.slice(0,Math.floor(n)+1).map(v=>xy(...v)).join('L')+(n<8?'L'+xy(...spine[Math.floor(n)].map((v,i)=>v+(spine[Math.ceil(n)][i]-v)*(n%1))):'');
      const fork=['M132 189L170 183L164 175L201 163','M104 176L69 149L59 157L19 129','M158 133L189 118L186 133L224 104',
        'M132 125L84 131L73 122L41 128','M189 83L206 63L215 69L215 53','M166 72L146 41L125 36L109 10','M179 46L152 40L127 16'];
      h=dot(113,206,53,grad(['#ffeffb','#ff5997','#661073'],true))
        +times(7,i=>fade(Math.min(1,Math.max(0,p*8-i-1)),fade(.34,line(fork[i],10,'#ff46d0'))+line(fork[i],3,'#ffc8fd')))
        +fade(.32,line(d,26,'#ff67fe'))+line(d,10,'#aaf5ff')+line(d,4,snow)
        +path('M0 0H139Q160 23 140 49Q155 74 138 88Q150 127 103 118Q67 130 41 118Q13 129 0 115Z',grad(['#170b32','#231146','#331357']))
        +oval(114,215,56,18,'#0e0628')+oval(114,211,40,10,mint);
      if(muted)h+=move(116,168,rotate(-30,rect(-38,-7,76,14,pink,6)));break;
    }
    case 'iris': {
      h=shutter(9+108*p,51*p,grad);
      if(p>.78)h+=move(143,69,rotate(32*p,scale((p-.78)*4,1,glint(0,0,66,cream)+glint(0,0,38,snow))));
      h+=path('M0 128Q41 155 67 143L91 147L127 140L177 146L206 131L240 127V240H0Z',grad(['#122347','#090e20']))
        +times(12,i=>move(i<6?i*10:182+(i-6)*10,153,scale(1,1+i%3*.35,path('M-11 0L0 -31L11 0Z','#122347'))));
      if(muted)h+=moon(120,93,26,cream,deep);break;
    }
    case 'flight':
      h=fade(p*.53,rect(0,0,240,240,grad(['#361079','#ff7581','#ffbf51'])))
        +mountains(130,'#7897b4')+mountains(149,'#325078')
        +path('M0 186L49 144L88 138L133 142L172 146L215 125L240 167V240H0Z','#103151')
        +fade(.8,line('M32 127Q121 130 181 40',3,snow))
        +plane(44+132*p,125-80*p*p,.75+.36*p,-16*p)
        +cloud(200,126+19*p,.88,snow)+cloud(29,144,.79,'#d1eeff');
      if(muted)h+=move(82,108,rotate(-18,line('M-14 0H14M0 -14V14',5,'#b94338')));break;
  }
  // The final two cached levels release stored motion into the foreground.
  if(p>.9){
    const crest=(p-.9)*10;
    const finale={
      latchlive:()=>move(120,84,times(7,i=>rotate((i-3)*31+5*crest,rect(-2,-57-29*crest,4,29*crest,snow,2)))),
      tide:()=>times(14,i=>dot(i%2?20+i*2:33+i*2,96-crest*(23+18*sin(i*5)),2+i%4,cream)
        +dot(193+i*2,103-crest*(24+21*cos(i*4)),2+i%3,snow)),
      equalizer:()=>times(20,i=>rect(3+12*i,24+12*sin(i)*crest,8,5,cream,2)),
      escapement:()=>wheel(89,91,28,82*crest,brass)+wheel(134,80,23,-104*crest,brass)
        +glint(190,107,26*crest,snow),
      bloom:()=>times(11,i=>glint(25+19*i,58+44*sin(i*5),4+5*crest,cream)),
      starpath:()=>times(4,i=>glint(...stars[2+i*4],13+12*crest,cream)),
      reel:()=>move(174,118,rotate(100*crest,rays(6,19,24,4,cream)))+
        times(7,i=>rect(65+15*i,174,9,4,i%2?gold:snow,2)),
      surge:()=>line('M169 72L191 48L202 55L193 25M159 133L188 146L205 127L227 125',4,mint),
      iris:()=>times(5,i=>glint(94+19*i,131+6*sin(i),3+5*crest,cream)),
      flight:()=>times(3,i=>line('M'+xy(26,110+i*7)+'Q97 '+xy(109+i*4,135)+' 72',3,[pink,cream,sky][i]))
        +plane(101,88-31*crest,.52,-23)+plane(143,114-27*crest,.59,-25)
    };
    h+=fade(crest,finale[style]());
  }
  return finish(h);
}

// The seven performances use the same eight sample times, with different
// trajectories. The last sample is transparent, even on held rotations.
export function sceneMove({style,move:action,frame=0,uid}){
  const k=[0,.13,.51,.93,1,.68,.27,0][frame]??0;
  const t=[0,.05,.21,.5,.77,1,.94,1][frame]??1;
  const pulse=[0,.45,1,.38,.81,1,.31,0][frame]??0;
  const {grad,finish}=paints(uid,'fx');
  const brass=grad([cream,gold,'#9b3428',cream],false,true);
  const silver=grad([snow,sky,'#6b5fa6'],false,true);
  const index=['right','left','press','long','double','hold_right','hold_left'].indexOf(action);
  const side=(fn)=>[-1,1].map(i=>move(120,0,scale(i,1,fn(i)))).join('');
  const foam=(x,y,n)=>times(n,i=>dot(x+sin(i*9)*17,y-(i*6+11)*k,2+i%4,ice));
  const arc=(d,f)=>fade(.38,line(d,17,'#ff42c9'))+line(d,7,f)+line(d,2,snow);
  let h='';
  switch(style){
    case 'latchlive': {
      const jaws=(gap,angle)=>side(i=>move(gap,84,rotate(angle,
        path('M0 -10L21 -39H110V39H21L0 10L19 0Z',i===1?silver:brass)
        +line('M9 -11L26 -31H100M21 0H78',3,cream)+dot(37,0,6,deep))));
      const star=(r,a)=>move(120,84,rotate(a,glint(0,0,r,cream)+glint(0,0,r*.6,gold)));
      h=[
        ()=>jaws(58*(1-t),0)+star(51*k,90*t)+move(120,84,rays(12,26+33*t,24*k,3,cream)),
        ()=>jaws(60*t,-19*k)+star(38-28*t,-110*t),
        ()=>jaws(7,-9*k)+star(68*k,45*k)+star(43*k,0),
        ()=>jaws(2,0)+move(120,84,lock(1-k,4.3)),
        ()=>jaws(33*(1-pulse),0)+side(()=>glint(45*pulse,81,33*pulse,cream)),
        ()=>jaws(21,29*t)+move(120,84,rotate(155*t,rays(8,13,45,8,gold)+glint(0,0,46,snow))),
        ()=>jaws(38,45*k)+side(()=>move(55*t,90-40*k,rotate(-108*t,glint(0,0,38,cream))))
      ][index]();break;
    }
    case 'tide': {
      const crest=(x,y,z)=>move(x,y,scale(z,1,path('M0 60V0Q20 -67 49 -26Q26 -34 33 -6L58 42Z','#10bdbb')+line('M0 0Q20 -67 49 -26',6,cream)));
      h=[
        ()=>crest(240,136-48*k,-1)+foam(216,115,10),
        ()=>crest(0,99+56*t,.92)+times(5,i=>ring(26,116+14*i-64*t,5+k*i,2,sky)),
        ()=>side(()=>move(91,104,rotate(-18,scale(1,k,
          path('M-16 34Q-23 -15 3 -47Q-4 -11 16 -25Q17 9 -16 34',mint)+foam(0,-23,7)))))
          +times(3,i=>oval(120,212+i*7,23+58*t-i*4,2,ice)),
        ()=>side(()=>crest(120,143-87*k,-1.12))+cloud(120,39,1.2,'#51608c'),
        ()=>side(()=>move(86,124-48*pulse,rotate(-32,path('M-19 0Q2 -32 21 0Q6 -3 -11 10L-23 18Z','#182850')+dot(11,-5,2,snow))))+foam(35,126,7),
        ()=>times(3,i=>move(195-64*t+i*28,39-16*k+i*5,line('M-17 0Q-7 -12 0 1Q5 -9 15 -4',4,cream))),
        ()=>times(5,i=>wave(190+11*i,t*6+i,240,i%2?sky:mint,8))+crest(0,170-39*k,.82)
      ][index]();break;
    }
    case 'equalizer': {
      const bars=(height,f)=>times(20,i=>{
        const v=height(i);return rect(2+i*12,141-v,9,v,f,3)+rect(2+i*12,134-v,9,4,cream,2);
      });
      h=[
        ()=>bars(i=>14+97*Math.exp(-((i-17*t)**2)/9),mint),
        ()=>line('M10 121L55 95L78 120L115 '+num(121-87*k)+'L146 126L183 88L232 109',6,pink),
        ()=>move(120,91,dot(0,0,46,deep)+ring(0,0,41,6,mint)+dot(0,0,24*k,silver)+ring(0,0,58*t,3,snow)),
        ()=>rect(0,0,240,144,deep)+bars(i=>5+89*(1-k)*Math.abs(cos(i)),gold),
        ()=>bars(i=>11+87*pulse*Math.abs(sin(i*.34)),pink),
        ()=>times(4,i=>line('M0 '+num(46+20*i)+'q35 '+num(54*sin(t*6+i))+' 60 0t60 0t60 0t60 0',6,i%2?mint:gold)),
        ()=>bars(i=>5+Math.abs(i-10)*9*k,silver)
      ][index]();break;
    }
    case 'escapement':
      h=[
        ()=>wheel(167,91,17+19*k,73*t,brass),
        ()=>move(69,89,rotate(50*t,line('M0 -32V21',5,gold)+dot(0,21,13,brass))),
        ()=>move(120,129,rotate(100*t,rays(8,14,21,4,cream)+dot(0,0,17,brass))),
        ()=>move(120,47*k,rect(-18,-44,36,50,brass,4)+rect(-5,4,10,65,cream)+wheel(0,69,23,89*k,brass)),
        ()=>side(()=>wheel(53,87-22*pulse,29,64*pulse,brass)),
        ()=>rotate(172*t-82,path('M112 132L120 24L128 132Z',cream),120,130)+wheel(120,130,22,144*t,brass),
        ()=>move(120,92,rotate(-138*t,times(5,i=>rotate(72*i,line('M0 0Q-43 -12 -17 -42Q16 -70 41 -23',3,i%2?cream:gold)))))
      ][index]();break;
    case 'bloom':
      h=[
        ()=>move(120,87,rotate(42*t,petal(70*k,26,cream,pink))),
        ()=>move(75-40*t,47+112*t,rotate(-130*t,petal(38,15,'#cc1963',cream))),
        ()=>move(120,88,times(19,i=>rotate(19*i,dot(0,18+t*(45+i%4*8),2+i%3,cream)))),
        ()=>oval(120,84,85,68,'#ffbc88')+move(120,90,blossom(1-k,grad)),
        ()=>move(182*t-120,13-33*k,side(()=>move(0,83,rotate(33*pulse,petal(36,21,'#6b2875',pink)+rotate(52,petal(29,19,gold,cream)))))),
        ()=>move(120,86,rotate(113*t,blossom(.85,grad))),
        ()=>side(()=>move(17,144,rotate(38*k,petal(98,32,'#147860','#84de87'))))
      ][index]();break;
    case 'starpath':
      h=[
        ()=>move(30+165*t,101-52*t,line('M-62 20L0 0',5,sky)+glint(0,0,18,cream)),
        ()=>move(65,69,rotate(87*t,rays(5,8,20,3,ice))+moon(0,0,23,ice,deep)),
        ()=>move(131,84,scale(1+k,1+k,glint(0,0,25,snow)+glint(0,0,14,gold))),
        ()=>dot(123,76,48,cream)+dot(177-56*k,75,45,deep)+glint(82,52,15*k,ice),
        ()=>side(()=>move(38*pulse,82+24*cos(t*9),glint(0,0,34,sky)+glint(0,0,21,snow))),
        ()=>times(8,i=>move(120,82,rotate(45*i+124*t,move(0,-32-5*i,glint(0,0,9+i,cream)+line('M0 0Q-17 2 -25 13',2,sky))))),
        ()=>times(6,i=>move(220-169*t+i*24,20+i*17,glint(0,0,11,ice)+line('M0 0L38 -23',3,pink)))
      ][index]();break;
    case 'reel': {
      const hub=(x,r,a)=>cassette(x,118,r,a,gold)+move(x,118,rotate(a,rays(5,15,r-15,5,cream)));
      h=[
        ()=>hub(174,21+27*t,157*t),
        ()=>hub(66,21+27*t,-252*t)+line('M43 143Q71 '+num(168+36*k)+' 114 159',4,gold),
        ()=>rect(99,96,42,44,deep,6)+path('M111 105L133 118L111 131Z',cream),
        ()=>move(0,-30*k,rect(83,155,74,34,brass,4)+rect(93,161,54,12,deep,2)),
        ()=>side(()=>move(54,118,rotate(142*pulse,ring(0,0,30,6,cream)+rays(3,5,25,8,gold)))),
        ()=>hub(66,26,269*t)+hub(174,44,269*t)+times(6,i=>rect(38+27*i+24*t,157,14,6,cream)),
        ()=>hub(66,40,-175*t)+hub(174,24,95*t)+path('M52 146Q123 '+num(155+93*k)+' 190 145L186 160Q120 '+num(177+95*k)+' 49 157Z','#e58b55')
      ][index]();break;
    }
    case 'surge':
      h=[
        ()=>arc('M114 211L136 179L111 170L165 128L153 112L'+xy(157+48*t,110-65*t),mint)+arc('M165 128L193 130L225 98',pink),
        ()=>arc('M158 133L94 128L75 139L35 119',gold)+bolt(28,116,1.1,gold),
        ()=>move(167,105,rotate(30*t,rays(12,9,29*k,4,snow))+dot(0,0,11,cream)),
        ()=>move(181,86,scale(k,k,dot(0,0,34,grad([snow,mint,'#7956ee'],true))
          +rotate(153*t,rays(9,36,14,3,pink))))+arc('M151 141L181 119L166 111L181 86',mint),
        ()=>side(()=>arc('M0 135L'+xy(54*pulse,117)+'L80 139L97 89',gold)),
        ()=>times(4,i=>arc('M114 210L'+xy(113+sin(i+t*6)*41,170)+'L'+xy(162+15*i,148-27*i)+'L'+xy(157+19*i,78-57*t),sky)),
        ()=>times(9,i=>rect(14+25*i,209-69*k*Math.abs(sin(i)),16,98,deep)+rect(14+25*i,208-69*k*Math.abs(sin(i)),16,5,pink))
      ][index]();break;
    case 'iris':
      h=[
        ()=>shutter(16+63*t,75*t,grad)+cloud(35+114*t,85,.8,cream),
        ()=>shutter(99-94*t,-55*t,grad),
        ()=>dot(120,85,63,grad([snow,cream,'#ff9767'],true))+shutter(88-60*k,25*k,grad),
        ()=>cover('#100e31')+moon(120,80,33,cream,'#100e31')+mountains(110,'#433676')+shutter(76*k,0,grad),
        ()=>shutter(17+69*pulse,34*pulse,grad)+times(3,i=>move(78+34*i,90-32*pulse+i*7,line('M-11 0Q-3 -8 0 4Q6 -6 12 0',4,deep))),
        ()=>mountains(99-37*t,'#843073')+mountains(121-40*t,deep)+shutter(85,145*t,grad),
        ()=>dot(143,33+81*t,33,gold)+cloud(227-100*t,75,1.25,cream)+shutter(64,-97*t,grad)
      ][index]();break;
    case 'flight':
      h=[
        ()=>plane(80+120*t,126-115*t,.85,-35*t),
        ()=>cloud(218-166*t,80+17*t,1.3,snow),
        ()=>move(108,91,rotate(42*t,plane(-22,-21,.52,-20)+plane(33,9,.56,13))),
        ()=>move(120,77,rotate(44*k,scale(1-k*.65,1,plane(0,0,1.85,0)))),
        ()=>plane(106+52*cos(t*tau),82+40*sin(t*tau),.93,360*t+90),
        ()=>times(3,i=>plane(26+122*t-i*22,91-72*t+i*31,.64,-19)),
        ()=>mountains(163-53*k,'#386282')+plane(194-123*t,48+63*t,1,-171)
      ][index]();break;
  }
  // Static safe areas also cover the full travel of the floating cabin.
  const id=idOf(uid)+'-action';
  const bounds={
    tide:'M0 0H240V240H0ZM64 44V145H43V210H197V145H176V44Z',
    reel:'M0 69H240V189H197V145H43V189H0Z',
    surge:'M0 0H240V240H0ZM43 145V212H198V145ZM37 45V114H140V45Z',
    escapement:'M0 0H240V144H0Z'
  };
  const clip='<clipPath id="'+id+'"><path clip-rule="evenodd" d="'+(bounds[style]||'M0 0H240V143H0Z')+'"/></clipPath>';
  const part=finish(group('clip-path="url(#'+id+')"',fade(k,h)));
  return {defs:part.defs+clip,back:part.back};
}
