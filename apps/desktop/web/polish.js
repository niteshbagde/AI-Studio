// Plain-English tab names with icons, full-screen ComfyUI, auto-start of ComfyUI when its tab is opened.
(function(){
const svg=p=>'<svg viewBox="0 0 24 24">'+p+'</svg>';
const ICON={
 create:svg('<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 17v4M17 19h4"/>'),
 home:svg('<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>'),
 nodes:svg('<circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="12" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="M8.5 6.5L15.5 11M8.5 17.5l7-5"/>'),
 cube:svg('<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M12 12l8-4.5M12 12v9M12 12L4 7.5"/>'),
 templates:svg('<rect x="3" y="3" width="18" height="6" rx="1"/><rect x="3" y="13" width="8" height="8" rx="1"/><rect x="14" y="13" width="7" height="8" rx="1"/>'),
 gallery:svg('<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M21 16l-5-5-8 9"/>'),
 notes:svg('<path d="M6 3h9l4 4v14H6z"/><path d="M14 3v5h5M9 13h7M9 17h7"/>')};
window.ICON=ICON;
const LABEL={studio:['Create','create'],home:['Home','home'],templates:['Templates','templates'],gallery:['Gallery','gallery'],image:['ComfyUI Editor','nodes'],models:['Models','cube'],memory:['Project Notes','notes']};
function relabel(){document.querySelectorAll('#tabs button').forEach(b=>{const l=LABEL[b.dataset.t];
 if(l&&!b.dataset.done){b.innerHTML=ICON[l[1]]+'<span>'+l[0]+'</span>';b.dataset.done=1}})}
function fit(){const n=document.getElementById('tabs');if(n)document.documentElement.style.setProperty('--top',Math.round(n.getBoundingClientRect().bottom)+'px')}
function plainCanvasBar(){
 const bar=document.querySelector('#image .canvas-bar');if(!bar||bar.dataset.done)return;bar.dataset.done=1;
 bar.innerHTML='<div class="row"><span class="pulse-dot"></span><strong style="font-size:14px">ComfyUI full editor</strong></div>'+
  '<div class="row"><button class="btn alt" id="cfreload">Reload</button><a class="btn" target="_blank" href="http://127.0.0.1:8188">Open in new tab</a></div>';
 document.getElementById('cfreload').onclick=()=>{document.getElementById('cf').src='http://127.0.0.1:8188'};
 const w=document.querySelector('#image .canvas-wrap');
 w.insertAdjacentHTML('beforeend','<div id="cfwait"><div class="spin"></div><div id="cfmsg" style="font-size:16px">Starting ComfyUI...</div><div style="color:var(--mu);font-size:13px">The first start takes about 30 seconds.</div></div>');}
async function loadComfyFrame(){
 const wait=document.getElementById('cfwait'),msg=document.getElementById('cfmsg'),fr=document.getElementById('cf');if(!wait)return;
 try{
  const st=await (await fetch('/api/status')).json();
  if(!st.apps.comfyui.running){
   wait.style.display='flex';await fetch('/api/launch/comfyui',{method:'POST',body:'{}'});
   for(let i=0;i<160;i++){await new Promise(r=>setTimeout(r,1500));
    const s=(await (await fetch('/api/launchstate')).json()).comfyui||{};
    if(['ready','warming','done'].includes(s.phase))break;
    if(s.phase=='failed'){msg.textContent='ComfyUI could not start: '+s.msg;return}}}
  if(fr.src=='about:blank'||!fr.dataset.ok){msg.textContent='Loading the editor...';wait.style.display='flex';fr.onload=()=>{wait.style.display='none'};fr.src='http://127.0.0.1:8188';fr.dataset.ok=1}else{wait.style.display='none'}
 }catch(e){msg.textContent='Could not reach the portal server. Please restart the app.'}}
const _show=window.show;
window.show=function(t){_show(t);document.body.dataset.tab=t;relabel();plainCanvasBar();fit();if(t=='image')loadComfyFrame()};
window.addEventListener('resize',fit);
if(window.ResizeObserver)new ResizeObserver(fit).observe(document.body);
relabel();plainCanvasBar();fit();document.body.dataset.tab=(document.querySelector('section.on')||{}).id||'';
})();
