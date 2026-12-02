// Controller doubles are the host boundary. Real fleet/research accounting is
// imported read-only, just as in radiooperationsbench; no controller is ported here.
import {createFleet} from '../../../../game/js/units/commander/fleet.js';
import {createTech} from '../../../../game/js/techtree.js';
import {createRadioOperations} from '../../../../game/js/voice/operations.js';
import {plain,clone} from '../../infantry/_support/common.mjs';
export function setup(patch={}){
  const store={mat:500,fuel:100},fleet=createFleet(),T=createTech(1,{start:'default'});
  const host={denied:[],credit:0,presence:0,dispatch:'normal',logisticsWhy:'',logisticsPhase:'active',requests:0,carrierLost:false};
  const islands=[{name:'HOME ISLAND',owner:1,pad:{x:0,z:0},structs:[]},{name:'SANDBAR',owner:0,pad:{x:200,z:50},structs:[]},{name:'CINDER',owner:0,cave:true,pad:{x:400,z:0},structs:[]}];
  const war={P:store,islands,units:[],air:{pending:[]},carrier:{},sim:{COST:{escort:30,drone:40,aa:30}},
    allow:(_,id)=>!host.denied.includes(id),gateMsg:(_,id)=>'NEEDS '+id+' RESEARCH',ground:{presence:()=>host.presence,CV:{poolCredit:()=>host.credit}},
    tech:[null,T],research:(_,id)=>T.research(id,store),
    sendEscort(I){if(host.dispatch==='refuse')return'NO LAUNCH';store.mat-=30;this.air.pending.push({type:'escort',side:1,name:'VICTORY 201',cap:I,deckE:{state:'hangar'},ai:{state:'deck'},sim:{}});if(host.dispatch==='lateThrow')throw Error('HUD failed');return'LAUNCH QUEUED';},
    sendDrone(I){store.mat-=40-host.credit;this.units.push({type:'drone',side:1,target:I.name,rot:{deployed:false,AI:{phase:'lift'}}});return'SEA KNIGHT LAUNCHED';},
    orderAA(I){if(I.structs.length>=4)return'NO ROOM';store.mat-=30;I.structs.push({kind:'aa',side:1,building:12});return'BUILDING';},
  };
  const airdrop={runs:[],can:()=>'',order(type,I){if(host.dispatch==='throw')throw Error('transport unavailable');if(host.dispatch==='refuse')return'NO FLIGHT';this.runs.push({type,I,call:'RAIDER 22',phase:'inbound'});if(host.dispatch==='lateThrow')throw Error('HUD failed');return'';}};
  const roster=['m151','m35','m113'].map(id=>({id,out:()=>false,airdropWhy:()=>''}));
  const logistics={check:()=>host.logisticsWhy,request:()=>{host.requests++;return{ok:true};},status:()=> 'Fuel and field repair dispatched.',watch:()=>({state:host.logisticsPhase,detail:'Field support.'})};
  const net=createRadioOperations({war,store,fleet,roster,airdrop,airCost:10,logistics});
  const m={store,fleet,T,host,islands,war,airdrop,net,receipt:null,result:null,watch:null};apply(m,patch);return m;
}
export function readHost(m){return{store:plain(m.store),fleet:plain(m.fleet,['types','byId']),tech:m.T.snapshot(),techLog:plain(m.T.log),host:plain(m.host),islands:plain(m.islands),units:plain(m.war.units),pending:plain(m.war.air.pending),runs:m.airdrop.runs.map(r=>({...plain(r,['I']),island:r.I.name}))};}
function objects(target,values){while(target.length>values.length)target.pop();values.forEach((v,i)=>{if(!target[i])target[i]=clone(v);else {for(const k of Object.keys(target[i]))delete target[i][k];Object.assign(target[i],clone(v));}});}
export function apply(m,s){
  if(s.store)Object.assign(m.store,clone(s.store));if(s.fleet)Object.assign(m.fleet,clone(s.fleet));if(s.tech){const current=m.T.current;m.T.restore(s.tech);if(current&&s.tech.current?.id===current.id){Object.assign(current,s.tech.current);m.T.current=current;}}if(s.techLog)m.T.log=clone(s.techLog);if(s.host)Object.assign(m.host,clone(s.host));
  if(m.host.carrierLost)m.war.carrier.sinking=1;else delete m.war.carrier.sinking;
  if(s.islands)s.islands.forEach((I,i)=>{const {structs,...rest}=I;Object.assign(m.islands[i],clone(rest));objects(m.islands[i].structs,structs);});
  if(s.units)objects(m.war.units,s.units);if(s.pending)objects(m.war.air.pending,s.pending);
  if(s.runs){objects(m.airdrop.runs,s.runs.map(r=>{const {island,...rest}=r;return rest;}));s.runs.forEach((r,i)=>m.airdrop.runs[i].I=m.islands.find(I=>I.name===r.island));}
}
export function dispatch(m,call,body){
  const order=m.net.targets().find(t=>t.call===call)?.orders.find(o=>o.body===body);if(!order)throw Error('fixture order missing: '+body);
  m.receipt={call,body,before:readHost(m)};m.result=order.execute();m.watch=m.result.watch||null;
}
export const adapter={
  create:setup,
  read:m=>({host:readHost(m),receipt:plain(m.receipt),result:plain(m.result),watch:m.watch?m.watch():null}),
  restore(s){const m=setup(s.receipt?.before||s.host);if(s.receipt)dispatch(m,s.receipt.call,s.receipt.body);apply(m,s.host);m.result=clone(s.result);return m;},
  step(m,c){if(c.patch)apply(m,c.patch);if(c.op==='dispatch')dispatch(m,c.call,c.body);else if(c.op==='patch'){}else throw Error(c.op);},
};
