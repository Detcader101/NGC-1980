import {register}from 'node:module';
import './oracle.mjs';
import {W,R,readWeapon,restoreWeapon,readSoldier,environment}from './state.mjs';
import {plain,assignState,mulberry32}from './common.mjs';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,ctx,next){const r=await next(url,ctx);if(!url.endsWith('/units/infantry/invbridge.js'))return r;let s=typeof r.source==='string'?r.source:Buffer.from(r.source).toString('utf8');s=s.replace('const views = new WeakMap();','const views = new WeakMap(), goldenViews = [];');s=s.replace('views.set(inst, v); return v;',"Object.defineProperty(v,'__goldenLast',{get:()=>last,set:x=>{last=x;}});goldenViews.push(v);views.set(inst, v); return v;");s=s.replace('  return B;', '  B.__goldenViews=()=>goldenViews; return B;');return {...r,source:s};}`));
export const I=await import('../../../../game/js/units/infantry/inventory.js');
export const IB=await import('../../../../game/js/units/infantry/invbridge.js');
export function create(init){const rng=mulberry32(init.seed),inv=I.loadout(init.kit),B=IB.createInvBridge(inv,{rng}),r=R.createRifleman({loadout:B.loadout(),inventory:B,kitKg:0,id:'test',rng});B.attach(r);return{rng,inv,B,r,last:null};}
function items(root,out=new Map()){for(const it of [root,...I.walk(root)])out.set(it.uid,it);return out;}
export function read(m){const reachable=items(m.inv),seen=new Map(reachable),detached=[];
 const retain=it=>{if(it&&!seen.has(it.uid)){detached.push(plain(it));items(it,seen);}};
 for(const w of m.B.weapons){retain(w.inst);retain(w.last);}for(const v of m.B.__goldenViews())retain(v.inst);
 return{rifleman:plain(m.r,['soldier','slots','inv','rng','cur','carrier']),soldier:readSoldier(m.r.soldier),slots:m.r.slots.map(readWeapon),inventory:plain(m.inv),detached,rng:m.rng.state(),allocation:[I.__goldenAllocation.get(),W.__goldenAllocation.get()],bridge:{weapons:m.B.weapons.map(w=>({slot:w.slot,uid:w.inst.uid,last:w.last?.uid??null,index:m.r.slots.indexOf(w.w)})),views:m.B.__goldenViews().map(v=>({uid:v.inst.uid,last:v.__goldenLast}))},last:m.last};}
export function restore(state,init){const rng=mulberry32(state.rng),inv=I.deserialize(JSON.stringify(state.inventory)),by=items(inv);for(const it of state.detached){const obj=I.deserialize(JSON.stringify(it));items(obj,by);}const B=IB.createInvBridge(inv,{rng}),r=R.createRifleman({loadout:B.loadout(),inventory:B,kitKg:0,id:'test',rng});assignState(r,state.rifleman);assignState(r.soldier,state.soldier);
 const view=v=>v?.inst?B.view(by.get(v.inst.uid)):v;
 function load(s){const w=W.createWeapon(s.key,{rng});restoreWeapon(w,s,B);w.mag=view(w.mag);if(w.act)for(const k of ['oldMag','newMag'])if(w.act.data[k])w.act.data[k]=view(w.act.data[k]);if(s.gl)w.gl=load(s.gl);return w;}
 r.slots.splice(0,r.slots.length,...state.slots.map(load));B.R=r;B.weapons=state.bridge.weapons.map(w=>({slot:w.slot,inst:by.get(w.uid),last:by.get(w.last)||null,w:r.slots[w.index]}));
 // Restore creation order of the WeakMap's observed views (load() may have asked for some first).
 const views=state.bridge.views.map(v=>{const view=B.view(by.get(v.uid));view.__goldenLast=v.last;return view;});const live=B.__goldenViews();live.splice(0,live.length,...views);
 I.__goldenAllocation.set(state.allocation[0]);W.__goldenAllocation.set(state.allocation[1]);return{rng,inv,B,r,last:structuredClone(state.last)};}
export function step(m,c){const {B,r,inv}=m;if(c.op==='resupply'){m.last=IB.resupply(inv);B.sync();return;}
 if(c.op==='view'){const it=I.find(inv,o=>o.id===c.item);const view=B.view(it);if(view){for(const rounds of c.rounds)view.rounds=rounds;m.last=plain(view);}else m.last=null;return;}
 if(c.op==='find'){const v=B.find(c.fit,c.prefer);m.last=v?plain(v):null;return;}
 if(c.op==='drop'){const it=inv.slots[c.slot];if(it)I.detach(it);B.sync();m.last=null;return;}
 if(c.op==='add'){I.slotIn(inv,c.slot,I.newItem(c.item));B.sync();m.last=null;return;}
 if(c.op==='gearMag'){const w=inv.slots.primary,mag=B.find('M16-20');if(mag){I.detach(mag.inst);if(w.slots.mag)I.detach(w.slots.mag);I.slotIn(w,'mag',mag.inst);}B.sync();m.last=null;return;}
 r.step(c.dt,c.input,environment(c.env),c.mods||{});B.sync();m.last=r.status();}
export const adapter={create,read,restore,step};
// Restore an existing closure-owned bridge/rifleman without replacing their root object or slots array.
export function restoreInto(state,m){
 const {inv,B,r,rng}=m;assignState(inv,structuredClone(state.inventory));I.deserialize(inv);const by=items(inv);
 for(const it of state.detached)items(I.deserialize(structuredClone(it)),by);
 assignState(r,state.rifleman);assignState(r.soldier,state.soldier);
 const view=v=>v?.inst?B.view(by.get(v.inst.uid)):v;
 function load(s){const w=W.createWeapon(s.key,{rng});restoreWeapon(w,s,B);w.mag=view(w.mag);if(w.act)for(const k of ['oldMag','newMag'])if(w.act.data[k])w.act.data[k]=view(w.act.data[k]);if(s.gl)w.gl=load(s.gl);return w;}
 r.slots.splice(0,r.slots.length,...state.slots.map(load));B.R=r;B.weapons=state.bridge.weapons.map(w=>({slot:w.slot,inst:by.get(w.uid),last:by.get(w.last)||null,w:r.slots[w.index]}));
 const views=state.bridge.views.map(v=>{const view=B.view(by.get(v.uid));view.__goldenLast=v.last;return view;});const live=B.__goldenViews();live.splice(0,live.length,...views);
 rng.load(state.rng);I.__goldenAllocation.set(state.allocation[0]);W.__goldenAllocation.set(state.allocation[1]);m.last=structuredClone(state.last);return by;
}
