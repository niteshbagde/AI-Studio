// Start page: remember tab, space scene behind the page (planets, black hole, comets, ship, meteoroids),
// glass 3D app catalogue, thin cursor-reactive waves. Loaded last.
(function(){
const $=s=>document.querySelector(s),R=Math.random;
document.body.classList.add('uni');
function uniFit(){const m=$('main');if(!m)return;const top=m.getBoundingClientRect().top+scrollY;document.documentElement.style.setProperty('--uni-h',Math.max(400,innerHeight-top-10)+'px')}
addEventListener('resize',uniFit);setTimeout(uniFit,50);setTimeout(uniFit,600);
const KEY='studioTab',_show=window.show;
function spaceFlag(){document.body.classList.toggle('space-on',!!($('#studio')&&$('#studio').classList.contains('on')))}
window.show=function(t){_show(t);try{localStorage.setItem(KEY,t);history.replaceState(null,'','#'+t)}catch(e){}
 const s=$('#studio');if(s&&t!='studio')s.classList.remove('formon');spaceFlag();uniFit()};
function restore(){let t=(location.hash||'').slice(1);if(!t){try{t=localStorage.getItem(KEY)||''}catch(e){}}
 if(t&&document.getElementById(t)&&document.querySelector('#tabs [data-t="'+t+'"]'))window.show(t);else spaceFlag()}
const css=document.createElement('style');css.textContent=`
#space{position:fixed;inset:0;width:100%;height:100%;z-index:0;pointer-events:none;display:none;background:radial-gradient(ellipse at 50% 120%,#0a1030 0%,#02030a 60%)}
body.space-on #space{display:block}
body.space-on header,body.space-on main{position:relative;z-index:2}
body.space-on{background:#02030a}
#studio:not(.formon)>*:not(#hero){display:none!important}
#studio.formon #hero{display:none}
#studio .hback{display:none}
#studio.formon .hback{display:inline-flex;margin-bottom:14px;padding:8px 14px;border-radius:10px;border:1px solid var(--card-border);background:rgba(255,255,255,.06);backdrop-filter:blur(10px);color:var(--tx);cursor:pointer;font:inherit}
#hero{position:relative;min-height:calc(100vh - 150px);padding-bottom:30px}
#hero canvas{display:none!important;position:absolute;inset:0;width:100%;height:100%;pointer-events:none;-webkit-mask-image:linear-gradient(90deg,transparent,#000 10%,#000 90%,transparent),linear-gradient(#000 80%,transparent);-webkit-mask-composite:source-in;mask-image:linear-gradient(90deg,transparent,#000 10%,#000 90%,transparent),linear-gradient(#000 80%,transparent);mask-composite:intersect}
#hero .hc{position:relative;z-index:2;padding:22px 8px 6px;text-align:center}
#hero .hk{font-size:11.5px;letter-spacing:.3em;color:#ff9a4d;font-weight:700}
#hero h1{font-size:36px;line-height:1.15;margin:8px 0 6px;font-weight:800;letter-spacing:-.01em}
#hero h1 span{background:linear-gradient(90deg,#ff7a1a,#f0395f,#ffb27a,#ff7a1a);background-size:250% 100%;-webkit-background-clip:text;background-clip:text;color:transparent;animation:hgrad 8s linear infinite}
@keyframes hgrad{to{background-position:250% 0}}
#hero p{margin:0 auto;color:var(--tx-dim);font-size:14.5px;max-width:560px}
#hero .htiles{position:relative;z-index:2;display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:22px;max-width:1120px;margin:26px auto 0;padding:10px 12px;perspective:1100px}
@media(max-width:900px){#hero .htiles{grid-template-columns:repeat(3,minmax(0,1fr))}}
@media(max-width:640px){#hero .htiles{grid-template-columns:repeat(2,minmax(0,1fr))}}
#hero .ht{--c:99,102,241;--rx:0deg;--ry:0deg;--mx:50%;--my:50%;--tz:0px;position:relative;height:178px;text-align:center;font:inherit;color:var(--tx);cursor:pointer;padding:0;border:0;background:none;border-radius:22px;
 transform-style:preserve-3d;transform:rotateX(var(--rx)) rotateY(var(--ry)) translateZ(var(--tz));transition:transform .16s ease-out;animation:flt 7s ease-in-out infinite}
#hero .ht:nth-child(2n){animation-delay:-2.3s}#hero .ht:nth-child(3n){animation-delay:-4.6s}#hero .ht:hover{--tz:34px;animation-play-state:paused}
@keyframes flt{0%,100%{translate:0 -6px}50%{translate:0 8px}}
#hero .gl{position:absolute;inset:0;border-radius:22px;pointer-events:none;
 background:radial-gradient(240px circle at var(--mx) var(--my),rgba(255,255,255,.17),transparent 60%),linear-gradient(145deg,rgba(var(--c),.20),rgba(255,255,255,.04) 60%);
 backdrop-filter:blur(16px) saturate(1.5);-webkit-backdrop-filter:blur(16px) saturate(1.5);border:1px solid rgba(255,255,255,.16);
 box-shadow:0 22px 50px rgba(0,0,0,.5),inset 0 1px 0 rgba(255,255,255,.28),inset 0 0 30px rgba(var(--c),.10);transition:box-shadow .2s,border-color .2s}
#hero .ht:hover .gl{border-color:rgba(var(--c),.75);box-shadow:0 34px 70px rgba(0,0,0,.55),0 0 46px rgba(var(--c),.45),inset 0 1px 0 rgba(255,255,255,.35)}
#hero .ht>*:not(.gl){position:relative}
#hero .hi{display:flex;align-items:center;justify-content:center;height:84px;margin-top:26px;color:rgb(var(--c));transform:translateZ(58px);filter:drop-shadow(0 8px 14px rgba(var(--c),.45))}
#hero .ht b{display:block;font-size:16px;margin-top:6px;transform:translateZ(34px)}
#hero .ht span.s{display:block;font-size:12px;color:var(--tx-dim);margin:4px 14px 0;line-height:1.35;transform:translateZ(18px)}
.ai{width:64px;height:64px;fill:none;stroke:currentColor;stroke-width:3;stroke-linecap:round;stroke-linejoin:round;overflow:visible}
.ai-img .sun{fill:currentColor;stroke:none;transform-box:fill-box;transform-origin:center;animation:sunb 3s ease-in-out infinite}
.ai-img .mt{stroke-dasharray:90;animation:draw 3.6s ease-in-out infinite}
.ai-img .sp{fill:currentColor;stroke:none;transform-box:fill-box;transform-origin:center;animation:twk 2.2s ease-in-out infinite}
@keyframes sunb{0%,100%{transform:translateY(0)}50%{transform:translateY(-4px)}}
@keyframes draw{0%{stroke-dashoffset:90}55%,100%{stroke-dashoffset:0}}
@keyframes twk{0%,100%{transform:scale(.4) rotate(0);opacity:.4}50%{transform:scale(1.15) rotate(35deg);opacity:1}}
.ai-vid .pl{fill:currentColor;stroke:none;transform-box:fill-box;transform-origin:center;animation:pls 1.8s ease-in-out infinite}
.ai-vid .pg{stroke-dasharray:44;animation:prog 3.2s linear infinite}
.ai-vid .rc{fill:#ef4444;stroke:none;animation:blink 1.2s steps(2) infinite}
@keyframes pls{0%,100%{transform:scale(1)}50%{transform:scale(1.22)}}
@keyframes prog{0%{stroke-dashoffset:44}100%{stroke-dashoffset:0}}
@keyframes blink{50%{opacity:.15}}
.cube{width:40px;height:40px;position:relative;transform-style:preserve-3d;animation:cspin 8s linear infinite}
.cube i{position:absolute;inset:0;border:2px solid currentColor;background:rgba(var(--c),.14);border-radius:3px}
.cube i:nth-child(1){transform:translateZ(20px)}.cube i:nth-child(2){transform:rotateY(180deg) translateZ(20px)}
.cube i:nth-child(3){transform:rotateY(90deg) translateZ(20px)}.cube i:nth-child(4){transform:rotateY(-90deg) translateZ(20px)}
.cube i:nth-child(5){transform:rotateX(90deg) translateZ(20px)}.cube i:nth-child(6){transform:rotateX(-90deg) translateZ(20px)}
@keyframes cspin{from{transform:rotateX(-24deg) rotateY(0)}to{transform:rotateX(-24deg) rotateY(360deg)}}
.eq{display:flex;align-items:flex-end;gap:5px;height:52px}
.eq i{width:7px;height:100%;border-radius:4px;background:linear-gradient(to top,rgb(var(--c)),#fbbf24);transform-origin:bottom;animation:eqa 1s ease-in-out infinite}
.eq i:nth-child(1){animation-delay:-.1s}.eq i:nth-child(2){animation-delay:-.45s;animation-duration:.8s}.eq i:nth-child(3){animation-delay:-.25s;animation-duration:1.2s}
.eq i:nth-child(4){animation-delay:-.6s;animation-duration:.9s}.eq i:nth-child(5){animation-delay:-.35s;animation-duration:1.1s}
@keyframes eqa{0%,100%{transform:scaleY(.25)}50%{transform:scaleY(1)}}
.ai-chat .d{fill:currentColor;stroke:none;animation:dot 1.3s ease-in-out infinite}.ai-chat .d:nth-of-type(2){animation-delay:.18s}.ai-chat .d:nth-of-type(3){animation-delay:.36s}
@keyframes dot{0%,60%,100%{transform:translateY(0);opacity:.5}30%{transform:translateY(-6px);opacity:1}}
.ai-gal .f1{animation:g1 3s ease-in-out infinite}.ai-gal .f2{animation:g2 3s ease-in-out infinite}
@keyframes g1{50%{transform:translate(-4px,-4px)}}@keyframes g2{50%{transform:translate(4px,4px)}}
.ai-cf .fl{stroke-dasharray:4 5;animation:fl 1s linear infinite}@keyframes fl{to{stroke-dashoffset:-9}}
.ai-chip .core{fill:currentColor;stroke:none;animation:cp 1.6s ease-in-out infinite}@keyframes cp{50%{opacity:.25}}
@media(prefers-reduced-motion:reduce){#hero *,.cube,.eq i{animation:none!important}}
`;document.head.appendChild(css);
const ICONS={
 image:'<svg class="ai ai-img" viewBox="0 0 64 64"><rect x="8" y="12" width="48" height="40" rx="6"/><circle class="sun" cx="23" cy="26" r="5"/><path class="mt" d="M10 47l14-14 10 10 8-8 14 14"/><path class="sp" d="M49 12l1.7 4.6L55 18l-4.3 1.4L49 24l-1.7-4.6L43 18l4.3-1.4z"/></svg>',
 video:'<svg class="ai ai-vid" viewBox="0 0 64 64"><rect x="6" y="10" width="52" height="34" rx="6"/><path class="pl" d="M28 19l12 8-12 8z"/><path class="pg" d="M10 53h44"/><circle class="rc" cx="50" cy="17" r="2.6"/></svg>',
 '3d':'<div class="cube"><i></i><i></i><i></i><i></i><i></i><i></i></div>',
 music:'<div class="eq"><i></i><i></i><i></i><i></i><i></i></div>',
 chat:'<svg class="ai ai-chat" viewBox="0 0 64 64"><path d="M10 12h44a4 4 0 0 1 4 4v24a4 4 0 0 1-4 4H30l-12 10V44h-8a4 4 0 0 1-4-4V16a4 4 0 0 1 4-4z"/><circle class="d" cx="22" cy="28" r="3"/><circle class="d" cx="32" cy="28" r="3"/><circle class="d" cx="42" cy="28" r="3"/></svg>',
 code:'<svg class="ai ai-code" viewBox="0 0 64 64"><rect x="6" y="10" width="52" height="44" rx="6"/><path d="M24 24l-9 8 9 8M40 24l9 8-9 8M35 20l-6 24"/></svg>',
 gallery:'<svg class="ai ai-gal" viewBox="0 0 64 64"><rect class="f1" x="10" y="10" width="34" height="28" rx="5"/><rect class="f2" x="20" y="24" width="34" height="28" rx="5"/><path d="M26 46l8-8 6 6 4-4 6 6"/></svg>',
 comfy:'<svg class="ai ai-cf" viewBox="0 0 64 64"><rect x="4" y="8" width="18" height="14" rx="3"/><rect x="42" y="6" width="18" height="14" rx="3"/><rect x="22" y="42" width="20" height="14" rx="3"/><path class="fl" d="M22 15C32 15 32 13 42 13"/><path class="fl" d="M13 22C13 36 18 49 22 49"/><path class="fl" d="M51 20C51 36 46 49 42 49"/></svg>',
 models:'<svg class="ai ai-chip" viewBox="0 0 64 64"><rect x="16" y="16" width="32" height="32" rx="5"/><rect class="core" x="26" y="26" width="12" height="12" rx="2"/><path d="M24 8v8M32 8v8M40 8v8M24 48v8M32 48v8M40 48v8M8 24h8M8 32h8M8 40h8M48 24h8M48 32h8M48 40h8"/></svg>'};
const TILES=[['image','99,102,241','Pictures','Photos and art from a sentence'],['video','34,211,238','Videos','Short clips from words or a photo'],
 ['3d','52,211,153','3D objects','Turn one picture into a 3D model'],['music','255,122,26','Music and songs','Songs, vocals and background music'],
 ['chat','192,132,252','AI chat','Chat and read pictures'],['code','45,212,191','Code','Read and edit your projects with AI'],['gallery','244,114,182','Gallery','Everything you have made'],
 ['comfy','250,204,21','ComfyUI Editor','Build your own workflows'],['models','96,165,250','Models','Download and manage models']];
const GO={music:'music',chat:'chat',code:'code',gallery:'gallery',comfy:'image',models:'models'};
const br=$('.brand');
if(br){br.style.cursor='pointer';br.title='Back to start page';br.setAttribute('role','link');br.tabIndex=0;
 const go=()=>{const s=$('#studio');if(s)s.classList.remove('formon');window.show('studio');scrollTo({top:0,behavior:'smooth'})};
 br.addEventListener('click',go);br.addEventListener('keydown',e=>{if(e.key=='Enter')go()})}
const st=$('#studio');
if(st){
 st.insertAdjacentHTML('afterbegin',`<button class="hback" id="hback">&larr; Back</button><div id="hero"><canvas id="hero-c"></canvas>
 <div class="hc"><div class="hk">LOCAL AI STUDIO</div><h1>Make anything. <span>On this computer.</span></h1>
 <p>Pictures, videos, 3D models and music from a sentence. Everything runs on your own computer, nothing is sent online.</p></div>
 <div class="htiles">${TILES.filter(t=>!GO[t[0]]||document.getElementById(GO[t[0]])).map(t=>`<button class="ht" data-go="${t[0]}" style="--c:${t[1]}"><i class="gl"></i><div class="hi">${ICONS[t[0]]}</div><b>${t[2]}</b><span class="s">${t[3]}</span></button>`).join('')}</div></div>`);
 $('#hback').onclick=()=>st.classList.remove('formon');
 let presets=null;
 async function kindPreset(k){if(!presets){try{presets=await (await fetch('/api/studio/presets')).json()}catch(e){presets=[]}}return presets.find(p=>p.kind==k&&p.available)}
 const tiles=$('#hero .htiles');
 tiles.onclick=async e=>{const b=e.target.closest('.ht');if(!b)return;const g=b.dataset.go;
  if(GO[g]){window.show(GO[g]);return}
  const p=await kindPreset(g);if(p&&window.studioReuse)window.studioReuse(p.id,'');
  st.classList.add('formon');const ta=document.getElementById('stprompt');if(ta)ta.focus({preventScroll:true})};
 tiles.addEventListener('mousemove',e=>{const b=e.target.closest('.ht');if(!b)return;const r=b.getBoundingClientRect(),x=(e.clientX-r.left)/r.width,y=(e.clientY-r.top)/r.height;
  b.style.setProperty('--ry',((x-.5)*30).toFixed(1)+'deg');b.style.setProperty('--rx',((.5-y)*30).toFixed(1)+'deg');b.style.setProperty('--mx',(x*100)+'%');b.style.setProperty('--my',(y*100)+'%')});
 tiles.addEventListener('mouseout',e=>{const b=e.target.closest('.ht');if(b&&!b.contains(e.relatedTarget)){b.style.setProperty('--rx','0deg');b.style.setProperty('--ry','0deg')}});
 // ---- thin cursor-reactive waves in the banner ----
 const c=$('#hero-c'),x=c.getContext('2d'),hero=$('#hero');
 let W=0,H=0,mx=0,my=0,tx=0,ty=0,act=0,want=0,nextRoll=0;
 const L=[{c:'99,102,241',a:.30,f:.011,y:.62,m:20,ph:R()*9,v:.06,tv:.06,d:1},{c:'34,211,238',a:.24,f:.017,y:.70,m:16,ph:R()*9,v:.08,tv:.08,d:-1},
  {c:'168,85,247',a:.22,f:.008,y:.78,m:26,ph:R()*9,v:.05,tv:.05,d:1},{c:'240,57,95',a:.14,f:.021,y:.86,m:12,ph:R()*9,v:.09,tv:.09,d:-1}];
 function size(){const r=c.getBoundingClientRect(),d=Math.min(devicePixelRatio||1,1.5);W=r.width;H=r.height;c.width=W*d;c.height=H*d;x.setTransform(d,0,0,d,0,0)}
 window.addEventListener('mousemove',e=>{if(!hero.offsetParent)return;const r=hero.getBoundingClientRect();tx=e.clientX-r.left;ty=e.clientY-r.top;
  const inside=ty>-40&&ty<r.height+40&&tx>0&&tx<r.width;if(inside){if(!want){mx=tx;my=ty}want=1}else want=0},{passive:true});
 addEventListener('resize',()=>{W=0});if(window.ResizeObserver)new ResizeObserver(()=>{W=0}).observe(hero);
 let lw=0;
 function wf(now){return;requestAnimationFrame(wf);if(!hero.offsetParent||document.hidden||now-lw<33)return;lw=now;
  if(!W)size();act+=(want-act)*.1;mx+=(tx-mx)*.14;my+=(ty-my)*.14;
  if(now>nextRoll){nextRoll=now+3000+R()*5000;L.forEach(l=>l.tv=.03+R()*.14)}
  x.clearRect(0,0,W,H);
  L.forEach(l=>{l.v+=(l.tv-l.v)*.02;l.ph+=l.v*.07*l.d;x.beginPath();x.moveTo(0,H);
   for(let px=0;px<=W+8;px+=8){const d=px-mx;
    let y=H*l.y+Math.sin(px*l.f+l.ph)*l.m+Math.sin(px*l.f*2.3-l.ph*.7)*l.m*.4;
    y-=act*(Math.exp(-(d*d)/(2*110*110))*30+Math.sin(Math.abs(d)*.045-l.ph*4)*Math.exp(-Math.abs(d)/170)*8);x.lineTo(px,y)}
   x.lineTo(W+8,H);x.closePath();const g=x.createLinearGradient(0,H*.5,0,H);g.addColorStop(0,`rgba(${l.c},${l.a})`);g.addColorStop(1,`rgba(${l.c},0)`);x.fillStyle=g;x.fill();
   x.lineWidth=.7;x.strokeStyle=`rgba(${l.c},.9)`;x.stroke()})}
 requestAnimationFrame(wf)}
// ---- space scene behind the page ----
const sc=document.createElement('canvas');sc.id='space';document.body.prepend(sc);
const sx=sc.getContext('2d');let SW=0,SH=0,mX=-999,mY=-999,pxo=0,pyo=0;
function ssize(){const d=Math.min(devicePixelRatio||1,1.25);SW=innerWidth;SH=innerHeight;sc.width=SW*d;sc.height=SH*d;sx.setTransform(d,0,0,d,0,0)}
ssize();addEventListener('resize',ssize);
let pmX=-999,pmY=-999,cvx=0,cvy=0;
addEventListener('mousemove',e=>{cvx=pmX>-900?e.clientX-pmX:0;cvy=pmX>-900?e.clientY-pmY:0;pmX=mX=e.clientX;pmY=mY=e.clientY},{passive:true});
const stars=Array.from({length:150},()=>({x:R(),y:R(),r:.4+R()*1.2,p:R()*6.28,s:.5+R()*2,z:.2+R()*.8}));
let ripples=[],planets=[],holes=[],comets=[],rocks=[],ships=[],sparks=[],tPl=3,tBH=18,tCo=2,tRk=4,tSh=12;
const pick=a=>a[(R()*a.length)|0];
function newPlanet(onScreen){const r=26+R()*80,dir=R()<.5?1:-1;planets.push({x:onScreen?SW*(.15+R()*.7):(dir>0?-r*2:SW+r*2),y:SH*(.12+R()*.76),r,v:dir*(7+R()*10),h:pick([210,260,20,340,150,190,40]),l:38+R()*14,ring:R()<.4,tilt:-.5+R()*1,hov:false,pvx:0,pvy:0,cd:0})}
function newRock(){const r=6+R()*12,dir=R()<.5?1:-1,pts=Array.from({length:9},(_,i)=>[Math.cos(i*.698)*r*(.7+R()*.4),Math.sin(i*.698)*r*(.7+R()*.4)]);
 rocks.push({x:dir>0?-30:SW+30,y:SH*R(),vx:dir*(25+R()*40),vy:-10+R()*20,rot:0,vr:-1+R()*2,pts,r,pvx:0,pvy:0,cd:0})}
function newComet(x0,y0,ang){const a=ang==null?(R()<.5?.6:Math.PI-.6)+R()*.3:ang,v=420+R()*300;comets.push({x:x0==null?R()*SW:x0,y:y0==null?-20:y0,vx:Math.cos(a)*v,vy:Math.sin(a)*v,l:0})}
function newShip(){const dir=R()<.5?1:-1;ships.push({x:dir>0?-40:SW+40,y:SH*(.15+R()*.7),dir,t:0,v:60+R()*30})}
function boom(x0,y0,n,hue){for(let i=0;i<n;i++){const a=R()*6.28,v=40+R()*120;sparks.push({x:x0,y:y0,vx:Math.cos(a)*v,vy:Math.sin(a)*v,l:1,h:hue==null?30+R()*30:hue})}}
newPlanet(true);
addEventListener('click',e=>{if(!document.body.classList.contains('space-on'))return;
 if(e.target.closest('button,a,input,textarea,select,.ht,#hero .hc,label,.card'))return;
 const px=e.clientX,py=e.clientY;
 for(const p of planets)if(Math.hypot(px-p.x,py-p.y)<p.r){boom(p.x,p.y,26,p.h);p.v*=1.6;return}
 for(let i=rocks.length-1;i>=0;i--){const k=rocks[i];if(Math.hypot(px-k.x,py-k.y)<k.r+14){boom(k.x,k.y,18);rocks.splice(i,1);return}}
 newComet(px,py,R()*6.28)});
let cspd=0;
// cursor hits an object: it is knocked away, a shock ring and sparks fly from the contact point
function hit(o,r,hue,pw){if((o.cd||0)>0||cspd<2.5)return false;const dx=o.x-mX,dy=o.y-mY,d=Math.hypot(dx,dy)||1;if(d>r)return false;
 o.cd=.35;const k=Math.min(520,cspd*22)*(pw||1);o.pvx=(o.pvx||0)+(dx/d)*k*.6+cvx*14*(pw||1);o.pvy=(o.pvy||0)+(dy/d)*k*.6+cvy*14*(pw||1);
 ripples.push({x:mX,y:mY,r:6,l:1,h:hue});boom(mX,mY,Math.min(16,4+(cspd|0)),hue);return true}
function step(dt){
 cvx*=.8;cvy*=.8;cspd=Math.hypot(cvx,cvy);
 ripples.forEach(q=>{q.r+=dt*230;q.l-=dt*1.7});ripples=ripples.filter(q=>q.l>0);
 pxo+=((mX-SW/2)/SW*14-pxo)*.05;pyo+=((mY-SH/2)/SH*10-pyo)*.05;
 if((tPl-=dt)<0&&planets.length<2){tPl=14+R()*14;newPlanet(false)}
 if((tBH-=dt)<0&&!holes.length){tBH=70+R()*60;holes.push({x:SW*(.15+R()*.7),y:SH*(.2+R()*.6),r:16+R()*10,t:0,a:0,life:42})}
 if((tCo-=dt)<0){tCo=2.5+R()*5;newComet()}
 if((tRk-=dt)<0&&rocks.length<3){tRk=6+R()*8;newRock()}
 if((tSh-=dt)<0&&!ships.length){tSh=28+R()*20;newShip()}
 planets.forEach(p=>{p.cd-=dt;hit(p,p.r,p.h,.5);p.x+=(p.v+p.pvx)*dt;p.y+=p.pvy*dt;p.pvx*=.96;p.pvy*=.96;p.hov=Math.hypot(mX-p.x,mY-p.y)<p.r+6});planets=planets.filter(p=>p.x>-p.r*3&&p.x<SW+p.r*3);
 holes.forEach(b=>{b.t+=dt;b.a=Math.min(1,b.t/3,(b.life-b.t)/3)});holes=holes.filter(b=>b.t<b.life);
 const pull=(o,k)=>{for(const b of holes){const dx=b.x-o.x,dy=b.y-o.y,d2=dx*dx+dy*dy+400,f=k*b.a/d2*dt;o.vx+=dx*f;o.vy+=dy*f;if(d2<b.r*b.r*1.3){o.dead=true;boom(b.x,b.y,6,30)}}};
 comets.forEach(c=>{pull(c,60000);if(!c.hit&&Math.hypot(c.x-mX,c.y-mY)<18){c.hit=1;const a=(R()<.5?-1:1)*(.7+R()*.6),co=Math.cos(a),si=Math.sin(a),vx=c.vx*co-c.vy*si;c.vy=c.vx*si+c.vy*co;c.vx=vx;boom(c.x,c.y,12,215);ripples.push({x:c.x,y:c.y,r:4,l:1,h:215})}
  c.x+=c.vx*dt;c.y+=c.vy*dt;c.l+=dt});comets=comets.filter(c=>!c.dead&&c.x>-150&&c.x<SW+150&&c.y>-150&&c.y<SH+150);
 rocks.forEach(k=>{k.cd-=dt;pull(k,30000);if(cspd>28&&Math.hypot(k.x-mX,k.y-mY)<k.r+8){boom(k.x,k.y,20);ripples.push({x:k.x,y:k.y,r:6,l:1,h:30});k.dead=true;return}
  hit(k,k.r+8,30,1.4);k.vr+=(k.pvx+k.pvy)*.0004;k.x+=(k.vx+k.pvx)*dt;k.y+=(k.vy+k.pvy)*dt;k.pvx*=.97;k.pvy*=.97;k.rot+=k.vr*dt});rocks=rocks.filter(k=>!k.dead&&k.x>-60&&k.x<SW+60&&k.y>-60&&k.y<SH+60);
 ships.forEach(s=>{s.t+=dt;if(!(s.rt>0)&&Math.hypot(s.x-mX,s.y-mY)<42){s.rt=.9;boom(s.x,s.y,14,190);ripples.push({x:s.x,y:s.y,r:6,l:1,h:190});s.v*=1.25}
  if(s.rt>0){s.rt-=dt;s.ra=(1-Math.max(0,s.rt)/.9)*12.566}else s.ra=0;s.x+=s.dir*s.v*dt;s.y+=Math.sin(s.t*1.4)*18*dt;if(R()<.5)sparks.push({x:s.x-s.dir*14,y:s.y,vx:-s.dir*20,vy:-5+R()*10,l:.7,h:30})});ships=ships.filter(s=>s.x>-60&&s.x<SW+60);
 sparks.forEach(p=>{p.x+=p.vx*dt;p.y+=p.vy*dt;p.l-=dt*1.1});sparks=sparks.filter(p=>p.l>0)}
function draw(now){
 sx.clearRect(0,0,SW,SH);
 for(const s of stars){let a=.35+.55*Math.abs(Math.sin(now/1000*s.s*.5+s.p)),px=s.x*SW+pxo*s.z,py=s.y*SH+pyo*s.z;
  const dx=px-mX,dy=py-mY,d=Math.hypot(dx,dy);if(d<90){const f=1-d/90;px+=dx/(d||1)*f*16;py+=dy/(d||1)*f*16;a=Math.min(1,a+f)}   // stars ripple away from the pointer
  sx.fillStyle=`rgba(255,255,255,${a*s.z})`;sx.fillRect(px,py,s.r,s.r)}
 for(const b of holes){sx.save();sx.translate(b.x,b.y);sx.globalAlpha=b.a;
  let g=sx.createRadialGradient(0,0,b.r*.8,0,0,b.r*3.4);g.addColorStop(0,'rgba(255,150,40,.32)');g.addColorStop(1,'rgba(255,150,40,0)');sx.fillStyle=g;sx.beginPath();sx.arc(0,0,b.r*3.4,0,6.283);sx.fill();
  sx.rotate(-.35);for(let i=0;i<4;i++){sx.strokeStyle=`hsla(${25+i*9},100%,${72-i*8}%,${.85-i*.17})`;sx.lineWidth=2.4-i*.4;sx.setLineDash([b.r*(1.3+i*.3),b.r*.5]);sx.lineDashOffset=-b.t*(40+i*16);sx.beginPath();sx.ellipse(0,0,b.r*(1.7+i*.35),b.r*(.42+i*.09),0,0,6.283);sx.stroke()}
  sx.setLineDash([]);sx.rotate(.35);sx.fillStyle='#000';sx.beginPath();sx.arc(0,0,b.r,0,6.283);sx.fill();sx.strokeStyle='rgba(255,210,140,.85)';sx.lineWidth=1.4;sx.stroke();sx.restore()}
 for(const p of planets){const r=p.r*(p.hov?1.06:1);sx.save();sx.translate(p.x,p.y);
  if(p.ring){sx.rotate(p.tilt);sx.strokeStyle=`hsla(${p.h},35%,75%,.4)`;sx.lineWidth=p.r*.13;sx.beginPath();sx.ellipse(0,0,r*1.7,r*.45,0,Math.PI,6.283);sx.stroke();sx.rotate(-p.tilt)}
  const g=sx.createRadialGradient(-r*.4,-r*.4,r*.1,0,0,r);g.addColorStop(0,`hsl(${p.h},60%,${p.l+22}%)`);g.addColorStop(.6,`hsl(${p.h},55%,${p.l}%)`);g.addColorStop(1,`hsl(${p.h},50%,${p.l-26}%)`);
  sx.fillStyle=g;if(p.hov){sx.shadowColor=`hsl(${p.h},85%,60%)`;sx.shadowBlur=30}sx.beginPath();sx.arc(0,0,r,0,6.283);sx.fill();sx.shadowBlur=0;
  sx.save();sx.beginPath();sx.arc(0,0,r,0,6.283);sx.clip();const d=sx.createRadialGradient(-r*.5,-r*.5,r*.4,-r*.5,-r*.5,r*1.8);d.addColorStop(0,'rgba(0,0,0,0)');d.addColorStop(1,'rgba(0,0,12,.78)');sx.fillStyle=d;sx.fillRect(-r,-r,2*r,2*r);sx.restore();
  if(p.ring){sx.rotate(p.tilt);sx.strokeStyle=`hsla(${p.h},35%,78%,.55)`;sx.lineWidth=p.r*.13;sx.beginPath();sx.ellipse(0,0,r*1.7,r*.45,0,0,Math.PI);sx.stroke()}
  sx.restore()}
 for(const k of rocks){sx.save();sx.translate(k.x,k.y);sx.rotate(k.rot);sx.fillStyle='#5d616c';sx.strokeStyle='#8a8f9c';sx.lineWidth=1;sx.beginPath();k.pts.forEach((q,i)=>i?sx.lineTo(q[0],q[1]):sx.moveTo(q[0],q[1]));sx.closePath();sx.fill();sx.stroke();sx.restore()}
 for(const c of comets){const n=Math.hypot(c.vx,c.vy),tl=Math.min(110,c.l*600),ux=c.vx/n,uy=c.vy/n;const g=sx.createLinearGradient(c.x,c.y,c.x-ux*tl,c.y-uy*tl);g.addColorStop(0,'rgba(255,255,255,.95)');g.addColorStop(1,'rgba(150,180,255,0)');
  sx.strokeStyle=g;sx.lineWidth=1.6;sx.beginPath();sx.moveTo(c.x,c.y);sx.lineTo(c.x-ux*tl,c.y-uy*tl);sx.stroke()}
 for(const s of ships){sx.save();sx.translate(s.x,s.y);sx.scale(s.dir,s.ra?Math.cos(s.ra):1);sx.rotate(Math.cos(s.t*1.4)*.12);
  sx.fillStyle=`rgba(255,${140+R()*80|0},40,.9)`;sx.beginPath();sx.moveTo(-8,-3);sx.lineTo(-18-R()*6,0);sx.lineTo(-8,3);sx.fill();
  sx.fillStyle='#d4dcff';sx.beginPath();sx.moveTo(16,0);sx.lineTo(-8,-8);sx.lineTo(-4,0);sx.lineTo(-8,8);sx.closePath();sx.fill();
  sx.fillStyle='#22d3ee';sx.beginPath();sx.arc(4,0,2.5,0,6.283);sx.fill();sx.restore()}
 for(const q of ripples){sx.strokeStyle=`hsla(${q.h},95%,72%,${Math.max(0,q.l)*.8})`;sx.lineWidth=2*q.l+.5;sx.beginPath();sx.arc(q.x,q.y,q.r,0,6.283);sx.stroke()}
 for(const p of sparks){sx.fillStyle=`hsla(${p.h},100%,65%,${Math.max(0,p.l)})`;sx.fillRect(p.x,p.y,2,2)}}
let last=0;
function loop(now){requestAnimationFrame(loop);if(!document.body.classList.contains('space-on')||document.hidden){last=now;return}
 if(now-last<33)return;const dt=Math.min(.05,(now-last)/1000);last=now;step(dt);draw(now)}
requestAnimationFrame(loop);
restore();
})();
