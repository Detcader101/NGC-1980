import * as C from '../../../game/js/units/infantry/carepose.js';
import {exportGolden,pure} from './_support/common.mjs';
await exportGolden('infantry/carepose',()=>{
  const cases=[];
  for(const t of [0,.1,.45,1,2.35,2.625,3,3.25,4,8]) {
    cases.push(pure(`drill/${t}`,'drillAt',[t],C.drillAt(t)));
    for(const kind of ['drag','carry','treat','unknown']) cases.push(pure(`${kind}/${t}`,'careHands',[kind,t,t*2],C.careHands(kind,t,t*2)));
    cases.push(pure(`climb/${t}`,'climbHands',[t],C.climbHands(t)));
    for(const region of ['head','thorax','stomach','armL','armR','legL','legR']) cases.push(pure(`${region}/${t}`,'selfAidHands',[region,t],C.selfAidHands(region,t)));
  }
  for(const phase of ['draw','pin','ready','cook','throw','recover']) for(const p of [0,.2,.45,.55,.7,1]) for(const under of [false,true]) cases.push(pure(`${phase}/${p}/${under}`,'throwHands',[phase,p,under],C.throwHands(phase,p,under)));
  for(const ph of [0,.2,.35,.5,.7,1]) for(const mv of [0,.199,.2,1]) cases.push(pure(`swim/${ph}/${mv}`,'swimHands',[ph,mv],C.swimHands(ph,mv)));
  return cases;
});
