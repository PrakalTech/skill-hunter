// The gallery: search, categories, packs, the skill page, saving and the router. The other pages are in pages.js.
const $=(s,r=document)=>r.querySelector(s), $$=(s,r=document)=>[...r.querySelectorAll(s)];
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const enc=encodeURIComponent;
const PATHS={
 all:'M3 3h5v7H3zM10 3h5v4h-5zM3 12h5v3H3zM10 9h5v6h-5z', theme:'M9 2.5a6.5 6.5 0 1 0 0 13c1.2 0 1.6-.8 1.3-1.7-.4-1.1.2-2 1.4-2h1.6c1.4 0 2.2-.9 2.2-2.4C15.500 5.300 12.600 2.500 9 2.500zM5.800 9h.01M7.300 5.900h.01M11 5.900h.01',
 star:'M9 2.300l2 4.200 4.600.600-3.400 3.200.900 4.600L9 12.600l-4.100 2.300.900-4.600L2.400 7.100 7 6.500z', pen:'M3 15l.700-3.200L12 3.500 14.500 6l-8.300 8.300zM10.500 5L13 7.500',
 pack:'M2.500 5.500L9 2.500l6.500 3v7L9 15.500l-6.500-3zM2.500 5.500L9 8.500l6.500-3M9 8.500v7', gear:'M3 5.500h6M13 5.500h2M3 12.500h2M9 12.500h6M11 3.500v4M7 10.500v4', plug:'M6 2.500v3.500M12 2.500v3.500M4 6h10v2.500a5 5 0 0 1-10 0zM9 13.500v2',
 plus:'M9 3.500v11M3.500 9h11', find:'M8 13A5 5 0 1 0 8 3a5 5 0 0 0 0 10zM11.700 11.700L15 15', copy:'M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3', x:'M4.500 4.500l9 9M13.500 4.500l-9 9', down:'M5 7.500l4 4 4-4', back:'M10.500 4.500L6 9l4.500 4.500', share:'M9 11V2.500M6 5.500l3-3 3 3M4 9v6h10V9', menu:'M3 5h12M3 9h12M3 13h12', dot:'M9 9h.01M4.500 9h.01M13.500 9h.01', file:'M4.500 2.500h6l3 3v10h-9zM10.500 2.500v3h3', tone:'M9 2.500a6.500 6.500 0 1 0 0 13zM9 2.500a6.500 6.500 0 0 1 0 13M9 6l4.500-1.500M9 9h6.500M9 12l4.500 1.500', trash:'M3.500 5h11M7 5V3h4v2M5 5l.700 10h6.600L13 5', note:'M3.500 3.500h11v8l-3 3h-8zM6 7h6M6 10h3',
};
Object.assign(PATHS,{book:'M9 4.500C7.500 3.300 5.300 3 3 3v11c2.300 0 4.500.300 6 1.500 1.500-1.200 3.700-1.500 6-1.500V3c-2.300 0-4.500.300-6 1.500zM9 4.500v11',cloud:'M5.500 14.500a3.500 3.500 0 0 1-.300-7 4.200 4.200 0 0 1 8.100 1 3 3 0 0 1-.300 6zM9 12.500V8.500M7.200 10L9 8.200l1.800 1.800',win:'M10.500 3H15v4.500M15 3L9 9M13 10.500V15H3V5h4.500',check:'M3.500 9.500l3.500 3.500 7.500-8',steps:'M4.500 3.500h.01M4.500 9h.01M4.500 14.500h.01M8 3.500h7M8 9h7M8 14.500h7',later:'M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500',health:'M2.500 9h3l2-5 3 10 2-5h3',moon:'M14.500 10.500A6 6 0 0 1 7.500 3.500a6 6 0 1 0 7 7z',compare:'M3 3.500h5v11H3zM10 3.500h5v11h-5z',more:'M4.500 9h.01M9 9h.01M13.500 9h.01',image:'M3 3.500h12v11H3zM3 12l3.500-3.500L10 12l2-2 3 3M11 6.500h.01',folder:'M2.500 4.500h5l1.500 2h6.500v8h-13z',up:'M9 14V4M5 8l4-4 4 4',low:'M9 4v10M5 10l4 4 4-4',warn:'M9 3l6.500 11.500h-13zM9 7.500v3M9 12.500h.01'});
const ic=n=>`<svg class="i" viewBox="0 0 18 18" aria-hidden="true"><path d="${PATHS[n]}"/></svg>`;

let L={skills:[]}, S={met:[],gone:[],fav:[],notes:{},cat:{},cats:null,packs:null}, ui={q:'',sort:'group',clip:false,kind:'',ask:null};
const isNew=s=>!s.missing&&!S.met.includes(s.id);
const byId=id=>L.skills.find(s=>s.id===id);
const cats=()=>S.cats, packs=()=>S.packs, catOf=s=>S.cat[s.id]??s.cat, catName=id=>cats().find(c=>c.id===id)?.name??'No category';
// One skill, one home: it sits in a pack or in a category, never in both and never in two packs.
const packOf=s=>packs().find(p=>p.skills.includes(s.id)), known=s=>cats().some(c=>c.id===catOf(s));
const shelf=id=>L.skills.filter(s=>!packOf(s)&&(id==='none'?!known(s):catOf(s)===id));
const homeName=s=>packOf(s)?.name??catName(catOf(s)), homeKey=s=>{const p=packOf(s);return p?'pack:'+p.id:'cat:'+(known(s)?catOf(s):'none')};
function move(id,key){packs().forEach(p=>p.skills=p.skills.filter(x=>x!==id));const v=key.slice(key.indexOf(':')+1);if(key.startsWith('pack:'))packs().find(p=>p.id===v).skills.push(id);else S.cat[id]=v}
const SKINS=[['graphite','Graphite'],['black','Black'],['slate','Slate'],['moss','Moss'],['cocoa','Cocoa'],['light','Light']];
const skins=()=>`<div class="skins">${SKINS.map(([k,n])=>`<button type="button" class="skin" data-act="skin" data-id="${k}" aria-pressed="${S.theme===k}"><span class="mini" data-theme="${k}" aria-hidden="true"><i><b></b><b></b><b></b></i><i><b></b><b></b><b></b><b></b><b></b></i></span>${n}</button>`).join('')}</div>`;
function wear(k){document.documentElement.dataset.theme=Covers.theme=k;$$('.skin').forEach(b=>b.setAttribute('aria-pressed',b.dataset.id===k));$$('canvas[data-ok]').forEach(c=>paint(c,POSTER));$$('.quilt canvas').forEach(cover)}
const LOGO='<svg viewBox="0 0 32 32" aria-hidden="true"><rect width="32" height="32" rx="8" fill="var(--ink)"/><path d="M8 12.500V8h4.500M19.500 8H24v4.500M24 19.500V24h-4.500M12.500 24H8v-4.500" fill="none" stroke="var(--paper)" stroke-width="2.200"/><rect x="13" y="13" width="6" height="6" rx="1.400" fill="var(--paper)"/></svg>';
const slug=s=>s.toLowerCase().trim().replace(/[^\p{L}\p{N}]+/gu,'-').replace(/^-|-$/g,'')||'item';
const unique=(base,list)=>{let id=base,n=2;while(list.some(x=>x.id===id))id=`${base}-${n++}`;return id};
let saveT, saving=Promise.resolve();
function save(){clearTimeout(saveT);saveT=setTimeout(flush,250)}
let base={};   // the library as last read or saved, to tell this page's changes from Claude's or another tab's
function flush(){clearTimeout(saveT);saveT=0;saving=saving.then(async()=>{const body=JSON.stringify(S),r=await fetch('/api/state',{method:'PUT',body,keepalive:body.length<6e4});
  if(r.status===409){if(!dlg.open){combine(await r.json());refresh()}save()}else if(!r.ok)throw 0;else{base=JSON.parse(body);base.rev=S.rev=(await r.json()).rev}}).catch(()=>toast('Could not save. Is Skill Hunter still running?'))}
