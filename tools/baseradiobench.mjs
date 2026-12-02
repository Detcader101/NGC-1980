#!/usr/bin/env node
// Production parser/readback transactions with an isolated existing-board deployment adapter.
import assert from 'node:assert/strict';
import {createBaseStation} from '../game/js/voice/basestation.js';
import {createCommandNet} from '../game/js/voice/commandnet.js';
import {createFleet} from '../game/js/units/commander/fleet.js';
let checks=0;
function test(label,fn){fn();checks++;console.log('PASS '+label);}
function fixture(){
  const fleet=createFleet(),store={mat:1000},out={c130:false,sr71:false};let calls=0,locked='',reject=false,time=0;
  const baseOps={L:{name:'WESTGATE'},defs:{c130:{},sr71:{}},status:id=>out[id]?'ON THE RAMP':'IN THE HANGAR'};
  const roster=['c130','sr71'].map(id=>({id,out:()=>out[id],can:()=>''}));
  const station=createBaseStation({baseOps,fleet,roster,store,gate:()=>locked,deploy:id=>{
    calls++;if(reject)return false;
    if(!fleet.has(id))assert.equal(fleet.buy(id,store),'');
    assert.ok(fleet.take(id));out[id]=true;return true;
  }});
  const net=createCommandNet({war:{},roster:[],islands:[],allowed:()=>true,voices:{speak(){}},operations:{targets:()=>[station()]},now:()=>time});
  const say=body=>net.receive([{transcript:'WESTGATE, this is Command. '+body+'. '+(body==='Disregard'?'Out':'Over')+'.',confidence:1}]);
  return {fleet,store,out,baseOps,net,say,get calls(){return calls;},set locked(v){locked=v;},set reject(v){reject=v;},set time(v){time=v;}};
}
for(const id of ['c130','sr71']){
  const label=id==='c130'?'C-130':'SR-71',f=fixture(),request='Request '+label+' sortie from WESTGATE';
  test(label+' addressed request waits for readback without spending',()=>{const r=f.say(request);assert.ok(r.ok&&r.pending);assert.equal(f.calls,0);assert.equal(f.fleet.n[id],1);assert.equal(f.store.mat,1000);});
  test(label+' say again preserves pending request',()=>{assert.ok(f.say('Say again').ok);assert.equal(f.calls,0);assert.equal(f.net.pending().length,1);});
  test(label+' correct uses the board adapter once',()=>{assert.ok(f.say('Correct').ok);assert.equal(f.calls,1);assert.equal(f.fleet.n[id],0);assert.ok(f.out[id]);assert.match(f.net.tasks[0].detail,/You have control/);});
  test(label+' duplicate confirmation/request cannot consume another reserve',()=>{assert.equal(f.say('Correct').ok,false);assert.equal(f.say(request).ok,false);assert.equal(f.calls,1);assert.equal(f.store.mat,1000);});
}
test('Disregard cancels a sortie before deployment',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');assert.ok(f.say('Disregard').ok);assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);assert.equal(f.net.tasks[0].state,'cancelled');});
test('Readback timeout cannot deploy',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');f.time=46;assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);});
test('Reserves changing after readback require a fresh request/cost',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');f.fleet.take('c130');assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);assert.equal(f.store.mat,1000);});
test('Replacement purchase cost is read back and delegated once',()=>{const f=fixture();f.fleet.take('sr71');const r=f.say('Request SR-71 sortie from WESTGATE');assert.ok(r.pending);assert.match(r.reason,/400 materiel/);assert.ok(f.say('Correct').ok);assert.equal(f.store.mat,600);assert.equal(f.fleet.n.sr71,0);assert.equal(f.calls,1);});
test('Funds disappearing after readback refuse before deployment',()=>{const f=fixture();f.fleet.take('sr71');f.say('Request SR-71 sortie from WESTGATE');f.store.mat=0;assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);});
test('Research gate is revalidated at confirmation',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');f.locked='Research unavailable';assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);});
test('Removed airframe cannot be deployed from an old readback',()=>{const f=fixture();f.say('Request SR-71 sortie from WESTGATE');delete f.baseOps.defs.sr71;assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);});
test('Rejected board dispatch is reported as unable',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');f.reject=true;assert.equal(f.say('Correct').ok,false);assert.equal(f.net.tasks[0].state,'failed');});
test('Unaddressed and over-and-out requests cannot authorize a sortie',()=>{const f=fixture();for(const transcript of ['Request C-130 sortie from WESTGATE','WESTGATE, this is Command. Request C-130 sortie from WESTGATE. Over and out.'])assert.equal(f.net.receive([{transcript,confidence:1}]).ok,false);assert.equal(f.calls,0);});
test('Reset removes previous sortie confirmations',()=>{const f=fixture();f.say('Request C-130 sortie from WESTGATE');f.net.reset();assert.equal(f.say('Correct').ok,false);assert.equal(f.calls,0);});
console.log(checks+'/'+checks+' base-radio transaction checks passed');
