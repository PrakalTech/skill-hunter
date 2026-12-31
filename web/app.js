const $=(s,r=document)=>r.querySelector(s), $$=(s,r=document)=>[...r.querySelectorAll(s)];
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const enc=encodeURIComponent;
const PATHS={
 all:'M3 3h5v7H3zM10 3h5v4h-5zM3 12h5v3H3zM10 9h5v6h-5z', theme:'M9 2.5a6.5 6.5 0 1 0 0 13c1.2 0 1.6-.8 1.3-1.7-.4-1.1.2-2 1.4-2h1.6c1.4 0 2.2-.9 2.2-2.4C15.500 5.300 12.600 2.500 9 2.500zM5.800 9h.01M7.300 5.900h.01M11 5.900h.01',
 star:'M9 2.300l2 4.200 4.600.600-3.400 3.200.900 4.600L9 12.600l-4.100 2.300.900-4.600L2.400 7.100 7 6.500z', pen:'M3 15l.700-3.200L12 3.500 14.500 6l-8.300 8.300zM10.500 5L13 7.500',
 pack:'M2.500 5.500L9 2.500l6.500 3v7L9 15.500l-6.500-3zM2.500 5.500L9 8.500l6.500-3M9 8.500v7', gear:'M3 5.500h6M13 5.500h2M3 12.500h2M9 12.500h6M11 3.500v4M7 10.500v4', plug:'M6 2.500v3.500M12 2.500v3.500M4 6h10v2.500a5 5 0 0 1-10 0zM9 13.500v2',
 plus:'M9 3.500v11M3.500 9h11', find:'M8 13A5 5 0 1 0 8 3a5 5 0 0 0 0 10zM11.700 11.700L15 15', copy:'M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3', x:'M4.500 4.500l9 9M13.500 4.500l-9 9', down:'M5 7.500l4 4 4-4', back:'M10.500 4.500L6 9l4.500 4.500', share:'M9 11V2.500M6 5.500l3-3 3 3M4 9v6h10V9', menu:'M3 5h12M3 9h12M3 13h12', dot:'M9 9h.01M4.500 9h.01M13.500 9h.01', file:'M4.500 2.500h6l3 3v10h-9zM10.500 2.500v3h3', tone:'M9 2.500a6.500 6.500 0 1 0 0 13zM9 2.500a6.500 6.500 0 0 1 0 13M9 6l4.500-1.500M9 9h6.500M9 12l4.500 1.500', trash:'M3.500 5h11M7 5V3h4v2M5 5l.700 10h6.600L13 5', note:'M3.500 3.500h11v8l-3 3h-8zM6 7h6M6 10h3',
};
const ic=n=>`<svg class="i" viewBox="0 0 18 18" aria-hidden="true"><path d="${PATHS[n]}"/></svg>`;

let L={skills:[]}, S={met:[],gone:[],fav:[],notes:{},cat:{},cats:null,packs:null}, ui={q:'',tag:'',sort:'mix',clip:false};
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
// Someone else saved too. Start from their copy and put this page's own changes on top.
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
function blend(b,m,t){const o=new Map(t);new Set([...b.keys(),...m.keys()]).forEach(k=>{if(!same(b.get(k),m.get(k)))m.has(k)?o.set(k,m.get(k)):o.delete(k)});return o}
function combine(t){const b=base,m=S,obj=k=>Object.fromEntries(blend(...[b,m,t].map(x=>new Map(Object.entries(x[k]||{}))))),set=k=>[...blend(...[b,m,t].map(x=>new Map((x[k]||[]).map(v=>[v,1])))).keys()],rows=k=>[...blend(...[b,m,t].map(x=>new Map((x[k]||[]).map(v=>[v.id,v])))).values()];
 const n={...t,notes:obj('notes'),cat:obj('cat'),fav:set('fav'),gone:set('gone'),met:set('met'),cats:rows('cats'),packs:rows('packs'),theme:same(b.theme,m.theme)?t.theme:m.theme};
 for(const [k,mine] of Object.entries(m.notes)){const was=b.notes?.[k]??'',their=t.notes?.[k]??'';if(mine!==was&&their!==was&&mine!==their&&their.startsWith(was))n.notes[k]=mine+(was?'':'\n')+their.slice(was.length)}   // both added to one remark: keep both
 base=JSON.parse(JSON.stringify(t));S=n;tidy();if(S.theme!==m.theme)wear(S.theme);
 const box=$('#note');if(box&&document.activeElement===box&&box.value.trim()!==(S.notes[box.dataset.id]||'')){const [x,y]=[box.selectionStart,box.selectionEnd];box.value=S.notes[box.dataset.id]||'';box.setSelectionRange(x,y)}
 if(t.last&&t.last.at!==m.last?.at)toast(t.last.text)}
