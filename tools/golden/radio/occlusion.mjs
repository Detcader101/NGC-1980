import {crossesBox,wallBetween} from '../../../game/js/voice/occlusion.js';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/occlusion',()=>{
 const cases=[];
 const vectors=[[{x:-2,y:1,z:0},{x:2,y:1,z:0}],[{x:0,y:-1,z:0},{x:0,y:3,z:0}],[{x:-2,y:3,z:0},{x:2,y:3,z:0}],[{x:0,y:1,z:-2},{x:0,y:1,z:2}],[{x:0,y:1,z:0},{x:0,y:1,z:0}],[{x:2,y:1,z:0},{x:2,y:1,z:0}],[{x:-1,y:0,z:0},{x:1,y:2,z:0}]];
 for(const yaw of [0,.8,-1.7])for(const hw of [0,.04,.5,2])for(const hl of [.4,1,3])for(const [i,[a,b]]of vectors.entries()) {
  const p={x:0,z:0,y0:0,y1:2,hw,hl,yaw};
  cases.push(pure(`crosses/${yaw}/${hw}/${hl}/${i}`,'crosses',[a,b,p],crossesBox(a,b,p)));
 }
 const wall={x:0,z:0,y0:0,y1:2,hw:.04,hl:.4},walls=[[],[{}],[wall],[{...wall,D:{}}],[{...wall,hw:.5}],[{...wall,crew:true,hw:1}],[{...wall,furn:true,hw:1}],[{...wall,D:{},yaw:Math.PI/2}],[{...wall,crew:true,hw:1},{...wall,D:{}}]];
 for(const [wi,near]of walls.entries())for(const yaw of [0,.8])for(const dist of [0,299.9,300,301])for(const heave of [0,.7]){
  const a={x:-1,y:1,z:0},b={x:1,y:1,z:0},calls=[];
  const boxes=[[-.04,.04,-.4,.4,0,2],[-.04,.04,-.1,.1,0,2]];
  const interior={boxes(){calls.push({f:'boxes',a:[]});return boxes;}};
  const solid={near(...a){calls.push({f:'near',a});return near;}};
  const carrier={p:{x:a.x+dist,y:0,z:0},yaw,att:{heave},interior};
  const result=wallBetween(a,b,solid,carrier);
  cases.push(pure(`world/${wi}/${yaw}/${dist}/${heave}`,'between',[a,b,{near,carrier:{p:carrier.p,yaw,heave,boxes}}],{result,calls}));
 }
 // Actual optional-host paths, without a synthetic empty solid near() call.
 for(const carrierPresent of [false,true]){const a={x:-1,y:1,z:0},b={x:1,y:1,z:0},calls=[],boxes=[[-.1,.1,-1,1,0,2]];const carrier=carrierPresent?{p:{x:0,y:0,z:0},yaw:0,interior:{boxes(){calls.push({f:'boxes',a:[]});return boxes;}}}:null;cases.push(pure(`optional/${carrierPresent}`,'between',[a,b,{carrier:carrierPresent?{p:carrier.p,yaw:0,heave:0,boxes}:null}],{result:wallBetween(a,b,null,carrier),calls}));}
 return cases;
});
