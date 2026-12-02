// Source ground-war volumes, deliberately separate from the displayed Skeleton's raycastHitboxes.
import {createMarine,partAt} from '../../../game/js/units/groundwar/marine.js';
import {exportGolden,nanAsNull} from './_support/common.mjs';
await exportGolden('infantry/marine-hit-volume',()=>{
 const cases=[];
 for(const from of ['stand','crouch','prone'])for(const to of ['stand','crouch','prone'])
 for(const t of [0,.6,.6000000001,1,NaN])for(const able of [false,true])for(const yaw of [0,.8,-1.7])for(const pad of [0,.02]){
  const p=[2.5,1.2,-3.25],M=createMarine({role:'tl'});
  Object.assign(M,{x:p[0],y:p[1],z:p[2],yaw,stanceFrom:from,stanceTo:to,stanceT:t,able});
  const rays=[[[0,1,-3],[0,1,3]],[[0,.22,-3],[0,.22,3]],[[0,3,0],[0,-1,0]],[[3,1,-3],[3,1,3]],[[0,.3,0],[0,.3,2]],[[-3,.22,0],[3,.22,0]],[[0,.22,0],[0,.22,0]],[[0,-1,0],[0,3,0]]].map(pair=>pair.map(v=>v.map((x,i)=>x+p[i])));
  const hits=rays.map(([a,b])=>{const t=M.segHit(...a,...b,pad);if(!(t>=0))return{t,hit:null};const point=a.map((x,i)=>x+(b[i]-x)*t);return{t,hit:{t,point,part:partAt(M,{x:point[0],y:point[1],z:point[2]})}};});
  cases.push({name:`${from}>${to}/${Number.isNaN(t)?'NaN':t}/${able}/${yaw}/${pad}`,input:{position:p,yaw,from,to,stanceT:nanAsNull([t])[0],able,pad,rays},output:{height:M.height(),hits}});
 }
 return cases;
});
