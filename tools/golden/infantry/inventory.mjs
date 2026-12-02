import './_support/oracle.mjs';
import {exportGolden,pure,trace,plain,clone} from './_support/common.mjs';
const I=await import('../../../game/js/units/infantry/inventory.js');
const adapter={
  create:init=>({root:I.loadout(init.loadout),loose:[I.newItem('r_m193',{n:50}),I.newItem('mag_m16_20'),I.newItem('r_m196',{n:10})],last:null}),
  read:m=>({root:plain(m.root),loose:plain(m.loose),last:plain(m.last),allocation:I.__goldenAllocation.get(),weight:I.totalWeight(m.root),parents:[...I.walk(m.root)].map(it=>{const p=I.parentOf(it);return{uid:it.uid,parent:p?.c.uid??null,...(p?.s?{slot:p.s}:p?.g!==undefined?{grid:p.g}:{})};})}),
  restore(state){const m={root:I.deserialize(state.root),loose:state.loose.map(o=>I.deserialize(o)),last:clone(state.last)};I.__goldenAllocation.set(state.allocation);return m;},
  step(m,c){
    const gun=m.root.slots.primary;
    switch(c.op){
      case 'load':m.last=I.loadMag(m.loose[1],m.loose[c.tracer?2:0],c.n);break;
      case 'pop':m.last=I.magPop(m.loose[1]);break;
      case 'unload':m.last=I.unloadMag(m.loose[1]);m.loose.push(...m.last.stacks);break;
      case 'store':m.last=I.autoStore(m.root,m.loose[c.index]);if(m.last)m.loose.splice(c.index,1);break;
      case 'reload':m.last=I.reload(m.root,gun);break;
      case 'bind':I.bindQuick(m.root,c.key,gun);m.last=I.quick(m.root,c.key)?.uid??null;break;
      case 'split':{const item=I.split(m.loose[0],c.n);m.last=item?plain(item):null;if(item)m.loose.push(item);break;}
      case 'hide':I.hideContents(m.root.slots.pack);m.last=null;break;
      case 'search':m.last=I.searchStep(m.root.slots.pack,c.dt)??null;break;
      case 'cycle':m.last=I.placeError(m.root.slots.pack,0,m.root,0,0);break;
      default:throw new Error(c.op);
    }
  },
};
await exportGolden('infantry/inventory',()=>{
  const cases=[];
  for(const kg of [0,20,40,80]){cases.push(pure(`encumbrance/${kg}`,'encumbrance',[kg,75],I.encumbrance(kg,75)));for(const speed of [0,1.52,2.74])cases.push(pure(`pandolf/${kg}/${speed}`,'pandolfWatts',[75,kg,speed,5,1.1],I.pandolfWatts(75,kg,speed,5,1.1)));}
  for(const loadout of ['rifleman','grenadier','mg','corpsman'])cases.push(trace(loadout,{loadout},[{op:'load',n:15},{op:'load',n:5,tracer:true},{op:'pop'},{op:'split',n:5},{op:'unload'},{op:'store',index:1},{op:'reload'},{op:'bind',key:1},{op:'hide'},{op:'search',dt:.1},{op:'search',dt:2},{op:'search',dt:10},{op:'cycle'}],adapter));
  return cases;
});
