import {T} from './_support/three.mjs';
import {exportGolden,pure,mulberry32} from './_support/common.mjs';
import fs from 'node:fs';import assert from 'node:assert/strict';
const {buildMarine}=await import('../../../game/js/units/air/rotary/figures.js');
const source=fs.readFileSync(new URL('../../../game/js/units/wheeled/wheeledcraft.js',import.meta.url),'utf8');
const start=source.indexOf('  function figure(kind) {'),end=source.indexOf('\n  // ---------------------------------------------------------------- presence',start);
assert(start>=0&&end>start);
const figure=new Function('THREE','buildMarine','return ('+source.slice(start,end).trim()+');')(T,buildMarine);
const ps=source.indexOf('  function placeFig(f, local, yaw, pose) {'),pe=source.indexOf('\n  let lastLook',ps);
assert(ps>=0&&pe>ps);
await exportGolden('infantry/uniformed-driver',()=>{
  const scene=new T.Group();
  let calls=0;const rng=mulberry32(21),previous=Math.random;Math.random=()=>{calls++;return rng();};
  const cases=[];
  try{const f=figure('marine'),S={pos:[0,0,0],q:[0,0,0,1]};
    const place=new Function('scene','S','bodyQ','_q','_q2','_v','_w','return ('+source.slice(ps,pe).trim()+');')(scene,S,q=>q.fromArray(S.q),new T.Quaternion(),new T.Quaternion(),new T.Vector3(),new T.Vector3());
    let before=0;
    for(const [pos,rot,local,yaw,state]of[[[3,2,-7],[0,0,0],[-.4,.53,-.45],0,'seated'],[[-12,4,19],[.2,.7,-.1],[.4,.53,.5],-Math.PI/2,'seated'],[[0,.2,1],[0,-1,0],[0,.45,1.05],.4,'stand'],[[5,3,9],[-.3,2,.2],[-.4,.53,-.45],0,'seated']]){
      S.pos=pos;const q=new T.Quaternion().setFromEuler(new T.Euler(...rot));S.q=q.toArray();place(f,local,yaw,state);f.group.updateMatrixWorld(true);const list=[];f.group.traverse(o=>list.push(o));
      cases.push(pure(`placed/${cases.length}`,'place',[pos,S.q,local,yaw,state],{draws:calls-before,cursor:rng.state(),objects:list.map(o=>({name:o.name,parent:o===f.group?-1:list.indexOf(o.parent),visible:o.visible!==false,world:o.matrixWorld.elements}))}));before=calls;
    }
  }finally{Math.random=previous;}
  return cases;
});