// Fill in what an older or new library lacks, and keep every skill in one pack at most.
function tidy(){S={notes:{},cat:{},fav:[],gone:[],...S};S.cats??=L.categories;S.packs??=L.packs;if(!SKINS.some(x=>x[0]===S.theme))S.theme='graphite';const once=new Set;S.packs.forEach(p=>p.skills=p.skills.filter(x=>!once.has(x)&&once.add(x)))}
addEventListener('pagehide',()=>saveT&&flush());
let toastT;function toast(m){const t=$('#toast');t.textContent=m;if(t.matches(':popover-open'))t.hidePopover();t.showPopover();t.classList.add('on');clearTimeout(toastT);toastT=setTimeout(()=>{t.classList.remove('on');toastT=setTimeout(()=>t.hidePopover(),220)},2600)}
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

/* ---------- masonry ---------- */
let feeds=[];
function card(o){const th=o.skill, s=th?byId(o.skill):o, on=S.fav.includes(o.id), note=!th&&S.notes[o.id];
  return `<div class="cell${s.missing?' gone':''}"><a class="card" href="#/skill/${enc(s.id)}${th?'/'+enc(o.id):''}">${shot(o)}<div class="cap"><b>${esc(th?o.name:o.id)}${!th&&o.missing?'<em class="pill">Missing</em>':!th&&isNew(o)?'<em class="pill new">New</em>':''}</b><span>${esc(th?'Made with '+s.id:o.what)}</span></div></a>${note?`<div class="note-m">${ic('note')}<span>${esc(note.length>110?note.slice(0,110)+'…':note)}</span></div>`:''}${th?'':`<button class="fav" data-act="fav" data-id="${esc(o.id)}" aria-pressed="${on}" aria-label="Favourite ${esc(o.id)}">${ic('star')}</button>`}</div>`}
function layout(f,force){const w=f.el.clientWidth;if(!w)return;const n=Math.max(2,Math.floor((w+20)/(innerWidth<821?170:256)));if(f.n===n&&!force)return;f.n=n;const col=(w-20*(n-1))/n,h=Array(n).fill(0),out=Array.from({length:n},()=>[]);
  f.items.forEach(o=>{const i=h.indexOf(Math.min(...h));out[i].push(card(o));h[i]+=col*ratioOf(o)+88+(S.notes[o.id]?50:0)});
  f.el.innerHTML=out.map(c=>`<div>${c.join('')}</div>`).join('');$$('canvas',f.el).forEach(c=>seen.observe(c))}
function feed(sel,items){const el=$(sel);if(!el)return;const f={el,items};feeds.push(f);layout(f,true)}
let rz;addEventListener('resize',()=>{clearTimeout(rz);rz=setTimeout(()=>{fit();feeds.forEach(f=>layout(f));$$('canvas[data-ok]').forEach(c=>paint(c,POSTER))},120)});
// The feed opens with a mix, one from each category in turn, with clips spread out.
const deal=a=>{const g={};a.forEach(s=>(g[catOf(s)]??=[]).push(s));const q=Object.values(g),o=[];while(o.length<a.length)q.forEach(x=>x.length&&o.push(x.shift()));return o};
const mix=a=>{const v=deal(a.filter(s=>s.clip)),d=deal(a.filter(s=>!s.clip));return a.map((_,i)=>(i%5===0||i%5===2?v.shift()??d.shift():d.shift()??v.shift()))};

/* ---------- shell ---------- */
const route=()=>location.hash.slice(2).split('/').map(x=>{try{return decodeURIComponent(x)}catch{return x}});
const nav=(href,icon,label,n)=>`<a class="nav" href="${href}" ${('#/'+route().map(enc).join('/'))===href||(href==='#/'&&!route()[0])?'aria-current="page"':''}>${icon?ic(icon):''}<span>${esc(label)}</span>${n!=null?`<span class="num">${n}</span>`:''}</a>`;
function side(){$('#side').innerHTML=`<div class="brand-row"><a class="brand" href="#/">${LOGO}Skill Hunter</a><button data-act="skins" aria-label="Change app theme" title="Change app theme">${ic('tone')}</button></div>
 <nav>${nav('#/','all','All skills',L.skills.length)}${L.themes.length?nav('#/themes','theme','Themes',L.themes.length):''}${nav('#/favourites','star','Favourites',S.fav.length)}</nav>
 <div class="side-h"><span>Categories</span><button data-act="newcat" aria-label="New category">${ic('plus')}</button></div>
 <nav>${cats().map(c=>nav('#/category/'+enc(c.id),'',c.name,shelf(c.id).length)).join('')}${shelf('none').length?nav('#/category/none','','No category',shelf('none').length):''}</nav>
 <div class="side-h"><span>Skill packs</span><button data-act="newpack" aria-label="New skill pack">${ic('plus')}</button></div>
 <nav>${packs().map(p=>nav('#/pack/'+enc(p.id),'',p.name,p.skills.length)).join('')}</nav>
 <nav class="side-end">${nav('#/packs','pack','Packs and sharing')}${nav('#/claude','plug','Claude connector')}${nav('#/settings','gear','Settings')}</nav>`}
const bar=`<div class="bar"><button class="btn big sq menu-b" data-act="menu" aria-label="Open menu">${ic('menu')}</button><label class="search">${ic('find')}<span class="sr">Search skills</span><input id="q" type="search" placeholder="What do you want to make?" autocomplete="off" spellcheck="false"><kbd>/</kbd></label><button class="btn pri big" data-act="add" aria-label="Add skill">${ic('plus')}<span>Add skill</span></button></div>`;

