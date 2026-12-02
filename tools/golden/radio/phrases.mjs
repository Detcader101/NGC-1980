import * as P from '../../../game/js/voice/phrases.js';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/phrases',()=>{
  const cases=[pure('library','PHRASES',[],P.PHRASES),pure('signals','RW_SIGNALS',[],P.RW_SIGNALS),pure('coverage','count',[],P.count())];
  for(const n of [0,9,12,99,101.5,249,250,251,499,500,999,1000,2500])for(const fn of ['digits','metres','fuelCall'])cases.push(pure(`${fn}/${n}`,fn,[n],P[fn](n)));
  for(const angle of [-8,-Math.PI,-Math.PI/12,0,Math.PI/12,Math.PI,8])for(const fn of ['clock','fireDir'])cases.push(pure(`${fn}/${angle}`,fn,[angle],P[fn](angle)));
  for(const values of [{},{range:'two hundred',kind:'tank'},{range:0,kind:'',extra:'unused'}])cases.push(pure(`fill/${JSON.stringify(values)}`,'fill',['Contact {kind}, {range} metres. {missing}',values],P.fill('Contact {kind}, {range} metres. {missing}',values)));
  return cases;
});
