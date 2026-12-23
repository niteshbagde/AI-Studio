// Settings tab: where things are on this computer. Opens by itself on the first run.
(function(){
const{el,api,addTab}=window.hubUi;
const FIELDS=[
 ['comfy_dir','ComfyUI folder','For pictures, videos and 3D. Leave empty if you do not use it.'],
 ['model_dirs','Chat model folders','One folder per line. These are searched for .gguf files.'],
 ['llama_server_path','llama-server program','The built-in chat engine. Use Download engine if you do not have it.'],
 ['lmstudio_path','LM Studio program','Optional.'],
 ['ace_url','ACE-Step address','For music. Must be on this computer.'],
 ['ace_dir','ACE-Step folder','Optional: lets the studio start the music engine itself.'],
 ['workspace','Code folder','The folder the Code tab may read and edit.'],
 ['outputs_dir','Outputs folder','Where everything you make is saved. Choose an empty or new folder.']];
addTab('settings','⚙ Settings',$('#tabs').lastElementChild);
document.querySelector('main').insertAdjacentHTML('beforeend',`<section id="settings"><div class="hc-box" style="max-width:760px;width:100%;margin:0 auto">
<h2>Settings</h2><p class="hc-note" id="se-intro"></p><div id="se-form" style="display:flex;flex-direction:column;gap:12px"></div>
<div class="hc-row"><button class="btn" id="se-save">Save</button><button class="btn alt" id="se-engine">Download engine</button><span class="hc-note" id="se-msg"></span></div>
<div class="hc-note">ComfyUI, LM Studio and ACE-Step are separate, optional programs. Clear a box and press Save to detect it again.</div></div></section>`);
const inputs={},errors={},shown={};
for(const[key,name,help]of FIELDS){
 const row=el('label'),input=el(key=='model_dirs'?'textarea':'input','hc-in'),error=el('div','hc-err');
 input.style.width='100%';inputs[key]=input;errors[key]=error;
 row.append(el('b',null,name),input,el('div','hc-note',help),error);$('#se-form').append(row);
}
function fill(r){
 for(const[key]of FIELDS){const v=r.values[key];inputs[key].value=shown[key]=Array.isArray(v)?v.join('\n'):v;errors[key].textContent=''}
 $('#se-intro').textContent=(r.first_run?'Welcome! Check these, then press Save. Everything is optional. ':'')+'Settings are kept in '+r.data_dir;
}
async function load(){const r=await api('/api/settings');if(r.ok)fill(r);return r}
$('#se-save').onclick=async()=>{
 // Only what was changed is saved, so detected values stay automatic.
 const body={};
 for(const[key]of FIELDS){const v=inputs[key].value;if(v!=shown[key])body[key]=key=='model_dirs'?v.split('\n'):v}
 const r=await api('/api/settings',body);
 for(const[key]of FIELDS)errors[key].textContent=(r.errors||{})[key]||'';
 if(r.ok)fill(r);$('#se-msg').textContent=r.ok?'Saved.':r.error;
};
$('#se-engine').onclick=()=>window.downloadEngine(t=>$('#se-msg').textContent=t).then(load);
const _show=window.show;window.show=function(t){_show(t);if(t=='settings')load()};
api('/api/settings').then(r=>{if(r.ok&&r.first_run)window.show('settings')});
})();
