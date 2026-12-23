// Gallery tab + big viewer (used by the Gallery and by the Create page results).
(function(){
const svg=p=>'<svg viewBox="0 0 24 24">'+p+'</svg>';
const IC={image:svg('<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M21 16l-5-5-8 9"/>'),
 video:svg('<rect x="3" y="5" width="13" height="14" rx="2"/><path d="M16 10l5-3v10l-5-3z"/>'),
 '3d':svg('<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M12 12l8-4.5M12 12v9M12 12L4 7.5"/>'),
 audio:svg('<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>'),
 play:'<svg viewBox="0 0 24 24"><path d="M8 5v14l11-7z" fill="currentColor"/></svg>'};
const SUP=/\.(glb|gltf|obj|ply|stl|fbx|dae)$/i;
const esc=s=>String(s||'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const fmtSize=b=>b>1e6?(b/1e6).toFixed(1)+' MB':Math.max(1,Math.round(b/1e3))+' KB';
const fmtDate=t=>{const d=new Date(t*1000),n=new Date(),hm=d.toLocaleTimeString([], {hour:'2-digit',minute:'2-digit'});
 return d.toDateString()==n.toDateString()?'Today, '+hm:d.toLocaleDateString([], {day:'numeric',month:'short',year:'numeric'})+', '+hm};
const GL={Images:'Picture',Videos:'Video','3D_Models':'3D model',Recordings:'Recording',Exports:'Export',Audio:'Music'};
const dayLabel=d=>{const t=new Date(),pad=n=>String(n).padStart(2,'0'),iso=x=>x.getFullYear()+'-'+pad(x.getMonth()+1)+'-'+pad(x.getDate()),y=new Date(t-864e5);return d==iso(t)?'Today':d==iso(y)?'Yesterday':new Date(d+'T00:00:00').toLocaleDateString([],{day:'numeric',month:'long',year:'numeric'})};
const label={image:'Picture',video:'Video','3d':'3D model',audio:'Music'};
document.querySelector('[data-t=templates]').insertAdjacentHTML('afterend','<button data-t="gallery">Gallery</button>');
document.querySelector('main').insertAdjacentHTML('afterbegin',`<section id="gallery">
<div class="ghead"><h2>Gallery</h2><div class="gtools"><input id="gq" class="gq" placeholder="Search descriptions..."><select id="gsort"><option value="new">Newest</option><option value="old">Oldest</option><option value="big">Largest</option></select>
<button class="btn alt" id="gsel">Select</button><button class="btn alt" id="grefresh">Refresh</button><button class="btn alt" id="gopen1">Outputs folder</button><button class="btn alt" id="gtrash">Trash</button></div></div>
<div class="chips" id="gchips"></div>
<div class="gbulk" id="gbulk" style="display:none"><span id="gcount">0 selected</span><button class="btn alt" id="gall">Select all</button><button class="btn danger" id="gdel">Delete selected</button><button class="btn alt" id="gcancel">Cancel</button></div>
<div class="gsplit"><div class="gleft"><div class="ggrid" id="glist"></div><div style="text-align:center;margin:18px 0"><button class="btn alt" id="gmore" style="display:none">Show more</button></div></div>
<div class="gright" id="gview"><div class="gempty"><b>Preview</b><span>Click an item on the left to see it here.</span></div></div></div></section>`);
document.body.insertAdjacentHTML('beforeend',`<div id="viewer" class="viewer" aria-hidden="true"><button class="vnav vprev" id="vprev" title="Previous">&#8249;</button>
<div class="vbox"><button class="vclose" id="vclose" title="Close">&times;</button><div class="vmedia" id="vmedia"></div><div class="vside" id="vside"></div></div>
<button class="vnav vnext" id="vnext" title="Next">&#8250;</button></div>`);
const FILT=[['all','All'],['fav','Favorites'],['image','Pictures'],['video','Videos'],['3d','3D models'],['audio','Music'],['clips','Recordings']];
let items=[],filter='all',shown=60,vItems=[],vIdx=0,mvLoaded=false,selMode=false,picked=new Set(),cur=null,sortBy='new',q='';
const match=(i,k)=>k=='all'||(k=='fav'?i.fav:k=='clips'?(i.group=='Recordings'||i.group=='Exports'):i.kind==k);
const vis=()=>{let l=items.filter(i=>match(i,filter)&&(!q||((i.prompt||'')+' '+i.name+' '+(i.template||'')).toLowerCase().includes(q)));
 if(sortBy=='old')l=l.slice().sort((a,b)=>a.time-b.time);else if(sortBy=='big')l=l.slice().sort((a,b)=>b.size-a.size);return l};
const TH=(()=>{try{return JSON.parse(localStorage.getItem('ai3dthumbs')||'{}')}catch(e){return {}}})();const tkey=i=>i.name+'|'+i.size+'|'+Math.round(i.time);
function thumb(i){
 if(i.kind=='image')return `<img src="${i.url}" loading="lazy" alt="${esc(i.name)}">`;
 if(i.kind=='video')return `<video src="${i.url}#t=0.5" muted preload="metadata"></video><span class="gplay">${IC.play}</span>`;
 if(i.kind=='audio')return `<div class="g3d">${IC.audio}<span>${esc(i.name.split('.').pop().toUpperCase())} song</span></div><span class="gplay">${IC.play}</span>`;
 if(TH[tkey(i)]&&TH[tkey(i)]!='fail')return `<img src="${TH[tkey(i)]}" alt="${esc(i.name)}">`;
 return `<div class="g3d">${IC['3d']}<span>${esc(i.name.split('.').pop().toUpperCase())} file</span></div>`}
function render(){
 const list=vis();
 gchips.innerHTML=FILT.map(([k,t])=>{const n=items.filter(i=>match(i,k)).length;
  return `<button class="chip ${filter==k?'on':''}" data-f="${k}">${t} <b>${n}</b></button>`}).join('');
 gbulk.style.display=selMode?'flex':'none';gcount.textContent=picked.size+' selected';gsel.classList.toggle('on',selMode);
 if(!list.length){glist.innerHTML=`<div class="gempty">${IC.image}<b>Nothing here</b><span>Create something, or change the filter.</span></div>`;gmore.style.display='none';return}
 let lastDay='';glist.innerHTML=list.slice(0,shown).map((i,n)=>((sortBy=='new'&&i.date!=lastDay)?(lastDay=i.date,`<h3 class="gday">${dayLabel(i.date)}</h3>`):'')+`<div class="gcard ${cur&&cur.rel==i.rel?'sel':''} ${picked.has(i.rel)?'pk':''}" data-n="${n}" data-rel="${esc(i.rel)}"><div class="gthumb">${thumb(i)}<span class="gbadge">${GL[i.group]||label[i.kind]}</span>
  ${selMode?`<span class="gchk">${picked.has(i.rel)?'&#10003;':''}</span>`:''}<button class="gstar ${i.fav?'on':''}" data-fav="${esc(i.rel)}" title="Favorite">${i.fav?'&#9733;':'&#9734;'}</button></div>
  <div class="gcap"><b>${esc(i.prompt||i.template||i.name)}</b><span>${fmtDate(i.time)}</span></div></div>`).join('');
 gmore.style.display=list.length>shown?'':'none';queueThumbs()}
let tq=[],tbusy=false,tfail=new Set();
function queueThumbs(){tq=items.filter(i=>i.kind=='3d'&&SUP.test(i.name)&&!TH[tkey(i)]&&!tfail.has(tkey(i)));runT()}
function runT(){if(tbusy||!tq.length)return;tbusy=true;const i=tq.shift(),k=tkey(i);
 const f=document.createElement('iframe');f.className='thumbframe';f.src='/viewer3d.html?thumb=1&src='+encodeURIComponent(i.url)+'&name='+encodeURIComponent(i.name);
 const done=ok=>{clearTimeout(to);window.removeEventListener('message',h);f.remove();tbusy=false;if(!ok)tfail.add(k);render()};
 const h=e=>{const d=e.data||{};if(d.source!='viewer3d'||d.name!=i.name)return;
  if(d.type=='thumb'){TH[k]=d.data;try{localStorage.setItem('ai3dthumbs',JSON.stringify(TH))}catch(x){}done(true)}else if(d.type=='loaded'&&!d.ok)done(false)};
 const to=setTimeout(()=>done(false),25000);window.addEventListener('message',h);document.body.appendChild(f)}
async function load(){try{items=await (await fetch('/api/gallery')).json();if(cur)cur=items.find(x=>x.rel==cur.rel)||null;render()}catch(e){glist.innerHTML='<div class="gempty"><b>Could not load the gallery</b><span>Please restart the portal with Launch_Local_AI_Studio.bat.</span></div>'}}
gchips.onclick=e=>{const b=e.target.closest('[data-f]');if(b){filter=b.dataset.f;shown=60;render()}};
gmore.onclick=()=>{shown+=60;render()};grefresh.onclick=load;
gopen1.onclick=()=>fetch('/api/gallery/open/out',{method:'POST',body:'{}'});
glist.onclick=async e=>{
 const st=e.target.closest('[data-fav]');if(st){e.stopPropagation();const rel=st.dataset.fav,it=items.find(x=>x.rel==rel);if(it){it.fav=!it.fav;
   fetch('/api/gallery/fav',{method:'POST',body:JSON.stringify({rel,on:it.fav})});render();if(cur&&cur.rel==rel)paint(it)}return}
 const c=e.target.closest('.gcard');if(!c)return;const it=vis()[+c.dataset.n];if(!it)return;
 if(selMode){picked.has(it.rel)?picked.delete(it.rel):picked.add(it.rel);render();return}
 cur=it;render();paint(it)};
glist.ondblclick=e=>{const c=e.target.closest('.gcard');if(c&&!selMode)openViewer(vis(),+c.dataset.n)};
gq.oninput=()=>{q=gq.value.trim().toLowerCase();shown=60;render()};gsort.onchange=()=>{sortBy=gsort.value;render()};
gsel.onclick=()=>{selMode=!selMode;picked.clear();render()};gcancel.onclick=()=>{selMode=false;picked.clear();render()};
gall.onclick=()=>{vis().forEach(i=>picked.add(i.rel));render()};
gtrash.onclick=()=>fetch('/api/gallery/open/trash',{method:'POST',body:'{}'});
async function delRels(rels){if(!rels.length)return;
 if(!confirm('Move '+rels.length+' item'+(rels.length>1?'s':'')+' to the Trash folder? You can still get them back from there.'))return;
 const r=await (await fetch('/api/gallery/delete',{method:'POST',body:JSON.stringify({rels})})).json();
 if(cur&&rels.includes(cur.rel)){cur=null;gview.innerHTML='<div class="gempty"><b>Preview</b><span>Click an item on the left to see it here.</span></div>'}
 picked.clear();selMode=false;await load()}
gdel.onclick=()=>delRels([...picked]);
function loadMV(){if(mvLoaded)return;mvLoaded=true;const s=document.createElement('script');s.type='module';
 s.src='https://ajax.googleapis.com/ajax/libs/model-viewer/3.5.0/model-viewer.min.js';document.head.appendChild(s)}
function mediaFor(i){let m;
 if(i.kind=='image')m=`<img src="${i.url}" alt="${esc(i.name)}">`;
 else if(i.kind=='video')m=`<video src="${i.url}" controls autoplay loop></video>`;
 else if(i.kind=='audio')m=`<div class="g3d big">${IC.audio}<b>${esc(i.prompt||i.name)}</b><audio src="${i.url}" controls autoplay style="width:min(420px,90%);margin-top:14px"></audio></div>`;
 else if(SUP.test(i.name))m=`<iframe class="v3d" src="/viewer3d.html?src=${encodeURIComponent(i.url)}&name=${encodeURIComponent(i.name)}" title="3D viewer" allow="fullscreen"></iframe>`;
 else m=`<div class="g3d big">${IC['3d']}<b>${esc(i.name)}</b><span>A preview is not available for this file type. Download it and open it in Blender (File, then Import).</span></div>`;
 return m}
function paint(i){
 gview.innerHTML=`<div class="gmedia">${mediaFor(i)}</div><div class="gdet"><h3>${esc(i.template||(i.group=='Recordings'?'Screen recording':i.group=='Exports'?'Exported video':label[i.kind]))}</h3>
 ${i.prompt?`<p class="vprompt">${esc(i.prompt)}</p>`:''}
 <dl><dt>Created</dt><dd>${fmtDate(i.time)}</dd><dt>File</dt><dd>${esc(i.name)}</dd><dt>Size</dt><dd>${fmtSize(i.size||0)}</dd>${i.seed?`<dt>Random number</dt><dd>${i.seed}</dd>`:''}</dl>
 <div class="vact"><a class="btn" href="${i.url}" download="${esc(i.name)}">Download</a><button class="btn alt" id="gfull">Full screen</button>
 ${i.prompt?'<button class="btn alt" id="gcopy">Copy description</button>':''}${(i.preset&&window.studioReuse)?'<button class="btn alt" id="gagain">Make it again</button>':''}
 ${(i.kind=='image'&&window.studioTo3d)?'<button class="btn alt" id="g3d">Make 3D model</button>':''}
 <button class="btn alt" id="gfav">${i.fav?'&#9733; Favorited':'&#9734; Favorite'}</button><button class="btn danger" id="gdelone">Delete</button></div></div>`;
 const $=id=>gview.querySelector('#'+id);
 $('gfull').onclick=()=>{const l=vis();openViewer(l,Math.max(0,l.findIndex(x=>x.rel==i.rel)))};
 if($('gcopy'))$('gcopy').onclick=()=>{navigator.clipboard.writeText(i.prompt);$('gcopy').textContent='Copied'};
 if($('gagain'))$('gagain').onclick=()=>window.studioReuse(i.preset,i.prompt);
 if($('g3d'))$('g3d').onclick=()=>window.studioTo3d(i.url);
 $('gfav').onclick=()=>{i.fav=!i.fav;fetch('/api/gallery/fav',{method:'POST',body:JSON.stringify({rel:i.rel,on:i.fav})});paint(i);render()};
 $('gdelone').onclick=()=>delRels([i.rel])}
function showV(){const i=vItems[vIdx];if(!i)return;let m;
 if(i.kind=='image')m=`<img src="${i.url}" alt="${esc(i.name)}">`;
 else if(i.kind=='video')m=`<video src="${i.url}" controls autoplay loop></video>`;
 else if(i.kind=='audio')m=`<div class="g3d big">${IC.audio}<b>${esc(i.prompt||i.name)}</b><audio src="${i.url}" controls autoplay style="width:min(420px,90%);margin-top:14px"></audio></div>`;
 else if(SUP.test(i.name)){m=`<iframe class="v3d" src="/viewer3d.html?src=${encodeURIComponent(i.url)}&name=${encodeURIComponent(i.name)}" title="3D viewer" allow="fullscreen"></iframe>`}
 else m=`<div class="g3d big">${IC['3d']}<b>${esc(i.name)}</b><span>A preview is not available for this file type. Download it and open it in Blender (File, then Import).</span></div>`;
 vmedia.innerHTML=m;
 vside.innerHTML=`<h3>${esc(i.template||(i.group=='Recordings'?'Screen recording':i.group=='Exports'?'Exported video':label[i.kind]))}</h3>
 ${i.prompt?`<h4>Description used</h4><p class="vprompt">${esc(i.prompt)}</p>`:''}
 <h4>Details</h4><dl><dt>Created</dt><dd>${fmtDate(i.time)}</dd><dt>File</dt><dd>${esc(i.name)}</dd><dt>Size</dt><dd>${fmtSize(i.size||0)}</dd>${i.seed?`<dt>Random number</dt><dd>${i.seed}</dd>`:''}</dl>
 <div class="vact"><a class="btn" href="${i.url}" download="${esc(i.name)}">Download</a><a class="btn alt" href="${i.url}" target="_blank">Open in new tab</a>
 ${i.prompt?'<button class="btn alt" id="vcopy">Copy description</button>':''}${(i.preset&&window.studioReuse)?'<button class="btn alt" id="vagain">Make it again</button>':''}</div>
 <p class="tip">${vIdx+1} of ${vItems.length}. Use the arrow keys to move between items.</p>`;
 const c=document.getElementById('vcopy');if(c)c.onclick=()=>{navigator.clipboard.writeText(i.prompt);c.textContent='Copied'};
 const a=document.getElementById('vagain');if(a)a.onclick=()=>{closeV();window.studioReuse(i.preset,i.prompt)};
 vprev.style.visibility=vIdx>0?'visible':'hidden';vnext.style.visibility=vIdx<vItems.length-1?'visible':'hidden'}
window.openViewer=(list,idx)=>{vItems=list;vIdx=idx;viewer.classList.add('on');viewer.setAttribute('aria-hidden','false');document.body.style.overflow='hidden';showV()};
function closeV(){viewer.classList.remove('on');viewer.setAttribute('aria-hidden','true');vmedia.innerHTML='';document.body.style.overflow=''}
vclose.onclick=closeV;viewer.onclick=e=>{if(e.target==viewer)closeV()};
vprev.onclick=()=>{if(vIdx>0){vIdx--;showV()}};vnext.onclick=()=>{if(vIdx<vItems.length-1){vIdx++;showV()}};
document.addEventListener('keydown',e=>{if(!viewer.classList.contains('on'))return;
 if(e.key=='Escape')closeV();else if(e.key=='ArrowLeft')vprev.onclick();else if(e.key=='ArrowRight')vnext.onclick()});
const _show=window.show;window.show=function(t){_show(t);if(t=='gallery')load()};
setInterval(()=>{if(document.getElementById('gallery').classList.contains('on')&&!viewer.classList.contains('on')&&!selMode)load()},20000);
load();
})();
