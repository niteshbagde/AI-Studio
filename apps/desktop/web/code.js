// Code tab: workspace tree and viewer, chat about the open file, diff review, apply and roll back.
(function(){
const {el,api,addTab,chatTab,watchEngine}=window.hubUi,$=s=>document.querySelector(s);
addTab('code','🧩 Code',chatTab);
const css=el('style');css.textContent=`
#cd-tree{overflow:auto;flex:1;font-size:13px}
#cd-tree button{display:block;width:100%;background:none;border:0;color:var(--tx-dim);cursor:pointer;font:inherit;text-align:left;padding:3px 6px;border-radius:5px;white-space:nowrap}
#cd-tree button:hover,#cd-tree button.on{background:rgba(99,102,241,.18);color:var(--tx)}
#cd-view{flex:1;overflow:auto;white-space:pre;margin:0;min-height:0;tab-size:4}
#cd-diff{flex:1;display:flex;flex-direction:column;gap:8px;min-height:0}
#cd-diff pre{flex:1;overflow:auto;white-space:pre;margin:0}
#cd-diff .a{color:#34d399}#cd-diff .d{color:#f87171}#cd-diff .h{color:var(--accent)}
`;document.head.appendChild(css);
$('main').insertAdjacentHTML('afterbegin',`<section id="code">
<div class="hc-box" style="width:250px;flex-shrink:0">
 <div class="hc-row"><input type="text" id="cd-ws" style="flex:1" title="Workspace folder"><button class="btn alt" id="cd-set">Open</button></div>
 <div id="cd-tree"></div></div>
<div class="hc-box" style="flex:1.2">
 <div class="hc-row"><b id="cd-name" style="flex:1;overflow-wrap:anywhere">No file open</b>
  <button class="btn alt" id="cd-copy">Copy</button><button class="btn alt" id="cd-undo" style="display:none">Roll back last change</button></div>
 <div class="hc-note" id="cd-msg">Pick a file on the left.</div>
 <pre id="cd-view"></pre>
 <div id="cd-diff" style="display:none"><pre></pre><div class="hc-row"><button class="btn" id="cd-apply">Apply</button><button class="btn alt" id="cd-cancel">Cancel</button></div></div>
</div>
<div class="hc-box" style="flex:1">
 <label class="hc-note"><input type="checkbox" id="cd-ask" checked> Ask about the open file</label>
 <div class="hc-row"><span class="hc-note" id="cd-engine" style="flex:1"></span><button class="btn alt" id="cd-model">Model settings</button></div>
 <div id="cd-chat" style="flex:1;display:flex;flex-direction:column;gap:10px;min-height:0"></div></div></section>`);

let file=null,proposal='',undo=[],loaded=false;
const msg=t=>$('#cd-msg').textContent=t;
const showDiff=on=>{$('#cd-diff').style.display=on?'':'none';$('#cd-view').style.display=on?'none':''};
async function listDir(dir,box,depth){
 const r=await api('/api/code/tree?dir='+encodeURIComponent(dir));
 if(!r.ok){box.replaceChildren(el('div','hc-err',r.error));return}
 box.replaceChildren(...r.entries.map(e=>{
  const path=dir?dir+'/'+e.name:e.name,wrap=el('div'),b=el('button',null,(e.dir?'▸ ':'  ')+e.name);
  b.style.paddingLeft=6+depth*14+'px';wrap.append(b);
  if(e.dir){const kids=el('div');wrap.append(kids);
   b.onclick=()=>{if(kids.childNodes.length){kids.replaceChildren();b.textContent='▸ '+e.name}else{b.textContent='▾ '+e.name;listDir(path,kids,depth+1)}}}
  else b.onclick=()=>{document.querySelectorAll('#cd-tree button.on').forEach(x=>x.classList.remove('on'));b.classList.add('on');openFile(path)};
  return wrap}));
 if(r.truncated)box.append(el('div','hc-note','Only the first 2000 entries are shown.'));
 if(!r.entries.length&&!dir)box.append(el('div','hc-note','This folder is empty.'));
}
async function openFile(path){
 const r=await api('/api/code/file?path='+encodeURIComponent(path));
 showDiff(false);
 file=r.ok?{path,text:r.text}:null;
 $('#cd-name').textContent=path;$('#cd-view').textContent=r.ok?r.text:'';
 msg(r.ok?`${r.text.split('\n').length} lines, ${r.text.length} characters`+(r.text.length>8000?'. Large file: raise the context size before asking about it.':''):r.error);
}
async function review(path,content){
 const r=await api('/api/code/propose',{path,content});
 if(!r.ok){msg(r.error);return}
 if(!r.diff){msg('That is the same as the file on disk.');return}
 proposal=r.id;
 $('#cd-diff pre').replaceChildren(...r.diff.split('\n').map(line=>el('div',/^(\+\+\+|---|@@)/.test(line)?'h':line[0]=='+'?'a':line[0]=='-'?'d':'',line||' ')));
 showDiff(true);msg(`Proposed change to ${path}. Nothing is written until you press Apply.`);
}
$('#cd-apply').onclick=async()=>{
 const r=await api('/api/code/apply',{id:proposal}),path=$('#cd-diff').dataset.path;
 if(!r.ok){msg(r.error);return}
 undo.push({id:r.id,path});$('#cd-undo').style.display='';
 await openFile(path);msg('Applied. You can roll it back.');
};
$('#cd-cancel').onclick=()=>{showDiff(false);msg('Change discarded.')};
$('#cd-undo').onclick=async()=>{
 const last=undo[undo.length-1],r=await api('/api/code/rollback',{id:last.id});
 if(!r.ok){msg(r.error);return}
 undo.pop();if(!undo.length)$('#cd-undo').style.display='none';
 await openFile(last.path);msg('Rolled back '+last.path);
};
$('#cd-copy').onclick=()=>{if(file)navigator.clipboard.writeText(file.text).then(()=>msg('Copied.'),()=>msg('Copy failed.'))};
async function loadWorkspace(){
 const r=await api('/api/code/workspace');if(!r.ok)return;
 $('#cd-ws').value=r.path;loaded=r.exists;
 if(r.exists)listDir('',$('#cd-tree'),0);else $('#cd-tree').replaceChildren(el('div','hc-note','That folder does not exist. Enter another one and press Open.'));
}
$('#cd-set').onclick=async()=>{
 const r=await api('/api/code/workspace',{path:$('#cd-ws').value.trim()});
 if(!r.ok){msg(r.error);return}
 file=null;showDiff(false);$('#cd-name').textContent='No file open';$('#cd-view').textContent='';loadWorkspace();
};
const chat=window.hubChat($('#cd-chat'),{
 system:()=>'You are a coding assistant. When you are asked to change a file, reply with the complete new file in one fenced code block, then explain the change briefly.',
 attach:()=>$('#cd-ask').checked&&file?{path:file.path,text:file.text}:null,
 onBlock:(m,code,bar)=>{
  if(!m.target||m.cut)return;
  const b=el('button','btn','Review as new '+m.target.split('/').pop());b.title='Compare this block with the whole file';
  b.onclick=()=>{$('#cd-diff').dataset.path=m.target;review(m.target,code)};bar.append(b)},
});
const clear=el('button','btn alt','New chat');clear.onclick=()=>chat.clear();$('#cd-model').before(clear);
$('#cd-model').onclick=()=>window.show('chat');
watchEngine(t=>$('#cd-engine').textContent=t);
const _show=window.show;window.show=function(t){_show(t);if(t=='code'&&!loaded)loadWorkspace()};
})();
