import './invbridge-state.mjs';
import {I}from './invbridge-state.mjs';import {W}from './state.mjs';
import {plain,assignState,mulberry32}from './common.mjs';
const {createFieldCare}=await import('../../../../game/js/units/groundwar/fieldcare.js');
const {createRichMarine}=await import('../../../../game/js/units/groundwar/richmarine.js');
const {createMarine}=await import('../../../../game/js/units/groundwar/marine.js');
const {createMedical}=await import('../../../../game/js/units/infantry/medical.js');
const {soldierMods}=await import('../../../../game/js/marinesim.js');
const xy=id=>({id,kind:'marine',role:id===0?'sl':id===1?'doc':'aar',alive:true,able:true,x:id*1.5,y:0,z:0,yaw:0,ai:{move:null,pace:'walk',stance:'stand',fire:null,aim:null,supp:0}});
export function world(spec={},calls=[]){const h=(x,z)=>(spec.slopeX||0)*x+(spec.slopeZ||0)*z;const record=(f,a,r)=>{calls.push({f,a:plain(a),r:plain(r)});return r;};return{
 height:(x,z)=>record('height',[x,z],h(x,z)),isWater:(x,z)=>record('isWater',[x,z],!!spec.water&&x>0),los:(...a)=>record('los',a,!spec.hidden),coverPoints:(x,z,r,out)=>record('coverPoints',[x,z,r,[]],[{x:x+1,z:z+1,h:.8},{x:x-3,z:z-1,h:1.2}]),coverScore:(cp,...a)=>record('coverScore',[cp,...a],{hidden:!!spec.hidden})};}
function femoral(M){M.bleeds.push({id:900,region:'legL',zone:'thigh',type:'arterial',rate:500,ctl:'tq',name:'FEMORAL A.',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false});M.regions.legL.hp=Math.max(1,M.regions.legL.hp-40);}
export function create(init){const units=[],rng=mulberry32(init.seed),calls=[],worldCalls=[],meta=[];
 for(let i=0;i<4;i++){const u=xy(i);u.body=createMarine({id:i,role:u.role,env:{height:()=>0}});if(init.noDoc&&i===1)u.role='aar';if(init.rich){const r=mulberry32(100+i);u.rich=createRichMarine(u,{rng:r});u.rich.noSelfAid=true;u.rich.place(u.x,u.z,0,{height:()=>0});u.inv=u.rich.inv;meta[i]={rng:r};}else meta[i]={};units.push(u);}
 const patient=units[2];patient.able=false;patient.body.able=false;patient.x=init.far?18:3;patient.z=init.far?8:0;if(init.legGone)patient.body.hp.legL=0;if(patient.rich){femoral(patient.rich.M);patient.rich.M.ko=init.unconscious?30:0;soldierMods(patient.rich.M,patient.rich.mods);}if(init.ext){const r=mulberry32(222),M=createMedical({rng:r});femoral(M);units.push({id:'player',ext:true,x:4,y:0,z:1,M,inv:I.loadout('rifleman'),moving:false});meta.push({rng:r});}
 const B={I:{id:0,pad:{x:0,z:30}},mar:{squads:[{id:'S0',members:units.slice(0,4),state:'defend',stateT:0,threat:init.threat?[0,-50]:null,cx:2,cz:0}]}};let m={units,meta,rng,calls,worldCalls,B,last:null,spec:init.world||{}};
 m.world=world(m.spec,worldCalls);m.FC=createFieldCare({world:m.world,R:rng,
 kill(u,why){calls.push({f:'kill',a:[u.id,why]});u.alive=u.able=false;u.body.alive=false;},
 rtd(u,k){calls.push({f:'rtd',a:[u.id,k]});const tot=Object.values(u.body.hp).reduce((a,b)=>a+b,0)/440;const ok=tot>k&&u.body.hp.legL>0&&u.body.hp.legR>0;if(ok)u.able=u.body.able=true;return ok;},
 drag(u,x,z,yaw){calls.push({f:'drag',a:[u.id,x,z,yaw]});Object.assign(u,{x,z,yaw,y:(m.spec.slopeX||0)*x+(m.spec.slopeZ||0)*z});},
 carry(u,medic,from){calls.push({f:'carry',a:[u.id,medic?.id??null,from?.id??null]});const p=medic||from;if(p){u.x=p.x+.2;u.z=p.z+.2;u.y=p.y+(medic?.7:0);}},
 ev(e,p){calls.push({f:'ev',a:[e,plain(p)]});},
 kitOf(u){if(!u.inv)u.inv=I.loadout(u.role==='doc'?'corpsman':'rifleman');calls.push({f:'kitOf',a:[u.id],r:u.inv.uid});return u.inv;},
 patients(){calls.push({f:'patients',a:[0]});return m.units.filter(u=>u.ext);}});return m;
}
const job=(j,units)=>j?{medic:units.indexOf(j.medic),patient:units.indexOf(j.p),state:plain(j,['medic','p'])}:null;
function unitState(u){const state=plain(u,['body','rich','M','inv']);if(state.ai)state.ai=Object.fromEntries(Object.entries(state.ai).sort(([a],[b])=>a.localeCompare(b)));return state;}
export function read(m){return{units:m.units.map((u,i)=>({state:unitState(u),body:u.body?plain(u.body):null,medical:u.rich?plain(u.rich.M):u.M?plain(u.M):null,rich:u.rich?{mods:plain(u.rich.mods),rng:m.meta[i].rng.state()}:null,inventory:u.inv?plain(u.inv):null,rng:u.ext?m.meta[i].rng.state():null})),battle:{state:plain(m.B,['mar']),squads:m.B.mar.squads.map(s=>({state:plain(s,['members','cares','care']),members:s.members.map(u=>m.units.indexOf(u)),jobs:(s.cares||[]).map(j=>job(j,m.units)),care:job(s.care,m.units),jobsSet:Object.hasOwn(s,'cares'),careSet:Object.hasOwn(s,'care')}))},fc:plain(m.FC),rng:m.rng.state(),allocation:[I.__goldenAllocation.get(),W.__goldenAllocation.get()],calls:plain(m.calls),worldCalls:plain(m.worldCalls),last:m.last};}
export function restore(state,init){const m=create(init),by=new Map();function retain(root){if(root)for(const it of [root,...I.walk(root)])by.set(it.uid,it);}
 for(let i=0;i<state.units.length;i++){const s=state.units[i],u=m.units[i];assignState(u,s.state);if(s.body)assignState(u.body,s.body);if(s.inventory){u.inv=I.deserialize(structuredClone(s.inventory));retain(u.inv);if(u.rich)u.rich.inv=u.inv;}else delete u.inv;if(s.medical){const M=u.rich?u.rich.M:u.M;assignState(M,s.medical);if(u.rich){assignState(u.rich.mods,s.rich.mods);m.meta[i].rng.load(s.rich.rng);}else m.meta[i].rng.load(s.rng);}}
 for(let i=0;i<state.units.length;i++){const u=m.units[i],M=u.rich?u.rich.M:u.M;if(M?.action?.item?.uid)M.action.item=by.get(M.action.item.uid);}
 assignState(m.B,state.battle.state);m.B.mar.squads=state.battle.squads.map(s=>{const sq={...structuredClone(s.state),members:s.members.map(i=>m.units[i])};const load=j=>j?{...structuredClone(j.state),medic:m.units[j.medic],p:m.units[j.patient]}:null;if(s.jobsSet)sq.cares=s.jobs.map(load);if(s.careSet)sq.care=load(s.care);return sq;});assignState(m.FC,state.fc);m.rng.load(state.rng);I.__goldenAllocation.set(state.allocation[0]);W.__goldenAllocation.set(state.allocation[1]);m.calls.splice(0,m.calls.length,...structuredClone(state.calls));m.worldCalls.splice(0,m.worldCalls.length,...structuredClone(state.worldCalls));m.last=structuredClone(state.last);return m;}
