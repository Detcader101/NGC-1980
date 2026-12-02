import * as M from '../../../game/js/units/infantry/medical.js';
import {FRAGS} from '../../../game/js/units/infantry/items.js';
import {exportGolden,pure,trace,mulberry32,plain,assignState} from './_support/common.mjs';
const adapter={
  create(init){const rng=mulberry32(init.seed),medical=M.createMedical({...init,rng});if(init.hit)medical.hit(init.hit);return{medical,rng};},
  read:m=>({medical:plain(m.medical),rng:m.rng.state(),derived:{vitals:m.medical.vitals(),mods:m.medical.mods(),summary:m.medical.summary()}}),
  restore(state,init){const m=this.create({...init,hit:null});assignState(m.medical,state.medical);m.rng.load(state.rng);return m;},
  step(m,c){if(c.treatment)m.medical.startTreatment(c.treatment);m.medical.update(c.dt,{exertion:c.exertion||0});},
};
await exportGolden('infantry/medical',()=>{
  const cases=[pure('constants','MED',[],M.MED),pure('regions','REGION',[],M.REGION),pure('zones','ZONES',[],M.ZONES)];
  for(const loss of [0,.149999,.15,.299999,.3,.4,.6])cases.push(pure(`shock/${loss}`,'shockClass',[loss],M.shockClass(loss)));
  for(const pen of [0,10,30,60])for(const cls of [1,2,3,5,6])for(const dur of [0,.5,1])cases.push(pure(`pen/${pen}/${cls}/${dur}`,'penProbability',[pen,cls,dur],M.penProbability(pen,cls,dur)));
  for(const part of ['head','thorax','stomach','armL','armR','legL','legR']){const hit={part,round:'M193',velocity:700,dmg:1,dir:[0,0,-1]},rng=mulberry32(37);cases.push({name:`normalise/${part}`,input:{fn:'normaliseHit',args:[hit],rng:rng.state()},output:plain({hit:M.normaliseHit(hit,rng),rng:rng.state()})});}
  for(const preset of Object.keys(FRAGS))for(const distance of [1,5,20])for(const prone of [false,true]){const rng=mulberry32(53),hits=M.fragmentHits(preset,distance,rng,{prone});cases.push({name:`fragments/${preset}/${distance}/${prone}`,input:{fn:'fragmentHits',args:[preset,distance,{prone}],rng:53},output:{hits:plain(hits),rng:rng.state()}});}
  for(const mods of [{weaponUse:'both',sprint:true,speedMul:1},{weaponUse:'one',sprint:false,speedMul:.5},{weaponUse:'none',sprint:false,speedMul:0}])for(const kind of ['dragSpeed','carrySpeed'])cases.push(pure(`${kind}/${mods.weaponUse}`,'BUDDY.'+kind,[mods,95,25],M.BUDDY[kind](mods,95,25)));
  for(const region of ['head','thorax','stomach','armL','legR']) {
    const hit={part:region,round:'M193',velocity:700,dmg:1,dir:[0,0,-1]};
    cases.push(trace(`hit/${region}`,{seed:17,massKg:75,hit},[{dt:0},{dt:1},{dt:10},{dt:30},{dt:60},{dt:120}],adapter));
  }
  cases.push(trace('healthy',{seed:0,massKg:90},[{dt:0},{dt:1,exertion:1},{dt:60,exertion:.5}],adapter));
  cases.push(trace('treatment progress',{seed:17,massKg:75,hit:{part:'legL',round:'M193',velocity:700,dmg:1}},[{dt:0,treatment:{item:'dressing_field',region:'legL'}},{dt:1},{dt:2},{dt:30},{dt:0,treatment:{item:'morphine',region:'armR'}},{dt:1},{dt:20},{dt:120}],adapter));
  return cases;
});
