// Music tab, modelled on the Suno layout: Create panel (Simple / Advanced, Audio / Voice / Inspo, Lyrics + Styles cards)
// | My Songs workspace (search, filters, day groups, big rows) | centred player bar. Runs on this computer with ACE-Step.
(function(){
const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
const esc=s=>String(s==null?'':s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const J=async(u,b)=>{try{const r=await fetch(u,b===undefined?{}:{method:'POST',body:JSON.stringify(b)});return await r.json()}catch(e){return{ok:false,error:'Could not reach the studio.'}}};
const I={play:'M8 5v14l11-7z',pause:'M6 5h4v14H6zM14 5h4v14h-4z',prev:'M6 6h2v12H6zM9.5 12l8.5 6V6z',next:'M16 6h2v12h-2zM6 18l8.5-6L6 6z',
 shuf:'M10.6 9.2L5 3.6 3.6 5l5.6 5.6 1.4-1.4zM14.5 4l2.05 2.05L3.6 19l1.4 1.4L18 7.45 20 9.5V4h-5.5zM14.8 13.4l-1.4 1.4 3.15 3.15L14.5 20H20v-5.5l-2.05 2.05-3.15-3.15z',
 rep:'M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z',up:'M1 21h4V9H1v12zm22-11c0-1.1-.9-2-2-2h-6.31l.95-4.57.03-.32c0-.41-.17-.79-.44-1.06L14.17 1 7.59 7.59C7.22 7.95 7 8.45 7 9v10c0 1.1.9 2 2 2h9c.83 0 1.54-.5 1.84-1.22l3.02-7.05c.09-.23.14-.47.14-.73v-2z',
 trash:'M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z',plus:'M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z',chev:'M7 10l5 5 5-5z',
 spark:'M12 2l2.2 6.8L21 11l-6.8 2.2L12 20l-2.2-6.8L3 11l6.8-2.2z',dl:'M5 20h14v-2H5v2zM19 9h-4V3H9v6H5l7 7 7-7z',note:'M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z',
 vol:'M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02z',mic:'M12 14c1.66 0 3-1.34 3-3V5c0-1.66-1.34-3-3-3S9 3.34 9 5v6c0 1.66 1.34 3 3 3zm5.3-3c0 3-2.54 5.1-5.3 5.1S6.7 14 6.7 11H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c3.28-.48 6-3.3 6-6.72h-1.7z',
 search:'M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z',
 exp:'M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z',lib:'M4 6H2v14c0 1.1.9 2 2 2h14v-2H4V6zm16-4H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2z'};
const ic=(k,sz,x)=>`<svg viewBox="0 0 24 24" width="${sz||18}" height="${sz||18}" fill="currentColor" ${x||''}><path d="${I[k]}"/></svg>`;
const LANGS=[['en','English'],['hi','Hindi'],['hi','Marathi (experimental, sung as Hindi)'],['ta','Tamil'],['te','Telugu'],['bn','Bengali'],['pa','Punjabi'],['ur','Urdu'],['ne','Nepali'],['sa','Sanskrit'],['es','Spanish'],['fr','French'],['de','German'],['pt','Portuguese'],['it','Italian'],['ja','Japanese'],['ko','Korean'],['zh','Chinese'],['ru','Russian'],['ar','Arabic'],['tr','Turkish'],['unknown','Auto detect']];
const TAGS=['pop','rock','hip hop','lo-fi','EDM','acoustic','cinematic','jazz','R&B','metal','synthwave','piano','guitar','female vocal','male vocal','dreamy','energetic','sad','epic','chill'];
const SECT=['[Intro]','[Verse]','[Pre-Chorus]','[Chorus]','[Bridge]','[Outro]'];
const KIND={style:'Style reference',cover:'Remix',repaint:'Fix section'};
const LS={get(k){try{return JSON.parse(localStorage.getItem(k)||'{}')}catch(e){return{}}},set(k,n,v){try{const m=LS.get(k);m[n]=v;localStorage.setItem(k,JSON.stringify(m))}catch(e){}}};
const hue=s=>{let h=0;for(const c of String(s))h=(h*31+c.charCodeAt(0))%360;return h};
const cov=s=>`linear-gradient(135deg,hsl(${hue(s)},65%,48%),hsl(${(hue(s)+60)%360},70%,30%))`;
const fmt=t=>isFinite(t)&&t>0?Math.floor(t/60)+':'+String(Math.floor(t%60)).padStart(2,'0'):'0:00';
const css=document.createElement('style');css.textContent=`
body.music-on main{max-width:none;padding:10px 12px 0}
#music{--mb:#0b0b0c;--mp:#161616;--mc:#1f1f20;--ml:#2b2b2d;--mt:#f3f3f3;--md:#9b9ba1;--mg:linear-gradient(90deg,#ff7a1a,#f0395f)}
#music.on{display:block;color:var(--mt)}
#music .mw{display:grid;grid-template-columns:430px minmax(0,1fr);gap:10px;height:calc(100% - 84px)}
@media(max-width:1000px){#music .mw{grid-template-columns:380px minmax(0,1fr)}}
#music .mp{background:var(--mp);border-radius:16px;display:flex;flex-direction:column;min-height:0;overflow:hidden;position:relative}
#music .mps{flex:1;overflow-y:auto;padding:4px 16px 12px}
#music .mps::-webkit-scrollbar{width:8px}#music .mps::-webkit-scrollbar-thumb{background:#3a3a3d;border-radius:8px}
#music .top{display:flex;align-items:center;justify-content:space-between;padding:14px 16px 8px;position:relative}
#music .seg{display:flex;background:var(--mc);border-radius:18px;padding:3px}
#music .seg button{border:0;background:none;color:var(--md);padding:6px 12px;border-radius:15px;cursor:pointer;font:inherit;font-size:13px;font-weight:600}
#music .seg button.on{background:#3a3a3d;color:#fff}
#music .pill{border:0;background:var(--mc);color:var(--mt);border-radius:18px;padding:8px 14px;cursor:pointer;font:inherit;font-size:13px;font-weight:600;display:inline-flex;align-items:center;gap:6px}
#music .pill:hover{background:var(--ml)}#music .pill.sel{background:#fff;color:#000}
#music .trio{display:grid;grid-template-columns:repeat(3,1fr);background:var(--mc);border-radius:28px;margin:8px 0 12px;overflow:hidden}
#music .trio button{border:0;background:none;color:var(--mt);padding:14px 4px;font:inherit;font-size:14px;font-weight:600;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:6px}
#music .trio button:hover{background:var(--ml)}
#music .card{background:var(--mc);border-radius:16px;margin-bottom:10px;overflow:hidden}
#music .ch{display:flex;align-items:center;justify-content:space-between;padding:13px 16px;font-size:14px;font-weight:600;cursor:pointer;user-select:none}
#music .ch .l{display:flex;align-items:center;gap:8px}#music .ch .r{display:flex;gap:6px;color:var(--md)}
#music .ch .r button{background:none;border:0;color:var(--md);cursor:pointer;padding:3px;border-radius:6px;display:flex}#music .ch .r button:hover{color:#fff;background:var(--ml)}
#music .ch .cv{transition:transform .15s}#music .card.shut .cv{transform:rotate(-90deg)}#music .card.shut .cb{display:none}
#music .cb{padding:0 16px 14px}
#music textarea,#music select,#music input[type=number],#music input[type=text]{width:100%;box-sizing:border-box;background:transparent;border:0;color:var(--mt);font:inherit;font-size:14px;outline:none;resize:none;line-height:1.5}
#music .cb select,#music .cb input[type=number],#music .cb input[type=text].f{background:var(--ml);border-radius:10px;padding:9px 11px}
#music select{color-scheme:dark}
#music select option,#music select optgroup{background:#242426!important;color:#f3f3f3!important}
#music .tools select option{background:#242426!important;color:#f3f3f3!important}
#music textarea::placeholder,#music input::placeholder{color:#6d6d73}
#music label.ml{display:flex;justify-content:space-between;font-size:12.5px;font-weight:600;color:var(--md);margin:12px 0 5px}
#music input[type=range]{width:100%;accent-color:#ff7a1a}
#music .chips{display:flex;gap:6px;flex-wrap:wrap;margin-top:8px}
#music .chip{font-size:12.5px;padding:4px 11px;border-radius:14px;background:var(--ml);color:var(--md);cursor:pointer;user-select:none}
#music .chip:hover,#music .chip.on{background:#fff;color:#000}
#music .row2{display:flex;gap:10px}#music .row2>div{flex:1;min-width:0}
#music .foot{display:flex;gap:10px;padding:10px 16px 14px}
#music .trashb{width:48px;height:48px;border-radius:50%;border:0;background:var(--mc);color:var(--md);cursor:pointer;flex:none;display:flex;align-items:center;justify-content:center}
#music .trashb:hover{background:var(--ml);color:#fff}
#music .mcreate{flex:1;height:48px;border:0;border-radius:24px;font:inherit;font-size:15.5px;font-weight:700;color:#fff;cursor:pointer;background:var(--mg);display:flex;align-items:center;justify-content:center;gap:8px}
#music .mcreate:disabled{opacity:.55;cursor:wait}
#music .prog{padding:0 20px 10px;font-size:12.5px;color:var(--md);display:none}
#music .audchip{display:flex;align-items:center;gap:10px;background:var(--mc);border:1px solid #ff7a1a;border-radius:14px;padding:9px 12px;font-size:13px;margin-bottom:10px}
#music .audchip div{flex:1;min-width:0}#music .audchip b{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}#music .audchip small{color:var(--md)}
#music .lk{font-size:12.5px;color:#ff9a4d;cursor:pointer;background:none;border:0;padding:0;font-weight:600}
#music .dd{position:absolute;top:56px;right:12px;z-index:30;width:350px;background:#202022;border-radius:16px;padding:8px;box-shadow:0 20px 50px rgba(0,0,0,.7);display:none}
#music .dd.open{display:block}
#music .mmod{padding:10px 12px;border-radius:12px;cursor:pointer}#music .mmod:hover{background:var(--ml)}#music .mmod.on{background:var(--ml);outline:1px solid #ff7a1a}
#music .mmod.no{opacity:.5;cursor:not-allowed}#music .mmod b{font-size:13.5px}#music .mmod span{display:block;font-size:12px;color:var(--md);margin-top:2px}
#music .bd{font-size:10px;padding:1px 6px;border-radius:9px;background:var(--ml);color:var(--md);margin-left:6px;font-weight:600;display:inline!important}
#music .head2{padding:14px 16px 0}
#music .tabs2{display:flex;gap:8px;align-items:center;justify-content:space-between}
#music .crumb{font-size:15px;margin:16px 0 12px;color:var(--md)}#music .crumb b{color:#fff}
#music .tools{display:flex;gap:8px;margin-bottom:8px;flex-wrap:wrap}
#music .sbox{flex:1;min-width:180px;display:flex;align-items:center;gap:8px;background:var(--mc);border-radius:22px;padding:0 16px;height:44px;color:var(--md)}
#music .sbox input{padding:0}
#music .tools select{width:auto;background:var(--mc);color:var(--mt);border-radius:22px;height:44px;padding:0 16px;font-weight:600;cursor:pointer}
#music .tools select:hover{background:var(--ml)}
#music .day{font-size:14px;font-weight:700;margin:14px 0 6px}
#music .srow{display:flex;gap:16px;padding:10px;border-radius:14px;cursor:pointer;position:relative}
#music .srow:hover,#music .srow.on{background:#1f1f20}
#music .scov{width:92px;height:92px;border-radius:10px;flex:none;position:relative;overflow:hidden;display:flex;align-items:center;justify-content:center;color:rgba(255,255,255,.85)}
#music .scov .pl{position:absolute;inset:0;background:rgba(0,0,0,.45);display:none;align-items:center;justify-content:center;color:#fff}
#music .srow:hover .pl,#music .srow.play .pl{display:flex}
#music .scov .du{position:absolute;right:5px;bottom:5px;background:rgba(0,0,0,.65);color:#fff;font-size:11px;font-weight:700;padding:1px 6px;border-radius:7px}
#music .sinfo{flex:1;min-width:0}
#music .tt{display:flex;align-items:center;gap:8px;font-size:15.5px;font-weight:700}
#music .tt .t{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#music .tag{font-size:10px;letter-spacing:.06em;color:var(--md);border:1px solid #3a3a3d;border-radius:6px;padding:1px 5px;font-weight:700;flex:none;text-transform:uppercase}
#music .ds{font-size:13px;color:var(--md);margin-top:4px;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
#music .acts{display:flex;gap:6px;margin-top:8px;flex-wrap:wrap}
#music .ab{display:inline-flex;align-items:center;gap:6px;border:0;background:var(--mc);color:var(--md);border-radius:18px;padding:6px 12px;font:inherit;font-size:12.5px;font-weight:600;cursor:pointer;text-decoration:none}
#music .ab:hover{background:var(--ml);color:#fff}#music .ab.on{color:#ff9a4d}
#music .dot2{position:absolute;left:-4px;top:50%;width:7px;height:7px;border-radius:50%;background:#f0395f;display:none}
#music .srow.play .dot2{display:block}
#music .pend{background:var(--mc);border-radius:14px;padding:12px 14px;margin:8px 0;font-size:13.5px}
#music .bar{height:4px;border-radius:4px;background:#333;overflow:hidden;margin-top:8px}
#music .bar i{display:block;height:100%;width:35%;background:var(--mg);animation:ms 1.4s ease-in-out infinite}
@keyframes ms{0%{margin-left:-35%}100%{margin-left:100%}}
#music .stat{display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--md)}
#music .stat i{width:8px;height:8px;border-radius:50%;background:#555}#music .stat.on i{background:#22c55e}
#music .mplayer{height:74px;margin-top:10px;background:#000;border-radius:16px;display:grid;grid-template-columns:minmax(0,1fr) minmax(300px,560px) minmax(0,1fr);align-items:center;gap:16px;padding:0 18px}
#music .pl-l{display:flex;align-items:center;gap:12px;min-width:0}#music .pl-l .c{width:46px;height:46px;border-radius:8px;flex:none;background:var(--mc)}
#music .pl-l b{display:block;font-size:13.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}#music .pl-l span{display:block;font-size:12px;color:var(--md);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#music .pl-c{display:flex;flex-direction:column;align-items:center;gap:4px}
#music .ctl{display:flex;align-items:center;gap:22px}
#music .ctl button{background:none;border:0;color:var(--md);cursor:pointer;display:flex;padding:2px}#music .ctl button:hover,#music .ctl button.on{color:#fff}
#music .ctl .big{width:36px;height:36px;border-radius:50%;background:#fff;color:#000;align-items:center;justify-content:center}#music .ctl .big:hover{color:#000;transform:scale(1.06)}
#music .seek{display:flex;align-items:center;gap:10px;width:100%;font-size:11.5px;color:var(--md)}#music .seek input{flex:1;accent-color:#fff}
#music .pl-r{display:flex;align-items:center;justify-content:flex-end;gap:10px;color:var(--md)}#music .pl-r input{width:100px;accent-color:#fff}
#music .mwarn{font-size:12.5px;color:#fbbf24;background:rgba(245,158,11,.12);border-radius:10px;padding:8px 12px;margin:0 16px 8px}
#music .modal{position:fixed;inset:0;background:rgba(0,0,0,.7);z-index:100;display:none;align-items:center;justify-content:center}
#music .modal.open{display:flex}
#music .mbox{width:500px;max-width:94vw;max-height:90vh;overflow-y:auto;background:var(--mp);border-radius:20px;padding:20px}
#music .drop{border:1.5px dashed #3a3a3d;border-radius:14px;padding:20px;text-align:center;color:var(--md);font-size:13.5px;margin-top:12px}
#music .drop.over{border-color:#ff7a1a}
#music .opt{display:flex;gap:10px;align-items:flex-start;padding:10px 12px;background:var(--mc);border-radius:12px;margin-top:8px;cursor:pointer;border:1px solid transparent}
#music .opt.on{border-color:#ff7a1a}#music .opt span{display:block;font-size:12px;color:var(--md);margin-top:2px}
#music .mbox select,#music .mbox input[type=number]{background:var(--ml);border-radius:10px;padding:9px 11px}
#music .bigcov{width:100%;aspect-ratio:1;max-height:260px;border-radius:14px;margin-bottom:12px;display:flex;align-items:center;justify-content:center;color:rgba(255,255,255,.85)}
#music .lyr{white-space:pre-wrap;font-size:13.5px;line-height:1.6;margin-top:8px}
`;document.head.appendChild(css);
const gb=document.querySelector('[data-t=gallery]');
(gb||document.querySelector('nav').lastElementChild).insertAdjacentHTML(gb?'beforebegin':'afterend','<button data-t="music">'+ic('note',16)+' Music</button>');
const card=(id,title,icons,body,shut)=>`<div class="card${shut?' shut':''}" id="${id}"><div class="ch"><span class="l">${ic('chev',20,'class="cv"')}${title}</span><span class="r">${icons||''}</span></div><div class="cb">${body}</div></div>`;
document.querySelector('main').insertAdjacentHTML('afterbegin',`<section id="music">
<div class="mw">
 <div class="mp">
  <div class="top"><div class="seg" id="m-tabs"><button data-k="simple">Simple</button><button data-k="custom" class="on">Advanced</button></div>
   <button class="pill" id="m-modelbtn">Model ${ic('chev',16)}</button>
   <div class="dd" id="m-dd"><div id="m-models"></div><div id="m-mprog" style="display:none;padding:8px 10px;font-size:12.5px"></div></div></div>
  <div id="m-warn"></div>
  <div class="mps">
   <div class="trio"><button data-q="audio">${ic('plus',16)} Audio</button><button data-q="voice">${ic('plus',16)} Voice</button><button data-q="inspo">${ic('plus',16)} Inspo</button></div>
   <div id="m-audbox"></div>
   <div id="m-simple" style="display:none">${card('c-desc','Song description','','<textarea id="m-desc" rows="7" placeholder="A happy pop song about a road trip with friends, female singer"></textarea><label class="ml" style="margin-top:6px"><span><input type="checkbox" id="m-inst2"> Instrumental (no singing)</span></label>')}</div>
   <div id="m-custom">
    ${card('c-lyr','Lyrics','<button id="m-write" title="Write lyrics with AI">'+ic('spark',17)+'</button><button id="m-clearl" title="Clear">'+ic('trash',17)+'</button>',
     '<div id="m-aibox" style="display:none;margin-bottom:8px"><div class="row2"><div style="flex:3"><input type="text" class="f" id="m-idea" placeholder="What is the song about?"></div><div><button class="pill" id="m-idea-go" style="width:100%;justify-content:center">Write</button></div></div></div><textarea id="m-lyrics" rows="7" placeholder="[Verse]\nWrite your lyrics here, one line at a time\n\n[Chorus]\nOr leave this empty and let the AI sing its own words"></textarea><div class="chips" id="m-sect"></div><label class="ml"><span><input type="checkbox" id="m-inst"> Instrumental (no singing)</span></label>')}
    ${card('c-sty','Styles','<button id="m-shuf" title="Shuffle styles">'+ic('shuf',17)+'</button>','<textarea id="m-prompt" rows="2" placeholder="warm acoustic pop, female singer, gentle drums"></textarea><div class="chips" id="m-tags"></div>')}
    ${card('c-adv','Advanced options','','<div id="m-f-len"><label class="ml" style="margin-top:0">Length <span id="m-len-v">60 sec</span></label><input type="range" id="m-len" min="10" max="240" step="5" value="60"></div>'+
     '<div class="row2"><div><label class="ml">Quality</label><select id="m-q"></select></div><div><label class="ml">Versions</label><select id="m-n"><option value="1">1</option><option value="2">2</option></select></div></div>'+
     '<label class="ml">Singing language</label><select id="m-lang">'+LANGS.map(l=>`<option value="${l[0]}">${l[1]}</option>`).join('')+'</select>'+
     '<div class="row2"><div><label class="ml">Tempo (BPM)</label><input type="number" id="m-bpm" placeholder="auto"></div><div><label class="ml">Key</label><input type="text" class="f" id="m-key" placeholder="auto"></div></div>'+
     '<label class="ml">Random number</label><input type="number" id="m-seed" placeholder="auto"><div id="m-f-cfg" style="display:none"><label class="ml">Follow my words <span id="m-g-v">7</span></label><input type="range" id="m-g" min="1" max="15" step="0.5" value="7"></div>',true)}
    ${card('c-title','Song title (optional)','','<input type="text" class="f" id="m-title" placeholder="My song">')}
   </div>
  </div>
  <div class="prog" id="m-prog"></div>
  <div class="foot"><button class="trashb" id="m-reset" title="Clear everything">${ic('trash',20)}</button><button class="mcreate" id="m-go">${ic('note',18)} Create</button></div>
 </div>
 <div class="mp"><div class="head2">
   <div class="tabs2"><div style="display:flex;gap:8px"><button class="pill sel">My Songs</button></div>
    <div style="display:flex;gap:10px;align-items:center"><span class="stat" id="meng-badge"><i></i><span id="meng-text">Checking</span></span><button class="pill" id="meng-start">Start engine</button><button class="pill" id="meng-stop" style="display:none">Stop engine</button></div></div>
   <div class="crumb"><b>Workspaces</b> &nbsp;&rsaquo;&nbsp; My Workspace</div>
   <div class="tools"><div class="sbox">${ic('search',20)}<input type="text" id="m-search" placeholder="Search"></div>
    <select id="m-filter"><option value="all">Filters: All</option><option value="plain">Made from words</option><option value="cover">Remixes</option><option value="style">Style references</option><option value="repaint">Fixed sections</option><option value="liked">Liked</option></select>
    <select id="m-sort"><option value="new">New</option><option value="old">Oldest</option></select></div></div>
  <div class="mps" id="m-list"></div></div>
</div>
<div class="mplayer">
 <div class="pl-l"><div class="c" id="p-cov"></div><div style="min-width:0"><b id="p-title">Nothing playing</b><span id="p-sub"></span></div></div>
 <div class="pl-c"><div class="ctl"><button id="p-shuf" title="Shuffle">${ic('shuf',20)}</button><button id="p-prev">${ic('prev',22)}</button><button class="big" id="p-play">${ic('play',20)}</button><button id="p-next">${ic('next',22)}</button><button id="p-rep" title="Repeat">${ic('rep',20)}</button></div>
  <div class="seek"><span id="p-cur" style="width:34px;text-align:right">0:00</span><input type="range" id="p-seek" min="0" max="1000" value="0"><span id="p-dur" style="width:34px">0:00</span></div></div>
 <div class="pl-r">${ic('vol',18)}<input type="range" id="p-vol" min="0" max="100" value="90"><a class="ab" id="p-dl" style="display:none">${ic('dl',16)}</a></div></div>
<div class="modal" id="m-modal"><div class="mbox"><div style="display:flex;justify-content:space-between;align-items:center"><b style="font-size:16px" id="m-mt">Add audio</b><button class="lk" id="m-mclose">Close</button></div>
 <div class="drop" id="m-drop">Drop an audio file here<br><button class="pill" id="m-pick" style="margin:10px 4px 0">Choose a file</button><button class="pill" id="m-rec" style="margin:10px 4px 0">${ic('mic',16)} Record your voice</button></div>
 <input type="file" id="m-file" accept="audio/*" style="display:none"><div id="m-recbox" style="display:none;margin-top:8px;font-size:13px;color:var(--md)"></div>
 <label class="ml">Or pick one of your songs</label><select id="m-songs"><option value="">None</option></select>
 <label class="ml">Or audio you added before</label><select id="m-refs"><option value="">None</option></select>
 <div id="m-picked" style="display:none;margin-top:10px"><div id="m-pname" style="font-weight:600;font-size:13px;margin-bottom:4px"></div><audio controls id="m-paudio" style="width:100%;height:34px"></audio></div>
 <label class="ml">What should I do with it?</label>
 <div class="opt on" data-k="cover"><input type="radio" name="mk" checked><div><b>Remix my recording</b><span>Keep the tune, change the style. Works with your voice, humming or any song.</span></div></div>
 <div class="opt" data-k="style"><input type="radio" name="mk"><div><b>Use as style reference</b><span>Make a new song that sounds like this one.</span></div></div>
 <div class="opt" data-k="repaint"><input type="radio" name="mk"><div><b>Fix a section</b><span>Redo part of the song and keep the rest.</span></div></div>
 <div id="m-o-cover"><label class="ml">How much to change <span id="m-str-v">60%</span></label><input type="range" id="m-str" min="0" max="100" value="60"></div>
 <div id="m-o-repaint" style="display:none"><div class="row2"><div><label class="ml">Redo from (sec)</label><input type="number" id="m-rs" value="0" min="0"></div><div><label class="ml">Until (sec, -1 = end)</label><input type="number" id="m-re" value="-1"></div></div></div>
 <div class="foot" style="padding:16px 0 0"><button class="mcreate" id="m-use">Use this audio</button></div></div></div>
<div class="modal" id="m-dmodal"><div class="mbox" id="m-dbox"></div></div>
</section>`);
let st={running:false},mods=[],busy=false,booting=false,mode='custom',aud=null,pick=null,pickKind='cover',songs=[],view=[],sel=null,playing=null,pend=null,timer=null,shuf=false,rep=false;
const A=new Audio();A.volume=.9;
const cur=()=>mods.find(m=>m.current)||mods[0]||{};
function fit(){const s=$('#music');if(!s.classList.contains('on'))return;const t=s.getBoundingClientRect().top+scrollY;s.style.height=Math.max(540,innerHeight-t-8)+'px'}
addEventListener('resize',fit);
// card collapse
$('#music').addEventListener('click',e=>{const h=e.target.closest('.ch');if(!h||e.target.closest('.r button'))return;h.parentElement.classList.toggle('shut')});
// ---- tabs and inputs
$('#m-tabs').onclick=e=>{const b=e.target.closest('button');if(!b)return;mode=b.dataset.k;$$('#m-tabs button').forEach(x=>x.classList.toggle('on',x===b));
 $('#m-simple').style.display=mode=='simple'?'':'none';$('#m-custom').style.display=mode=='custom'?'':'none'};
$('#m-sect').innerHTML=SECT.map(t=>`<span class="chip" data-s="${t}">${t}</span>`).join('');
$('#m-tags').innerHTML=TAGS.map(t=>`<span class="chip" data-t="${esc(t)}">${esc(t)}</span>`).join('');
$('#m-sect').onclick=e=>{const c=e.target.closest('.chip');if(!c)return;const t=$('#m-lyrics');t.value+=(t.value&&!t.value.endsWith('\n')?'\n':'')+c.dataset.s+'\n';t.focus()};
function tagSync(){const p=$('#m-prompt').value.split(',').map(x=>x.trim());$$('#m-tags .chip').forEach(c=>c.classList.toggle('on',p.includes(c.dataset.t)))}
$('#m-tags').onclick=e=>{const c=e.target.closest('.chip');if(!c)return;const t=c.dataset.t,p=$('#m-prompt'),a=p.value.split(',').map(x=>x.trim()).filter(Boolean),i=a.indexOf(t);if(i>=0)a.splice(i,1);else a.push(t);p.value=a.join(', ');tagSync()};
$('#m-prompt').oninput=tagSync;
$('#m-shuf').onclick=()=>{$('#m-prompt').value=[...TAGS].sort(()=>Math.random()-.5).slice(0,4).join(', ');tagSync()};
$('#m-clearl').onclick=()=>{$('#m-lyrics').value=''};
$('#m-len').oninput=()=>$('#m-len-v').textContent=$('#m-len').value+' sec';
$('#m-g').oninput=()=>$('#m-g-v').textContent=$('#m-g').value;
$('#m-inst').onchange=()=>{$('#m-lyrics').disabled=$('#m-inst').checked};
$('#m-write').onclick=()=>{const b=$('#m-aibox');b.style.display=b.style.display=='none'?'':'none'};
$('#m-idea-go').onclick=async()=>{const b=$('#m-idea-go');b.disabled=true;b.textContent='...';
 const r=await J('/api/music/lyrics',{idea:$('#m-idea').value,language:$('#m-lang').selectedOptions[0].text});b.disabled=false;b.textContent='Write';if(r.ok)$('#m-lyrics').value=r.lyrics;else alert(r.error)};
$('#m-reset').onclick=()=>{['m-lyrics','m-prompt','m-desc','m-title','m-bpm','m-key','m-seed','m-idea'].forEach(i=>$('#'+i).value='');$('#m-inst').checked=$('#m-inst2').checked=false;$('#m-lyrics').disabled=false;aud=null;renderAud();lenShow();tagSync()};
function renderAud(){const b=$('#m-audbox');if(!aud){b.innerHTML='';return}
 b.innerHTML=`<div class="audchip"><span style="color:#ff9a4d">${ic('note',20)}</span><div><b>${esc(aud.name)}</b><small>${KIND[aud.kind]}${aud.kind=='cover'?' · change '+aud.strength+'%':aud.kind=='repaint'?' · '+aud.start+'s to '+(aud.end<0?'end':aud.end+'s'):''}</small></div><button class="lk" id="m-edit">Edit</button><button class="lk" id="m-rm">Remove</button></div>`;
 $('#m-edit').onclick=()=>openModal('audio');$('#m-rm').onclick=()=>{aud=null;renderAud();lenShow()}}
function lenShow(){$('#m-f-len').style.display=(aud&&(aud.kind=='cover'||aud.kind=='repaint'))?'none':''}
// ---- audio dialog (Audio / Voice / Inspo). Files are converted to WAV in the browser so the engine can always read them.
function openModal(preset){$('#m-modal').classList.add('open');loadRefs();fillSongs();
 $('#m-mt').textContent={audio:'Add audio',voice:'Add your voice',inspo:'Inspiration (copy the style of a song)'}[preset]||'Add audio';
 if(aud){pick={ref:aud.ref,name:aud.name,url:aud.url};pickKind=aud.kind}else{pick=null;pickKind=preset=='inspo'?'style':'cover'}
 setPick(pick);$$('#m-modal .opt').forEach(o=>o.classList.toggle('on',o.dataset.k==pickKind));kindUI();
 if(preset=='voice'){const n=$('#m-recbox');n.style.display='';n.textContent='Press "Record your voice", sing or hum, then press Stop. Then choose Remix to turn it into a full song.'}else $('#m-recbox').style.display='none'}
function kindUI(){$('#m-o-cover').style.display=pickKind=='cover'?'':'none';$('#m-o-repaint').style.display=pickKind=='repaint'?'':'none'}
$$('.trio button').forEach(b=>b.onclick=()=>openModal(b.dataset.q));
$('#m-mclose').onclick=()=>$('#m-modal').classList.remove('open');
$('#m-modal').onclick=e=>{if(e.target.id=='m-modal')$('#m-modal').classList.remove('open')};
$$('#m-modal .opt').forEach(o=>o.onclick=()=>{pickKind=o.dataset.k;$$('#m-modal .opt').forEach(x=>x.classList.toggle('on',x===o));kindUI()});
$('#m-str').oninput=()=>$('#m-str-v').textContent=$('#m-str').value+'%';
function setPick(p){pick=p;$('#m-picked').style.display=p?'':'none';if(p){$('#m-pname').textContent=p.name;$('#m-paudio').src=p.url}else $('#m-paudio').removeAttribute('src');
 $('#m-refs').value=p&&p.ref&&p.ref.startsWith('ref:')?p.ref:'';$('#m-songs').value=p&&p.ref&&p.ref.startsWith('/media/')?p.ref:''}
$('#m-use').onclick=()=>{if(!pick){alert('Add or pick some audio first.');return}
 aud={ref:pick.ref,name:pick.name,url:pick.url,kind:pickKind,strength:+$('#m-str').value,start:+$('#m-rs').value,end:+$('#m-re').value};
 $('#m-modal').classList.remove('open');renderAud();lenShow()};
function toWav(ab){const n=ab.length,sr=ab.sampleRate,ch=ab.numberOfChannels,d=new Float32Array(n);
 for(let c=0;c<ch;c++){const x=ab.getChannelData(c);for(let i=0;i<n;i++)d[i]+=x[i]/ch}
 const buf=new ArrayBuffer(44+n*2),v=new DataView(buf),w=(o,s)=>[...s].forEach((c,i)=>v.setUint8(o+i,c.charCodeAt(0)));
 w(0,'RIFF');v.setUint32(4,36+n*2,true);w(8,'WAVEfmt ');v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,1,true);
 v.setUint32(24,sr,true);v.setUint32(28,sr*2,true);v.setUint16(32,2,true);v.setUint16(34,16,true);w(36,'data');v.setUint32(40,n*2,true);
 for(let i=0;i<n;i++){const s=Math.max(-1,Math.min(1,d[i]));v.setInt16(44+i*2,s<0?s*0x8000:s*0x7FFF,true)}return new Uint8Array(buf)}
function b64(u8){let s='';for(let i=0;i<u8.length;i+=0x8000)s+=String.fromCharCode.apply(null,u8.subarray(i,i+0x8000));return btoa(s)}
async function addAudio(blob,name){const note=$('#m-recbox');note.style.display='';note.textContent='Preparing your audio...';
 try{const ctx=new (window.AudioContext||window.webkitAudioContext)();const ab=await ctx.decodeAudioData(await blob.arrayBuffer());ctx.close();
  if(ab.duration>600){note.textContent='That file is longer than 10 minutes. Please use a shorter one.';return}
  const r=await J('/api/music/upload',{name:(name||'audio').replace(/\.[^.]+$/,'')+'.wav',data:b64(toWav(ab))});
  if(!r.ok){note.textContent=r.error;return}note.style.display='none';setPick({ref:r.ref,name:r.name,url:r.url});loadRefs()}
 catch(e){note.textContent='This browser could not read that audio file. Try a WAV or MP3.'}}
$('#m-pick').onclick=()=>$('#m-file').click();
$('#m-file').onchange=e=>{const f=e.target.files[0];if(f)addAudio(f,f.name);e.target.value=''};
const dr=$('#m-drop');dr.ondragover=e=>{e.preventDefault();dr.classList.add('over')};dr.ondragleave=()=>dr.classList.remove('over');
dr.ondrop=e=>{e.preventDefault();dr.classList.remove('over');const f=e.dataTransfer.files[0];if(f)addAudio(f,f.name)};
let mr=null,chunks=[];
$('#m-rec').onclick=async()=>{const note=$('#m-recbox'),b=$('#m-rec');if(mr&&mr.state=='recording'){mr.stop();return}
 try{const s=await navigator.mediaDevices.getUserMedia({audio:true});mr=new MediaRecorder(s);chunks=[];mr.ondataavailable=e=>chunks.push(e.data);
  mr.onstop=()=>{s.getTracks().forEach(t=>t.stop());b.innerHTML=ic('mic',16)+' Record your voice';addAudio(new Blob(chunks,{type:mr.mimeType}),'my_recording')};
  mr.start();b.innerHTML='Stop recording';note.style.display='';note.textContent='Recording... sing or hum, then press Stop.'}
 catch(e){note.style.display='';note.textContent='The microphone is not available. Allow microphone access in the browser and try again.'}};
async function loadRefs(){const r=await J('/api/music/refs');if(!r.ok)return;$('#m-refs').innerHTML='<option value="">None</option>'+r.refs.map(x=>`<option value="${esc(x.ref)}" data-u="${esc(x.url)}">${esc(x.name)}</option>`).join('');
 $('#m-refs').value=pick&&pick.ref&&pick.ref.startsWith('ref:')?pick.ref:''}
function fillSongs(){$('#m-songs').innerHTML='<option value="">None</option>'+songs.map(s=>`<option value="${esc(s.url)}" data-n="${esc(s.name)}">${esc(titleOf(s))}</option>`).join('')}
$('#m-refs').onchange=e=>{const o=e.target.selectedOptions[0];setPick(o&&o.value?{ref:o.value,name:o.text,url:o.dataset.u}:null)};
$('#m-songs').onchange=e=>{const o=e.target.selectedOptions[0];setPick(o&&o.value?{ref:o.value,name:o.text,url:o.value}:null)};
// ---- models
$('#m-modelbtn').onclick=e=>{e.stopPropagation();$('#m-dd').classList.toggle('open')};
document.addEventListener('click',e=>{if(!e.target.closest('#m-dd'))$('#m-dd').classList.remove('open')});
function qualityOpts(){const m=cur();const o=m.max_steps>8?[['16','Fast'],['32','Balanced'],['50','Best']]:[['4','Quick draft'],['8','Best']];
 const sl=$('#m-q'),old=sl.value;sl.innerHTML=o.map(x=>`<option value="${x[0]}">${x[1]}</option>`).join('');sl.value=o.some(x=>x[0]==old)?old:String(m.steps||8);$('#m-f-cfg').style.display=m.cfg?'':'none'}
async function loadModels(){const r=await J('/api/music/models');if(!r.ok)return;mods=r.models;
 $('#m-modelbtn').innerHTML=((cur().name||'Model').split(' (')[0])+' '+ic('chev',16);
 $('#m-models').innerHTML=mods.map(m=>`<div class="mmod${m.current?' on':''}${m.fits?'':' no'}" data-id="${m.id}"><b>${esc(m.name)}</b>${m.downloaded?'<span class="bd">installed</span>':m.fits?'<span class="bd">downloads on first use</span>':''}<span>${esc(m.note)}</span></div>`).join('');
 qualityOpts();const sw=r.switch||{},p=$('#m-mprog');
 if(sw.state=='working'){p.style.display='';p.innerHTML='Loading '+esc(sw.model)+(sw.downloaded?'':' (first time: downloading several GB)')+'...<div class="bar"><i></i></div>';$('#m-modelbtn').innerHTML='Loading... '+ic('chev',16);setTimeout(loadModels,4000)}
 else if(sw.state=='failed'){p.style.display='';p.innerHTML='<span style="color:#f87171">'+esc(sw.error)+'</span>'}else p.style.display='none'}
$('#m-models').onclick=async e=>{const c=e.target.closest('.mmod');if(!c)return;if(c.classList.contains('no')){alert('This model needs about 12 GB of graphics memory, more than was detected on this computer.');return}
 if(c.classList.contains('on'))return;if(!st.running){alert('Start the music engine first.');return}
 const r=await J('/api/music/model',{model:c.dataset.id});if(!r.ok)alert(r.error);loadModels()};
// ---- engine
async function status(){st=await J('/api/music/status');if(st.ok===false)return;
 const b=$('#meng-badge');b.className='stat'+(st.running?' on':'');
 $('#meng-text').textContent=st.running?'Engine on':booting?'Starting...':st.installed?'Engine off':'Not installed';
 $('#meng-start').style.display=st.running||!st.installed?'none':'';$('#meng-stop').style.display=st.running?'':'none';
 const all=st.busy_apps||[];$('#m-warn').innerHTML=(st.running||booting)&&all.length?`<div class="mwarn">${all.join(' and ')} is open and also uses the graphics card. Close ${all.length>1?'them':'it'} while making music.</div>`:'';
 if(st.running)booting=false}
$('#meng-start').onclick=async()=>{booting=true;$('#meng-start').style.display='none';await J('/api/music/start',{});status()};
$('#meng-stop').onclick=async()=>{await J('/api/music/stop',{});setTimeout(()=>{status();loadModels()},1500)};
// ---- My Songs
const kindOf=s=>{const p=s.prompt||'';return /^\[cover\]/.test(p)?'cover':/^\[style ref\]/.test(p)?'style':/^\[repaint\]/.test(p)?'repaint':'plain'};
const titleOf=s=>(s.meta&&s.meta.title)||s.name.replace(/\.[^.]+$/,'');
const descOf=s=>(s.meta&&s.meta.style)||(s.prompt||'').replace(/^\[[^\]]+\]\s*/,'');
const durOf=s=>/\.wav$/i.test(s.name)&&s.size>1000?(s.size-88)/384000:0;
function applyView(){const q=($('#m-search').value||'').toLowerCase(),f=$('#m-filter').value,likes=LS.get('musicLikes');
 view=songs.filter(s=>(!q||(s.name+' '+(s.prompt||'')+' '+titleOf(s)).toLowerCase().includes(q))&&(f=='all'||(f=='liked'?likes[s.name]==1:kindOf(s)==f)));
 if($('#m-sort').value=='old')view=[...view].reverse()}
function rowHTML(s,i){const k=kindOf(s),likes=LS.get('musicLikes'),l=likes[s.name],on=sel===s.url,pl=playing===s.url&&!A.paused,du=durOf(s);
 return `<div class="srow${on?' on':''}${pl?' play':''}" data-i="${i}"><span class="dot2"></span><div class="scov" style="background:${cov(s.name)}">${ic('note',34)}<div class="pl">${ic(pl?'pause':'play',30)}</div>${du?`<span class="du">${fmt(du)}</span>`:''}</div>
 <div class="sinfo"><div class="tt"><span class="t">${esc(titleOf(s))}</span>${s.meta&&s.meta.model?`<span class="tag">${esc(s.meta.model)}</span>`:''}${k!='plain'?`<span class="tag">${k=='style'?'Style ref':k=='cover'?'Cover':'Repaint'}</span>`:''}</div>
 <div class="ds">${esc(descOf(s))}</div>
 <div class="acts"><button class="ab${l==1?' on':''}" data-a="like">${ic('up',16)}</button><button class="ab${l==-1?' on':''}" data-a="dislike">${ic('up',16,'style="transform:rotate(180deg)"')}</button>
  <a class="ab" href="${s.url}" download="${esc(s.name)}">${ic('dl',16)} Download</a><button class="ab" data-a="style">Use as style</button><button class="ab" data-a="cover">Remix</button><button class="ab" data-a="repaint">Fix</button><button class="ab" data-a="info">Details</button></div></div></div>`}
function renderList(){applyView();const today=new Date().toISOString().slice(0,10);let h=pend?`<div class="pend">${pend}<div class="bar"><i></i></div></div>`:'',last='';
 if(!view.length&&!pend)h='<p style="color:var(--md);padding:14px 4px;font-size:14px">No songs here yet. Describe a song on the left and press Create.</p>';
 view.forEach((s,i)=>{const d=s.date||'';if(d!=last){last=d;h+=`<div class="day">${d==today?'Today':esc(d)}</div>`}h+=rowHTML(s,i)});
 const sc=$('#m-list').scrollTop;$('#m-list').innerHTML=h;$('#m-list').scrollTop=sc}
async function loadSongs(){const all=await J('/api/gallery');if(!Array.isArray(all))return;const m=LS.get('musicMeta');
 songs=all.filter(i=>i.kind=='audio').slice(0,120).map(i=>({url:i.url,name:i.name,prompt:i.prompt,date:i.date,size:i.size,meta:m[i.name]}));renderList()}
['m-search','m-filter','m-sort'].forEach(i=>$('#'+i).addEventListener('input',renderList));
function play(s){if(playing===s.url){A.paused?A.play():A.pause();return}A.src=s.url;A.play();playing=s.url;
 $('#p-title').textContent=titleOf(s);$('#p-sub').textContent=descOf(s);$('#p-cov').style.background=cov(s.name);const d=$('#p-dl');d.style.display='';d.href=s.url;d.download=s.name}
$('#m-list').onclick=e=>{const r=e.target.closest('.srow');if(!r)return;const s=view[+r.dataset.i];if(!s)return;const a=e.target.closest('[data-a]');
 if(a){const k=a.dataset.a;if(k=='like'||k=='dislike'){const v=k=='like'?1:-1,m=LS.get('musicLikes');LS.set('musicLikes',s.name,m[s.name]==v?0:v);renderList()}
  else if(k=='info')details(s);else useAs(s,k);return}
 if(e.target.closest('a'))return;sel=s.url;play(s);renderList()};
function useAs(s,k){aud={ref:s.url,name:titleOf(s),url:s.url,kind:k,strength:60,start:0,end:-1};pick={ref:s.url,name:titleOf(s),url:s.url};pickKind=k;
 if(k=='repaint'){openModal('audio');return}renderAud();lenShow()}
function details(s){const m=s.meta||{};$('#m-dbox').innerHTML=`<div style="display:flex;justify-content:space-between"><b style="font-size:16px">${esc(titleOf(s))}</b><button class="lk" id="m-dclose">Close</button></div>
 <div class="bigcov" style="background:${cov(s.name)};margin-top:12px">${ic('note',70)}</div><div style="font-size:13px;color:var(--md)">${esc(descOf(s))}</div>
 ${m.lyrics?'<b style="font-size:13px;display:block;margin-top:12px">Lyrics</b><div class="lyr">'+esc(m.lyrics)+'</div>':''}`;
 $('#m-dmodal').classList.add('open');$('#m-dclose').onclick=()=>$('#m-dmodal').classList.remove('open')}
$('#m-dmodal').onclick=e=>{if(e.target.id=='m-dmodal')$('#m-dmodal').classList.remove('open')};
// ---- player (centred controls)
function step(d){if(!view.length)return;let i=view.findIndex(s=>s.url===playing);
 i=shuf?Math.floor(Math.random()*view.length):(i<0?0:(i+d+view.length)%view.length);const s=view[i];sel=s.url;playing=null;play(s);renderList()}
$('#p-play').onclick=()=>{if(A.src)A.paused?A.play():A.pause();else if(view[0]){sel=view[0].url;play(view[0]);renderList()}};
$('#p-prev').onclick=()=>step(-1);$('#p-next').onclick=()=>step(1);
$('#p-shuf').onclick=()=>{shuf=!shuf;$('#p-shuf').classList.toggle('on',shuf)};$('#p-rep').onclick=()=>{rep=!rep;$('#p-rep').classList.toggle('on',rep)};
A.onplay=A.onpause=()=>{$('#p-play').innerHTML=ic(A.paused?'play':'pause',20);renderList()};
A.ontimeupdate=()=>{$('#p-cur').textContent=fmt(A.currentTime);$('#p-dur').textContent=fmt(A.duration);if(A.duration)$('#p-seek').value=A.currentTime/A.duration*1000};
A.onended=()=>{if(rep){A.currentTime=0;A.play()}else step(1)};
$('#p-seek').oninput=e=>{if(A.duration)A.currentTime=e.target.value/1000*A.duration};
$('#p-vol').oninput=e=>A.volume=e.target.value/100;
// ---- create
function done(msg,err){const p=$('#m-prog');p.style.display=msg?'block':'none';p.innerHTML=err?`<span style="color:#f87171">${esc(msg)}</span>`:esc(msg||'');busy=false;$('#m-go').disabled=false;pend=null;renderList()}
async function create(){
 if(busy)return;if(!st.running){alert('Start the music engine first (top right of My Songs).');return}
 const simple=mode=='simple';const prompt=(simple?$('#m-desc').value:$('#m-prompt').value).trim();
 const inst=simple?$('#m-inst2').checked:$('#m-inst').checked;let lyrics=simple?'':$('#m-lyrics').value;
 const k=aud?aud.kind:'create';
 if(!prompt&&(k=='create'||k=='style')){alert(simple?'Describe the song first.':'Add a style first, for example "warm acoustic pop, female singer".');return}
 busy=true;$('#m-go').disabled=true;const pr=$('#m-prog');pr.style.display='block';pr.textContent='Starting...';
 if(simple&&!inst&&(st.busy_apps||[]).includes('LM Studio')){pr.textContent='Writing lyrics...';const r=await J('/api/music/lyrics',{idea:prompt,language:$('#m-lang').selectedOptions[0].text});if(r.ok)lyrics=r.lyrics}
 const title=simple?'':$('#m-title').value;
 const body={mode:k,prompt,lyrics,instrumental:inst,duration:+$('#m-len').value,language:$('#m-lang').value,steps:+$('#m-q').value,count:+$('#m-n').value,seed:$('#m-seed').value,
  title,bpm:$('#m-bpm').value,key:$('#m-key').value,guidance:+$('#m-g').value,ref:aud?aud.ref:null,strength:aud?aud.strength/100:.6,start:aud?aud.start:0,end:aud?aud.end:-1};
 const mname=((cur().name||'').split(' ')[0]||'').toUpperCase();
 const r=await J('/api/music/generate',body);if(!r.ok){done(r.error||'Something went wrong.',true);return}
 const t0=Date.now(),label=title||prompt.slice(0,40);pend='Making "'+esc(label)+'"...';renderList();
 timer=setInterval(async()=>{const j=await J('/api/music/job?id='+encodeURIComponent(r.job)),s=Math.round((Date.now()-t0)/1000);
  if(j.state=='done'){clearInterval(timer);j.files.forEach(f=>LS.set('musicMeta',f.name,{title,style:prompt,lyrics:inst?'':lyrics,model:mname}));
   await loadSongs();const s0=songs.find(x=>x.url===j.files[0].url);if(s0){sel=s0.url;playing=null;play(s0)}done('Done in '+s+' seconds.')}
  else if(j.state=='failed'||j.ok===false){clearInterval(timer);done(j.error||'It did not work.',true)}
  else{pend='Making "'+esc(label)+'"... '+s+' sec';renderList();pr.textContent='Keep this page open while your music is made.'}},3000)}
$('#m-go').onclick=create;
const _show=window.show;window.show=function(t){_show(t);document.body.classList.toggle('music-on',t=='music');if(t=='music'){fit();status();loadModels();loadSongs()}};
setInterval(()=>{if($('#music').classList.contains('on')&&!busy)status()},4000);
})();
