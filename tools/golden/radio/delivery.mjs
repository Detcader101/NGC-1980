import * as D from '../../../game/js/voice/delivery.js';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/delivery',()=>{
  const cases=[];
  for(const who of [0,1,17,'conn','Hotel one','😀'])for(const role of ['marine','civ','betty','command','tower','boss','rto','lso'])for(const urgent of [false,true])cases.push(pure(`${who}/${role}/${urgent}`,'deliveryFor',[who,role,urgent],D.deliveryFor(who,role,urgent)));
  for(const text of ['Victory 201 RTB. CAP 50%.','UH-1H CH-46E F/A-18A F-14A KC-130R','M113A2 M151A2 M35A2 M60A3 AA','Huey 19 — ready & <clear> "now".','Apostrophe\'s & escaped > test']){cases.push(pure(text,'speechText',[text],D.speechText(text)));const delivery=D.deliveryFor('conn','command');cases.push(pure(`SSML/${text}`,'speechSSML',[text,delivery],D.speechSSML(text,delivery)));}
  return cases;
});
