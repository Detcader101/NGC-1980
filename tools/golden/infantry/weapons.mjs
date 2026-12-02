import {W,readWeapon,restoreWeapon} from './_support/state.mjs';
import {exportGolden,pure,trace,mulberry32,plain,clone} from './_support/common.mjs';
const adapter={
  create(init){const rng=mulberry32(init.seed),inv=W.createSimpleInventory([W.makeItem('M16-20',18),W.makeItem('M1911-7'),W.makeItem('M60-belt'),W.makeItem('40mm'),W.makeItem('M60-barrel')]);
    const fit=W.WEAPONS[init.key].fit,w=W.createWeapon(init.key,{rng,...(fit?{mag:W.makeItem(fit)}:{})});if(init.auto)w.mode=w.def.modes.indexOf('auto');if(init.patch)Object.assign(w,clone(init.patch));return{w,inv,rng};},
  read:m=>({weapon:readWeapon(m.w),inventory:plain(m.inv),rng:m.rng.state(),allocation:W.__goldenAllocation.get()}),
  restore(state,init){const m=this.create(init);m.inv.items=clone(state.inventory.items);m.inv.extraKg=state.inventory.extraKg;restoreWeapon(m.w,state.weapon,m.inv);m.rng.load(state.rng);W.__goldenAllocation.set(state.allocation);return m;},
  step(m,c){const ctx={inv:m.inv,canFire:c.canFire!==false,mods:c.mods||{},dirt:c.dirt||0};if(c.action)m.w.start(c.action,ctx);if(c.selector)m.w.cycleMode();m.w.step(c.dt,{trigger:!!c.trigger},ctx);},
};
await exportGolden('infantry/weapons',()=>{
  const cases=[pure('definitions','WEAPONS',[],W.WEAPONS),pure('fits','FITS',[],W.FITS)];
  for(const [key,def] of Object.entries(W.WEAPONS)) {
    cases.push(pure(`${key}/recoil`,'freeRecoil',[def],W.freeRecoil(def)));
    cases.push(pure(`${key}/sights`,'sightSettings',[def],W.sightSettings(def)));
    for(let setting=0;setting<W.sightSettings(def).length;setting++){cases.push(pure(`${key}/sight range/${setting}`,'sightRange',[def,setting],W.sightRange(def,setting)));cases.push(pure(`${key}/sight angle/${setting}`,'sightAngle',[def,setting],W.sightAngle(def,setting)));}
    const commands=Array.from({length:18},(_,n)=>({dt:1/30,trigger:n<14}));
    commands.push({dt:0,action:'checkMag'},{dt:.5},{dt:1},{dt:1},{dt:0,action:'charge'},{dt:1});
    if(key==='M72A2')commands.push({dt:0,action:'extend'},{dt:2},{dt:0,action:'arm'},{dt:2},{dt:.1,trigger:true});
    else commands.push({dt:0,action:def.feed==='mag'?'speed':'reload'},{dt:1},{dt:2},{dt:3},{dt:4},{dt:.1,trigger:true});
    cases.push(trace(`${key}/cycle`,{key,seed:1729,auto:def.modes.includes('auto')},commands,adapter));
  }
  for(const malf of ['feed','stovepipe','extract','double','dud','oob']) cases.push(trace(`M16A1/${malf}`,{key:'M16A1',seed:39,patch:{malf,malfKnown:true}},[{dt:0,action:malf==='double'?'remedialDouble':'ia'},...Array.from({length:12},()=>({dt:.5})),{dt:.1,trigger:true}],adapter));
  cases.push(trace('M60/runaway',{key:'M60',seed:42,patch:{malf:'runaway'}},[{dt:.2},{dt:0,action:'breakBelt'},{dt:.5},{dt:1}],adapter));
  return cases;
});