// Everything a button does on the PC goes through here. The page's own changes are saved first.
async function api(name,a={}){if(saveT)flush();await saving;let r;try{r=await fetch('/api/do/'+name,{method:'POST',headers:{'X-Skill-Hunter':'1'},body:JSON.stringify(a)})}catch{throw Error('Skill Hunter is not running. Start it and try again')}
 const v=await r.json().catch(()=>({error:'Something went wrong. Try again'}));if(!r.ok)throw Error(v.error||'That did not work');return v}
async function upload(file){let r;try{r=await fetch('/api/upload?name='+enc(file.name),{method:'POST',headers:{'X-Skill-Hunter':'1'},body:file})}catch{throw Error('The file did not arrive. Try again')}const v=await r.json();if(!r.ok)throw Error(v.error);return v.path}
// Shows that a button is working, and puts any problem right above it.
async function work(b,label,fn){const h=b.innerHTML,box=b.closest('form,.panel,.page')||document;$$('.oops',box).forEach(x=>x.remove());b.disabled=true;b.textContent=label;
 try{return await fn()}catch(e){const f=b.closest('.d-f');if(f)f.insertAdjacentHTML('beforebegin',`<p class="oops" role="alert">${esc(e.message)}</p>`);else toast(e.message,6000)}finally{if(b.isConnected){b.disabled=false;b.innerHTML=h}}}
// Someone else saved too. Start from their copy and put this page's own changes on top.
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
function blend(b,m,t){const o=new Map(t);new Set([...b.keys(),...m.keys()]).forEach(k=>{if(!same(b.get(k),m.get(k)))m.has(k)?o.set(k,m.get(k)):o.delete(k)});return o}
function combine(t){const b=base,m=S,obj=k=>Object.fromEntries(blend(...[b,m,t].map(x=>new Map(Object.entries(x[k]||{}))))),set=k=>[...blend(...[b,m,t].map(x=>new Map((x[k]||[]).map(v=>[v,1])))).keys()],rows=k=>[...blend(...[b,m,t].map(x=>new Map((x[k]||[]).map(v=>[v.id,v])))).values()];
 const n={...t,notes:obj('notes'),cat:obj('cat'),fav:set('fav'),gone:set('gone'),met:set('met'),cats:rows('cats'),packs:rows('packs'),later:rows('later'),recipes:rows('recipes'),welcomed:t.welcomed||m.welcomed,theme:same(b.theme,m.theme)?t.theme:m.theme};
 for(const [k,mine] of Object.entries(m.notes)){const was=b.notes?.[k]??'',their=t.notes?.[k]??'';if(mine!==was&&their!==was&&mine!==their&&their.startsWith(was))n.notes[k]=mine+(was?'':'\n')+their.slice(was.length)}   // both added to one remark: keep both
 base=JSON.parse(JSON.stringify(t));S=n;tidy();if(S.theme!==m.theme)wear(S.theme);
 const box=$('#note');if(box&&document.activeElement===box&&box.value.trim()!==(S.notes[box.dataset.id]||'')){const [x,y]=[box.selectionStart,box.selectionEnd];box.value=S.notes[box.dataset.id]||'';box.setSelectionRange(x,y)}
 if(t.last&&t.last.at!==m.last?.at)toast(t.last.text)}
// Fill in what an older or new library lacks, and keep every skill in one pack at most.
function tidy(){S={notes:{},cat:{},fav:[],gone:[],met:[],later:[],recipes:[],...S};S.cats??=L.categories;S.packs??=L.packs;if(!SKINS.some(x=>x[0]===S.theme))S.theme='graphite';const once=new Set;S.packs.forEach(p=>p.skills=p.skills.filter(x=>!once.has(x)&&once.add(x)))}
addEventListener('pagehide',()=>saveT&&flush());
let toastT;function toast(m,ms=2600){const t=$('#toast');t.textContent=m;if(t.matches(':popover-open'))t.hidePopover();t.showPopover();t.classList.add('on');clearTimeout(toastT);toastT=setTimeout(()=>{t.classList.remove('on');toastT=setTimeout(()=>t.hidePopover(),220)},ms)}
async function copy(text,msg){try{await navigator.clipboard.writeText(text)}catch{const a=document.createElement('textarea');a.value=text;(($('#dlg').open&&$('#dlg'))||document.body).append(a);a.select();document.execCommand('copy');a.remove()}toast(msg)}

/* ---------- moving pictures ---------- */
const ratioOf=o=>o.clip?o.clip.ratio:Covers.ratio(o.id);
const shot=(o,extra='')=>`<span class="shot" data-shot="${esc(o.id)}" ${o.clip?.src?`data-src="${esc(o.clip.src)}"`:''} style="aspect-ratio:1/${ratioOf(o)};${extra}">${media(o)}<span class="lock"></span></span>`;
const media=o=>o.clip?`<img src="${esc(o.clip.poster)}" alt="" loading="lazy">`:`<canvas data-cover="${esc(o.cover||o.id)}"></canvas>`;
const POSTER=1.75, seen=new IntersectionObserver(es=>es.forEach(e=>{if(e.isIntersecting){seen.unobserve(e.target);paint(e.target,POSTER)}}),{rootMargin:'400px'});
function paint(cv,t){const w=cv.clientWidth||cv.parentNode.clientWidth;if(!w)return;const px=Math.round(w*Math.min(devicePixelRatio||1,2)),r=Covers.ratio(cv.dataset.cover);if(cv.width!==px||!cv.dataset.ok){cv.width=px;cv.height=Math.round(px*r);cv.dataset.ok=1}Covers.paint(cv,cv.dataset.cover,t)}
let live=null;
function play(el){if(live?.el===el)return;stop();const cv=$('canvas',el);live={el};
  if(cv){const t0=performance.now();const f=n=>{if(live?.el!==el)return;if(!el.isConnected)return stop();paint(cv,POSTER+(n-t0)/1000);live.raf=requestAnimationFrame(f)};live.raf=requestAnimationFrame(f)}
  else if(el.dataset.src){const v=document.createElement('video');Object.assign(v,{src:el.dataset.src,muted:true,loop:true,playsInline:true});v.style.opacity=0;v.onplaying=()=>v.style.opacity=1;$('img',el).after(v);v.play().catch(()=>{});live.v=v}}
