import * as A from '../../../game/js/units/infantry/animation.js';
import {exportGolden,pure,trace,clone,nanAsNull} from './_support/common.mjs';
await exportGolden('infantry/animation',()=>{
  const cases=[];
  for(const t of [-1,0,.1,.5,.999,1,2,2.1,2.34,2.58,3.25,7.3,9.4]) {cases.push(pure(`ease/${t}`,'easePose',[t],A.easePose(t)));cases.push(pure(`idle/${t}`,'activeIdle',[t],A.activeIdle(t)));}
  for(const damping of [0,.3,.75,.9998,1,2]) cases.push(trace(`spring/${damping}`,{p:.3,v:-2},[0,1/240,1/60,.1,.5,-1].map(dt=>({dt,target:1,omega:14,damping})),{create:clone,read:clone,restore:clone,step:(s,c)=>A.stepSpring(s,'p','v',c.target,c.omega,c.damping,c.dt)}));
  const track=[[.1,{wrist:[0,0,0],mag:0}],[.4,{mag:1}],[.6,{wrist:[1,2,3]}],[.8,{wrist:[1,2,3]}],[1,{wrist:[0,0,0],mag:0}]],channels=A.compileTrack(track);
  cases.push(pure('compile','compileTrack',[track],channels));
  for(const key of ['wrist','mag','absent']) for(const p of [-.1,0,.1,.3,.6,.7,.8,1,1.1]) cases.push(pure(`${key}/${p}`,'sampleChannel',[channels,key,p,key==='wrist'?[0,0,0]:0],A.sampleChannel(channels,key,p,key==='wrist'?[0,0,0]:0)));
  const broken={p:1,v:0};A.stepSpring(broken,'p','v',0,0,.5,.1);
  cases.push({name:'zero omega underdamped JS defect',input:{fn:'stepSpring',state:{p:1,v:0},target:0,omega:0,damping:.5,dt:.1},output:{numeric:nanAsNull([broken.p,broken.v]),numeric_fields:['p','v'],nan_fields:[true,true]}});
  return cases;
});
