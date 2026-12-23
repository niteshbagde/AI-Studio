// AI chat tab, and the chat panel the Code tab reuses. Model text is only ever set as text.
(function(){
const $=s=>document.querySelector(s);
const el=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!=null)e.textContent=text;return e};
const api=async(u,body)=>{try{const r=await fetch(u,body===undefined?{}:{method:'POST',body:JSON.stringify(body)});return await r.json()}catch(e){return{ok:false,error:'Could not reach the studio.'}}};
const store={get:k=>{try{return localStorage.getItem(k)}catch(e){return null}},set:(k,v)=>{try{localStorage.setItem(k,v)}catch(e){}}};

const css=el('style');css.textContent=`
#chat.on,#code.on{display:flex;gap:14px;min-height:420px}
.hc-box{background:var(--card-bg);border:1px solid var(--card-border);border-radius:var(--radius-md);backdrop-filter:blur(16px);padding:12px;min-height:0;min-width:0;display:flex;flex-direction:column;gap:10px}
.hc-in,.hc-box select,.hc-box input[type=number],.hc-box input[type=text]{background:rgba(10,14,22,.8);color:var(--tx);border:1px solid var(--card-border);border-radius:var(--radius-sm);padding:8px 10px;font:inherit;font-size:13px;min-width:0}
.hc-row{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
.hc-note{font-size:12px;color:var(--tx-muted)}
.hc-msgs{flex:1;overflow:auto;display:flex;flex-direction:column;gap:12px;min-height:0}
.hc-msg{padding:10px 14px;border-radius:var(--radius-md);border:1px solid var(--card-border);background:rgba(255,255,255,.03);font-size:14px;line-height:1.55;max-width:100%}
.hc-msg.user{align-self:flex-end;background:rgba(99,102,241,.15);border-color:rgba(99,102,241,.35);max-width:85%}
.hc-msg .t{white-space:pre-wrap;overflow-wrap:anywhere}
.hc-msg pre{margin:8px 0;white-space:pre;overflow:auto;max-height:340px}
.hc-msg img{max-width:180px;max-height:140px;border-radius:8px;margin:4px 6px 0 0}
.hc-msg details{color:var(--tx-muted);font-size:12.5px;margin-bottom:6px}
.hc-err{color:#f87171;white-space:pre-wrap;overflow-wrap:anywhere}
.hc-item{display:flex;align-items:center;gap:4px}
.hc-item button{background:none;border:0;color:var(--tx-dim);cursor:pointer;font:inherit;font-size:13px;padding:6px 8px;border-radius:6px;text-align:left}
.hc-item button:first-child{flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.hc-item button:hover,.hc-item.on button:first-child{background:rgba(99,102,241,.18);color:var(--tx)}
@media(max-width:900px){#chat.on,#code.on{flex-direction:column;height:auto}.hc-box{max-height:80vh}}
`;document.head.appendChild(css);

const after=document.querySelector('#tabs [data-t=studio]');
const addTab=(id,label,prev)=>{const b=el('button',null,label);b.dataset.t=id;prev?prev.after(b):$('#tabs').prepend(b);return b};
const chatTab=addTab('chat','💬 Chat',after);

const main=$('main');
main.insertAdjacentHTML('afterbegin',`<section id="chat">
<div class="hc-box" style="width:220px;flex-shrink:0"><button class="btn" id="hc-new">+ New chat</button><div id="hc-list" style="overflow:auto;flex:1"></div></div>
<div class="hc-box" style="flex:1">
 <div class="hc-row">
  <select id="hc-engine" title="Which program answers"><option value="llama">Built-in (llama.cpp)</option><option value="lmstudio">LM Studio</option></select>
  <select id="hc-model" style="flex:1;max-width:340px" title="Model"></select>
  <label class="hc-note llama">GPU layers <input type="number" id="hc-ngl" min="0" max="999" style="width:70px"></label>
  <label class="hc-note llama">Context <input type="number" id="hc-ctx" min="256" step="1024" style="width:90px"></label>
  <button class="btn llama" id="hc-start">Start</button><button class="btn alt llama" id="hc-stop">Stop</button>
 </div>
 <div class="hc-row"><span class="hc-note" id="hc-state" style="flex:1">Checking...</span><button class="btn llama" id="hc-get" style="display:none">Download engine</button></div>
 <div id="hc-panel" style="flex:1;display:flex;flex-direction:column;gap:10px;min-height:0"></div>
</div></section>`);