function stop(){if(!live)return;cancelAnimationFrame(live.raf);if(live.v){live.v.pause();live.v.remove()}const l=live;live=null;const cv=$('canvas',l.el);if(cv&&l.el.isConnected)paint(cv,POSTER)}
const hero=()=>$('.stage .shot');
document.addEventListener('pointerover',e=>{if(e.pointerType==='touch')return;const c=e.target.closest?.('.card');const h=hero();if(c)play($('.shot',c));else if(h)play(h);else stop()});
document.addEventListener('focusin',e=>{const c=e.target.closest?.('.card');if(c&&c.matches(':focus-visible'))play($('.shot',c))});

/* ---------- neat grid ---------- */
function card(o){const th=o.skill, s=th?byId(o.skill):o, on=S.fav.includes(o.id), note=!th&&S.notes[o.id], why=!th&&ui.q&&ui.ask?.why[o.id];
  return `<div class="cell${s.missing?' gone':s.resting?' rests':''}"><a class="card" href="#/skill/${enc(s.id)}${th?'/'+enc(o.id):''}">${shot(o).replace(/aspect-ratio:[^;]+/,'aspect-ratio:4/3')}<div class="cap"><b>${esc(th?o.name:o.id)}${!th&&o.missing?'<em class="pill">Missing</em>':!th&&o.resting?'<em class="pill">Resting</em>':!th&&isNew(o)?'<em class="pill new">New</em>':''}</b><span>${esc(th?'Made with '+s.id:o.what)}</span></div></a>${why?`<div class="why">Found ${esc(why)}</div>`:''}${note?`<div class="note-m">${ic('note')}<span>${esc(note.length>110?note.slice(0,110)+'…':note)}</span></div>`:''}${th?'':`<button class="fav" data-act="fav" data-id="${esc(o.id)}" aria-pressed="${on}" aria-label="Favourite ${esc(o.id)}">${ic('star')}</button>`}</div>`}
const items=n=>`${n} ${n===1?'skill':'skills'}`;
const grid=a=>`<div class="grid">${a.map(card).join('')}</div>`, watch=()=>$$('.grid canvas').forEach(c=>seen.observe(c));
const az=a=>[...a].sort((x,y)=>S.fav.includes(y.id)-S.fav.includes(x.id)||(x.name||x.id).localeCompare(y.name||y.id,'en',{sensitivity:'base'}));   // favourites first, then A to Z
let rz;addEventListener('resize',()=>{clearTimeout(rz);rz=setTimeout(()=>{fit();$$('canvas[data-ok]').forEach(c=>paint(c,POSTER))},120)});

/* ---------- shell ---------- */
const route=()=>location.hash.slice(2).split('/').map(x=>{try{return decodeURIComponent(x)}catch{return x}});
const nav=(href,icon,label,n)=>`<a class="nav" href="${href}" ${('#/'+route().map(enc).join('/'))===href||(href==='#/'&&!route()[0])||(['#/ai','#/guide','#/check','#/recipes'].includes(href)&&'#/'+route()[0]===href)?'aria-current="page"':''}>${icon?ic(icon):''}<span>${esc(label)}</span>${n!=null?`<span class="num">${n}</span>`:''}</a>`;
function side(){$('#side').innerHTML=`<div class="brand-row"><a class="brand" href="#/">${LOGO}Skill Hunter</a><button data-act="skins" aria-label="Change app theme" title="Change app theme">${ic('tone')}</button></div>
 <nav>${nav('#/','all','All skills',L.skills.length)}${L.themes.length?nav('#/themes','theme','Themes',L.themes.length):''}${nav('#/favourites','star','Favourites',S.fav.length)}${nav('#/recipes','steps','Recipes',S.recipes.length)}${nav('#/find','find','Find new skills')}${nav('#/later','later','Try later',S.later.length)}</nav>
 <div class="side-h"><span>Categories</span><button data-act="newcat" aria-label="New category">${ic('plus')}</button></div>
 <nav>${cats().map(c=>nav('#/category/'+enc(c.id),'',c.name,shelf(c.id).length)).join('')}${shelf('none').length?nav('#/category/none','','No category',shelf('none').length):''}</nav>
 <div class="side-h"><span>Skill packs</span><button data-act="newpack" aria-label="New skill pack">${ic('plus')}</button></div>
 <nav>${packs().map(p=>nav('#/pack/'+enc(p.id),'',p.name,p.skills.length)).join('')}</nav>
 <nav class="side-end">${nav('#/packs','pack','Packs and sharing')}${nav('#/ai','plug','AI tools')}${nav('#/backup','cloud','Backup',L.backup?.error||L.backup?.waiting?'!':null)}${nav('#/check','health','Health check')}${nav('#/guide','book','Guide')}${nav('#/settings','gear','Settings')}</nav>`}
const bar=`<div class="bar"><button class="btn big sq menu-b" data-act="menu" aria-label="Open menu">${ic('menu')}</button><label class="search">${ic('find')}<span class="sr">Search skills</span><input id="q" type="search" placeholder="What do you want to make?" autocomplete="off" spellcheck="false"><kbd>/</kbd></label><button class="btn pri big" data-act="add" aria-label="Add skill">${ic('plus')}<span>Add skill</span></button></div>`;

/* ---------- search ---------- */
// The app finds matches by meaning as well, and says why. The plain search answers at once.
async function askLibrary(q){try{const a=await fetch('/api/ask?q='+enc(q)).then(r=>r.json());if(ui.q!==q)return;ui.ask={q,score:Object.fromEntries(a.map(x=>[x.id,x.score])),why:Object.fromEntries(a.map(x=>[x.id,x.why]))};if(LIST.includes(route()[0]||''))render(true)}catch{}}
const scoreOf=o=>ui.ask?.q===ui.q&&!o.skill&&ui.ask.score[o.id]||0;
function match(o,q){if(scoreOf(o))return true;const s=o.skill?byId(o.skill):o;const hay=[o.name,s.id,s.what,homeName(s),s.tags.join(' '),s.when.join(' '),s.about,o.skill?'':S.notes[s.id],o.skill?'':L.themes.filter(t=>t.skill===s.id).map(t=>t.name).join(' ')].join(' ').toLowerCase();return q.toLowerCase().split(/\s+/).filter(Boolean).every(w=>hay.includes(w))}

