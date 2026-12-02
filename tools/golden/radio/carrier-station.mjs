import {adapter,setup,targetData,initial} from './_support/carrier-fixture.mjs';
import {exportGolden,pure,trace} from '../infantry/_support/common.mjs';
const send=body=>({op:'dispatch',body}),patch=p=>({op:'patch',patch:p});
await exportGolden('radio/carrier-station',()=>[
 pure('carrier factory','targets',[initial],targetData(setup())),
 trace('slowing arrival retained goal',{},[send('Proceed to SANDBAR'),patch({carriers:{1:{p:{x:25,z:30},path:[],speed:3}}}),patch({carriers:{1:{speed:.5}}})],adapter),
 trace('superseded same-coordinate goal identity',{},[send('Proceed to SANDBAR'),patch({newGoal:[1,[25,30]]})],adapter),
 trace('superseded course despite old position',{},[send('Proceed to CINDER'),patch({carriers:{1:{p:{x:600,z:0},path:[]}},newGoal:[1,[1100,0]]})],adapter),
 trace('no navigable route',{},[send('Proceed to SANDBAR'),patch({carriers:{1:{path:[],p:{x:500,z:500}}}})],adapter),
 trace('lost or replaced carrier',{},[send('Proceed to SANDBAR'),patch({carriers:{1:{sinking:null}}}),patch({current:2,carriers:{2:{p:{x:25,z:30},goal:null,path:[],speed:0}}})],adapter),
 trace('refused course',{},[patch({refuse:true}),send('Proceed to SANDBAR')],adapter),
 trace('arrival threshold and live place name',{},[send('Proceed to SANDBAR'),patch({carriers:{1:{path:[],p:{x:90,z:30}}}}),patch({carriers:{1:{p:{x:89.999,z:30}}},place:[0,{name:'RENAMED'}]})],adapter),
]);