// ---- engine selection, shared with the Code tab
$('#hc-engine').value=store.get('hubEngine')||'llama';
$('#hc-ngl').value=store.get('hubNgl')||99;
$('#hc-ctx').value=store.get('hubCtx')||4096;
let info=null,timer=0;const watchers=[];
function paint(){
 const kind=$('#hc-engine').value,llama=kind=='llama',sel=$('#hc-model'),keep=sel.value||store.get('hubModel_'+kind);
 document.querySelectorAll('#chat .llama').forEach(e=>e.style.display=llama?'':'none');
 let text='Could not reach the studio.';
 if(info){
  const list=llama?info.models.map(m=>[m.id,`${m.name} (${m.gb} GB${m.vision?', reads pictures':''})`]):info.lmstudio.models.map(m=>[m,m]);
  sel.replaceChildren(...list.map(([v,n])=>{const o=el('option',null,n);o.value=v;return o}));
  if(list.some(m=>m[0]==keep))sel.value=keep;
  const e=info.engine,name=String(e.model||'').split(/[\\/]/).pop();
  if(!llama)text=info.lmstudio.running?'LM Studio server is running.':'LM Studio server is not running. Start it in LM Studio, or use the built-in engine.';
  else if(!info.binary_found)text='No chat engine yet. Press Download engine, or choose your own llama-server in Settings.';
  else if(!info.models.length)text='No chat models yet. Download one in the Models tab, or add a model folder in Settings.';
  else if(e.state=='ready')text=`Ready: ${name} (GPU layers ${e.ngl}, context ${e.ctx})`;
  else if(e.state=='loading')text=`Loading ${name}...`;
  else if(e.state=='failed')text=e.error;
  else text='Choose a model and press Start.';
 }
 $('#hc-get').style.display=llama&&info&&!info.binary_found?'':'none';
 $('#hc-state').textContent=text;watchers.forEach(w=>w((llama?'Built-in: ':'LM Studio: ')+text));
}
async function refresh(){
 clearTimeout(timer);
 const r=await api('/api/llm/status');info=r.models?r:null;paint();
 const open=$('#chat.on')||$('#code.on');
 if(open)timer=setTimeout(refresh,info&&info.engine.state=='loading'?1500:10000);
}
$('#hc-engine').onchange=()=>{store.set('hubEngine',$('#hc-engine').value);$('#hc-model').replaceChildren();paint()};
$('#hc-model').onchange=()=>store.set('hubModel_'+$('#hc-engine').value,$('#hc-model').value);
$('#hc-start').onclick=async()=>{
 store.set('hubNgl',$('#hc-ngl').value);store.set('hubCtx',$('#hc-ctx').value);store.set('hubModel_llama',$('#hc-model').value);
 $('#hc-state').textContent='Starting...';
 const r=await api('/api/llm/start',{model:$('#hc-model').value,ngl:$('#hc-ngl').value,ctx:$('#hc-ctx').value});
 if(!r.ok){$('#hc-state').textContent=r.error;return}
 refresh()};
window.downloadEngine=async show=>{
 let r=await api('/api/engine/download',{});if(!r.ok){show(r.error);return}
 for(;;){r=await api('/api/engine/status');show(r.msg||r.error||'');if(r.state!='working')break;await new Promise(f=>setTimeout(f,1000))}
};
$('#hc-get').onclick=async()=>{const b=$('#hc-get');b.disabled=true;let last='';
 await window.downloadEngine(t=>$('#hc-state').textContent=last=t);b.disabled=false;await refresh();if(!info||!info.binary_found)$('#hc-state').textContent=last};
$('#hc-stop').onclick=async()=>{await api('/api/llm/stop',{});refresh()};