/* ---------- search ---------- */
function match(o,q){const s=o.skill?byId(o.skill):o;const hay=[o.name,s.id,s.what,homeName(s),s.tags.join(' '),s.when.join(' '),s.about,o.skill?'':S.notes[s.id],o.skill?'':L.themes.filter(t=>t.skill===s.id).map(t=>t.name).join(' ')].join(' ').toLowerCase();return q.toLowerCase().split(/\s+/).filter(Boolean).every(w=>hay.includes(w))}

/* ---------- pages ---------- */
function listPage(title,items,{sub='',tools='',isTheme=false,empty}={}){
  let a=items.filter(o=>!ui.q||match(o,ui.q));const found=a;
  const count={};found.forEach(o=>(o.tags||[]).forEach(t=>count[t]=(count[t]||0)+1));
  const tags=Object.entries(count).filter(([t,n])=>n>1||t===ui.tag).sort((x,y)=>y[1]-x[1]).slice(0,14).map(x=>x[0]);
  if(ui.tag)a=a.filter(o=>o.tags?.includes(ui.tag));if(ui.clip&&!isTheme)a=a.filter(o=>o.clip);
  if(!isTheme)a=ui.sort==='new'?[...a].sort((x,y)=>y.added.localeCompare(x.added)):ui.sort==='az'?[...a].sort((x,y)=>x.id.localeCompare(y.id)):(m=>[...m.filter(isNew),...m.filter(s=>!isNew(s))])(mix([...a]));
  $('#body').innerHTML=`<div class="page"><header class="head"><div><h1>${esc(ui.q?`Results for “${ui.q}”`:title)}</h1><p>${ui.q?`${a.length} in ${esc(title)}`:sub}</p></div><div class="row">${tools}${isTheme||items.length<7&&!ui.q&&!ui.clip?'':`${L.skills.some(s=>s.clip)?`<button class="chip" style="height:36px" data-act="clip" aria-pressed="${ui.clip}">With demo clip</button>`:''}<span class="sel"><select id="sort" aria-label="Sort"><option value="mix">Mixed</option><option value="new">Newest</option><option value="az">A to Z</option></select>${ic('down')}</span>`}</div></header>
  ${tags.length>2&&!isTheme||ui.tag?`<div class="chips">${tags.map(t=>`<button class="chip" data-act="tag" data-id="${esc(t)}" aria-pressed="${t===ui.tag}">${esc(t)}</button>`).join('')}</div>`:''}
  ${a.length?'<div class="feed"></div>':`<div class="empty">${ui.q||ui.tag||ui.clip?`<h2>No skill matches that</h2><p>Try a simpler word, or clear the filters.</p><button class="btn" data-act="clear">Clear filters</button>`:empty||'<h2>Nothing here yet</h2>'}</div>`}</div>`;
  if($('#sort'))$('#sort').value=ui.sort;feed('.feed',a)}

