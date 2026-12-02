import './_support/foot-state.mjs';
import {footWorld,SURF} from './_support/foot-world.mjs';
import {exportGolden,pure,trace,plain,clone,assignState} from './_support/common.mjs';
const {createWalker,SOLDIER}=await import('../../../game/js/footsim.js');
function encode(x,v){if(v===x.ship)return{$ship:1};if(typeof v==='number'&&!Number.isFinite(v))return{$number:String(v)};if(Array.isArray(v))return v.map(v=>encode(x,v));if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v).filter(([k,v])=>k!=='P'&&typeof v!=='function').map(([k,v])=>[k,encode(x,v)]));return v;}
function decode(x,v){if(v?.$ship)return x.ship;if(v?.$number)return Number(v.$number);if(Array.isArray(v))return v.map(v=>decode(x,v));if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v).map(([k,v])=>[k,decode(x,v)]));return v;}
const readW=x=>encode(x,x.w);
function wire(x){for(const name of ['floor','sample','collide','ladderAt','carry','settle','stairAt']){const fn=x.env[name];x.env[name]=(...args)=>{const before=args.map(v=>v===x.w?readW(x):encode(x,v));const result=fn(...args);const after=(name==='carry'||name==='settle')?readW(x):(name==='sample'?encode(x,args[2]):name==='collide'?encode(x,args[0]):null);x.calls.push({name,args:before,result:result===undefined?null:encode(x,result),after});return result;};}}
const adapter={
 create(init){const x=footWorld();x.w=createWalker(init.parameters||SOLDIER);x.w.place(...(init.place||[0,0,0,0]));Object.assign(x.w,clone(init.patch||{}));wire(x);return x;},
 read(x){return{walker:readW(x),scratch:encode(x,x.w.__nativeScratch()),ship:clone(x.ship),spec:clone(x.spec),calls:clone(x.calls)};},
 restore(s,init){const x=this.create(init);Object.assign(x.ship,clone(s.ship));Object.assign(x.w,decode(x,s.walker));const scratch=x.w.__nativeScratch();for(const k of ['sample','collision']){for(const key of Object.keys(scratch[k]))delete scratch[k][key];Object.assign(scratch[k],clone(s.scratch[k]));}x.spec=clone(s.spec);x.calls=clone(s.calls);return x;},
 step(x,c){x.calls=[];if(c.ship){for(const[k,v]of Object.entries(c.ship))if(k==='p')Object.assign(x.ship.p,v);else x.ship[k]=clone(v);}if(c.spec)Object.assign(x.spec,c.spec);if(c.op==='place'){x.w.place(...c.at);return;}Object.assign(x.w,clone(c.patch||{}));x.w.step(c.dt,c.intent||{},x.env);}
};
await exportGolden('infantry/footsim',()=>{
 const cases=[pure('parameters','SOLDIER',[],SOLDIER),pure('surface speeds','SURF',[],SURF)];
 for(const[name,place,patch,intent]of [['walk',[-80,0,20,-Math.PI/2],{},{mz:1,walk:true}],['run',[-80,0,20,-Math.PI/2],{},{mz:1}],['sprint',[-80,0,20,-Math.PI/2],{},{mz:1,sprint:true}],['prone',[0,0,20,0],{},{mz:-1,mx:.3,stance:'prone'}],['step',[18,0,0,-Math.PI/2],{},{mz:1,walk:true}],['wall',[28,0,0,-Math.PI/2],{},{mz:1}],['slope',[38,0,0,-Math.PI/2],{},{mz:1}],['drop',[0,3,0,0],{onGround:false},{}],['beach',[88,0,30,-Math.PI/2],{},{mz:1}],['dive',[110,-2,30,0],{swim:true,onGround:false},{mz:.3,dive:true}],['breath',[110,-3,30,0],{swim:true,onGround:false,breath:.03},{dive:true}],['deck',[203,8,10,0],{},{}],['ladder',[200,-1.3,33,0],{swim:true,onGround:false},{mz:1}]]){
  let time=0;const commands=Array.from({length:72},(_,i)=>{const dt=[0,1/120,1/60,1/30,.125,.25][i%6];time+=dt;return{dt,intent:{...intent,...(i===3?{jump:true}:{}),...(i>55?{mz:0,mx:0}:{}),...(i===40?{vel:{x:1.2,z:-.3}}:{})},...(name==='deck'||name==='ladder'?{ship:{p:{x:200+time*2,y:time*.1,z:0},yaw:time*.02,att:{heave:.2*Math.sin(time),pitch:.01*Math.sin(time*.3),roll:.02*Math.cos(time*.3)}}}:{})};});
  commands.push({op:'place',at:place});commands.push({dt:1/30,intent:{}});cases.push(trace(name,{place,patch},commands,adapter));
 }
 cases.push(trace('collision/surface/stairs/blocked',{place:[0,0,20,0]},[{dt:.125,intent:{mx:-1},spec:{push:.04}},{dt:.125,intent:{mz:1},spec:{surface:'sand',push:0}},{dt:.125,intent:{mz:1},spec:{stair:true}},{dt:.125,intent:{mz:1},spec:{blockFloor:true}},{dt:0,intent:{},spec:{blockFloor:false}},{dt:-.01,intent:{jump:true}}],adapter));
 return cases;
});
