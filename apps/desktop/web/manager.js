// Model Manager UI
const FR={unet:'Main models',text_encoders:'Text models',vae:'Image decoders (VAE)',checkpoints:'Checkpoints',loras:'Style add-ons (LoRA)',controlnet:'Control models',upscale_models:'Upscalers',diffusion_models:'Diffusion models',lmstudio:'Chat models (LM Studio)'};const lbl=k=>FR[k]||k;
async function loadModels(){
  const [m,c,f,d]=await Promise.all(['/api/models','/api/catalog','/api/folders','/api/downloads'].map(u=>fetch(u).then(r=>r.json())));
  const tbl=(rows,head)=>`<table><tr>${head.map(h=>`<th>${h}</th>`).join('')}</tr>${rows.join('')}</table>`;
  const cat=c.map(x=>`<tr><td>${x.name}</td><td>${lbl(x.folder)}</td><td>${x.gb||''}</td><td>${x.installed?'Installed':
    `<button class="btn" onclick="dl('${x.url}','${x.folder}')">Download</button>`}</td></tr>`);
  const act=d.map(x=>`<tr><td>${x.name}</td><td>${x.state}</td><td>${x.gb}${x.total_gb?' / '+x.total_gb:''} GB</td></tr>`);
  const fl=f.map(k=>`<button class="btn alt" onclick="fetch('/api/openfolder/${k}',{method:'POST'})">${lbl(k)}</button>`).join(' ');
  const list=(a)=>tbl(a.map(x=>`<tr><td>${x.file}</td><td>${x.gb}</td></tr>`),['File','GB']);
  if(!$('#hf'))hfSetup(f);
  $('#mm-add').innerHTML=`
  <h3>Add models</h3>
  <p class="tip">To add a model, copy its file into one of these folders (click a button to open it). It then appears here and in ComfyUI automatically.</p>
  <div class="row" style="flex-wrap:wrap">${fl}</div>
  <h3>Download from a web link</h3>
  <div class="row"><input id="u" placeholder="https://huggingface.co/owner/repo/resolve/main/file.gguf" style="flex:1;padding:7px;background:var(--card);color:var(--tx);border:1px solid var(--line);border-radius:6px">
  <select id="fo" style="padding:7px;background:var(--card);color:var(--tx);border:1px solid var(--line);border-radius:6px">${f.map(k=>`<option value="${k}">${lbl(k)}</option>`).join('')}</select>
  <button class="btn" onclick="dl($('#u').value,$('#fo').value)">Download</button></div>
  <p class="tip">Chat models are saved in their own folders automatically. If a download stops, press Download again and it continues.</p>`;
  $('#mm-rest').innerHTML=`
  ${d.length?'<h3>Downloads</h3>'+tbl(act,['File','Status','Downloaded']):''}
  <h3>Recommended downloads</h3>${tbl(cat,['Model','Type','Size (GB)',''])}
  <h3>Installed - LM Studio</h3>${list(m.lmstudio)}
  <h3>Installed - ComfyUI</h3>${list(m.comfyui)}`;
  if(d.some(x=>x.state=='running')){clearTimeout(window._t);window._t=setTimeout(loadModels,4000)}
}
// Search Hugging Face. Built once, so results survive the list refreshing during downloads.
function hfSetup(folders){
  $('#mods').innerHTML='<div id="mm-add"></div><div id="hf"><h3>Search Hugging Face</h3><div class="row"><input id="hf-q" placeholder="Model name, for example qwen" style="flex:1;padding:7px;background:var(--card);color:var(--tx);border:1px solid var(--line);border-radius:6px"><button class="btn" id="hf-go">Search</button></div><div id="hf-msg" class="tip"></div><div id="hf-list"></div></div><div id="mm-rest"></div>';
  // Names come from the internet, so they are only ever set as text.
  const make=(tag,text,cls)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!=null)e.textContent=text;return e};
  const say=t=>$('#hf-msg').textContent=t,get=u=>fetch(u).then(r=>r.json()).catch(()=>({ok:false,error:'Could not reach the studio.'}));
  async function files(repo,box){
    if(box.childElementCount){box.replaceChildren();return}
    say('Reading the file list...');const r=await get('/api/hf/files?repo='+encodeURIComponent(repo));
    say(!r.ok?r.error:r.files.length?'':'No .gguf or .safetensors files in this repository.');if(!r.ok)return;
    box.replaceChildren(...r.files.map(f=>{const row=make('div',null,'row'),to=make('select'),b=make('button','Download','btn'),name=make('code',f.path+' ('+f.gb+' GB)');
      name.style.flex=1;to.title='Save to';
      to.append(...folders.map(k=>{const o=make('option',lbl(k));o.value=k;return o}));
      to.value=f.path.endsWith('.gguf')?'lmstudio':'checkpoints';
      b.onclick=()=>dl(f.url,to.value);row.append(name,to,b);return row}));
  }
  async function search(){
    const q=$('#hf-q').value.trim();if(!q)return;say('Searching...');
    const r=await get('/api/hf/search?q='+encodeURIComponent(q));
    say(!r.ok?r.error:r.models.length?'':'Nothing found.');
    $('#hf-list').replaceChildren(...(r.models||[]).map(m=>{const wrap=make('div'),box=make('div'),b=make('button',`${m.id}  -  ${m.downloads} downloads, ${m.likes} likes`,'btn alt');
      b.style.cssText='display:block;width:100%;text-align:left;margin:4px 0';b.onclick=()=>files(m.id,box);wrap.append(b,box);return wrap}));
  }
  $('#hf-go').onclick=search;$('#hf-q').onkeydown=e=>{if(e.key=='Enter')search()};
}
async function dl(url,folder){
  if(!url)return;
  const r=await fetch('/api/download',{method:'POST',body:JSON.stringify({url,folder})}).then(r=>r.json());
  if(!r.ok)alert(r.error);setTimeout(loadModels,800);
}

