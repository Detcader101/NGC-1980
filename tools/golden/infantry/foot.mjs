import {foot,adapter} from './_support/foot-craft-state.mjs';
import {exportGolden,pure,trace} from './_support/common.mjs';
await exportGolden('infantry/foot',()=>{
 const cases=[pure('body parts','BODY_PARTS',[],foot.BODY_PARTS),pure('war damage scale','HP_PER_WAR_UNIT',[],foot.HP_PER_WAR_UNIT)];
 for(const stance of['stand','crouch','prone'])for(let i=0;i<128;i++){const p={x:i*.23-13,y:i*.019-1,z:i*.37-22},yaw=(i-64)*.071,tall=stance==='stand'?1.8:stance==='crouch'?1.2:.4,at=i%11?{x:p.x+Math.sin(i)*.5,y:p.y+(i%23)*tall/20,z:p.z+Math.cos(i)*1.1}:null;cases.push(pure(`${stance}/${i}`,'hitZone',[at,p.x,p.y,p.z,yaw,stance,tall],foot.hitZone(at,p.x,p.y,p.z,yaw,stance,tall)));}
 const pad=(axes,pressed=[])=>({axes,buttons:Array.from({length:12},(_,i)=>({pressed:pressed.includes(i)}))});
 for(const[name,place]of[['land',[0,0,20,0]],['deck',[203,8,10,0]],['water',[110,-1.3,30,0]],['fall',[0,10,20,0]]]){
  const c=[{op:'projection'},{op:'hud'},{op:'spawn',spots:[{x:0,y:5,z:20},{x:0,y:0,z:20}],opts:{fresh:true}},{op:'key',code:'KeyC'},{op:'key',code:'KeyZ'},{op:'look',dx:100,dy:23},{op:'camera',dt:1/30},{op:'key',code:'KeyV'},{op:'camera',dt:.1,spec:{clearClamp:[.5,-1,3]}},{op:'hud',spec:{door:{label:'HUEY',seatName:'PILOT'}}},{op:'key',code:'KeyI'},{op:'key',code:'KeyR'},{op:'key',code:'KeyH'},{op:'key',code:'Nonsense'}, {op:'spawn',spots:{x:place[0],y:place[1],z:place[2],yaw:place[3]},opts:{force:true}}];
  for(let i=0;i<80;i++){c.push({dt:[0,1/120,1/30,.125,.5][i%5],keys:i<50?['KeyW',...(i%9===1?['Space']:[]),...(i%7===2?['ShiftLeft']:[])]:[],input:{fire:i%3===0,...(i%13===0?{pad:pad([.4,-.3,.2,-.1],[...(i%26===0?[1]:[]),7])}:{}),...(i===39?{pad:{axes:[],buttons:[]}}:{})},...(name==='deck'?{ship:{p:{x:200+i*.11,y:i*.007,z:0},yaw:i*.005}}:{})});if(i%8===0)c.push({op:'camera',dt:1/30},{op:'hud'},{op:'projection'},{op:'render',dt:1/30,time:i,fp:i%16===0});if(i===25)c.push({op:'key',code:'KeyR'});if(i===60)c.push({op:'afterWar',ship:{p:{x:212,y:1,z:0},yaw:.45}});}
  c.push({op:'hurt',amount:.3,why:'TEST',at:{x:place[0]+.3,y:place[1]+.2,z:place[2]}},{op:'hurt',amount:.2,why:'BLAST',at:null},{op:'hud'},{op:'kill',why:'TEST END'},{op:'key',code:'KeyC'},{op:'look',dx:15,dy:-4},{dt:.5,input:{}},{op:'camera',dt:.25},{op:'hud'},{op:'projection'},{op:'exit'},{op:'projection'},{op:'spawn',spots:[{x:0,y:0,z:20}],opts:{force:true,fresh:true}},{op:'projection'});
  cases.push(trace(name,{place},c,adapter));
 }
 cases.push(trace('blocked spawn / force / lost-limb spill',{place:[0,0,20,0]},[{op:'spawn',spots:[{x:0,y:0,z:20}],spec:{blockFloor:true}},{op:'spawn',spots:[{x:0,y:0,z:20}],spec:{blockFloor:true},opts:{force:true}},{op:'spawn',spots:[{x:0,y:0,z:20}],spec:{blockFloor:false,push:1}},{op:'spawn',spots:[{x:0,y:0,z:20}],spec:{push:.4}},{op:'hurt',amount:.3,why:'LEG',at:{x:0,y:.1,z:20}},{op:'hurt',amount:.1,why:'SPILL',at:{x:0,y:.1,z:20}},{op:'hurt',amount:50,why:'IMMUNE',spec:{invulnerable:true}},{op:'hud'},{op:'projection'}],adapter));
 return cases;
});