/* ---------- pages ---------- */
// Types inside one category. The AI suggests them on each card and you can change them there.
const kindsOf=list=>[...new Set(list.map(s=>s.kind).filter(Boolean))].sort();
function listPage(title,items,{sub='',tools='',isTheme=false,empty,place='',groups}={}){
  let a=items.filter(o=>!ui.q||match(o,ui.q));const kinds=!ui.q&&place?kindsOf(items):[];if(!kinds.includes(ui.kind))ui.kind='';
  if(ui.kind)a=a.filter(o=>o.kind===ui.kind);if(ui.clip&&!isTheme)a=a.filter(o=>o.clip);
  const split=groups&&!ui.q&&ui.sort==='group';
  a=ui.q&&!isTheme?az(a).sort((x,y)=>scoreOf(y)-scoreOf(x)):ui.sort==='new'&&!isTheme?[...a].sort((x,y)=>y.added.localeCompare(x.added)):az(a);
  const none=groups&&!ui.q&&!ui.clip?L.skills.filter(s=>!s.missing&&!s.resting&&!S.notes[s.id]).length:0;
  $('#body').innerHTML=`<div class="page"><header class="head"><div><h1>${esc(ui.q?`Results for “${ui.q}”`:title)}</h1><p>${ui.q?`${a.length} in ${esc(title)}`:sub}</p></div><div class="row">${tools}${isTheme||items.length<7&&!ui.q&&!ui.clip?'':`${items.some(s=>s.clip)?`<button class="chip" style="height:36px" data-act="clip" aria-pressed="${ui.clip}">With real demo</button>`:''}<span class="sel"><select id="sort" aria-label="Sort">${groups?'<option value="group">By category</option>':''}<option value="az">A to Z</option><option value="new">Newest</option></select>${ic('down')}</span>`}</div></header>
  ${kinds.length>1?`<div class="chips">${['',...kinds].map(k=>`<button class="chip" data-act="kind" data-id="${esc(k)}" aria-pressed="${k===ui.kind}">${esc(k||'All')}</button>`).join('')}</div>`:''}
  ${none?`<div class="nudge"><span><b>${none===1?'1 skill has':none+' skills have'} no remark from you yet.</b> <span class="soft">One line each makes them easy to find again</span></span><button class="btn" data-act="remarks">${ic('note')}Add remarks</button></div>`:''}
  ${!a.length?`<div class="empty">${ui.q||ui.kind||ui.clip?`<h2>No skill matches that</h2><p>Try a simpler word, clear the filters, or look for a new skill online.</p><div class="row mid"><button class="btn" data-act="clear">Clear filters</button>${ui.q?`<button class="btn pri" data-act="hunt">${ic('find')}Search online</button>`:''}</div>`:empty||'<h2>Nothing here yet</h2>'}</div>`
   :split?groups().map(([n,href,list])=>[n,href,az(list.filter(s=>a.includes(s)))]).filter(g=>g[2].length).map(([n,href,list])=>`<section class="group"><header><h2><a href="${href}">${esc(n)}</a></h2><span class="num">${list.length}</span><a href="${href}">Open</a></header>${grid(list)}</section>`).join(''):grid(a)}</div>`;
  if($('#sort'))$('#sort').value=!groups&&ui.sort==='group'?'az':ui.sort;watch()}
const allGroups=()=>[...cats().map(c=>[c.name,'#/category/'+enc(c.id),shelf(c.id)]),...packs().map(p=>[p.name+' pack','#/pack/'+enc(p.id),p.skills.map(byId).filter(Boolean)]),['No category','#/category/none',shelf('none')]];

