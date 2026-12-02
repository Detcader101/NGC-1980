import {trace} from './_support/localvoices-state.mjs';
import {exportGolden} from '../infantry/_support/common.mjs';
const prepare=text=>({op:'prepare',request:{text,who:'marine:1',role:'marine'}}),pending=(id,voice)=>({op:'complete',id,holdDecode:true,voice}),decoded=(id,rest={})=>({op:'decoded',id,...rest});
await exportGolden('radio/local-decoding',async()=>[
 await trace('cancel after actual decoder starts,late success cannot resurrect/cache',{},[prepare('late'),pending(1,'Late voice'),{op:'cancel',id:1},decoded(1),{op:'prepare',request:{text:'late',who:'marine:1',role:'marine',cacheOnly:true}}]),
 await trace('held decoder owns active slot until completion; priority resumes after',{},[prepare('one'),prepare('two'),prepare('three'),pending(1,'Voice one'),pending(2,'Voice two'),decoded(2),{op:'stop'},decoded(1),{op:'complete',id:3}]),
 await trace('decoder rejection and cancellation before rejection',{},[prepare('bad'),pending(1,'voice'),decoded(1,{error:true}),prepare('cancelled bad'),pending(2,'voice'),{op:'cancel',id:2},decoded(2,{error:true})]),
]);
