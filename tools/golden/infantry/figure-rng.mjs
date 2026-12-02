import './_support/three.mjs';
import {exportGolden,pure,mulberry32} from './_support/common.mjs';
const {FIGURES}=await import('../../../game/js/units/air/rotary/figures.js');
await exportGolden('infantry/figure-rng',()=>{
  const rng=mulberry32(19801110),previous=Math.random;let calls=0;
  Math.random=()=>{calls++;return rng();};
  const cases=[];
  try{
    for(const[kind,options]of[['marine',{variant:0,scale:1}],['marine',{variant:0,scale:1}],['marine',{variant:1}],['marine',{}],['machine',{}],['machine',{scale:.99}],['marine',{variant:13}],['marine',{scale:.97}],['marine',{variant:2,scale:1}]]){
      const before=calls,f=FIGURES[kind](options);
      const snap=()=>({draws:calls-before,cursor:rng.state(),scale:f.group.scale.x,upperPosition:Array.from(f.group.children[0].children[0].geometry.attributes.position.array).slice(0,12),nodes:(()=>{let n=0;f.group.traverse(()=>n++);return n;})()});
      cases.push(pure(`build/${cases.length}`,'build',[kind,options],snap()));
      for(const state of['seated','stand','seated','walk']){const start=calls;f.pose(state,0);const out=snap();out.draws=calls-start;cases.push(pure(`pose/${cases.length}`,'pose',[state],out));}
    }
  }finally{Math.random=previous;}
  return cases;
});