export function step(m,c){m.calls.length=0;m.worldCalls.length=0;const sq=m.B.mar.squads[0];if(c.op==='advance'){for(let i=0;i<m.units.length;i++){const u=m.units[i],M=u.rich?u.rich.M:u.M;if(M){M.update(c.dt,{moving:!!u.moving});if(u.rich)soldierMods(M,u.rich.mods);if(u.inv)I.prune(u.inv);}if(u.ai?.move&&u.able){const dx=u.ai.move[0]-u.x,dz=u.ai.move[1]-u.z,l=Math.hypot(dx,dz);if(l>.1){const v=Math.min(u.ai.paceV??2,l/c.dt);u.x+=dx/l*v*c.dt;u.z+=dz/l*v*c.dt;}}if(u.crawl){u.x+=u.crawl.vx*c.dt;u.z+=u.crawl.vz*c.dt;}}m.last=null;return;}
 if(c.op==='jobs'){sq.cares=c.jobs.map(j=>({...structuredClone(j.state),medic:m.units[j.medic],p:m.units[j.patient]}));m.last=null;return;}
 if(c.op==='selfTreatment'){const u=m.units[c.unit],M=u.rich?u.rich.M:u.M;const it=I.find(u.inv,o=>o.id==='dressing_field');m.last=M.startTreatment({item:it,region:'legL',by:{self:true,skill:'rifleman'}});return;}
 if(c.op==='patch'){if(c.medical)for(const [i,p]of c.medical){const u=m.units[i],M=u.rich?u.rich.M:u.M;Object.assign(M,p);}for(const [i,p]of c.units||[])Object.assign(m.units[i],p);Object.assign(sq,c.squad||{});if(c.cas)for(const[i,p]of c.cas){m.units[i].cas={...m.units[i].cas,...p};}if(c.pause!==undefined)m.FC.pause=c.pause;m.last=null;return;}
 if(c.op==='ccp'){m.last=plain(m.FC.ccp(m.B,c.noSquad?null:sq));return;}
 m.FC.step(m.B,c.dt);m.last=null;}
export const adapter={create,read,restore,step};