// Gaps in a prompt, such as [team name], become small boxes to fill in.
const withBlanks=s=>esc(s).replace(/\[([^\[\]\n]{2,40})\]/g,(_,n)=>`<input class="blank" placeholder="${n}" aria-label="${n}" size="${Math.max(6,n.length)}">`);
const readBlanks=el=>[...el.childNodes].map(n=>n.nodeName==='INPUT'?n.value.trim()||`[${n.placeholder}]`:n.childNodes.length?readBlanks(n):n.nodeName==='BR'?'\n':n.textContent).join('');
const mb=n=>n>1e6?(n/1e6).toFixed(n>1e7?0:1)+' MB':Math.max(1,Math.round(n/1e3))+' KB', day=d=>new Date(d.length===10?d+'T00:00':d).toLocaleDateString('en-GB',{day:'numeric',month:'short',year:'numeric'});
const ago=t=>{const m=Math.max(0,Math.round(Date.now()/6e4-t/60));return m<2?'just now':m<60?`${m} minutes ago`:m<2880?`${Math.round(m/60)} hours ago`:`${Math.round(m/1440)} days ago`};
const and=a=>a.length<2?a.join(''):a.slice(0,-1).join(', ')+' and '+a.at(-1);
const stampDay=s=>{const m=String(s).match(/^(\d{4})-?(\d\d)-?(\d\d)[^\d]?(\d\d)?-?:?(\d\d)?/);return m?day(`${m[1]}-${m[2]}-${m[3]}`)+(m[4]?`, ${m[4]}:${m[5]||'00'}`:''):s};
const backupLine=()=>L.backup?.connected?L.backup.last?.at?`Backed up ${ago(L.backup.last.at)}`:'<a href="#/backup">Waiting for the first upload</a>':'<a href="#/backup">Not backed up yet</a>';
function skillPage(id,tid){const s=byId(id);if(!s)return lost();if(isNew(s)){S.met.push(id);save()}const th=L.themes.filter(t=>t.skill===id),cur=th.find(t=>t.id===tid)||th.find(t=>t.clip?.src===s.clip?.src),o=cur?{...s,id:cur.id,clip:cur.clip}:s;
  const like=L.skills.filter(x=>x!==s&&!x.missing).map(x=>({x,k:x.tags.filter(t=>s.tags.includes(t)).length*2+(catOf(x)===catOf(s)?1:0)+(s.kind&&x.kind===s.kind?1:0)})).filter(y=>y.k).sort((a,b)=>b.k-a.k).slice(0,10).map(y=>y.x);
  const say=tid&&cur&&th.length>1?`Use ${id} to make a 10 second video in the ${cur.name} style`:s.prompt, src=L.sources.find(x=>x.id===s.from), I=esc(id), fav=S.fav.includes(id);
  const item=(act,icon,label,cls='')=>`<button data-act="${act}" data-id="${I}" class="${cls}">${ic(icon)}${label}</button>`;
  $('#body').innerHTML=`<div class="page"><div class="skill"><div class="hero"><div class="stage">${shot(o)}</div>
   ${th.length>1?`<nav class="strip" aria-label="Styles this skill can make">${th.map(t=>`<a href="#/skill/${enc(id)}/${enc(t.id)}" ${t===cur?'aria-current="true"':''}><img src="${esc(t.clip.poster)}" alt="">${esc(t.name)}</a>`).join('')}</nav>`:''}${!s.clip&&!s.missing?`<button class="btn wide" data-act="demo" data-id="${I}">${ic('image')}Add a real demo</button>`:''}</div>
  <div class="info"><header><h1>${I}</h1><p class="lead">${esc(s.what)}</p></header>
   ${s.missing?`<div class="notice"><b>This skill is not in its folder any more</b><p>Your remarks are safe. Install it again and this card goes back to normal.</p><div class="row">${s.source?`<button class="btn" data-act="look" data-id="${esc(s.origin?.includes(':')?s.source:s.source)}">${ic('plus')}Install again</button>`:''}<button class="btn" data-act="forget" data-id="${I}">${ic('trash')}Remove card</button></div></div>`:''}
   ${s.resting?`<div class="notice"><b>This skill is resting</b><p>It stays on your PC, but your AI tools do not load it.</p><button class="btn" data-act="wake" data-id="${I}">Wake it up</button></div>`:''}
   ${!s.described&&!s.missing?`<div class="notice"><b>No AI has described this skill yet</b><p>Paste this into Claude or another connected tool, and it fills in the card and asks for your remark.</p><button class="btn" data-act="describe" data-id="${I}">${ic('copy')}Copy the sentence</button></div>`:''}
   <div class="row"><button class="btn pri" data-act="copy">${ic('copy')}Copy prompt</button><button class="btn" data-act="fav" data-id="${I}" aria-pressed="${fav}">${ic('star')}<span>Favourite</span></button>
    <details class="more"><summary class="btn">${ic('more')}More</summary><div class="menu">${item('editcard','pen','Edit card')}${item('demo','image',s.clip?'Change demo':'Add demo')}${item('topack','pack','Move to pack')}${item('torecipe','steps','Add to a recipe')}${item('compare','compare','Compare with another')}${item('sharecard','share','Make a share card')}${s.missing?'':`${item('astext','copy','Copy skill as text')}${s.source?item('update','cloud','Check for a newer version'):''}${item('reveal','folder','Show in folder')}${s.resting?'':item('rest','moon','Rest this skill')}${item('remove','trash','Remove from PC','bad')}`}</div></details></div>
   <section><h3><label for="note">Your remark</label><span class="by">Only you write this</span></h3><textarea id="note" data-id="${I}" placeholder="Why did you save this? Where did you use it?">${esc(S.notes[id]||'')}</textarea></section>
   <section><h3>Try saying${/\[[^\[\]\n]{2,40}\]/.test(say)?'<span class="by">Fill in the boxes first</span>':''}</h3><div class="prompt"><p id="say">${withBlanks(say)}</p></div></section>
   ${s.when.length?`<section><h3>Use it when<span class="by">Written by the AI</span></h3><ul class="uses">${s.when.map(w=>`<li>${esc(w)}</li>`).join('')}</ul></section>`:s.about?`<section><h3>About</h3><p class="soft">${esc(s.about)}</p></section>`:''}
   <section><h3>Works in</h3><div class="works">${TOOLS.map(t=>`<a href="#/ai/${t.id}">${t.name}</a>`).join('')}</div><div id="needs"></div></section>
   <section><h3>Details</h3><dl class="facts"><dt style="align-self:center">Kept in</dt><dd><span class="sel"><select id="cat" data-id="${I}" aria-label="Kept in"><optgroup label="Categories">${cats().map(c=>`<option value="cat:${esc(c.id)}">${esc(c.name)}</option>`).join('')}<option value="cat:none">No category</option><option value="+">New category…</option></optgroup>${packs().length?`<optgroup label="Skill packs">${packs().map(p=>`<option value="pack:${esc(p.id)}">${esc(p.name)}</option>`).join('')}</optgroup>`:''}</select>${ic('down')}</span></dd>
    ${s.kind?`<dt>Type</dt><dd>${esc(s.kind)}</dd>`:''}${s.tags.length?`<dt>Tags</dt><dd>${s.tags.map(esc).join(', ')}</dd>`:''}
    <dt>Source</dt><dd>${s.source?`<a href="${esc(s.source)}" target="_blank" rel="noopener">${esc(s.source.replace('https://github.com/',''))}</a>`:`<span class="mute">Not recorded.</span> <button class="link" data-act="editcard" data-id="${I}">Add the link</button>`}</dd><dt>Added</dt><dd>${day(s.added)}</dd><dt>${s.missing?'Was in':'Found in'}</dt><dd>${esc(src?.name)}</dd><dt>Picture</dt><dd>${o.clip?(o.clip.src?'Demo clip':'Demo picture'):'Drawn cover, no demo clip yet'}</dd><dt>Backup</dt><dd>${backupLine()}</dd></dl><dl class="facts" id="inside" style="margin-top:8px"></dl></section>
  </div></div>${like.length?`<section class="sect"><h2>Similar skills</h2>${grid(like)}</section>`:''}</div>`;
  $('#cat').value=homeKey(s);fit();const h=hero();if($('canvas',h))paint($('canvas',h),POSTER);play(h);watch();$('.strip [aria-current]')?.scrollIntoView({block:'nearest',inline:'center'});if(!s.missing)inside(id)}
// What is really in the skill's folder. Read when its page opens, and kept until something changes.
const looks=new Map;
async function detail(id){const k=id+L.version;if(!looks.has(k)){if(looks.size>60)looks.clear();looks.set(k,await api('detail',{id}))}return looks.get(k)}
const careList=a=>`<ul class="uses">${a.map(c=>`<li>${esc(c.what)} <code>${esc(c.file)}${c.line?', line '+c.line:''}</code></li>`).join('')}</ul>`;
const programs=a=>a.map(p=>esc(p.name)+(p.here?'':' <em class="pill">Not on this PC</em>')).join(', ');
async function inside(id){let d;try{d=await detail(id)}catch{return}const box=$('#inside');if(!box||route()[1]!==id)return;
 $('#needs').innerHTML=d.differs.map(x=>`<p class="soft gap">${esc(x)}</p>`).join('')+(d.programs.length?`<p class="soft gap">Uses ${programs(d.programs)}</p>`:'');
 box.innerHTML=`<dt>Size</dt><dd>${mb(d.size)}, ${d.files} ${d.files===1?'file':'files'}</dd><dt>Scripts</dt><dd>${d.scripts.length?`${d.scripts.length}, such as <code>${esc(d.scripts[0])}</code>`:'None'}</dd>${d.hosts.length?`<dt>Websites</dt><dd>${d.hosts.slice(0,8).map(esc).join(', ')}${d.hosts.length>8?` and ${d.hosts.length-8} more`:''}</dd>`:''}<dt>Licence</dt><dd>${esc(d.licence||'Not stated')}</dd>${d.damaged?`<dt>Problem</dt><dd>${esc(d.damaged)}</dd>`:''}${d.care.length?`<dt>Be careful</dt><dd>${careList(d.care)}</dd>`:''}
  ${d.old.length||d.saved.length?`<dt>Older versions</dt><dd>${d.old.map(w=>`<button class="link" data-act="goback" data-id="${esc(id+'|'+w)}">Before ${esc(stampDay(w))}</button>`).join('<br>')}${d.old.length&&d.saved.length?'<br>':''}${d.saved.slice(1).map(v=>`<button class="link" data-act="oldversion" data-id="${esc(id+'|'+v.commit)}">Backup of ${day(new Date(v.at*1e3).toISOString())}</button>`).join('<br>')||(d.old.length?'':'<span class="mute">None yet</span>')}</dd>`:''}`}
