import {adapter,setup,targetData,initial} from './_support/field-fixture.mjs';
import {exportGolden,pure,trace} from '../infantry/_support/common.mjs';
import {contactReport} from '../../../game/js/voice/fieldstations.js';
const send=(call,body)=>({op:'dispatch',call,body}),patch=p=>({op:'patch',patch:p});
await exportGolden('radio/fieldstations',()=>{
 const cases=[pure('field station descriptors/status/validation','targets',[initial],targetData(setup()))];
 for(const body of ['Hold position','Report contacts','Report casualties','Formation wedge','Formation column','Formation line','Cease fire','Resume fire'])cases.push(trace('squad/'+body,{},[send('Hotel one',body)],adapter));
 cases.push(trace('squad move completion and command replacement',{},[send('Hotel one','Move to SANDBAR'),patch({objects:{10:{x:25,z:30},11:{x:26,z:31}}}),patch({currentOrder:[30,{type:'hold',x:25,z:30,r:8}]})],adapter));
 cases.push(trace('movement keeps original pad and live place name',{},[send('Hotel one','Move to SANDBAR'),patch({links:{1:{pad:4}}}),patch({objects:{10:{x:25,z:30},11:{x:26,z:31},1:{name:''}}})],adapter));
 cases.push(trace('squad cross-island refusal',{},[send('Hotel one','Move to CINDER')],adapter));
 cases.push(trace('squad defend lost operational members',{},[send('Hotel one','Defend SANDBAR'),patch({objects:{10:{alive:false},11:{able:false}}})],adapter));
 cases.push(trace('rally captures the point',{},[send('Hotel one','Rally on me'),patch({objects:{50:{x:900,z:900},10:{x:5,z:5},11:{x:6,z:5}}})],adapter));
 cases.push(trace('rally requires same island',{},[patch({links:{50:{island:3}}}),send('Hotel one','Rally on me')],adapter));
 cases.push(trace('roster recovery complete/takeover/loss',{},[send('Falcon one one','Return to base'),patch({roster:{100:{canStandDown:true}}}),patch({roster:{100:{active:true}}}),patch({roster:{100:{out:false}}})],adapter));
 cases.push(trace('roster stand down and structured Huey watcher',{},[send('Falcon one one','Stand down'),send('Huey one','Return to base'),patch({flags:{hueyState:'complete'}})],adapter));
 cases.push(trace('flight patrol and recall recovery/loss',{},[send('VICTORY two zero one','Patrol over CINDER'),send('VICTORY two zero one','Return to base'),patch({objects:{20:{stowed:true}}}),patch({objects:{20:{stowed:false,dead:true}}})],adapter));
 for(const heard of[false,true])for(const kind of['strider','hovertank','mbt','air','inf','other'])for(const[x,z]of[[0,-100],[100,-100],[100,0],[0,0]]){const squad={members:[{alive:true,able:true,x:0,z:0,ai:{own:new Map([['a',{x,z,t:5,conf:.9,kind,heard,seen:!heard}]])}}],know:new Map([['a',{x:1,z:2,t:1,conf:.9,kind:'old'}],['low',{x:0,z:0,t:9,conf:.25,kind:'inf'}]])};const input={members:squad.members.map(m=>({...m,ai:{own:[...m.ai.own]}})),know:[...squad.know]};cases.push(pure(`contact/${heard}/${kind}/${x}/${z}`,'contact',[input],contactReport(squad)));}
 cases.push(pure('contact empty','contact',[{members:[],know:[]}],contactReport({members:[],know:[]})));
 return cases;
});
