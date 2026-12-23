// Create page + Templates page (with an "i" button that explains the steps of each template).
(function(){
const I={image:'<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M21 16l-5-5-8 9"/></svg>',
 video:'<svg viewBox="0 0 24 24"><rect x="3" y="5" width="13" height="14" rx="2"/><path d="M16 10l5-3v10l-5-3z"/></svg>',
 '3d':'<svg viewBox="0 0 24 24"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M12 12l8-4.5M12 12v9M12 12L4 7.5"/></svg>'};
const MESH=/\.(glb|gltf|obj|ply|stl|fbx|dae)$/i;
const tabs=document.querySelector('#tabs');
tabs.insertAdjacentHTML('afterbegin','<button data-t="templates">Templates</button>');
tabs.insertAdjacentHTML('afterbegin','<button data-t="studio">Create</button>');
const main=document.querySelector('main');
main.insertAdjacentHTML('afterbegin',`<section id="templates"><h2>Templates</h2>
<p class="tip" style="margin:-6px 0 8px">Ready-made recipes. Press the <b>i</b> button on a card to see how it works, step by step.</p><div id="tplist"></div></section>`);
main.insertAdjacentHTML('afterbegin',`<section id="studio">
<h2>What would you like to create?</h2>
<h3 class="st">Template</h3>
<div class="cur" id="stcur"><span id="stcuri"></span><div class="curt"><b id="stcurt"></b><span id="stcurn"></span></div>
 <button class="info" id="stinfo" title="How to use this template">i</button><button class="btn alt" id="stchg">Change template</button></div>
<h3 class="st" id="stdesc">Describe your idea</h3>
<textarea id="stprompt" placeholder="Example: a red sports car driving on a mountain road at sunset, realistic photo"></textarea>
<div id="stimgrow" style="display:none;margin-top:10px"><label class="tip">Choose a picture: </label><input type="file" id="stimg" accept="image/*"></div>
<div id="stopts"></div>
<details><summary>More options (size, quality, length)</summary>
<div class="adv">
<div id="stsizew"><label>Width (pixels)</label><input id="stw" type="number" step="32"></div>
<div id="stsizeh"><label>Height (pixels)</label><input id="sth" type="number" step="32"></div>
<div id="stsw"><label>Quality steps</label><input id="sts" type="number"><small>More steps looks better but takes longer.</small></div>
<div id="stlenw"><label>Video length (frames)</label><input id="stl" type="number" step="4"><small>24 frames is about 1 second.</small></div>
<div><label>Random number (optional)</label><input id="stseed" type="number"><small>Leave empty to get something new each time.</small></div>
</div>
<div style="margin-top:12px" id="stnegw"><label class="tip">Things to avoid in the video (optional)</label>
<input id="stneg" placeholder="Example: blurry, text, watermark" style="width:100%;margin-top:4px"></div></details>
<label class="chk" id="stdraftw"><input type="checkbox" id="stdraft" checked><span>Quick draft first, then upgrade the ones I like</span></label>
<button class="btn go" id="stgo"><svg viewBox="0 0 24 24"><path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/></svg><span>Create</span></button>
<div class="bar" id="stbar"><i></i></div><div id="stmsg"></div><div class="res" id="stres"></div></section>`);
document.body.insertAdjacentHTML('beforeend',`<div id="minfo" class="modal" aria-hidden="true"><div class="mbox" role="dialog" aria-modal="true">
<button class="mclose" id="mclose" title="Close">&times;</button><div id="mbody"></div></div></div>`);
let presets=[],cur=null;
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),J=(u,b)=>fetch(u,b?{method:'POST',body:JSON.stringify(b)}:{}).then(r=>r.json());
const msg=(t,c)=>{const e=document.getElementById('stmsg');e.textContent=t;e.className=c||''};
const busy=on=>{document.getElementById('stbar').classList.toggle('on',on);document.getElementById('stgo').disabled=on;
 document.querySelector('#stgo span').textContent=on?'Working...':'Create'};
const byId=id=>presets.find(p=>p.id==id);
function openInfo(id){const p=byId(id);if(!p)return;const f=p.info||{};
 mbody.innerHTML=`<div class="mhead">${I[p.kind]}<div><h3>${p.title}</h3><span>Made with ${p.model}</span></div></div>
 <p class="msum">${f.summary||''}</p><h4>How to use it</h4><ol>${(f.steps||[]).map(s=>`<li>${s}</li>`).join('')}</ol>
 ${f.tips?`<h4>Good to know</h4><ul>${f.tips.map(s=>`<li>${s}</li>`).join('')}</ul>`:''}
 ${p.available?`<button class="btn" id="muse">Use this template</button>`:`<p class="tip">This template is still being set up.</p>`}`;
 minfo.classList.add('on');minfo.setAttribute('aria-hidden','false');
 const u=document.getElementById('muse');if(u)u.onclick=()=>{closeInfo();useTpl(id)};}
function closeInfo(){minfo.classList.remove('on');minfo.setAttribute('aria-hidden','true')}
mclose.onclick=closeInfo;minfo.onclick=e=>{if(e.target==minfo)closeInfo()};
document.addEventListener('keydown',e=>{if(e.key=='Escape')closeInfo()});
function renderTemplates(){const groups=[...new Set(presets.filter(p=>!p.hidden).map(p=>p.group))];
 tplist.innerHTML=groups.map(g=>`<h3 class="st">${g}</h3><div class="tgrid">`+presets.filter(p=>!p.hidden&&p.group==g).map(p=>`
 <div class="tc ${p.available?'':'off'}"><div class="tctop"><span class="tci">${I[p.kind]}</span><button class="info" data-info="${p.id}" title="How to use this template">i</button></div>
 <b>${p.title}</b><span class="model">${p.model}</span><p>${p.note}</p>
 ${p.available?`<button class="btn" data-use="${p.id}">Use this template</button>`:`<span class="soon">Being set up</span>`}</div>`).join('')+'</div>').join('');}
tplist.onclick=e=>{const i=e.target.closest('[data-info]'),u=e.target.closest('[data-use]');
 if(i)openInfo(i.dataset.info);else if(u)useTpl(u.dataset.use)};
function pick(id){cur=byId(id);const d=cur.defaults||{};
 stcuri.innerHTML=I[cur.kind];stcurt.textContent=cur.title;stcurn.textContent=cur.note;
 stw.value=d.width||'';sth.value=d.height||'';sts.value=d.steps||'';stl.value=d.length||'';
 stsizew.style.display=stsizeh.style.display=d.width?'':'none';stsw.style.display=d.steps?'':'none';
 stlenw.style.display=d.length?'':'none';stnegw.style.display=cur.kind=='video'?'':'none';
 stimgrow.style.display=cur.needs_image?'':'none';stdraftw.style.display=cur.draft?'':'none';stprompt.style.display=cur.no_prompt?'none':'';
 Object.assign(OPT,{style:-1,shape:0,n:1,q:1,secs:1,detail:1});renderOpts();stdesc.textContent=cur.kind=='3d'?'Describe the object, or choose a picture':cur.no_prompt?'Choose your picture':(cur.needs_image?'Choose a picture and describe the movement':'Describe your idea');}
function useTpl(id){pick(id);show('studio')}
stinfo.onclick=()=>openInfo(cur.id);stchg.onclick=()=>show('templates');
J('/api/studio/presets').then(p=>{presets=p;renderTemplates();pick((p.find(x=>x.available&&!x.hidden)||p[0]).id)});
async function ensureComfy(){
 const st=await J('/api/status');if(st.apps.comfyui.running)return true;
 msg('Starting the image engine (ComfyUI). This takes about 30 seconds...');await J('/api/launch/comfyui',{});
 for(let i=0;i<160;i++){await sleep(1500);const s=(await J('/api/launchstate')).comfyui||{};
  if(['ready','warming','done'].includes(s.phase))return true;
  if(s.phase=='failed'){msg('The image engine could not start: '+s.msg,'err');return false}}
 msg('The image engine took too long to start. Please try again.','err');return false;}
const UP={};let upN=0;
function badge(c){if(!c)return '';return `<div class="meta"><span class="badge ${c.draft?'dr':'fn'}">${c.draft?'Draft':'Final quality'}</span>${c.draft&&c.up?`<button class="btn up" data-up="${c.id}">Upgrade to final quality</button>`:''}</div>`}
function card(u,c){const fn=decodeURIComponent(u.split('?')[0].split('/').pop());
 if(MESH.test(fn))return `<div class="rc">${/\.(glb|gltf|obj|ply|stl|fbx|dae)$/i.test(fn)?`<iframe class="v3d inline" src="/viewer3d.html?src=${encodeURIComponent(u)}&name=${encodeURIComponent(fn)}" title="3D preview"></iframe>`:`<div class="mesh">${I['3d']}<b>${fn}</b></div>`}<div class="meta"><span>3D model ready</span><a href="${u}" download="${fn}">Download 3D file</a></div>
  <div class="meta"><span>Next step: open Blender, then File, Import.</span></div>${badge(c)}</div>`;
 const v=/\.(mp4|webm)$/i.test(fn);
 return `<div class="rc">${v?`<video src="${u}" controls loop autoplay muted></video>`:`<img src="${u}" alt="Result">`}<div class="meta"><span>${(c&&c.title)||cur.title}</span><a href="${u}" target="_blank">Open full size</a></div>${v?'':`<div class="meta"><button class="btn up" data-3d="${u}">Make 3D model from this</button></div>`}${badge(c)}</div>`}
async function runJob(pr,o,label){
 const r=await J('/api/studio/generate',Object.assign({preset:pr.id},o));
 if(!r.ok){msg('Something went wrong: '+r.error,'err');return null}
 const t0=Date.now();
 for(;;){await sleep(2000);const s=await J('/api/studio/status/'+r.id),sec=Math.round((Date.now()-t0)/1000);
  if(s.state=='done'){msg(`${label} finished in ${sec} seconds.`,'ok');return {files:s.files,seed:r.seed}}
  if(s.state=='error'){msg('The model reported a problem: '+s.msg,'err');return null}
  msg(`${label}: `+(s.state=='queued'?'waiting in line... ':'working... ')+sec+' seconds. The first run is slower because the model has to load.')}}
const b64=blob=>new Promise(r=>{const fr=new FileReader();fr.onload=()=>r(fr.result.split(',')[1]);fr.readAsDataURL(blob)});
const OPT={style:-1,shape:0,n:1,q:1,secs:1,detail:1,nobg:true};
const STY={image:[['Photo','realistic photo, natural light, highly detailed'],['Cinematic','cinematic lighting, film still, dramatic mood, shallow depth of field'],
 ['Ghibli-style','hand-painted anime film style, soft watercolor backgrounds, gentle pastel colors, whimsical, studio ghibli inspired'],['Anime','anime style, clean line art, vibrant colors, cel shading'],
 ['Pixar-style 3D','3D animated movie style, cute stylized characters, soft global illumination, smooth shading, pixar inspired'],['Watercolor','watercolor painting, soft washes, paper texture'],
 ['Oil painting','oil painting, visible brush strokes, rich color'],['Pixel art','pixel art, 16-bit game style, limited palette'],['Cyberpunk','cyberpunk city, neon lights, rain, futuristic, high contrast'],
 ['Fantasy art','epic fantasy concept art, dramatic lighting, highly detailed'],['Comic book','comic book style, bold ink outlines, halftone shading'],['Sketch','pencil sketch, hand drawn, cross hatching'],
 ['Product shot','professional product photo, studio lighting, clean background'],['Isometric','isometric 3D illustration, clean, soft colors'],['Low poly','low poly 3D render, flat shaded, minimal'],['Illustration','digital illustration, painterly, detailed']],
 video:[['Slow zoom','slow zoom in'],['Pan','camera pans slowly sideways'],['Orbit','camera slowly orbits around the subject'],['Handheld','handheld camera, natural motion'],['Static','static camera, subtle movement'],
 ['Drone shot','aerial drone shot, smooth forward motion'],['Cinematic','cinematic film look, dramatic lighting, smooth camera'],['Anime','anime style animation, vibrant colors'],['Ghibli-style','hand-painted anime film style, gentle motion, soft pastel colors'],['Timelapse','timelapse, fast moving clouds and light']],
 '3d':[['Prop','game prop'],['Vehicle','vehicle'],['Building','small building'],['Character','stylized character, T-pose'],['Furniture','furniture piece']]};
const SHP={image:[['Square',768,768],['Portrait',672,896],['Landscape',896,672],['Wide 16:9',960,544],['Tall 9:16',544,960]],video:[['Wide 16:9',640,352],['Tall 9:16',352,640],['Square',480,480]]};
const LEN=[['1 sec',25],['1.5 sec',33],['2 sec',49]],QN=['Fast','Balanced','Best'],DET=[['Draft',256],['Standard',384],['High',512]];
function renderOpts(){if(!cur)return;const k=cur.kind;
 const row=(t,items,key,hint)=>`<div class="orow"><label>${t}</label><div class="chips">${items.map((x,i)=>`<button type="button" class="chip ${(key=='model'?(mods[i]&&mods[i].id==cur.id):OPT[key]===i)?'on':''}" data-o="${key}" data-i="${i}">${x}</button>`).join('')}</div>${hint?`<small class="tip">${hint}</small>`:''}</div>`;
 const mods=presets.filter(x=>x.kind==k&&!x.hidden&&x.available);let h=mods.length>1?row('Model',mods.map(x=>x.model+': '+x.title),'model'):'';
 if(k=='image')h+=row('Style',STY.image.map(x=>x[0]),'style')+row('Shape',SHP.image.map(x=>x[0]),'shape')+row('Versions',['1','2','3','4'],'n')+row('Quality',QN,'q');
 if(k=='video')h+=row('Camera',STY.video.map(x=>x[0]),'style')+row('Shape',SHP.video.map(x=>x[0]),'shape')+row('Length',LEN.map(x=>x[0]),'secs')+row('Quality',QN,'q');
 if(k=='3d')h+=row('Object type (when drawn from words)',STY['3d'].map(x=>x[0]),'style')+row('Detail',DET.map(x=>x[0]),'detail','Higher detail takes longer.')+`<label class="chk"><input type="checkbox" id="stnobg" ${OPT.nobg?'checked':''}><span>Remove the background automatically (better shapes)</span></label>`;
 stopts.innerHTML=h;}
stopts.onclick=e=>{const c=e.target.closest('[data-o]');if(!c)return;const k=c.dataset.o,i=+c.dataset.i;
 if(k=='model'){const m=presets.filter(x=>x.kind==cur.kind&&!x.hidden&&x.available)[i];if(m)pick(m.id);return}if(k=='style')OPT.style=OPT.style===i?-1:i;else if(k=='n')OPT.n=i+1;else OPT[k]=i;renderOpts()};
stopts.onchange=e=>{if(e.target.id=='stnobg')OPT.nobg=e.target.checked};
stw.oninput=sth.oninput=()=>{OPT.shape=-1;renderOpts()};
function fit(w,h,area){const s=Math.sqrt(area/(w*h));return[Math.max(128,Math.round(w*s/32)*32),Math.max(128,Math.round(h*s/32)*32)]}
function params(){const k=cur.kind;let prompt=stprompt.value.trim();
 const st=k=='3d'?null:(STY[k]||[])[OPT.style];if(st)prompt+=(prompt?', ':'')+st[1];
 let w=+stw.value||undefined,h=+sth.value||undefined,steps=+sts.value||undefined,length=+stl.value||undefined;
 const sh=(SHP[k]||[])[OPT.shape];if(sh){w=sh[1];h=sh[2]}
 if(steps)steps=Math.max(2,Math.round(steps*(k=='video'?[.6,1,1.4]:[.5,1,1.5])[OPT.q]));
 if(k=='video')length=LEN[OPT.secs][1];
 return{prompt,negative:stneg.value,width:w,height:h,steps,length,seed:stseed.value}}
async function make3d(P,file,srcUrl){busy(true);
 try{
  if(!await ensureComfy())return;
  let blob=file||null;
  if(!blob&&srcUrl)blob=await (await fetch(srcUrl)).blob();
  if(!blob){if(!P.prompt){msg('Describe the object, or choose a picture.','err');return}
   const sty=(STY['3d'][OPT.style]||['',''])[1];
   msg('Drawing a clean picture of your object first...');
   const r=await runJob(byId('zimage'),{prompt:`${P.prompt}${sty?', '+sty:''}, single object, centered, three-quarter view, plain white background, soft studio lighting, no shadow, highly detailed`,width:640,height:640,steps:8,seed:P.seed},'Picture');
   if(!r)return;
   stres.insertAdjacentHTML('afterbegin',card(r.files[0],{title:'Picture for your 3D model'}));
   blob=await (await fetch(r.files[0])).blob()}
  msg(OPT.nobg?'Removing the background...':'Uploading...');
  const u=await J('/api/studio/upload',{name:'object.png',data:await b64(blob),rembg:OPT.nobg});
  if(!u.ok){msg('Upload failed: '+u.error,'err');return}
  const pr=byId('model3d'),res=await runJob(pr,{image:u.name,seed:P.seed,geometry_resolution:DET[OPT.detail][1]},'3D model');
  if(res){const id='u'+(++upN);UP[id]={pr,image:u.name,seed:res.seed};
   stres.insertAdjacentHTML('afterbegin',res.files.map(f=>card(f,{draft:OPT.detail<2,up:OPT.detail<2&&pr.upgrade,id})).join(''))}
 }catch(e){msg('Something went wrong: '+e,'err')}
 finally{busy(false)}}
stgo.onclick=async()=>{
 if(cur.kind=='3d')return make3d(params(),stimg.files[0]);
 const P=params();
 if(!cur.no_prompt&&!P.prompt){msg('Please describe your idea first.','err');return}
 if(!cur.available){msg('This template is still being set up. Please choose another one.','err');return}
 busy(true);
 try{
  if(!await ensureComfy())return;
  let image;
  if(cur.needs_image){const f=stimg.files[0];if(!f){msg('Please choose a picture first.','err');return}
   msg('Uploading your picture...');const u=await J('/api/studio/upload',{name:f.name,data:await b64(f)});if(!u.ok){msg('Upload failed: '+u.error,'err');return}image=u.name}
  const draft=!!(cur.upgrade&&(cur.draft?stdraft.checked:true));
  const o=Object.assign({},P,{image});
  if(draft&&cur.draft){const dr=cur.draft;if(o.width&&o.height&&dr.width)[o.width,o.height]=fit(o.width,o.height,dr.width*dr.height);if(dr.steps)o.steps=dr.steps;if(dr.length)o.length=dr.length}
  const n=cur.kind=='image'?OPT.n:1;
  for(let i=0;i<n;i++){
   if(i&&o.seed)o.seed=+o.seed+i;
   const res=await runJob(cur,o,n>1?`Version ${i+1} of ${n}`:(draft?'Draft':'Result'));
   if(!res)break;
   const id='u'+(++upN);UP[id]={pr:cur,prompt:P.prompt,seed:res.seed,image,final:Object.assign({},P,{image}),draftUrl:res.files[0]};
   stres.insertAdjacentHTML('afterbegin',res.files.map(f=>card(f,{draft,up:cur.upgrade,id})).join(''))}
 }catch(e){msg('Lost connection to the portal. Please restart the app.','err')}
 finally{busy(false)}};
async function doUpgrade(id){const c=UP[id];if(!c)return;const up=c.pr.upgrade;busy(true);
 try{
  let pr=c.pr,o=Object.assign({},c.final,{seed:c.seed});
  if(up.mode=='highres3d'){pr=c.pr;o={image:c.image,seed:c.seed,geometry_resolution:512}}else if(up.mode=='engine'){pr=byId(up.preset);if(!pr||!pr.available){msg('The 3D upgrade engine is not ready yet.','err');return}o={image:c.image,seed:c.seed,quality:'final'}}
  else{if(!await ensureComfy())return;
   if(up.mode=='hires'){pr=byId(up.preset);msg('Preparing the draft...');
    const blob=await (await fetch(c.draftUrl)).blob(),u=await J('/api/studio/upload',{name:'draft.png',data:await b64(blob)});
    if(!u.ok){msg('Upload failed: '+u.error,'err');return}
    o={prompt:c.prompt,seed:c.seed,image:u.name,scale:up.scale,denoise:up.denoise,steps:up.steps}}}
  const res=await runJob(pr,o,'Upgrade');
  if(res)stres.insertAdjacentHTML('afterbegin',res.files.map(f=>card(f,{draft:false})).join(''))
 }catch(e){msg('Upgrade failed: '+e,'err')}
 finally{busy(false)}}
window.studioTo3d=u=>{pick('model3d');show('studio');make3d(params(),null,u)};
window.studioReuse=(id,pt)=>{const p=byId(id);if(p&&p.available){pick(id);stprompt.value=pt||'';show('studio')}};
stres.onclick=e=>{const t3=e.target.closest('[data-3d]');if(t3){pick('model3d');make3d(params(),null,t3.dataset['3d']);return}const ub=e.target.closest('[data-up]');if(ub){doUpgrade(ub.dataset.up);return}const c=e.target.closest('.rc');if(!c||e.target.closest('a,button'))return;const m=c.querySelector('img,video'),a=c.querySelector('a[download]');
 const url=(m&&m.getAttribute('src'))||(a&&a.getAttribute('href'));if(!url||!window.openViewer)return;
 const name=decodeURIComponent(url.split('/').pop().split('?')[0]);
 openViewer([{url,name,kind:m?(m.tagName=='VIDEO'?'video':'image'):'3d',prompt:'',template:cur.title,preset:'',source:'studio',time:Date.now()/1000,size:0}],0)};
show('studio');
})();
