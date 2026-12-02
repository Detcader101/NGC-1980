import {W,readWeapon,restoreWeapon} from './_support/state.mjs';
import {exportGolden,pure,trace,mulberry32,plain,clone} from './_support/common.mjs';
const adapter={
 create(init){const rng=mulberry32(init.seed),inv=W.createSimpleInventory([W.makeItem('M16-20',18),W.makeItem('M16-20',0),W.makeItem('M1911-7'),W.makeItem('M60-belt'),W.makeItem('40mm'),W.makeItem('M60-barrel')]);
 const fit=W.WEAPONS[init.key].fit,w=W.createWeapon(init.key,{rng,...(fit?{mag:W.makeItem(fit)}:{})});Object.assign(w,clone(init.patch||{}));return {w,inv,rng};},
 read:m=>({weapon:readWeapon(m.w),inventory:plain(m.inv),rng:m.rng.state(),allocation:W.__goldenAllocation.get()}),
 restore(state,init){const m=this.create(init);m.inv.items=clone(state.inventory.items);m.inv.extraKg=state.inventory.extraKg;restoreWeapon(m.w,state.weapon,m.inv);for(const key of ['oldBarrel','oldMag','newMag']){const item=m.w.act?.data[key];const live=item&&m.inv.items.find(it=>it.id===item.id);if(live)m.w.act.data[key]=live;}m.rng.load(state.rng);W.__goldenAllocation.set(state.allocation);return m;},
 step(m,c){const ctx={inv:m.inv,canFire:c.canFire!==false,mods:c.mods||{},dirt:c.dirt||0};if(c.patch)Object.assign(m.w,clone(c.patch));if(c.action)m.w.start(c.action,ctx);if(c.cancel)m.w.cancel();if(c.sight!==undefined)m.w.setSight(c.sight);if(c.selector)m.w.cycleMode(c.selector);m.w.step(c.dt,{trigger:!!c.trigger},ctx);}
};
await exportGolden('infantry/weapons-more',()=>{
 const cases=[];
 for(const [key,d] of Object.entries(W.WEAPONS))for(const action of Object.keys(d.actions))for(const variant of [0,1]){
 const patch=variant?{bolt:'locked',chamber:null,malf:'extract',barrel:W.makeItem('M60-barrel',0,{temp:780,wear:.8}),dirt:.7}:{};
 if(key==='M72A2'){patch.law=action==='arm'||action==='collapse'?'extended':action==='retry'?'armed':'closed';if(action==='retry')patch.malf='misfire';}
 const dur=d.actions[action].dur*(variant?3:1);
 const cmds=[{dt:0,action,mods:variant?{armInjury:.7,pain:.8,slowHands:.2}:{}}];
 for(let i=0;i<12;i++)cmds.push({dt:dur/8,trigger:i>10});
 cmds.push({dt:.1,selector:-1,sight:999},{dt:.1,selector:1,sight:-3},{dt:0,action:'inspect'},{dt:.1,cancel:true});
 cases.push(trace(`${key}/${action}/${variant}`,{key,seed:913+variant,patch},cmds,adapter));
 }
 for(const key of ['M16A1','M60','M1911A1'])cases.push(trace(`${key}/hot`,{key,seed:81,patch:{barrel:{temp:950,wear:.9},dirt:1,fouling:5000}},Array.from({length:30},(_,i)=>({dt:.2,trigger:i%3===0})),adapter));
 return cases;
});