// Fit the hero inside its stage whatever the clip's shape.
function fit(){const st=$('.stage');if(!st)return;const h=hero(),r=1/h.style.aspectRatio.split('/').map(Number).reduce((a,b)=>a/b),W=st.clientWidth-48,H=st.clientHeight-48,w=Math.min(W,H/r);h.style.width=w+'px';const c=$('canvas',h);if(c&&c.dataset.ok)paint(c,POSTER)}

const quilt=p=>{const a=p.skills.map(byId).filter(Boolean);a.sort((x,y)=>!!y.clip-!!x.clip);return `<span class="quilt">${[0,1,2].map(i=>`<i>${a[i]?media(a[i]):''}</i>`).join('')}<span class="lock"></span></span>`};
function packsPage(){$('#body').innerHTML=`<div class="page"><header class="head"><div><h1>Packs and sharing</h1><p>A skill moves out of its category while it is in a pack, so nothing shows up twice. Send a pack to a friend as a single file</p></div><div class="row"><button class="btn" data-act="import">${ic('file')}Open a pack file</button><button class="btn pri" data-act="newpack">${ic('plus')}New pack</button></div></header>
  ${packs().length?`<div class="packs">${packs().map(p=>`<a class="packc" href="#/pack/${enc(p.id)}">${quilt(p)}<div class="cap"><b>${esc(p.name)}</b><span>${p.skills.length} ${p.skills.length===1?'skill':'skills'}${p.note?', '+esc(p.note[0].toLowerCase()+p.note.slice(1)):''}</span></div></a>`).join('')}</div>`:`<div class="empty"><h2>No packs yet</h2><p>A pack is a small set of skills for one kind of job.</p><button class="btn pri" data-act="newpack">New pack</button></div>`}</div>`;$$('.quilt canvas').forEach(cover)}
// Covers inside a quilt are cropped to fill, so draw them at their natural shape and let CSS crop.
function cover(c){const r=Covers.ratio(c.dataset.cover),b=c.parentNode,w=Math.max(b.clientWidth,b.clientHeight/r)*Math.min(devicePixelRatio,2);c.width=w;c.height=w*r;Covers.paint(c,c.dataset.cover,POSTER)}
function packPage(id){const p=packs().find(x=>x.id===id);if(!p)return lost();listPage(p.name,p.skills.map(byId).filter(Boolean),{sub:esc(p.note),tools:`<button class="btn pri" data-act="share" data-id="${esc(id)}">${ic('share')}Share pack</button><button class="btn" data-act="editpack" data-id="${esc(id)}">${ic('pen')}Edit</button>`,empty:`<h2>This pack is empty</h2><p>Pick the skills you want to keep together.</p><button class="btn pri" data-act="editpack" data-id="${esc(id)}">Choose skills</button>`})}

function lost(){$('#body').innerHTML='<div class="page"><div class="empty"><h2>That is not in your library</h2><p>It may have been renamed or removed.</p><a class="btn" href="#/">See all skills</a></div></div>'}

/* ---------- dialogs ---------- */
const dlg=$('#dlg');
function show(title,body,wide){dlg.className=wide?'wide':'';dlg.innerHTML=`<form method="dialog"><div class="d-h"><h2>${esc(title)}</h2><button type="button" class="btn sq" style="background:none" data-act="close" aria-label="Close">${ic('x')}</button></div><div class="d-b">${body}</div></form>`;if(!dlg.open)dlg.showModal()}
const onSubmit=fn=>$('form',dlg).onsubmit=e=>{e.preventDefault();if(fn(new FormData(e.target))!==false){dlg.close();save();side();render(true)}};
dlg.addEventListener('mousedown',e=>{if(e.target===dlg)dlg.close()});
const foot=(label,extra='')=>`<div class="d-f">${extra}<button type="button" class="btn" data-act="close">Cancel</button><button class="btn pri">${label}</button></div>`;
function catDlg(c,then){show(c?'Rename category':'New category',`<label class="f"><span>Name</span><input class="in" name="n" required maxlength="40" value="${esc(c?.name||'')}" placeholder="Discord bots" autofocus></label>${foot(c?'Rename':'Create category')}`);
  onSubmit(f=>{const n=f.get('n').trim();if(!n)return false;if(cats().some(x=>x!==c&&x.name.toLowerCase()===n.toLowerCase())){toast('You already have that category');return false}if(c)c.name=n;else{const id=unique(slug(n),cats());cats().push({id,name:n});then?.(id)}toast(c?'Category renamed':`${n} created`)})}
function packDlg(p,pre=[]){const has=p?p.skills:pre;show(p?'Edit pack':'New skill pack',`<label class="f"><span>Name</span><input class="in" name="n" required maxlength="50" value="${esc(p?.name||'')}" placeholder="Reel kit" autofocus></label><label class="f"><span>What is it for?</span><input class="in" name="d" maxlength="140" value="${esc(p?.note||'')}" placeholder="Everything for a vertical reel"></label><div class="f"><span>Skills</span><div class="pick">${[...L.skills].sort((a,b)=>has.includes(b.id)-has.includes(a.id)||a.id.localeCompare(b.id)).map(s=>`<label class="check"><input type="checkbox" name="s" value="${esc(s.id)}" ${has.includes(s.id)?'checked':''}><span title="${esc(s.id)}">${esc(s.id)}</span>${packOf(s)&&packOf(s)!==p?`<small>${esc(packOf(s).name)}</small>`:''}</label>`).join('')}</div></div><p class="soft">Skills you tick move here from their category or other pack. Untick one and it goes back to its category.</p>${foot(p?'Save pack':'Create pack',p?`<button type="button" class="btn bad" style="margin-right:auto" data-act="delpack" data-id="${esc(p.id)}">Delete pack</button>`:'')}`,true);
  onSubmit(f=>{const n=f.get('n').trim();if(!n)return false;const v={name:n,note:f.get('d').trim(),skills:f.getAll('s')};packs().forEach(x=>x.skills=x.skills.filter(y=>!v.skills.includes(y)));if(p)Object.assign(p,v);else{const id=unique(slug(n),packs());packs().push({id,...v});location.hash='#/pack/'+enc(id)}toast(p?'Pack saved':'Pack created')})}
