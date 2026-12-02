import './_support/view-events-state.mjs';
import './_support/three.mjs';
import {exportGolden,trace,plain} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const registry=[null,5,[],{}, {e:'wpn',ev:{e:'click'}},{e:'body',ev:{e:'land',v:5}},{e:'walker',ev:{e:'land',v:5}},...Array.from({length:80},()=>({e:'wpn',weapon:'M16A1',ev:{e:'shot',w:'M16A1'}}))];
const adapter={
 create(init){const vm=createViewmodel();vm.landingSource=init.source;return vm;},
 read(vm){const {queue,seen}=vm.__nativeEvents();return {source:vm.landingSource,dropped:vm.animation.dropped,queued:vm.animation.queued,queue:queue.map(e=>registry.indexOf(e)),seen:registry.map((e,i)=>seen.has(e)?i:-1).filter(i=>i>=0)};},
 restore(s,init){const vm=this.create(init),{queue,seen}=vm.__nativeEvents();vm.landingSource=s.source;vm.animation.dropped=s.dropped;vm.animation.queued=s.queued;queue.push(...s.queue.map(i=>registry[i]));for(const i of s.seen)seen.add(registry[i]);return vm;},
 step(vm,c){if(c.op==='clear')vm.clearEvents();else if(c.op==='source')vm.landingSource=c.value;else vm.enqueueEvents(c.ids.map(i=>registry[i]));}
};
await exportGolden('infantry/viewevents',()=>['body','walker','custom'].map(source=>trace(source,{source,registry:plain(registry)},[
 {ids:[0,1,2,3,4,5,6,7,7,8]},{ids:[2,3,4,5,6,7,8]},{op:'clear'},{ids:[5,6,7,8]},{ids:Array.from({length:78},(_,i)=>i+9)},{ids:[7,8,9,10]},{op:'source',value:'walker'},{ids:[5,6]},{op:'clear'},{ids:[0,1,2,3,4,5,6,7,8,9,10]}
],adapter)));