// ---- messages
function copy(text,button){navigator.clipboard.writeText(text).then(()=>button.textContent='Copied',()=>button.textContent='Copy failed');setTimeout(()=>button.textContent='Copy',1500)}
function render(box,m,onBlock){
 box.replaceChildren();
 if(m.thinking){const d=el('details');d.append(el('summary',null,'Thinking'),el('div','t',m.thinking));box.append(d)}
 if(m.file)box.append(el('div','hc-note','📄 '+m.file.path));
 // Odd pieces are fenced code; the first line of each is the language.
 String(m.content||'').split(/^[ \t]*```/m).forEach((part,i,all)=>{
  if(i%2==0){const t=part.replace(/^\n+|\n+$/g,'');if(t)box.append(el('div','t',t));return}
  const code=part.slice(part.indexOf('\n')+1),closed=i<all.length-1;
  const pre=el('pre',null,code),bar=el('div','hc-row'),b=el('button','btn alt','Copy');
  b.onclick=()=>copy(code,b);bar.append(b);
  if(onBlock&&closed)onBlock(m,code,bar);
  box.append(pre,bar)});
 (m.images||[]).forEach(u=>{const i=el('img');i.src=u;box.append(i)});
 if(m.error)box.append(el('div','hc-err',m.error));
}
function toApi(m){
 let text=m.content||'';
 if(m.file)text=`File ${m.file.path}:\n\`\`\`\n${m.file.text}\n\`\`\`\n\n${text}`;
 if(!m.images||!m.images.length)return{role:m.role,content:text};
 return{role:m.role,content:[{type:'text',text},...m.images.map(url=>({type:'image_url',image_url:{url}}))]};
}
async function readStream(response,onData){
 const reader=response.body.getReader(),dec=new TextDecoder();let buf='';
 for(;;){
  const {value,done}=await reader.read();if(done)return;
  buf+=dec.decode(value,{stream:true});
  const lines=buf.split('\n');buf=lines.pop();
  for(const line of lines){
   if(!line.startsWith('data:'))continue;
   const data=line.slice(5).trim();if(data=='[DONE]')return;
   try{onData(JSON.parse(data))}catch(e){}
  }
 }
}

// opts: system(), attach() -> {path,text}|null, onBlock(message, code, bar)
window.hubChat=function(root,opts){
 let chat={id:'',messages:[]},abort=null,images=[];
 root.innerHTML=`<div class="hc-msgs"></div><div class="hc-row hc-pend hc-note"></div>
 <div class="hc-row"><textarea class="hc-in" rows="2" style="flex:1;resize:vertical" placeholder="Type a message. Enter sends, Shift+Enter makes a new line."></textarea>
 <label class="btn alt" title="Attach pictures">🖼<input type="file" accept="image/*" multiple hidden></label>
 <button class="btn hc-send">Send</button></div>`;
 const q=s=>root.querySelector(s),msgs=q('.hc-msgs'),input=q('textarea'),send=q('.hc-send');
 const pending=()=>{q('.hc-pend').replaceChildren(...images.map((u,i)=>{const b=el('button','btn alt',`Picture ${i+1} ✕`);b.onclick=()=>{images.splice(i,1);pending()};return b}))};
 const addImage=f=>{if(!f||!f.type.startsWith('image/'))return;const r=new FileReader();r.onload=()=>{images.push(r.result);pending()};r.readAsDataURL(f)};
 q('input[type=file]').onchange=e=>{[...e.target.files].forEach(addImage);e.target.value=''};
 input.addEventListener('paste',e=>[...e.clipboardData.files].forEach(addImage));
 function add(m){const box=el('div','hc-msg '+m.role);render(box,m,opts.onBlock);msgs.append(box);msgs.scrollTop=msgs.scrollHeight;return box}
 async function save(c){
  const first=c.messages.find(m=>m.role=='user');
  const r=await api('/api/chats/save',{id:c.id,title:(first&&(first.content||first.file&&first.file.path))||'Chat',messages:c.messages});
  if(r.ok){c.id=r.id;if(opts.onSaved)opts.onSaved(r.id)}
 }
 async function ask(){
  if(abort){abort.abort();return}
  const content=input.value.trim();if(!content&&!images.length)return;
  const file=opts.attach?opts.attach():null,user={role:'user',content};
  if(images.length)user.images=images;
  // A file is sent once per version, to save context.
  const last=[...chat.messages].reverse().find(m=>m.file);
  if(file&&(!last||last.file.path!=file.path||last.file.text!=file.text))user.file=file;
  const current=chat,reply={role:'assistant',content:''};
  if(file)reply.target=file.path;
  const history=[...current.messages,user].filter(m=>m.content||m.file||m.images).map(toApi);
  const system=opts.system&&opts.system();if(system)history.unshift({role:'system',content:system});
  current.messages.push(user,reply);
  input.value='';images=[];pending();add(user);const box=add(reply);
  abort=new AbortController();send.textContent='Stop';
  let frame=0;const draw=()=>{frame=0;const near=msgs.scrollHeight-msgs.scrollTop-msgs.clientHeight<80;render(box,reply,opts.onBlock);if(near)msgs.scrollTop=msgs.scrollHeight};
  try{
   const r=await fetch('/api/chat',{method:'POST',signal:abort.signal,body:JSON.stringify({engine:$('#hc-engine').value,model:$('#hc-model').value,messages:history})});
   if(!r.ok)throw new Error((await r.json()).error||r.statusText);
   await readStream(r,d=>{
    if(d.error)reply.error=d.error.message||String(d.error);
    const c=d.choices&&d.choices[0];if(!c)return;
    if(c.delta&&c.delta.content)reply.content+=c.delta.content;
    if(c.delta&&c.delta.reasoning_content)reply.thinking=(reply.thinking||'')+c.delta.reasoning_content;
    if(c.finish_reason=='length'){reply.cut=true;reply.error='The reply was cut off: the context is full.'}
    if(!frame)frame=requestAnimationFrame(draw)});
  }catch(e){reply.cut=true;reply.error=e.name=='AbortError'?'Stopped.':e.message}
  abort=null;send.textContent='Send';draw();
  await save(current);
 }
 send.onclick=ask;
 input.onkeydown=e=>{if(e.key=='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(!abort)ask()}};
 return{
  clear(){if(abort)abort.abort();chat={id:'',messages:[]};msgs.replaceChildren()},
  open(c){this.clear();chat=c;c.messages.forEach(add)},
  id:()=>chat.id,
 };
};

// ---- the Chat tab and its saved chats
let panel;
async function list(){
 const chats=await api('/api/chats');if(!Array.isArray(chats))return;
 $('#hc-list').replaceChildren(...chats.map(c=>{
  const row=el('div','hc-item'+(c.id==panel.id()?' on':'')),open=el('button',null,c.title),del=el('button',null,'✕');
  open.title=c.title;del.title='Delete (moves it to the trash folder)';
  open.onclick=async()=>{const full=await api('/api/chats/'+c.id);if(full.messages){panel.open(full);list()}};
  del.onclick=async()=>{if(!confirm(`Delete the chat "${c.title}"?`))return;const r=await api('/api/chats/delete',{id:c.id});if(r.ok&&panel.id()==c.id)panel.clear();list()};
  row.append(open,del);return row}));
}
panel=window.hubChat($('#hc-panel'),{onSaved:list});
$('#hc-new').onclick=()=>{panel.clear();list()};

// Measured, because the page's other style sheets change the space above the panels.
function fit(){const s=$('#chat.on')||$('#code.on');if(!s)return;
 s.style.height=innerWidth>900?Math.max(420,innerHeight-s.getBoundingClientRect().top-scrollY-12)+'px':''}
addEventListener('resize',fit);
const _show=window.show;window.show=function(t){_show(t);if(t=='chat'||t=='code'){refresh();fit();setTimeout(fit,350)}if(t=='chat')list()};
window.hubUi={el,api,addTab,chatTab,watchEngine:w=>watchers.push(w)};
})();