function toPack(id){const now=packOf(byId(id));show('Move to pack',`<div>${packs().map(p=>`<label class="check"><input type="radio" name="p" value="${esc(p.id)}" required ${p===now?'checked':''}><span>${esc(p.name)}</span></label>`).join('')||'<p class="soft">You have no packs yet.</p>'}${now?`<label class="check"><input type="radio" name="p" value=""><span>Take it out, back to ${esc(catName(catOf(byId(id))))}</span></label>`:''}</div>${packs().length?foot('Move',`<button type="button" class="btn" style="margin-right:auto" data-act="newpackwith" data-id="${esc(id)}">${ic('plus')}New pack</button>`):`<div class="d-f"><button type="button" class="btn pri" data-act="newpackwith" data-id="${esc(id)}">${ic('plus')}New pack</button></div>`}`);
  onSubmit(f=>{const v=f.get('p');move(id,v?'pack:'+v:'cat:'+(known(byId(id))?catOf(byId(id)):'none'));toast(`Moved to ${homeName(byId(id))}`)})}
let passed=new Set;
function remarkDlg(){const s=az(L.skills.filter(x=>!x.missing&&!x.resting&&!S.notes[x.id]&&!passed.has(x.id)))[0];if(!s){passed=new Set;return toast('That was the last one')}
 show(s.id,`<div class="prompt" style="align-items:center"><span style="width:132px;flex:none">${shot(s).replace(/aspect-ratio:[^;]+/,'aspect-ratio:4/3')}</span><p>${esc(s.what)}</p></div><label class="f"><span>Why did you save this? Where will you use it?</span><textarea name="r" placeholder="For the match intro on tournament streams" autofocus></textarea></label><div class="d-f"><button type="button" class="btn" style="margin-right:auto" data-act="close">Stop here</button><button type="button" class="btn" data-act="pass" data-id="${esc(s.id)}">Skip</button><button class="btn pri">Save and next</button></div>`);
 const c=$('canvas',dlg);if(c)paint(c,POSTER);
 onSubmit(f=>{const v=f.get('r').trim();if(!v)return false;S.notes[s.id]=v;setTimeout(remarkDlg,60)})}

/* ---------- actions ---------- */
const A={
 menu(){document.body.classList.toggle("open")},close(){dlg.close()},
 skins(){show('App theme',skins(),true)},skin(k){S.theme=k;wear(k);save()},
 newcat(){catDlg()},editcat(id){catDlg(cats().find(c=>c.id===id))},
 delcat(id){const c=cats().find(x=>x.id===id),n=shelf(id).length;show(`Delete ${c.name}?`,`<p class="soft">${n?`Its ${n} ${n===1?'skill moves':'skills move'} to “No category”. No skill is deleted.`:'It has no skills in it.'}</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Delete category</button></div>`);onSubmit(()=>{L.skills.forEach(s=>{if(catOf(s)===id)S.cat[s.id]='none'});S.cats=cats().filter(x=>x!==c);toast('Category deleted')})},
 newpack(){packDlg()},newpackwith(id){packDlg(null,[id])},editpack(id){packDlg(packs().find(p=>p.id===id))},topack:toPack,
 delpack(id){const p=packs().find(x=>x.id===id);show(`Delete ${p.name}?`,`<p class="soft">The skills inside go back to their categories.</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Delete pack</button></div>`);onSubmit(()=>{S.packs=packs().filter(x=>x!==p);location.hash='#/packs';toast('Pack deleted')})},
 fav(id){const on=!S.fav.includes(id);S.fav=on?[...S.fav,id]:S.fav.filter(x=>x!==id);$$('[data-act=fav]').forEach(b=>b.dataset.id===id&&b.setAttribute('aria-pressed',on));save();side();if(!on&&route()[0]==='favourites')render(true)},
 forget(id){show(`Remove the card for ${id}?`,`<p class="soft">It leaves the gallery, your favourites and its pack. Your remarks are kept, and come back if you install the skill again.</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Remove card</button></div>`);
  onSubmit(()=>{S.gone.push(id);S.fav=S.fav.filter(x=>x!==id);packs().forEach(p=>p.skills=p.skills.filter(x=>x!==id));take(L);location.hash='#/';toast('Card removed')})},
 copy(){copy(readBlanks($('#say')),'Prompt copied. Paste it into any AI tool')},grab(i){copy(document.getElementById(i).textContent,'Copied')},
 remarks(){remarkDlg()},pass(id){passed.add(id);remarkDlg()},
 async window(id){const page=`#/category/${enc(id)}`;try{if((await api('window',{page})).opened)return}catch{}window.open('/?only'+page,'_blank','popup,width=940,height=860')},
 clip(){ui.clip=!ui.clip;render(true)},kind(k){ui.kind=k;render(true)},clear(){ui.q=ui.kind='';ui.clip=false;$('#q').value='';render(true)},
};
document.addEventListener('click',e=>{const b=e.target.closest('[data-act]');if(b){e.preventDefault();const m=b.closest('details.more');if(m)m.open=false;Promise.resolve(A[b.dataset.act](b.dataset.id,b)).catch(x=>toast(x.message,6000))}else if(e.target.id==='scrim'||e.target.closest('#side a'))document.body.classList.remove('open')});
// Links to the web open in the normal browser, also from the app's own window.
document.addEventListener('click',e=>{const a=e.target.closest('a[target=_blank]');if(a&&L.in_app){e.preventDefault();api('open-link',{url:a.href}).catch(x=>toast(x.message))}$$('details.more[open]').forEach(d=>d.contains(e.target)||(d.open=false))});
document.addEventListener('change',e=>{const t=e.target;if(t.id==='sort'){ui.sort=t.value;render(true)}if(t.id==='cat'){const id=t.dataset.id;if(t.value==='+'){t.value=homeKey(byId(id));catDlg(null,c=>move(id,'cat:'+c))}else{move(id,t.value);save();side();toast(`Moved to ${homeName(byId(id))}`)}}});
let qT,askT;document.addEventListener('input',e=>{const t=e.target;if(t.id==='note'){const v=t.value.trim();if(v)S.notes[t.dataset.id]=v;else delete S.notes[t.dataset.id];save()}
 if(t.id==='q'){ui.q=t.value.trim();ui.ask=null;clearTimeout(askT);if(ui.q.length>2)askT=setTimeout(()=>askLibrary(ui.q),220);clearTimeout(qT);qT=setTimeout(()=>{if(!LIST.includes(route()[0]||''))location.hash='#/';else render(true)},90)}});
document.addEventListener('keydown',e=>{if(e.key==='/'&&!/INPUT|TEXTAREA|SELECT/.test(e.target.tagName)&&!dlg.open){e.preventDefault();$('#q').focus()}
 if(e.key==='Escape'&&!dlg.open){if($('details.more[open]'))$('details.more[open]').open=false;else if(document.body.classList.contains('open'))document.body.classList.remove('open');else if(e.target.id==='q'&&ui.q)A.clear();else if(route()[0]==='skill'&&e.target.tagName!=='TEXTAREA')history.length>1?history.back():location.hash='#/'}});