// ---- Launch = start app, wait, pre-load models, open it ----
document.body.insertAdjacentHTML('afterbegin','<div id="ban" style="display:none;padding:8px 20px;background:#1d2a3d;border-bottom:1px solid var(--line)"></div>');
async function open_(k){
  const b=$('#ban');b.style.display='block';b.textContent='Launching '+k+'...';
  await fetch('/api/launch/'+k,{method:'POST'});
  let opened=false;
  for(let i=0;i<400;i++){
    await new Promise(r=>setTimeout(r,1500));
    const s=(await fetch('/api/launchstate').then(r=>r.json()))[k]||{phase:'starting',msg:'Starting...'};
    b.textContent=k+': '+s.msg;
    if(k=='comfyui'&&!opened&&['ready','warming','done'].includes(s.phase)){opened=true;show('image');$('#cf').src='http://127.0.0.1:8188';}
    if(s.phase=='done'||s.phase=='failed'){b.style.background=s.phase=='done'?'#173b25':'#4a1d1d';status();setTimeout(()=>b.style.display='none',8000);break;}
  }
}

// ---- v2: open the app in a NEW TAB as soon as it is ready ----
async function open_(k){
  const urls={comfyui:'http://127.0.0.1:8188'};
  const b=$('#ban');b.style.display='block';b.style.background='#1d2a3d';b.textContent='Launching '+k+'...';
  const w=urls[k]?window.open('','_blank'):null;      // opened on click so it is not popup-blocked
  if(w)w.document.write('<body style="background:#0e1116;color:#e6e9ef;font:16px system-ui;padding:40px">Starting '+k+'... this tab will switch to it when ready.</body>');
  await fetch('/api/launch/'+k,{method:'POST'});
  let nav=false;
  for(let i=0;i<400;i++){
    await new Promise(r=>setTimeout(r,1500));
    const s=(await fetch('/api/launchstate').then(r=>r.json()))[k]||{phase:'starting',msg:'Starting...'};
    b.textContent=k+': '+s.msg;
    if(w&&!nav&&['ready','warming','done'].includes(s.phase)){nav=true;w.location=urls[k];}
    if(s.phase=='done'||s.phase=='failed'){b.style.background=s.phase=='done'?'#173b25':'#4a1d1d';status();setTimeout(()=>b.style.display='none',10000);break;}
  }
}
