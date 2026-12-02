import * as C from '../../../game/js/voice/commands.js';
import {exportGolden,pure,plain} from '../infantry/_support/common.mjs';
await exportGolden('radio/commands',()=>{
  const places=[{name:'SANDBAR',x:0,z:0,pad:{x:25,z:30}},{name:'CINDER',x:200,z:0}];
  const targets=[{id:'squad:1',call:'Hotel one',aliases:['Hotel 1'],actions:['check','status','again','move','defend','hold','rtb','correct','disregard']},{id:'air:1',call:'Falcon one one',actions:['check','status','rtb']}];
  const cases=[];
  for(const target of targets){const orders=C.ordersFor(target,places);cases.push(pure(`${target.id}/orders`,'ordersFor',[target,places],orders));for(const order of orders){const call=C.commandCall(target,order);cases.push(pure(call,'commandCall',[target,order],call));cases.push(pure(`parse/${call}`,'parseCommand',[call,targets,places],C.parseCommand(call,targets,places)));}}
  for(const text of ['','Hotel one move','Hotel 1, this is Command. Radio check. Over.','Hotel one, this is Command. Return to mother. Over.','Hotel one this is Command Disregard Over','Hotel one this is Command Radio check over and out','Hotel one this is Command Roger Wilco Over','Hotel one this is Command Move to Cinder Over','unknown this is Command Radio check Over','x'.repeat(241)])cases.push(pure(`reject-or-alias/${text}`,'parseCommand',[text,targets,places],C.parseCommand(text,targets,places)));
  const good='Hotel one this is Command Hold position Over',other='Hotel one this is Command Report status Over';
  for(const alternatives of [[],[{transcript:good,confidence:.64}],[{transcript:good,confidence:.65}],[{transcript:good,confidence:0}],[{transcript:good,confidence:1},{transcript:other,confidence:.2}]])cases.push(pure(`select/${JSON.stringify(alternatives)}`,'selectCommand',[alternatives,targets,places],C.selectCommand(alternatives,targets,places)));
  for(const value of ['VICTORY 201',902,'UH-1H','niner','M60A3 & Hotel 12'])cases.push(pure(`words/${value}`,'radioWords',[value],C.radioWords(value)));
  for(const value of [0,9,10,99,201])cases.push(pure(`number/${value}`,'radioNumber',[value],C.radioNumber(value)));
  return plain(cases);
});
