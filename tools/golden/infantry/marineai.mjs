import './_support/marineai-oracle.mjs';
import {exportGolden,plain,clone,assertParity,pure} from './_support/common.mjs';
const {createMarineAI,MAR_T}=await import('../../../game/js/units/groundwar/marineai.js');
function makeWorld(kind,covers){
 const w={kind,covers,tape:[]};const call=(name,args,out)=>{w.tape.push(plain({name,args,out}));return out;};
 w.height=(x,z)=>call('height',[x,z],kind==='slope'?.02*x-.03*z:0);
 w.los=(...a)=>call('los',a,kind==='wall'?((a[2]<-10)===(a[5]<-10)||a[4]>1.5):true);
 w.isWater=(x,z)=>call('is_water',[x,z],kind==='shore'&&x>35);
 w.coverPoints=(x,z,r,out=[])=>{out.length=0;for(const c of w.covers)if(Math.hypot(c.x-x,c.z-z)<=r)out.push(c);call('cover_points',[x,z,r],out.map(c=>w.covers.indexOf(c)));return out;};
 w.coverScore=(c,tx,ty,tz,lo,hi)=>call('cover_score',[w.covers.indexOf(c),plain(c),tx,ty,tz,lo,hi],{hidden:kind!=='flat',canFire:true,facing:c.nx??.8});
 w.raycast=(...a)=>{const out=kind==='wall'?{t:.98}:null;call('raycast',a,out?.t??null);return out;};
 w.steer=(x,z,dx,dz,r,look,ignore)=>{const d=Math.hypot(dx,dz)||1;return call('steer',[x,z,dx,dz,r,look,ignore],[dx/d,dz/d]);};return w;
}
function encode(value,w){if(value&&typeof value==='object'&&w.covers.includes(value))return {$cover:w.covers.indexOf(value)};if(value instanceof Map)return [...value].map(([k,v])=>[k,encode(v,w)]);if(Array.isArray(value))return value.map(v=>encode(v,w));if(value&&typeof value==='object')return Object.fromEntries(Object.entries(value).filter(([k,v])=>typeof v!=='function'&&v!==undefined).sort(([a],[b])=>a<b?-1:a>b?1:0).map(([k,v])=>[k,encode(v,w)]));return value;}
function decode(value,w){if(value&&typeof value==='object'&&value.$cover!==undefined)return w.covers[value.$cover];if(Array.isArray(value))return value.map(v=>decode(v,w));if(value&&typeof value==='object')return Object.fromEntries(Object.entries(value).map(([k,v])=>[k,decode(v,w)]));return value;}
function read(m){const {R,byMember}=m.AI.__inspect();return plain({ai:{squads:m.AI.squads.map(S=>({...encode(Object.fromEntries(Object.entries(S).filter(([k])=>k!=='members')),m.w),members:S.members.map(x=>m.members.indexOf(x))})),members:m.members.map(x=>encode(x,m.w)),time:m.AI.time,sounds:encode(m.AI.sounds,m.w),log:encode(m.AI.log,m.w),byMember:[...byMember].map(([id,{m:member,S}])=>[id,{m:m.members.indexOf(member),S:m.AI.squads.indexOf(S)}])},rng:R.state(),covers:m.w.covers,last:m.last});}
function create(init){const w=makeWorld(init.world,clone(init.covers));const AI=createMarineAI(w,{seed:init.seed});const members=clone(init.members);for(const sq of init.squads)AI.addSquad({...sq,members:sq.members.map(i=>members[i])});return {AI,members,w,last:null};}
function restore(state,init){const w=makeWorld(init.world,clone(state.covers)),AI=createMarineAI(w,{seed:init.seed});const members=state.ai.members.map(x=>decode(x,w));for(const m of members)if(m.ai){m.ai.own=new Map(m.ai.own);m.ai.spot=new Map(m.ai.spot);}AI.squads=state.ai.squads.map(S=>{const sq=decode(S,w);sq.know=new Map(sq.know);sq.members=S.members.map(i=>members[i]);return sq;});AI.time=state.ai.time;AI.sounds=decode(state.ai.sounds,w);AI.log=decode(state.ai.log,w);const{R,byMember}=AI.__inspect();R.load(state.rng);for(const[id,p]of state.ai.byMember)byMember.set(id,{m:members[p.m],S:AI.squads[p.S]});return {AI,members,w,last:clone(state.last)};}
function step(m,c){m.w.tape=[];const A=m.AI;switch(c.op){
case 'update':A.update(c.dt,c.targets);m.last=null;break;
case 'order':A.order(c.id,c.order);m.last=null;break;
case 'hear':A.hear(c.sound);m.last=null;break;
case 'near_miss':A.nearMiss(c.id,c.k);m.last=null;break;
case 'casualty':A.casualty(c.id,c.kind);m.last=null;break;
case 'add_member':{const s=A.addMember(c.id,m.members[c.member]);m.last=s?A.squads.indexOf(s):null;break;}
case 'squad_of':{const s=A.squadOf(c.id);m.last=s?A.squads.indexOf(s):null;break;}
case 'steer':m.last=A.steerVel(m.members[c.member],c.speed);break;
case 'patch_squad':Object.assign(A.squads[c.squad],clone(c.patch));m.last=null;break;
case 'patch_member':Object.assign(m.members[c.member],clone(c.patch));m.last=null;break;
case 'contacts':{const S=A.squads[c.squad];for(const k of c.contacts){S.know.set(k.id,clone(k));for(const member of S.members)member.ai.own.set(k.id,clone(k));}m.last=null;break;}
default:throw Error(c.op);
}}
function trace(name,init,commands){const m=create(init),steps=[];for(const c of commands){const state=read(m);step(m,clone(c));const next=read(m),tape=plain(m.w.tape);const replay=restore(clone(state),init);assertParity(read(replay),state,name+'/restore');step(replay,clone(c));assertParity(read(replay),next,name+'/step');assertParity(replay.w.tape,tape,name+'/world-tape');steps.push({state,input:{...c,tape},next});}return{name,input:init,output:read(m),steps};}
const roles=['sl','tl','mg','aar','gren','tl','ar','aar','gren','tl','ar','aar','gren'];
const makeMembers=()=>roles.concat(['doc','aar']).map((role,i)=>({id:i+1,role,x:(i%5)*4-8,y:0,z:Math.floor(i/5)*4,yaw:0,alive:true,able:true,laws:['tl','aar'].includes(role)?1:0,gl:role==='gren'?12:0,frags:2}));
const covers=[[-6,-2],[4,-3],[-12,-12],[12,-12],[0,-20],[30,-25]].map(([x,z],i)=>({x,y:0,z,h:i%2?1.5:.8,nx:.8,nz:0}));
const targets=[{id:'s1',side:2,kind:'strider',x:0,y:0,z:-19,vx:0,vz:0,h:2,alive:true,firing:0,cover:.6},{id:900,side:2,kind:'mbt',x:15,y:0,z:-130,h:2.4,alive:true,firing:0},{id:'air1',side:2,kind:'air',x:20,y:20,z:-110,h:2,alive:true,firing:1}];
await exportGolden('infantry/marineai',()=>{const cases=[pure('constants','MAR_T',[],MAR_T)];for(const seed of [0,3,1980])for(const world of ['flat','wall','shore','slope']){
 const init={seed,world,members:makeMembers(),covers,squads:[{id:'alpha',side:1,members:Array.from({length:13},(_,i)=>i),order:{type:'take',x:0,z:-120,r:20}}]};
 const lifecycle=[{op:'squad_of',id:1},{op:'squad_of',id:999},{op:'add_member',id:'missing',member:13},{op:'add_member',id:'alpha',member:13},...Array.from({length:12},()=>({op:'update',dt:.2,targets:[]})),{op:'patch_squad',squad:0,patch:{formation:'column'}},{op:'update',dt:.3,targets:[]},{op:'patch_squad',squad:0,patch:{formation:'line'}},{op:'update',dt:.3,targets:[]},{op:'steer',member:1,speed:2.74},{op:'hear',sound:{x:0,y:1,z:-60,loud:200,side:2,kind:'blast'}},{op:'near_miss',id:2,k:.8},...Array.from({length:24},()=>({op:'update',dt:.4,targets})),{op:'casualty',id:1,kind:'kia'},{op:'patch_member',member:0,patch:{alive:false,able:false}},{op:'update',dt:1,targets},{op:'order',id:'alpha',order:{type:'defend',x:0,z:0,r:20}},{op:'update',dt:1,targets},{op:'patch_squad',squad:0,patch:{firePolicy:'hold'}},{op:'order',id:'alpha',order:{type:'take',x:30,z:-100}},{op:'update',dt:.3,targets},{op:'update',dt:40,targets:targets.map(t=>({...t,alive:false}))}];
 cases.push(trace(`lifecycle/${seed}/${world}`,init,lifecycle));
 for(const state of ['defend','contact','fight','pinned','assault','withdraw']){const contacts=targets.map(t=>({...t,vx:t.vx??0,vz:t.vz??0,t:0,px:t.x,pz:t.z,conf:1,seen:true}));const commands=[{op:'contacts',squad:0,contacts},{op:'patch_squad',squad:0,patch:{state,stateT:12,thinkT:100,threat:[0,-50],leaderNow:1,cx:0,cz:4,flank:{x:30,z:-50},rally:[0,50],base:1,man:2,swapAt:30}},{op:'update',dt:.2,targets:[]},{op:'steer',member:3,speed:1.52},{op:'near_miss',id:3,k:1.3},{op:'update',dt:.4,targets:[]},{op:'update',dt:4,targets:[]},{op:'update',dt:12,targets:[]},{op:'patch_squad',squad:0,patch:{thinkT:0,morale:.1}},{op:'update',dt:1,targets:[]}];cases.push(trace(`${state}/${seed}/${world}`,init,commands));}

 }
 for(const world of ['flat','wall','shore']) {
 const init={seed:17,world,members:makeMembers(),covers:[...covers,{x:0,y:0,z:0,h:.5,nx:0,nz:0,terrain:true}],squads:[{id:'alpha',side:null,members:Array.from({length:7},(_,i)=>i),order:{type:'take',x:0,z:-120}},{id:'beta',side:1,members:[7,8,9,10,11,12,13,14],order:{type:'defend',x:0,z:0}}]};
 const contacts=targets.map(t=>({...t,vx:t.vx??0,vz:t.vz??0,t:0,px:t.x,pz:t.z,conf:1,seen:true}));
 const cs=[{op:'contacts',squad:0,contacts},{op:'contacts',squad:1,contacts},...Array.from({length:12},()=>({op:'update',dt:.5,targets})),{op:'hear',sound:{x:10,y:0,z:-10,loud:100,side:2,kind:'gun',src:'s1'}},{op:'update',dt:.1,targets},{op:'patch_squad',squad:0,patch:{morale:.1,thinkT:0}},{op:'update',dt:1,targets},...Array.from({length:7},(_,i)=>({op:'patch_member',member:i,patch:{alive:false,able:false}})),{op:'casualty',id:1,kind:'wia'},{op:'near_miss',id:999,k:.15},{op:'casualty',id:999,kind:'kia'},{op:'order',id:'missing',order:{type:'hold'}},{op:'update',dt:50,targets:[]},{op:'squad_of',id:14}];
 cases.push(trace('multi-squad/'+world,init,cs));
 }
 cases.push(trace('empty-squad',{seed:1980,world:'flat',members:[],covers:[],squads:[{id:'empty',members:[],order:null}]},[{op:'update',dt:1,targets:[]},{op:'order',id:'empty',order:{type:'retreat'}},{op:'update',dt:0,targets:[]} ]));
 return cases;});
