import * as B from '../../../game/js/units/infantry/ballistics.js';
import {exportGolden,pure,trace,mulberry32,plain,clone} from './_support/common.mjs';
await exportGolden('infantry/ballistics', () => {
  const cases = [pure('round table','ROUNDS',[],B.ROUNDS),pure('materials','MATERIALS',[],B.MATERIALS)];
  for (const model of ['G1','G7']) for (const mach of [-.1,0,.005,.7,.995,1,1.025,1.2,2.3,4.999,5,6]) cases.push(pure(`${model}/${mach}`,'cdStd',[model,mach],B.cdStd(model,mach)));
  for (const T of [-30,0,15,35]) for (const alt of [0,1500]) { const args={T,alt,rh:.5,wind:[4.47,0,-2]}; cases.push(pure(`atmos/${T}/${alt}`,'atmosphere',[args],B.atmosphere(args))); }
  for (const round of Object.keys(B.ROUNDS)) {
    const projectile = B.createProjectile(round,1,1.6,-2,.1,.05,-1);
    cases.push(pure(`${round}/create`,'createProjectile',[round,1,1.6,-2,.1,.05,-1,null,{}],projectile));
    cases.push(trace(`${round}/flight`,{projectile,atmos:B.atmosphere({wind:[4.47,0,0]})},[0,1/240,1/60,.1,.5].map(dt=>({dt})),{
      create:i=>clone(i.projectile),read:plain,restore:s=>clone(s),step:(p,c)=>B.stepProjectile(p,c.dt,B.atmosphere({wind:[4.47,0,0]})),
    }));
    for (const material of ['wood','steel','water','flesh']) for (const thickness of [2,25,300]) {
      const p=clone(projectile),r=mulberry32(29),input={projectile:clone(p),normal:[0,0,1],material,thickness,rng:r.state()};
      const result=B.impact(p,0,0,1,material,thickness,r);
      cases.push({name:`${round}/${material}/${thickness}`,input,output:plain({result,projectile:p,rng:r.state()})});
    }
    const options={xMax:300,every:25,angle:.005,crossWind:4.47};
    cases.push(pure(`${round}/trajectory`,'trajectory',[round,options],B.trajectory(round,options)));
    cases.push(pure(`${round}/zero`,'zeroAngle',[round,100,{sightHeight:.07}],B.zeroAngle(round,100,{sightHeight:.07})));
    cases.push(pure(`${round}/elevation`,'elevationFor',[round,200],B.elevationFor(round,200)));
    const info={},range=B.groundRange(round,.2,{info});cases.push(pure(`${round}/ground range`,'groundRange',[round,.2],{range,info}));
    cases.push(pure(`${round}/maximum range`,'maxRange',[round],B.maxRange(round)));
    for(const v of [100,B.ROUNDS[round].mv]){cases.push(pure(`${round}/energy/${v}`,'energy',[B.ROUNDS[round],v],B.energy(B.ROUNDS[round],v)));for(const material of ['wood','steel','flesh'])cases.push(pure(`${round}/penetration/${v}/${material}`,'penetration',[round,v,material],B.penetration(round,v,material)));}
    cases.push(pure(`${round}/hit`,'makeHitInfo',[projectile,'thorax',1,2,3],B.makeHitInfo(projectile,'thorax',1,2,3)));
    cases.push(pure(`${round}/explosion`,'explosionInfo',[projectile,1,2,3],B.explosionInfo(projectile,1,2,3)));
  }
  for(const seed of [0,1,1980,4294967295]) {const r=mulberry32(seed); cases.push(pure(`mulberry32/${seed}`,'mulberry32',[seed,12],Array.from({length:12},()=>r())));const b=B.rngSeeded(seed);cases.push(pure(`ballistics rng/${seed}`,'rngSeeded',[seed,12],Array.from({length:12},()=>b())));}
  return cases;
});
