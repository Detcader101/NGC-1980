// Read-only source checks used by the third-person host mapping. No fixture rewrite.
import assert from 'node:assert/strict';
import {P,poseAdapter} from './pose-state.mjs';
import {mulberry32} from './common.mjs';
const old=Math.random;Math.random=mulberry32(19801110);
try {
  let checks=0;
  for(const detail of ['low','high']){
    const init={figure:true,detail,weapon:'M16A1'};
    const sk=poseAdapter.create(init);
    const levels=sk.person.lod.levels.map(l=>l.distance);
    assert.deepEqual(levels,detail==='high'?[0,7,28]:[0,26]);
    const state=poseAdapter.read(sk);
    for(const stance of ['stand','crouch','prone'])for(const from of ['stand','crouch','prone'])
      for(const to of ['stand','crouch','prone'])for(const down of [false,true]){
        const p=P.makePose({stance,stanceFrom:from,stanceTo:to,stanceT:NaN,down,speed:1.4,gait:'walk',gaitPhase:.73});
        const a=poseAdapter.restore(state,init),b=poseAdapter.restore(state,init);
        P.poseSkeleton(a,p,1/60);
        P.poseSkeleton(b,{...p,stanceT:1},1/60);
        assert.deepEqual(poseAdapter.read(a),poseAdapter.read(b));checks++;
      }
    console.log(`source attachMarine ${detail}: distances=${JSON.stringify(levels)}`);
  }
  console.log(`source poseSkeleton NaN stance clock -> consumed completed-clock projection: ${checks}/${checks} complete retained states EXACT`);
} finally {Math.random=old;}
