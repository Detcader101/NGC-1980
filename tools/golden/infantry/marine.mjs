import {createMarine,MARINE,segCyl,segCapsule} from '../../../game/js/units/groundwar/marine.js';
import {exportGolden,pure,trace,plain,assignState} from './_support/common.mjs';
const envs={flat:{height:()=>0},slope:{height:(x,z)=>.3*x-.2*z},shore:{height:()=>0,water:(x,z)=>z>1}};
const adapter={
 create(init){return {body:createMarine({...init,env:envs[init.env]}),env:init.env,last:null};},
 read(m){const b=m.body;return {body:plain(b),env:m.env,last:m.last,queries:{height:b.height(),parts:[[-.3,.3,0],[0,.95,0],[.25,1.3,0],[0,1.7,0],[0,.22,-1]].map(([x,y,z])=>b&&importedPart(b,{x:b.x+x,y:b.y+y,z:b.z+z})),segments:[[[0,1,-3],[0,1,3]],[[0,.22,-3],[0,.22,3]],[[0,3,0],[0,-1,0]],[[3,1,-3],[3,1,3]]].map(([a,c])=>b.segHit(...a.map((v,i)=>v+[b.x,b.y,b.z][i]),...c.map((v,i)=>v+[b.x,b.y,b.z][i]),.02))}};},
 restore(state){const m={body:createMarine(),env:state.env,last:structuredClone(state.last)};assignState(m.body,state.body);return m;},
 step(m,c){const b=m.body,e=envs[m.env];switch(c.op){case 'step':m.last=plain(b.step(c.dt,c.command,e));break;case 'hit':m.last=b.hit(c.hit);break;case 'place':b.place(...c.at,e);m.last=null;break;default:throw Error(c.op);}},
};
import {partAt as importedPart} from '../../../game/js/units/groundwar/marine.js';
await exportGolden('infantry/marine',()=>{
 const cases=[pure('constants','MARINE',[],MARINE)];
 for(const env of Object.keys(envs))for(const role of Object.keys(MARINE.LOAD)){
 const commands=[{op:'place',at:[2,0,.7]},...['stand','crouch','prone','crouch','stand','prone','stand'].flatMap(stance=>[0,.1,.5,1.3].map(dt=>({op:'step',dt,command:{stance,vx:3,vz:4,face:-3}}))),{op:'step',dt:.3,command:{}},{op:'hit',hit:{part:'armL',hp:15,kind:'bullet'}},{op:'hit',hit:{part:'head',hp:12,kind:'bullet'}},{op:'hit',hit:{point:{x:2,y:1,z:0},hp:20}},{op:'hit',hit:{part:'legR',hp:70}},{op:'step',dt:.5,command:{crawl:true,vx:1,vz:-1}},{op:'step',dt:1.5,command:{crawl:'walk',vx:1,vz:1}},{op:'hit',hit:{hp:100,kind:'blast'}},{op:'hit',hit:{part:'thorax',hp:100,why:'test'}},{op:'hit',hit:{part:'head',hp:200}},{op:'step',dt:1,command:{}}];
 cases.push(trace(`${role}/${env}`,{role,env,seed:13},commands,adapter));}
 for(const args of [[0,1,-2,0,1,2,0,0,.27,0,1.78],[0,3,0,0,-1,0,0,0,.27,0,1.78],[2,1,0,2,2,0,0,0,.27,0,1.78],[0,1,0,0,1,0,0,0,.27,0,1.78]])cases.push(pure(`cylinder/${cases.length}`,'segCyl',args,segCyl(...args)));
 for(const args of [[0,.22,-3,0,.22,3,0,.22,-.9,0,.22,.9,.26],[0,0,0,0,0,0,0,0,0,0,0,0,0],[2,1,0,2,2,0,0,0,-1,0,0,1,.3]])cases.push(pure(`capsule/${cases.length}`,'segCapsule',args,segCapsule(...args)));
 return cases;
});
