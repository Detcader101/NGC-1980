import './oracle.mjs';
import {plain,assignState,mulberry32,clone} from './common.mjs';
export const W = await import('../../../../game/js/units/infantry/weapons.js');
export const S = await import('../../../../game/js/units/infantry/soldier.js');
export const R = await import('../../../../game/js/units/infantry/rifleman.js');
export function readWeapon(w) {
  const state=plain(w,['def','rng','act','gl']);
  state.act=w.act?{...plain(w.act,['ctx']),ctx:plain(w.act.ctx,['inv'])}:null;
  if(w.gl)state.gl=readWeapon(w.gl);
  return state;
}
export function restoreWeapon(w,state,inv) {
  assignState(w,state); if(w.act)w.act.ctx={...w.act.ctx,inv};
  if(state.gl){w.gl=W.createWeapon(state.gl.key,{rng:w.rng});restoreWeapon(w.gl,state.gl,inv);}
  return w;
}
export const readSoldier = s => plain(s,['_env']);
export function environment(spec={}) {
  const {slopeX=0,slopeZ=0,step=0,water=0,headroom=3,surface='grass'}=spec;
  const env={groundY:(x,z)=>x*slopeX+z*slopeZ+(z<-.15?step:0),waterDepth:()=>water,surface:()=>surface,headroom:()=>headroom,restAt:()=>false};
  if(spec.hit)env.raycast=(x0,y0,z0,x1,y1,z1,p)=>{const h=spec.hit,t=(h.z-z0)/(z1-z0);if(!(t>=0&&t<=1)||p.ignore==='fixture-target')return null;return{t,x:x0+(x1-x0)*t,y:y0+(y1-y0)*t,z:h.z,nx:0,ny:0,nz:1,material:h.material||'wood',thickness:h.thickness??25,...(h.body?{body:{target:'fixture-target',part:h.part||'thorax',armour:h.armour||[]}}:{})};};
  return env;
}
export const soldierAdapter={
  create:init=>{const rng=mulberry32(init.seed),soldier=S.createSoldier({...init,rng});return{soldier,rng};},
  read:m=>({soldier:readSoldier(m.soldier),rng:m.rng.state()}),
  restore(state,init){const m=this.create(init);assignState(m.soldier,state.soldier);m.rng.load(state.rng);return m;},
  step:(m,c)=>m.soldier.step(c.dt,c.input,environment(c.env),c.mods||{},c.weapon),
};
export const riflemanAdapter={
  create(init){const rng=mulberry32(init.seed),rifleman=R.createRifleman({...init,rng});return{rifleman,rng};},
  read({rifleman:r,rng}){return{rifleman:plain(r,['soldier','slots','inv','rng','cur','carrier']),soldier:readSoldier(r.soldier),slots:r.slots.map(readWeapon),inventory:plain(r.inv),rng:rng.state(),allocation:W.__goldenAllocation.get()};},
  restore(state,init){const m=this.create(init),r=m.rifleman;assignState(r,state.rifleman);assignState(r.soldier,state.soldier);r.inv.items=clone(state.inventory.items);r.inv.extraKg=state.inventory.extraKg;
    r.slots.splice(0,r.slots.length,...state.slots.map(s=>restoreWeapon(W.createWeapon(s.key,{rng:m.rng}),s,r.inv)));
    m.rng.load(state.rng);W.__goldenAllocation.set(state.allocation);return m;},
  step:(m,c)=>m.rifleman.step(c.dt,c.input,environment(c.env),c.mods||{}),
};
