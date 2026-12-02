import {stepLength,gaitFoot} from '../../../game/js/units/infantry/locomotion.js';
import {exportGolden,pure} from './_support/common.mjs';
await exportGolden('infantry/locomotion',()=>{
  const cases=[];
  for(const stance of ['stand','crouch','prone']) for(const speed of [0,.299,.3,1.519999,1.52,2.739999,2.74,5.8]) {
    const stride=stepLength(speed,stance);cases.push(pure(`${stance}/${speed}`,'stepLength',[speed,stance],stride));
    for(const side of [0,1]) for(const phase of [-Math.PI*2,-.001,0,.1,Math.PI,Math.PI*2,9.7]) cases.push(pure(`${stance}/${speed}/${side}/${phase}`,'gaitFoot',[phase,speed,side,stride],gaitFoot(phase,speed,side,stride)));
  }return cases;
});
