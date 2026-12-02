import {createCommandNet} from '../../../../game/js/voice/commandnet.js';
import {plain,clone} from '../../infantry/_support/common.mjs';
export const initial={carriers:{1:{p:{x:0,z:0},speed:0,path:[],goal:null}},current:1,goalTokens:{1:0},nextGoal:0,places:[{name:'SANDBAR',x:0,z:0,pad:{x:25,z:30}},{name:'CINDER',pad:{x:600,z:0}}],refuse:false};
export function setup(raw=initial){
 const h={actors:new Map(),goals:new Map(),goalIDs:new WeakMap(),meta:null,places:[]};
 h.apply=s=>{h.meta=clone(s);for(const[k,data]of Object.entries(s.carriers)){const id=+k;let c=h.actors.get(id);if(!c){c={};h.actors.set(id,c);}for(const k of Object.keys(c))delete c[k];Object.assign(c,clone(data));if(c.goal){const token=s.goalTokens[id];let goal=h.goals.get(token);if(!goal){goal=[];h.goals.set(token,goal);h.goalIDs.set(goal,token);}goal.splice(0,goal.length,...c.goal);c.goal=goal;}}
  for(let i=0;i<s.places.length;i++){if(!h.places[i])h.places[i]={};for(const k of Object.keys(h.places[i]))delete h.places[i][k];Object.assign(h.places[i],clone(s.places[i]));}if(h.war)h.war.carrier=h.actors.get(s.current)||null;
 };
 h.read=()=>{const carriers={},goalTokens={};for(const[id,c]of h.actors){carriers[id]=plain(c);goalTokens[id]=c.goal?h.goalIDs.get(c.goal):0;}return{...clone(h.meta),carriers,goalTokens,places:plain(h.places)};};
 h.patch=p=>{const raw=h.read();for(const[k,v]of Object.entries(p.carriers||{})){if(!raw.carriers[k])raw.carriers[k]={p:{x:0,z:0},speed:0,path:[],goal:null};Object.assign(raw.carriers[k],clone(v));}for(const k of ['current','refuse'])if(k in p)raw[k]=p[k];if(p.newGoal){const[id,value]=p.newGoal;raw.carriers[id].goal=value;raw.goalTokens[id]=++raw.nextGoal;}if(p.place){const[i,values]=p.place;Object.assign(raw.places[i],clone(values));}h.apply(raw);};
 h.apply(raw);h.war={carrier:h.actors.get(raw.current)||null,orderCarrier(x,z){if(h.meta.refuse)return false;const c=this.carrier,goal=[x,z],token=++h.meta.nextGoal;h.goals.set(token,goal);h.goalIDs.set(goal,token);c.goal=goal;c.path=[[x,z]];return true;}};
 const net=createCommandNet({war:h.war,roster:[],islands:h.places,allowed:()=>true,voices:{speak(){}}});return{h,net,receipt:null,result:null,watch:null};
}
export function dispatch(m,body){const before=m.h.read(),order=m.net.targets().find(t=>t.id==='carrier').orders.find(o=>o.body===body);if(!order)throw Error('missing carrier order');m.receipt={before,body};m.result=order.execute();m.watch=m.result.watch||null;}
export const read=m=>({host:m.h.read(),receipt:plain(m.receipt),result:plain(m.result),watch:m.watch?m.watch():null});
export const targetData=m=>m.net.targets().map(t=>({...plain(t,['identity']),status:t.status()}));
export const adapter={create:()=>setup(),read,restore(s){const m=setup(s.receipt?.before||s.host);if(s.receipt)dispatch(m,s.receipt.body);m.h.apply(s.host);m.result=clone(s.result);return m;},step(m,c){if(c.patch)m.h.patch(c.patch);if(c.op==='dispatch')dispatch(m,c.body);else if(c.op!=='patch')throw Error(c.op);}};
