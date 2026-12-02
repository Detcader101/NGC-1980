import {createContactProbe} from '../infantrymeasure.mjs';
export default {name:'infantry-stance-cycle',seed:1980,query:'dev/infantry.html?view=model&debug&ui=0&res=1&seed=1980',async run(h){
  await h.goto(this.query);await h.waitFor('window.__I?.marines',30000);
  await h.eval(`(async()=>{
    const I=__I,T=I.THREE,{makePose,poseSkeleton,BONES}=await import('../js/units/infantry/soldiermodel.js'),{createSoldier}=await import('../js/units/infantry/soldier.js');
    I.marines.forEach(m=>m.root.visible=false);I.models.forEach(m=>m.group.visible=false);
    const me=I.marines[0];me.root.visible=true;me.root.position.set(0,0,0);me.root.rotation.set(0,0,0);
    I.cam.t.set(0,.83,.35);I.cam.yaw=2.35;I.cam.pitch=.12;I.cam.dist=3.8;
    const S=createSoldier({load:20,rng:()=>.5,swayScale:0}),probe=(${createContactProbe.toString()})(T,me,BONES.map(b=>b[0]));
    const C=window.__cycle={S,me,playing:false,trace:[],queue:[],hold:0};
    C.pose=dt=>{poseSkeleton(me,makePose(S.pose()),dt,()=>0);I.render();return probe();};
    C.set=(from,to,t)=>{C.playing=false;S.place(0,0,0,0,from);poseSkeleton(me,makePose({stance:from,stanceFrom:from,stanceTo:to,stanceT:t}),0,()=>0);I.render();return probe();};
    C.read=()=>probe();
    C.start=direct=>{S.place(0,0,0,0,'stand');C.queue=direct?['prone','stand']:['crouch','prone','crouch','stand'];C.trace=[];C.elapsed=0;C.hold=.35;C.playing=true;C.started=performance.now();C.pose(0);};
    C.report=()=>({frames:C.trace.length,done:!C.playing,stance:S.stance,minGap:Math.min(...C.trace.map(r=>r.minGap)),handsInTorso:C.trace.reduce((s,r)=>s+r.handsInTorso,0),weaponInTorso:C.trace.reduce((s,r)=>s+r.weaponInTorso,0),endpoints:[...new Set(C.trace.filter(r=>r.stanceT===1).map(r=>r.stance))]});
    const tick=()=>{if(C.playing){const end=(performance.now()-C.started)/1000;while(C.elapsed<end&&C.playing){const dt=Math.min(1/120,end-C.elapsed);let input={};if(S.stanceT===1){if(C.hold>0)C.hold-=dt;else if(C.queue.length){input={stance:C.queue.shift()};C.hold=.35;}else C.playing=false;}S.step(dt,input,{groundY:()=>0});C.elapsed+=dt;}const r=C.pose(1/60);C.trace.push({...r,stance:S.stance,stanceT:S.stanceT,from:S.stanceFrom,to:S.stanceTo});}requestAnimationFrame(tick);};requestAnimationFrame(tick);
    return C.set('stand','stand',1);
  })()`);
  for(const [from,to,t] of [['stand','crouch',.5],['crouch','prone',.5],['prone','stand',.35]]){
    await h.eval(`__cycle.set('${from}','${to}',${t})`);
    await h.expect('__cycle.read().minGap>=-.02',`${from}>${to}: every sampled surface clears the floor`);
    await h.expect('(()=>{const r=__cycle.read();return !r.handsInTorso&&!r.weaponInTorso;})()',`${from}>${to}: hands and rifle remain outside the torso`);
    await h.eval('__cycle.read()',`${from}>${to} geometric sample`);await h.shot(`stance-${from}-${to}-${t}`);
  }
  if(h.capture)for(const [name,direct,durationMs] of [['stand-crouch-prone-and-return',false,10000],['stand-prone-and-rise',true,7000]]){
    await h.clip(name,{durationMs},async()=>{await h.eval(`__cycle.start(${direct})`);});
    await h.eval('__cycle.report()',name+' rendered-frame measurements');
    await h.expect('__cycle.report().done&&__cycle.report().stance==="stand"',name+' completes its production-timed cycle');
    await h.expect('(()=>{const r=__cycle.report();return r.minGap>=-.02&&!r.handsInTorso&&!r.weaponInTorso;})()',name+' rendered frames clear floor and torso');
  }
}};
