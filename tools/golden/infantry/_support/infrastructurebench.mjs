// Test oracle contracts that would otherwise quietly invalidate native parity.
import assert from 'node:assert/strict';
import {plain,mulberry32,assertParity,trace} from './common.mjs';
import {mulberry32 as medicalRng} from '../../../../game/js/units/infantry/medical.js';
import {stepSpring} from '../../../../game/js/units/infantry/animation.js';
for(const n of [NaN,Infinity,-Infinity])assert.throws(()=>plain({nested:[{number:n}]}),/non-finite/);
assert.throws(()=>assertParity(1.00000001,1),/numeric parity/);
assert.doesNotThrow(()=>assertParity(1+1e-10,1));assert.doesNotThrow(()=>assertParity(1e-13,0));
assert.throws(()=>assertParity({x:1},{x:1,y:2}),/keys/);
for(const seed of [0,1,1980,4294967295]){const actual=mulberry32(seed),oracle=medicalRng(seed);for(let i=0;i<1000;i++)assert.equal(actual(),oracle());const state=actual.state(),next=actual();actual.load(state);assert.equal(actual(),next);}
// Prove missing state makes isolated replay fail instead of producing a golden.
assert.throws(()=>trace('incomplete fixture',{n:3},[{}],{create:i=>({...i}),read:m=>({}),restore:()=>({n:0}),step:m=>{m.n++;if(m.n!==4)throw Error('missing state');}}),/missing state/);
// Existing JS defect: preserve and document it; it must never become JSON null.
const spring={p:1,v:0};stepSpring(spring,'p','v',0,0,.5,.1);assert(Number.isNaN(spring.p));assert.throws(()=>plain(spring),/non-finite/);
console.log('PASS finite rejection, parity thresholds/shape, 4000 RNG draws and cursor restore, missing-state rejection, carried zero-omega spring defect');