/* ---------- router ---------- */
const LIST=['','themes','favourites','category','pack'];const scrolls={};let last='';
function render(keep){stop();const [a='',b,c]=route(),m=$('#main'),y=m.scrollTop;
 ({'':()=>listPage('All skills',L.skills,{sub:[[L.skills,'skill'],[L.themes,'theme'],[packs(),'pack']].filter(([a])=>a.length).map(([a,n])=>`${a.length} ${n}${a.length>1?'s':''}`).join(', '),groups:allGroups,empty:`<h2>No skills yet</h2><p>Paste a link to your first skill, or search online for one.</p><div class="row mid"><button class="btn pri" data-act="add">${ic('plus')}Add a skill</button><a class="btn" href="#/find">Find new skills</a></div>`}),
  themes:()=>listPage('Themes',L.themes,{sub:'Pick a look first. Each one opens the skill that makes it',isTheme:true}),
  favourites:()=>listPage('Favourites',S.fav.map(byId).filter(Boolean),{sub:'The skills you reach for most',empty:'<h2>No favourites yet</h2><p>Press the star on any skill to keep it here.</p><a class="btn" href="#/">See all skills</a>'}),
  category:()=>{const none=b==='none';if(!none&&!cats().some(x=>x.id===b))return lost();const it=shelf(b);listPage(none?'No category':catName(b),it,{place:b,tools:`<button class="btn" data-act="window" data-id="${esc(b)}">${ic('win')}Open in its own window</button>`,sub:`${it.length} ${it.length===1?'skill':'skills'}`,empty:'<h2>No skills here yet</h2><p>Open any skill and change its category, or ask your AI tool to file one here.</p>'})},
  skill:()=>skillPage(b,c),packs:packsPage,pack:()=>packPage(b),ai:()=>aiPage(b),find:findPage,later:laterPage,recipes:recipesPage,recipe:()=>recipePage(b),compare:()=>comparePage(b,c),check:()=>checkPage(b),backup:backupPage,guide:()=>guidePage(b),settings:settingsPage}[a]||lost)();
 document.title=(({skill:b,pack:packs().find(p=>p.id===b)?.name,category:catName(b),themes:'Themes',packs:'Packs',ai:AI.find(x=>x.id===b)?.name||'AI tools',find:'Find new skills',later:'Try later',recipes:'Recipes',recipe:S.recipes.find(r=>r.id===b)?.name,compare:'Compare',check:'Health check',backup:'Backup',guide:'Guide',settings:'Settings',favourites:'Favourites'})[a]||'All skills')+' · Skill Hunter';
 m.scrollTop=keep?y:scrolls[location.hash]||0}
addEventListener('hashchange',()=>{const [a,b]=route(),[p,q]=last.slice(2).split('/');ui.kind='';if(!LIST.includes(a||'')&&ui.q){ui.q='';ui.ask=null;$('#q').value=''}side();render(a==='skill'&&p==='skill'&&b===decodeURIComponent(q||''));last=location.hash});
$('#main').addEventListener('scroll',e=>{scrolls[location.hash]=e.target.scrollTop},{passive:true});

/* ---------- live library ---------- */
// Uses a fresh copy of the gallery: leaves out cards the user removed, and forgets that choice once the skill is back on disk.
function take(g){const back=new Set(g.skills.filter(s=>!s.missing).map(s=>s.id));S.gone=S.gone.filter(id=>!back.has(id));
 L={...g,skills:g.skills.filter(s=>!S.gone.includes(s.id))};L.themes=g.themes.filter(t=>byId(t.skill))}
const list=a=>a.length>2?`${a.length} skills`:a.join(' and ');
let stale=false, asking=false;
// Never redraw under the user's hands: while a dialog is open or a remark is being typed, wait.
function refresh(){if(dlg.open||document.activeElement?.matches('#note,#cat')){stale=true;return}stale=false;side();render(true)}
async function check(now){if(asking||document.hidden&&now!==true)return;asking=true;if(stale)refresh();
 try{await saving;const {version,rev}=await fetch('/api/version').then(r=>r.json());let theirs=false;
  if(rev!==(S.rev??0)&&!saveT&&!dlg.open){const t=await fetch('/api/state').then(r=>r.json());if(!saveT&&!dlg.open&&(t.rev??0)!==(S.rev??0)){combine(t);theirs=true}}
  if(version!==L.version){const g=await fetch('/api/library').then(r=>r.json()),was=new Map(L.skills.map(s=>[s.id,!!s.missing]));take(g);
   const added=L.skills.filter(s=>!s.missing&&was.get(s.id)!==false),lost=L.skills.filter(s=>s.missing&&was.get(s.id)===false).map(s=>s.id);
   refresh();save();
   if(theirs);else if(added.length)toast(added.length===1?`${added[0].id} added to ${homeName(added[0])}`:`${added.length} skills added`);
   else if(lost.length)toast(`${list(lost)} removed from disk. Remarks kept`)}else if(theirs)refresh()}catch{}   // the server is off: try again at the next tick
 asking=false}
// After a button changed something on the PC: show it now instead of at the next check.
async function sync(){if(saveT)flush();while(asking)await new Promise(r=>setTimeout(r,60));await check(true)}
dlg.addEventListener('close',()=>stale&&setTimeout(refresh));
document.addEventListener('focusout',e=>stale&&e.target.matches('#note,#cat')&&setTimeout(refresh,400));
document.addEventListener('visibilitychange',check);setInterval(check,3000);

if(location.search.startsWith('?only'))document.body.classList.add('only');
(async()=>{try{[L,S]=await Promise.all([fetch('/api/library').then(r=>r.json()),fetch('/api/state').then(r=>r.json())])}catch{$('#main').innerHTML='<div class="empty"><h2>Skill Hunter is not running</h2><p>Start it from the Start menu, then reload this page.</p></div>';return}
 base=JSON.parse(JSON.stringify(S));tidy();const g=L;L={...g,skills:[],themes:[]};if(!S.met){S.met=g.skills.map(s=>s.id);save()}take(g);wear(S.theme);await document.fonts.load('700 20px "Instrument Sans"');await document.fonts.load('400 20px "Instrument Sans"');await document.fonts.load('400 20px "JetBrains Mono"');
 $('#main').innerHTML=bar+'<div id="body"></div>';last=location.hash;side();render();$('#main').focus();const n=L.skills.filter(isNew).map(s=>s.id);if(!S.welcomed&&!document.body.classList.contains('only'))welcome();else if(n.length)toast(`New in your library: ${list(n)}`);window.takeOpened=()=>{const f=window.openedFile;window.openedFile=null;if(f)look(f)};takeOpened();
 if(L.in_app&&!document.body.classList.contains('only'))setTimeout(()=>api('app-update').then(v=>v.version&&toast(`Version ${v.version} is ready. You can update in Settings`,8000)).catch(()=>{}),20000)})();
