import {S,readSoldier} from './_support/state.mjs';
import {exportGolden,pure,trace,mulberry32,assignState,plain,clone} from './_support/common.mjs';
function environment(spec={}){const height=(x,z)=>x*(spec.slopeX||0)+z*(spec.slopeZ||0);return {groundY:height,waterDepth:()=>spec.water||0,surface:()=>spec.surface||'grass',headroom:()=>spec.headroom??3,restAt:()=>!!spec.rest,onStair:()=>!!spec.stair,...(spec.block?{move:(p,dx,dz)=>({x:p.x,z:p.z+dz,blockedX:true,blockedZ:false})}:{})};}
const adapter={
 create(init){const rng=mulberry32(init.seed),soldier=S.createSoldier({...init,rng});Object.assign(soldier,clone(init.patch||{}));return{soldier,rng};},
 read:m=>({soldier:readSoldier(m.soldier),rng:m.rng.state(),pose:m.soldier.pose()}),
 restore(state,init){const m=this.create(init);assignState(m.soldier,state.soldier);m.rng.load(state.rng);return m;},
 step(m,c){if(c.op==='recoil')m.soldier.recoil(c.shot);else if(c.op==='place')m.soldier.place(...c.at);else m.soldier.step(c.dt,c.input,environment(c.env),c.mods||{},c.weapon);}
};
await exportGolden('infantry/soldier-more',()=>{
 const cases=[];
 for(const patch of [{},{reserve:3,hr:185,fatigue:.5,ads:.8},{pos:{x:0,y:4,z:0},onGround:false,vel:{x:2,y:0,z:0}},{stance:'prone',stanceFrom:'prone',stanceTo:'prone',bipod:true}])
 for(const env of [{rest:true},{stair:true,slopeZ:-.4},{block:true},{slopeX:1.5},{water:1.5},{headroom:1}]){
  const commands=[];
  for(let i=0;i<48;i++){
   const mods=i<12?{armL:.8,pain:.6,tremor:.4}:i<24?{legL:.9,bloodLoss:.35,shock:.5}:i<36?{unconscious:true}:{vCap:.7};
   commands.push({dt:1/30,env,mods,input:{move:[.7,1],look:[.1,-.2],ads:true,holdBreath:true,bipod:i===1,sprint:i>36,freeLook:i>18&&i<30,deadzone:.2,stance:i===0?'prone':i===15?'down':i===33?'up':null},weapon:{mass:10.5,cls:i%2?'mg':'pistol',adsTime:.5,bipod:true}});
   if(i%9===0)commands.push({op:'recoil',shot:{J:5,rise:.055,riseYaw:.02}});
  }
  commands.push({op:'place',at:[2,1,-3,.7,'crouch']});
  cases.push(trace(`body/${JSON.stringify(patch)}/${JSON.stringify(env)}`,{seed:981,load:33,patch},commands,adapter));
 }
 for(const W of [70,80])for(const L of [0,20,60])for(const V of [0,1.34,2,2.3,3,5])for(const G of [-25,0,20])for(const crawl of [false,true]){const o={W,L,V,G,crawl,eta:2.1,stance:'crouch',sprint:V>4};cases.push(pure(`metabolic/${cases.length}`,'metabolicDemand',[o],S.metabolicDemand(o)));}
 for(const slope of [-1,-.2,0,.2,1])cases.push(pure(`tobler/${slope}`,'tobler',[slope],S.tobler(slope)));
 return cases;
});