function skillPage(id,tid){const s=byId(id);if(!s)return lost();if(isNew(s)){S.met.push(id);save()}const th=L.themes.filter(t=>t.skill===id),cur=th.find(t=>t.id===tid)||th.find(t=>t.clip.src===s.clip?.src),o=cur?{...s,id:cur.id,clip:cur.clip}:s;
  const like=L.skills.filter(x=>x!==s).map(x=>({x,k:x.tags.filter(t=>s.tags.includes(t)).length*2+(catOf(x)===catOf(s)?1:0)})).filter(y=>y.k).sort((a,b)=>b.k-a.k).slice(0,10).map(y=>y.x);
  const say=tid&&cur&&th.length>1?`Use ${id} to make a 10 second video in the ${cur.name} style`:s.prompt, src=L.sources.find(x=>x.id===s.from);
  $('#body').innerHTML=`<div class="page"><div class="skill"><div class="hero"><div class="stage">${shot(o)}</div>
   ${th.length>1?`<nav class="strip" aria-label="Styles this skill can make">${th.map(t=>`<a href="#/skill/${enc(id)}/${enc(t.id)}" ${t===cur?'aria-current="true"':''}><img src="${esc(t.clip.poster)}" alt="">${esc(t.name)}</a>`).join('')}</nav>`:''}</div>
  <div class="info"><header><h1>${esc(id)}</h1><p class="lead">${esc(s.what)}</p></header>
   ${s.missing?`<div class="notice"><b>This skill is not in its folder any more</b><p>Your remarks are safe. Install it again and this card goes back to normal.</p><button class="btn" data-act="forget" data-id="${esc(id)}">${ic('trash')}Remove card</button></div>`:''}
   <div class="row"><button class="btn pri" data-act="copy">${ic('copy')}Copy prompt</button><button class="btn" data-act="fav" data-id="${esc(id)}" aria-pressed="${S.fav.includes(id)}">${ic('star')}<span>Favourite</span></button><button class="btn" data-act="topack" data-id="${esc(id)}">${ic('pack')}Move to pack</button></div>
   <section><h3><label for="note">Your remarks</label></h3><textarea id="note" data-id="${esc(id)}" placeholder="Why did you save this? Where did you use it?">${esc(S.notes[id]||'')}</textarea></section>
   <section><h3>Try saying</h3><div class="prompt"><p id="say">${esc(say)}</p></div></section>
   ${s.when.length?`<section><h3>Use it when</h3><ul class="uses">${s.when.map(w=>`<li>${esc(w)}</li>`).join('')}</ul></section>`:s.about?`<section><h3>About</h3><p class="soft">${esc(s.about)}</p></section>`:''}
   <section><h3>Details</h3><dl class="facts"><dt style="align-self:center">Kept in</dt><dd><span class="sel"><select id="cat" data-id="${esc(id)}" aria-label="Kept in"><optgroup label="Categories">${cats().map(c=>`<option value="cat:${esc(c.id)}">${esc(c.name)}</option>`).join('')}<option value="cat:none">No category</option><option value="+">New category…</option></optgroup>${packs().length?`<optgroup label="Skill packs">${packs().map(p=>`<option value="pack:${esc(p.id)}">${esc(p.name)}</option>`).join('')}</optgroup>`:''}</select>${ic('down')}</span></dd>
    ${s.tags.length?`<dt>Tags</dt><dd>${s.tags.map(esc).join(', ')}</dd>`:''}
    <dt>Source</dt><dd>${s.source?`<a href="${esc(s.source)}" target="_blank" rel="noopener">${esc(s.source.replace('https://github.com/',''))}</a>`:'<span class="mute">Not recorded</span>'}</dd><dt>Added</dt><dd>${new Date(s.added+'T00:00').toLocaleDateString('en-GB',{day:'numeric',month:'short',year:'numeric'})}</dd><dt>${s.missing?'Was in':'Found in'}</dt><dd>${esc(src?.name)}</dd><dt>Picture</dt><dd>${o.clip?(o.clip.src?'Demo clip':'Demo picture'):'Drawn cover, no demo clip yet'}</dd></dl></section>
  </div></div>${like.length?'<section class="sect"><h2>Similar skills</h2><div class="feed"></div></section>':''}</div>`;
  $('#cat').value=homeKey(s);fit();const h=hero();if($('canvas',h))paint($('canvas',h),POSTER);play(h);feed('.sect .feed',like);$('.strip [aria-current]')?.scrollIntoView({block:'nearest',inline:'center'})}
// Fit the hero inside its stage whatever the clip's shape.
function fit(){const st=$('.stage');if(!st)return;const h=hero(),r=1/h.style.aspectRatio.split('/').map(Number).reduce((a,b)=>a/b),W=st.clientWidth-48,H=st.clientHeight-48,w=Math.min(W,H/r);h.style.width=w+'px';const c=$('canvas',h);if(c&&c.dataset.ok)paint(c,POSTER)}

const quilt=p=>{const a=p.skills.map(byId).filter(Boolean);a.sort((x,y)=>!!y.clip-!!x.clip);return `<span class="quilt">${[0,1,2].map(i=>`<i>${a[i]?media(a[i]):''}</i>`).join('')}<span class="lock"></span></span>`};
function packsPage(){$('#body').innerHTML=`<div class="page"><header class="head"><div><h1>Packs and sharing</h1><p>A skill moves out of its category while it is in a pack, so nothing shows up twice. Send a pack to a friend as a single file</p></div><div class="row"><button class="btn" data-act="import">${ic('file')}Open a pack file</button><button class="btn pri" data-act="newpack">${ic('plus')}New pack</button></div></header>
  ${packs().length?`<div class="packs">${packs().map(p=>`<a class="packc" href="#/pack/${enc(p.id)}">${quilt(p)}<div class="cap"><b>${esc(p.name)}</b><span>${p.skills.length} ${p.skills.length===1?'skill':'skills'}${p.note?', '+esc(p.note[0].toLowerCase()+p.note.slice(1)):''}</span></div></a>`).join('')}</div>`:`<div class="empty"><h2>No packs yet</h2><p>A pack is a small set of skills for one kind of job.</p><button class="btn pri" data-act="newpack">New pack</button></div>`}</div>`;$$('.quilt canvas').forEach(cover)}
// Covers inside a quilt are cropped to fill, so draw them at their natural shape and let CSS crop.
function cover(c){const r=Covers.ratio(c.dataset.cover),b=c.parentNode,w=Math.max(b.clientWidth,b.clientHeight/r)*Math.min(devicePixelRatio,2);c.width=w;c.height=w*r;Covers.paint(c,c.dataset.cover,POSTER)}
function packPage(id){const p=packs().find(x=>x.id===id);if(!p)return lost();listPage(p.name,p.skills.map(byId).filter(Boolean),{sub:esc(p.note),tools:`<button class="btn pri" data-act="share" data-id="${esc(id)}">${ic('share')}Share pack</button><button class="btn" data-act="editpack" data-id="${esc(id)}">${ic('pen')}Edit</button>`,empty:`<h2>This pack is empty</h2><p>Pick the skills you want to keep together.</p><button class="btn pri" data-act="editpack" data-id="${esc(id)}">Choose skills</button>`})}

