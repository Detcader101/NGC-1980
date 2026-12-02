import './_support/oracle.mjs';
import * as M from '../../../game/js/units/infantry/medical.js';
import {ITEMS} from '../../../game/js/units/infantry/items.js';
import {exportGolden,trace,mulberry32,plain,assignState} from './_support/common.mjs';
const I=await import('../../../game/js/units/infantry/inventory.js');
const adapter={
 create(init){I.__goldenAllocation.set(1);const rng=mulberry32(init.seed),medical=M.createMedical({rng,skill:init.skill});
 for(const r of M.REGIONS){Object.assign(medical.regions[r],{hp:20,pain:50,wounds:2,fracture:r==='head'?null:'BONE'});const zone=Object.keys(M.REGION[r].zones)[0];medical.bleeds.push({id:medical.nextId++,region:r,zone,type:'arterial',rate:10,ctl:r==='thorax'?'internal':r==='head'?'junctional':'tq',name:'TEST ARTERY',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false});medical.bleeds.push({id:medical.nextId++,region:r,zone,type:'light',rate:1,ctl:'surface',name:'TEST OOZE',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false});}
 medical.ptx={open:true,sev:.45,sealed:false,vented:false,tension:.4,decompressed:0};medical.vol=4000;medical.rbc=1760;medical.waterDef=2000;medical.kcalDef=3000;
 const item=I.newItem(init.item);return {medical,rng,item,last:null};},
 read(m){return {medical:plain(m.medical),rng:m.rng.state(),item:plain(m.item),last:plain(m.last),derived:{vitals:m.medical.vitals(),mods:m.medical.mods(),summary:m.medical.summary()}};},
 restore(state,init){const m=this.create(init);assignState(m.medical,state.medical);m.rng.load(state.rng);m.item=structuredClone(state.item);m.last=structuredClone(state.last);if(m.medical.action?.item)m.medical.action.item=m.item;return m;},
 step(m,c){const by={self:c.self??false,skill:c.skill??'corpsman'};if(c.hasP38!==undefined)by.has=()=>c.hasP38;switch(c.op){
 case 'options':m.last=m.medical.treatOptions(m.item,c.region,by);break;
 case 'start':m.last=m.medical.startTreatment({item:m.item,region:c.region,by});break;
 case 'special':m.last=m.medical.startTreatment({item:c.item,region:c.region,by});break;
 case 'update':m.last=plain(m.medical.update(c.dt,{exertion:c.exertion??.5,moving:c.moving??true}));break;
 case 'cancel':m.medical.cancelTreatment();m.last=null;break;
 case 'fall':m.last=m.medical.fall(c.v,{plf:c.plf});break;
 case 'hit':{const armour=c.armour??[];const hit=m.medical.hit(c.hit,armour);m.last={hit,armour};break;}
 case 'restore':m.medical.restore();m.last=null;break;
 case 'load':m.medical.load(m.medical.serialize());m.last=null;break;
 case 'target':m.last=m.medical.autoTarget(m.item,by)??null;break;
 default:throw Error(c.op);
 }}
};
await exportGolden('infantry/medical-more',()=>{
 const out=[];for(const item of Object.keys(ITEMS).filter(id=>ITEMS[id].med))for(const region of ['legL','armR',null]){
 const cs=[{op:'options',region,self:true,skill:'rifleman'},{op:'options',region},{op:'options',region,hasP38:false},{op:'options',region,hasP38:true},{op:'target'},{op:'start',region,hasP38:false},{op:'update',dt:1},{op:'update',dt:400},{op:'update',dt:1},{op:'special',item:'tightenTQ',region},{op:'update',dt:20},{op:'special',item:'removeTQ',region},{op:'update',dt:8},{op:'load'},{op:'fall',v:12,plf:false},{op:'restore'}];
 out.push(trace(`${item}/${region}`,{fixture:'injured7',item,seed:53,skill:'corpsman'},cs,adapter));}
 for(const seed of [0,1,7,19,100,1980])for(const part of M.REGIONS)out.push(trace(`armour/${seed}/${part}`,{fixture:'injured7',item:'dressing_field',seed},[{op:'restore'},{op:'hit',hit:{part,round:'M193',velocity:900,dir:[0,0,1]},armour:[{id:'m69_vest',uid:99,dur:45},{id:'m1_helmet',uid:100,dur:30}]},{op:'update',dt:.5},{op:'update',dt:20}],adapter));
 return out;
});
