import {riflemanAdapter,environment,W}from './_support/state.mjs';import {exportGolden,trace}from './_support/common.mjs';import {atmosphere}from '../../../game/js/units/infantry/ballistics.js';
const adapter={...riflemanAdapter,read(m){return {...riflemanAdapter.read(m),sightCache:W.__goldenSightCache.get()};},restore(s,init){const m=riflemanAdapter.restore(s,init);W.__goldenSightCache.set(s.sightCache);return m;},step(m,c){const e=environment(c.env);if(c.env?.atmos)e.atmos=atmosphere(c.env.atmos);if(c.env?.listener)e.listener=c.env.listener;if(c.env?.dirt!==undefined)e.dirt=c.env.dirt;m.rifleman.step(c.dt,c.input,e,c.mods||{});}};
await exportGolden('infantry/rifleman-more',()=>{
 const cases=[];for(const slot of [1,2,3,4]){const env={hit:{z:-40,material:'wood',thickness:15},listener:{id:'observer',x:1,y:1,z:-12},atmos:{T:27,rh:.75,wind:[2,0,-1]},dirt:.4};const commands=[{dt:3,input:{actions:[`slot${slot}`]},env}];
 const add=(dt,input)=>commands.push({dt,input,env});
 for(let i=0;i<80;i++)add(1/30,{ads:true,fire:i>25&&i%3===0,stance:i===0?'prone':null,actions:i===20?['mode']:[]});
 for(const action of ['gl','law','law','zeroUp','zeroRight','sightUp','sightDown','checkChamber','reloadSpeed','reload','inspect']){add(0,{actions:[action]});for(let i=0;i<6;i++)add(.5,{ads:true});add(.05,{ads:true,fire:true});add(.05,{ads:true,fire:false});}
 cases.push(trace(`range/slot${slot}`,{loadout:'range',seed:1980},commands,adapter));}
 const cmds=[];for(let i=0;i<80;i++)cmds.push({dt:1/60,input:{ads:true,fire:i>20&&i%5===0,xrAim:i<65?{origin:{x:1,y:2,z:3},direction:{x:0,y:0,z:-1}}:{origin:{x:0,y:0,z:0},direction:{x:0,y:0,z:0}},actions:i===45?['zeroLeft','zeroDown']:[]},env:{hit:{z:-5,body:true,part:'armR'}}});cases.push(trace('xrAim/string-owner',{loadout:'grenadier',id:'player',seed:713},cmds,adapter));return cases;
});