const SAY=['Install this skill and save it in Skill Hunter under Motion graphics. I will use it for tournament intros.','Find me a skill for lower thirds, then store it in Skill Hunter with a demo.','Make a new category called Discord bots in Skill Hunter.','Which of my skills can make a vertical reel?'];
const CAN=[['Add a skill','with its category, purpose and your note'],['Make a category','when none of yours fits'],['Attach a demo','a short clip or picture of the result'],['Find a skill','by what you want to make'],['Build a pack','ready to send to a friend']];
function claudePage(){$('#body').innerHTML=`<div class="page"><header class="head"><div><h1>Claude connector</h1><p>Lets Claude add to this library while you work, so you never have to stop and file a skill yourself</p></div><span class="soon" style="background:var(--raised)">${L.connector.seen?`Connected. Last opened by Claude ${new Date(L.connector.seen*1000).toLocaleString('en-GB',{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'})}`:'Not connected yet'}</span></header><div class="two">
  <section class="panel"><h2>What to say</h2><p>In Claude Code, in your own words</p><div style="display:grid;gap:8px">${SAY.map((t,i)=>`<div class="prompt"><p>${esc(t)}</p><button class="btn sq" data-act="say" data-id="${i}" aria-label="Copy this sentence">${ic('copy')}</button></div>`).join('')}</div></section>
  <section class="panel"><h2>What Claude can do here</h2><p>It can add and change, but never delete a skill or a remark by itself</p><ul class="list">${CAN.map(([a,b])=>`<li><div><b>${a}</b><br><span class="soft">${b}</span></div></li>`).join('')}</ul></section></div>
  <section class="panel" style="margin-top:20px"><h2>${L.connector.seen?'Connect another Claude':'Connect it'}</h2><p>Do this once, then start a new Claude session. Your library stays on this PC, and Claude reads your cards and notes when it uses it</p><div style="display:grid;gap:8px">${['Paste this into Claude Code','Or run this command yourself'].map((t,i)=>`<div class="prompt"><p><b>${t}</b><br><span class="soft" style="overflow-wrap:anywhere">${esc(setup(i))}</span></p><button class="btn sq" data-act="setup" data-id="${i}" aria-label="Copy: ${t}">${ic('copy')}</button></div>`).join('')}</div></section></div>`}
const setup=i=>{const cmd=`claude mcp add --scope user skill-hunter -- "${L.connector.python}" "${L.connector.file}"`;return +i?cmd:`Add my Skill Hunter connector so it works in all my projects. It is a local stdio MCP server, added at user scope: ${cmd}`};
function settingsPage(){$('#body').innerHTML=`<div class="page"><header class="head"><h1>Settings</h1></header><div class="two set"><div>
  <section class="panel"><h2>App theme</h2><p>Changes the app only. Your demo clips keep their own colours</p>${skins()}</section>
  <section class="panel"><h2>Skill folders</h2><p>Checked every few seconds, so new skills show up by themselves. Skill Hunter only reads these folders</p><ul class="list">${L.sources.map(s=>`<li><div><b>${esc(s.name)}</b><br><code>${esc(s.path)}</code></div><span class="num soft">${s.found?s.count:'Not found'}</span></li>`).join('')}</ul><button class="btn" style="margin-top:8px" data-act="soon">${ic('plus')}Add folder</button></section>
  <section class="panel"><h2>Updates</h2><p>New versions will come from GitHub</p><div class="row"><span>Version ${esc(L.app)}</span><button class="btn" data-act="soon">Check for updates</button></div></section>
  <section class="panel"><h2>Your data</h2><p>Remarks, categories and packs are saved in one file next to the app</p><code>library/state.json</code></section></div>
  <section class="panel"><h2>Categories</h2><p>Deleting a category keeps its skills</p><ul class="list">${cats().map(c=>`<li><div><b>${esc(c.name)}</b></div><button class="btn sq" data-act="editcat" data-id="${esc(c.id)}" aria-label="Rename ${esc(c.name)}">${ic('pen')}</button><button class="btn sq" data-act="delcat" data-id="${esc(c.id)}" aria-label="Delete ${esc(c.name)}">${ic('trash')}</button></li>`).join('')}</ul><button class="btn" style="margin-top:8px" data-act="newcat">${ic('plus')}New category</button></section></div></div>`}
function lost(){$('#body').innerHTML='<div class="page"><div class="empty"><h2>That is not in your library</h2><p>It may have been renamed or removed.</p><a class="btn" href="#/">See all skills</a></div></div>'}

/* ---------- dialogs ---------- */
const dlg=$('#dlg');
function open(title,body,wide){dlg.className=wide?'wide':'';dlg.innerHTML=`<form method="dialog"><div class="d-h"><h2>${esc(title)}</h2><button type="button" class="btn sq" style="background:none" data-act="close" aria-label="Close">${ic('x')}</button></div><div class="d-b">${body}</div></form>`;if(!dlg.open)dlg.showModal()}
const onSubmit=fn=>$('form',dlg).onsubmit=e=>{e.preventDefault();if(fn(new FormData(e.target))!==false){dlg.close();save();side();render(true)}};
dlg.addEventListener('mousedown',e=>{if(e.target===dlg)dlg.close()});
const foot=(label,extra='')=>`<div class="d-f">${extra}<button type="button" class="btn" data-act="close">Cancel</button><button class="btn pri">${label}</button></div>`;
function catDlg(c,then){open(c?'Rename category':'New category',`<label class="f"><span>Name</span><input class="in" name="n" required maxlength="40" value="${esc(c?.name||'')}" placeholder="Discord bots" autofocus></label>${foot(c?'Rename':'Create category')}`);
  onSubmit(f=>{const n=f.get('n').trim();if(!n)return false;if(cats().some(x=>x!==c&&x.name.toLowerCase()===n.toLowerCase())){toast('You already have that category');return false}if(c)c.name=n;else{const id=unique(slug(n),cats());cats().push({id,name:n});then?.(id)}toast(c?'Category renamed':`${n} created`)})}
function packDlg(p,pre=[]){const has=p?p.skills:pre;open(p?'Edit pack':'New skill pack',`<label class="f"><span>Name</span><input class="in" name="n" required maxlength="50" value="${esc(p?.name||'')}" placeholder="Reel kit" autofocus></label><label class="f"><span>What is it for?</span><input class="in" name="d" maxlength="140" value="${esc(p?.note||'')}" placeholder="Everything for a vertical reel"></label><div class="f"><span>Skills</span><div class="pick">${[...L.skills].sort((a,b)=>has.includes(b.id)-has.includes(a.id)||a.id.localeCompare(b.id)).map(s=>`<label class="check"><input type="checkbox" name="s" value="${esc(s.id)}" ${has.includes(s.id)?'checked':''}><span title="${esc(s.id)}">${esc(s.id)}</span>${packOf(s)&&packOf(s)!==p?`<small>${esc(packOf(s).name)}</small>`:''}</label>`).join('')}</div></div><p class="soft">Skills you tick move here from their category or other pack. Untick one and it goes back to its category.</p>${foot(p?'Save pack':'Create pack',p?`<button type="button" class="btn bad" style="margin-right:auto" data-act="delpack" data-id="${esc(p.id)}">Delete pack</button>`:'')}`,true);
  onSubmit(f=>{const n=f.get('n').trim();if(!n)return false;const v={name:n,note:f.get('d').trim(),skills:f.getAll('s')};packs().forEach(x=>x.skills=x.skills.filter(y=>!v.skills.includes(y)));if(p)Object.assign(p,v);else{const id=unique(slug(n),packs());packs().push({id,...v});location.hash='#/pack/'+enc(id)}toast(p?'Pack saved':'Pack created')})}
function toPack(id){const now=packOf(byId(id));open('Move to pack',`<div>${packs().map(p=>`<label class="check"><input type="radio" name="p" value="${esc(p.id)}" required ${p===now?'checked':''}><span>${esc(p.name)}</span></label>`).join('')||'<p class="soft">You have no packs yet.</p>'}${now?`<label class="check"><input type="radio" name="p" value=""><span>Take it out, back to ${esc(catName(catOf(byId(id))))}</span></label>`:''}</div>${packs().length?foot('Move',`<button type="button" class="btn" style="margin-right:auto" data-act="newpackwith" data-id="${esc(id)}">${ic('plus')}New pack</button>`):`<div class="d-f"><button type="button" class="btn pri" data-act="newpackwith" data-id="${esc(id)}">${ic('plus')}New pack</button></div>`}`);
  onSubmit(f=>{const v=f.get('p');move(id,v?'pack:'+v:'cat:'+(known(byId(id))?catOf(byId(id)):'none'));toast(`Moved to ${homeName(byId(id))}`)})}
function shareDlg(p){const n=p.skills.length;open('Share pack',`<div class="packfile"><span class="doc">${ic('pack')}</span><div style="min-width:0;overflow-wrap:anywhere"><b>${esc(slug(p.name))}.skillpack</b><br><span class="soft">${n} ${n===1?'skill':'skills'} with categories, prompts and source links</span></div></div>
  <div><label class="check"><input type="checkbox" checked><span>Include demo clips</span></label><label class="check"><input type="checkbox"><span>Include my remarks</span></label></div><p class="soft">Your friend opens the file in their own Skill Hunter, sees what is inside, and picks the skills to install.</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button type="button" class="btn pri" data-act="soon">Save pack file</button></div>`)}
function importDlg(){open('Open a pack file',`<div class="drop"><b>Drop a .skillpack file here</b><span class="soft">or choose one from your PC</span><button type="button" class="btn" style="margin-top:8px" data-act="soon">Choose file</button></div><p class="soft">Nothing is installed until you have seen the list. Skills can contain scripts, so only open packs from people you trust.</p>`)}
function addDlg(){open('Add a skill',`<p class="soft">The easy way is to ask Claude while you work. It installs the skill, picks a category and adds a demo.</p><div class="prompt"><p>${esc(SAY[0])}</p><button type="button" class="btn sq" data-act="say" data-id="0" aria-label="Copy this sentence" style="background:var(--paper)">${ic('copy')}</button></div>
  <label class="f"><span>Or add it yourself</span><input class="in" name="u" placeholder="GitHub link or folder path"></label><label class="f"><span>What will you use it for?</span><textarea name="w" placeholder="Intros for tournament streams"></textarea></label><label class="f"><span>Category</span><span class="sel"><select name="c" style="width:100%;height:40px"><option>Let Claude choose</option>${cats().map(c=>`<option>${esc(c.name)}</option>`).join('')}</select>${ic('down')}</span></label><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button type="button" class="btn pri" data-act="soon">Add skill</button></div>`)}

/* ---------- actions ---------- */
const A={
 menu(){document.body.classList.toggle('open')},add:addDlg,close(){dlg.close()},import:importDlg,
 skins(){open('App theme',skins(),true)},skin(k){S.theme=k;wear(k);save()},
 soon(){toast('Design only for now. This gets built in the next stage')},
 newcat(){catDlg()},editcat(id){catDlg(cats().find(c=>c.id===id))},
 delcat(id){const c=cats().find(x=>x.id===id),n=shelf(id).length;open(`Delete ${c.name}?`,`<p class="soft">${n?`Its ${n} ${n===1?'skill moves':'skills move'} to “No category”. No skill is deleted.`:'It has no skills in it.'}</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Delete category</button></div>`);onSubmit(()=>{L.skills.forEach(s=>{if(catOf(s)===id)S.cat[s.id]='none'});S.cats=cats().filter(x=>x!==c);toast('Category deleted')})},
 newpack(){packDlg()},newpackwith(id){packDlg(null,[id])},editpack(id){packDlg(packs().find(p=>p.id===id))},topack:toPack,share(id){shareDlg(packs().find(p=>p.id===id))},
 delpack(id){const p=packs().find(x=>x.id===id);open(`Delete ${p.name}?`,`<p class="soft">The skills inside go back to their categories.</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Delete pack</button></div>`);onSubmit(()=>{S.packs=packs().filter(x=>x!==p);location.hash='#/packs';toast('Pack deleted')})},
 fav(id){const on=!S.fav.includes(id);S.fav=on?[...S.fav,id]:S.fav.filter(x=>x!==id);$$('[data-act=fav]').forEach(b=>b.dataset.id===id&&b.setAttribute('aria-pressed',on));save();side();if(!on&&route()[0]==='favourites')render(true)},
 forget(id){open(`Remove the card for ${id}?`,`<p class="soft">It leaves the gallery, your favourites and its pack. Your remarks are kept, and come back if you install the skill again.</p><div class="d-f"><button type="button" class="btn" data-act="close">Cancel</button><button class="btn bad">Remove card</button></div>`);
  onSubmit(()=>{S.gone.push(id);S.fav=S.fav.filter(x=>x!==id);packs().forEach(p=>p.skills=p.skills.filter(x=>x!==id));take(L);location.hash='#/';toast('Card removed')})},
 copy(){copy($('#say').textContent,'Prompt copied. Paste it into Claude')},say(i){copy(SAY[i],'Copied. Paste it into Claude')},setup(i){copy(setup(i),'Copied')},
 clip(){ui.clip=!ui.clip;render(true)},tag(t){ui.tag=ui.tag===t?'':t;render(true)},clear(){ui.q=ui.tag='';ui.clip=false;$('#q').value='';render(true)},
};
document.addEventListener('click',e=>{const b=e.target.closest('[data-act]');if(b){e.preventDefault();A[b.dataset.act](b.dataset.id)}else if(e.target.id==='scrim'||e.target.closest('#side a'))document.body.classList.remove('open')});
document.addEventListener('change',e=>{const t=e.target;if(t.id==='sort'){ui.sort=t.value;render(true)}if(t.id==='cat'){const id=t.dataset.id;if(t.value==='+'){t.value=homeKey(byId(id));catDlg(null,c=>move(id,'cat:'+c))}else{move(id,t.value);save();side();toast(`Moved to ${homeName(byId(id))}`)}}});
let qT;document.addEventListener('input',e=>{const t=e.target;if(t.id==='note'){const v=t.value.trim();if(v)S.notes[t.dataset.id]=v;else delete S.notes[t.dataset.id];save()}
 if(t.id==='q'){ui.q=t.value.trim();clearTimeout(qT);qT=setTimeout(()=>{if(!LIST.includes(route()[0]||''))location.hash='#/';else render(true)},90)}});
document.addEventListener('keydown',e=>{if(e.key==='/'&&!/INPUT|TEXTAREA|SELECT/.test(e.target.tagName)&&!dlg.open){e.preventDefault();$('#q').focus()}
 if(e.key==='Escape'&&!dlg.open){if(document.body.classList.contains('open'))document.body.classList.remove('open');else if(e.target.id==='q'&&ui.q)A.clear();else if(route()[0]==='skill'&&e.target.tagName!=='TEXTAREA')history.length>1?history.back():location.hash='#/'}});

/* ---------- router ---------- */
const LIST=['','themes','favourites','category','pack'];const scrolls={};let last='';
function render(keep){stop();feeds=[];const [a='',b,c]=route(),m=$('#main'),y=m.scrollTop;
 ({'':()=>listPage('All skills',L.skills,{sub:[[L.skills,'skill'],[L.themes,'theme'],[packs(),'pack']].filter(([a])=>a.length).map(([a,n])=>`${a.length} ${n}${a.length>1?'s':''}`).join(', '),empty:'<h2>No skills found yet</h2><p>Install a skill into your .claude/skills folder and it shows up here by itself.</p>'}),
  themes:()=>listPage('Themes',L.themes,{sub:'Pick a look first. Each one opens the skill that makes it',isTheme:true}),
  favourites:()=>listPage('Favourites',S.fav.map(byId).filter(Boolean),{sub:'The skills you reach for most',empty:'<h2>No favourites yet</h2><p>Press the star on any skill to keep it here.</p><a class="btn" href="#/">See all skills</a>'}),
  category:()=>{const none=b==='none';if(!none&&!cats().some(x=>x.id===b))return lost();const it=shelf(b);listPage(none?'No category':catName(b),it,{sub:`${it.length} ${it.length===1?'skill':'skills'}`,empty:'<h2>No skills here yet</h2><p>Open any skill and change its category, or ask Claude to file one here.</p>'})},
  skill:()=>skillPage(b,c),packs:packsPage,pack:()=>packPage(b),claude:claudePage,settings:settingsPage}[a]||lost)();
 document.title=(({skill:b,pack:packs().find(p=>p.id===b)?.name,category:catName(b),themes:'Themes',packs:'Packs',claude:'Claude connector',settings:'Settings',favourites:'Favourites'})[a]||'All skills')+' · Skill Hunter';
 m.scrollTop=keep?y:scrolls[location.hash]||0}
addEventListener('hashchange',()=>{const [a,b]=route(),[p,q]=last.slice(2).split('/');ui.tag='';if(!LIST.includes(a||'')&&ui.q){ui.keep=ui.q;ui.q='';$('#q').value=''}side();render(a==='skill'&&p==='skill'&&b===decodeURIComponent(q||''));last=location.hash});
$('#main').addEventListener('scroll',e=>{scrolls[location.hash]=e.target.scrollTop},{passive:true});

/* ---------- live library ---------- */
// Uses a fresh copy of the gallery: leaves out cards the user removed, and forgets that choice once the skill is back on disk.
function take(g){const back=new Set(g.skills.filter(s=>!s.missing).map(s=>s.id));S.gone=S.gone.filter(id=>!back.has(id));
 L={...g,skills:g.skills.filter(s=>!S.gone.includes(s.id))};L.themes=g.themes.filter(t=>byId(t.skill))}
const list=a=>a.length>2?`${a.length} skills`:a.join(' and ');
let stale=false, asking=false;
// Never redraw under the user's hands: while a dialog is open or a remark is being typed, wait.
function refresh(){if(dlg.open||document.activeElement?.matches('#note,#cat')){stale=true;return}stale=false;side();render(true)}
async function check(){if(asking||document.hidden)return;asking=true;if(stale)refresh();
 try{await saving;const {version,rev}=await fetch('/api/version').then(r=>r.json());let theirs=false;
  if(rev!==(S.rev??0)&&!saveT&&!dlg.open){const t=await fetch('/api/state').then(r=>r.json());if(!saveT&&!dlg.open&&(t.rev??0)!==(S.rev??0)){combine(t);theirs=true}}
  if(version!==L.version){const g=await fetch('/api/library').then(r=>r.json()),was=new Map(L.skills.map(s=>[s.id,!!s.missing]));take(g);
   const added=L.skills.filter(s=>!s.missing&&was.get(s.id)!==false),lost=L.skills.filter(s=>s.missing&&was.get(s.id)===false).map(s=>s.id);
   refresh();save();
   if(theirs);else if(added.length)toast(added.length===1?`${added[0].id} added to ${homeName(added[0])}`:`${added.length} skills added`);
   else if(lost.length)toast(`${list(lost)} removed from disk. Remarks kept`)}else if(theirs)refresh()}catch{}   // the server is off: try again at the next tick
 asking=false}
dlg.addEventListener('close',()=>stale&&setTimeout(refresh));
document.addEventListener('focusout',e=>stale&&e.target.matches('#note,#cat')&&setTimeout(refresh,400));
document.addEventListener('visibilitychange',check);setInterval(check,3000);

(async()=>{try{[L,S]=await Promise.all([fetch('/api/library').then(r=>r.json()),fetch('/api/state').then(r=>r.json())])}catch{$('#main').innerHTML='<div class="empty"><h2>Skill Hunter is not running</h2><p>Start it again with “Start Skill Hunter.bat”, then reload this page.</p></div>';return}
 base=JSON.parse(JSON.stringify(S));tidy();const g=L;L={...g,skills:[],themes:[]};if(!S.met){S.met=g.skills.map(s=>s.id);save()}take(g);wear(S.theme);await document.fonts.load('700 20px "Instrument Sans"');await document.fonts.load('400 20px "Instrument Sans"');await document.fonts.load('400 20px "JetBrains Mono"');
 $('#main').innerHTML=bar+'<div id="body"></div>';last=location.hash;side();render();const n=L.skills.filter(isNew).map(s=>s.id);if(n.length)toast(`New in your library: ${list(n)}`)})();
