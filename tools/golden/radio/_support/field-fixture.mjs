import {fieldStations} from '../../../../game/js/voice/fieldstations.js';
import {plain,clone} from '../../infantry/_support/common.mjs';
function encode(v){if(v instanceof Map)return [...v].map(([k,v])=>[k,encode(v)]);if(Array.isArray(v))return v.map(encode);if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v).filter(([,v])=>typeof v!=='function').map(([k,v])=>[k,encode(v)]));return v;}
function ai(obj,id,h){if(obj.ai){if(Array.isArray(obj.ai.own))obj.ai.own=new Map(obj.ai.own);obj.ai.set=(state,reason)=>{obj.ai.state=state;h.effects.push({op:'flightSet',id,state,reason});};}}
export const initial={objects:{1:{name:'SANDBAR',owner:0},2:{x:25,z:30},3:{name:'CINDER',owner:0},4:{x:600,z:0},10:{id:7,kind:'marine',side:1,alive:true,able:true,role:'sl',x:-100,z:0,ai:{own:[],fire:{target:'old'},law:true,frag:true}},11:{id:8,kind:'marine',side:1,alive:true,able:true,role:'rifle',x:-95,z:2,ai:{own:[]}},12:{id:9,kind:'marine',side:1,alive:true,able:false,x:0,z:0,ai:{own:[]}},13:{id:10,kind:'marine',side:1,alive:false,able:false,x:0,z:0,ai:{own:[]}},14:{id:11,kind:'marine',side:1,alive:true,able:true,evac:true,x:0,z:0,ai:{own:[]}},20:{side:1,type:'escort',name:'VICTORY 201',ai:{state:'cap'},sim:{fuel:1400}},50:{x:5,z:5}},links:{1:{pad:2},3:{pad:4},20:{cap:1},50:{island:1}},roster:[{identity:100,id:'jet',data:{label:'Hornet',out:true,active:false,hasRecall:true,hasStandDown:true,canStandDown:false,status:'Returning.'}},{identity:101,id:'heli',data:{out:true,active:false,status:'active'}}],squads:[{identity:30,island:1,members:[10,11,12,13,14],data:{marines:true,state:'move',know:[],firePolicy:'free'}}],units:[20],pending:[20],groundUnits:[10,11,12,13,14],unitSquads:[[10,30],[11,30],[12,30],[13,30],[14,30]],places:[1,3],player:50,flags:{standDown:true,playerPosition:true,hueyState:'active'},nextOrder:0,orderTokens:{},effects:[]};
export function createHost(raw=initial){
 const h={objects:new Map(),objectIDs:new WeakMap(),squads:new Map(),squadIDs:new WeakMap(),roster:new Map(),commands:new Map(),commandIDs:new WeakMap(),nextOrder:0,effects:[],meta:null};
 h.apply=raw=>{
  raw=clone(raw);h.meta=raw;h.nextOrder=raw.nextOrder;h.effects=clone(raw.effects);
  for(const id of Object.keys(raw.objects).map(Number))if(!h.objects.has(id)){const o={};h.objects.set(id,o);h.objectIDs.set(o,id);}
  for(const [key,data]of Object.entries(raw.objects)){const id=+key,o=h.objects.get(id);for(const k of Object.keys(o))delete o[k];Object.assign(o,clone(data));ai(o,id,h);}
  for(const [key,links]of Object.entries(raw.links))for(const[k,id]of Object.entries(links))h.objects.get(+key)[k]=h.objects.get(id);
  for(const row of raw.squads){let s=h.squads.get(row.identity);if(!s){s={};h.squads.set(row.identity,s);h.squadIDs.set(s,row.identity);}for(const k of Object.keys(s))delete s[k];Object.assign(s,clone(row.data));if(Array.isArray(s.know))s.know=new Map(s.know);
   if(s.order){const token=raw.orderTokens[row.identity];let command=h.commands.get(token);if(!command){command={};h.commands.set(token,command);h.commandIDs.set(command,token);}for(const k of Object.keys(command))delete command[k];Object.assign(command,s.order);s.order=command;}
   s.B={I:h.objects.get(row.island)};s.members=row.members.map(id=>h.objects.get(id));
  }
  for(const[id,sid]of raw.unitSquads)h.objects.get(id).squad=h.squads.get(sid);
  for(const row of raw.roster){let r=h.roster.get(row.identity);if(!r){r={};h.roster.set(row.identity,r);}r.id=row.id;r.label=row.data.label;r.data=clone(row.data);r.out=()=>r.data.out;r.active=()=>r.data.active;r.status=()=>r.data.status;r.canStandDown=()=>r.data.canStandDown;
   r.recall=r.data.hasRecall?()=>{r.data.recalls=(r.data.recalls||0)+1;return r.data.recallResult||'';}:null;r.standDown=r.data.hasStandDown?()=>{}:null;
  }
 };
 h.read=()=>{
  const objects={},links={};for(const[id,o]of h.objects){const data={},refs={};for(const[k,v]of Object.entries(o)){if(k==='squad'||typeof v==='function')continue;if(v&&typeof v==='object'&&h.objectIDs.has(v))refs[k]=h.objectIDs.get(v);else data[k]=encode(v);}objects[id]=data;if(Object.keys(refs).length)links[id]=refs;}
  const squads=h.meta.squads.map(row=>{const s=h.squads.get(row.identity),data={};for(const[k,v]of Object.entries(s))if(k!=='B'&&k!=='members')data[k]=encode(v);return{...row,data};});
  const roster=h.meta.roster.map(row=>({...row,data:clone(h.roster.get(row.identity).data)})),orderTokens={};for(const[id,s]of h.squads)if(s.order)orderTokens[id]=h.commandIDs.get(s.order);
  return{...clone(h.meta),objects,links,squads,roster,nextOrder:h.nextOrder,orderTokens,effects:clone(h.effects)};
 };
 h.patch=p=>{
  const raw=h.read();for(const[k,v]of Object.entries(p.objects||{}))Object.assign(raw.objects[k],clone(v));for(const[k,v]of Object.entries(p.links||{}))raw.links[k]={...(raw.links[k]||{}),...clone(v)};
  for(const[k,v]of Object.entries(p.roster||{}))Object.assign(raw.roster.find(r=>r.identity===+k).data,clone(v));for(const[k,v]of Object.entries(p.squads||{}))Object.assign(raw.squads.find(r=>r.identity===+k).data,clone(v));
  for(const[k,v]of Object.entries(p.flags||{}))raw.flags[k]=clone(v);if(p.currentOrder){const[id,command]=p.currentOrder;raw.squads.find(s=>s.identity===id).data.order=clone(command);raw.orderTokens[id]=++raw.nextOrder;}
  h.apply(raw);
 };
 h.context=()=>({war:{units:h.meta.units.map(id=>h.objects.get(id)),air:{pending:h.meta.pending.map(id=>h.objects.get(id))},ground:{sim:{units:h.meta.groundUnits.map(id=>h.objects.get(id)),order(s,command){const id=h.squadIDs.get(s);s.order=command;const token=++h.nextOrder;h.commands.set(token,command);h.commandIDs.set(command,token);h.effects.push({op:'groundOrder',id,command:plain(command)});}}}},roster:h.meta.roster.map(row=>h.roster.get(row.identity)),places:h.meta.places.map(id=>h.objects.get(id)),
  heliHome:()=>({ok:true,detail:'Crew flying home.',watch:()=>({state:h.meta.flags.hueyState,detail:'Huey recovery.'})}),standDown:h.meta.flags.standDown?r=>{r.data.standDowns=(r.data.standDowns||0)+1;if(r.data.standDownWhy)return r.data.standDownWhy;r.data.out=false;return '';}:null,playerPosition:h.meta.flags.playerPosition?()=>{h.effects.push({op:'playerPosition'});return h.objects.get(h.meta.player)||null;}:null});
 h.apply(raw);return h;
}
function identities(h,state={counts:{},ids:[]}){const book=new Map(state.ids.map(([id,n])=>[id,n])),counts=clone(state.counts);return {get:(object,kind='unit')=>{const id=h.objectIDs.get(object)??h.squadIDs.get(object);if(!book.has(id)){counts[kind]=(counts[kind]||0)+1;book.set(id,counts[kind]);}return book.get(id);},read:()=>({counts:clone(counts),ids:[...book].sort((a,b)=>a[0]-b[0])})};}
export function setup(raw=initial,idState){const h=createHost(raw),m={h,receipt:null,result:null,watch:null,ids:null};m.ids=identities(h,idState);m.targets=()=>fieldStations({...h.context(),identity:m.ids.get});return m;}
export function dispatch(m,call,body){const identityBefore=m.ids.read(),before=m.h.read(),t=m.targets().find(t=>t.call===call),o=t?.orders.find(o=>o.body===body);if(!o)throw Error('unknown field order '+call+'/'+body);m.receipt={before,identityBefore,call,body};m.result=o.execute();m.watch=m.result.watch||null;}
export function read(m){return{host:m.h.read(),identity:m.ids.read(),receipt:plain(m.receipt),result:plain(m.result),watch:m.watch?m.watch():null};}
export const adapter={create:()=>setup(),read,restore(s){const m=setup(s.receipt?.before||s.host,s.receipt?.identityBefore||s.identity);if(s.receipt)dispatch(m,s.receipt.call,s.receipt.body);m.h.apply(s.host);m.ids=identities(m.h,s.identity);m.result=clone(s.result);return m;},step(m,c){if(c.patch)m.h.patch(c.patch);if(c.op==='dispatch')dispatch(m,c.call,c.body);else if(c.op!=='patch')throw Error(c.op);}};
export const targetData=m=>m.targets().map(t=>({...plain(t,['identity']),status:t.status(),orders:t.orders.map(o=>({...plain(o),validation:o.validate?.()||''}))}));
