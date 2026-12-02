import {trace} from './_support/localvoices-state.mjs';
import {exportGolden} from '../infantry/_support/common.mjs';
const prepare=(text,rest={})=>({op:'prepare',request:{text,who:'marine:1',role:'marine',...rest}}),complete=(id,rest={})=>({op:'complete',id,...rest});
await exportGolden('radio/localvoices',async()=>{
 const cases=[];
 cases.push(await trace('guards/UTF16 and exact request/cache key',{},[{op:'prepare',request:{text:123}}, {...prepare('no context'),context:false},{...prepare('no decoder'),canDecode:false},prepare('a'.repeat(481)),prepare('😀'.repeat(241)),prepare('cache only',{cacheOnly:true}),prepare('Ready',{who:'x'.repeat(95)+'😀tail'}),complete(1,{voice:'Actual local voice'}),prepare('Ready',{who:'x'.repeat(95)+'😀tail',cacheOnly:true}),{op:'cancel',id:2},{op:'cancel',id:1},prepare('Ready',{who:'x'.repeat(95)+'😀tail'})]));
 cases.push(await trace('unavailable capability',{available:false},[prepare('no voice')]));
 cases.push(await trace('two active/eight jobs/priority/stable ties/cancelled queue',{},[...Array.from({length:9},(_,i)=>prepare('job '+i,{pri:i===4?3:i===5?3:1})),{op:'cancel',id:4},complete(1),complete(2),complete(5),{op:'stop'},complete(6),complete(3)]));
 for(const [name,result]of Object.entries({http:{ok:false},contentLength:{count:2500001},bodyTooLarge:{bytes:2500001},duration:{duration:25.00001},empty:{length:0},decode:{decodeError:true},fetch:{error:true},exactLimits:{count:2500000,bytes:2500000,duration:25},emptyVoice:{voice:''}}))cases.push(await trace('response/'+name,{},[prepare('line'),complete(1,result),prepare('line',{cacheOnly:true}),{op:'cancel',id:1}]));
 cases.push(await trace('cancel active then late completion cannot cache or resurrect',{},[prepare('late'),{op:'cancel',id:1},complete(1),prepare('late',{cacheOnly:true})]));
 const churn=[];for(let i=0;i<42;i++)churn.push(prepare('line '+i),complete(i+1,{length:16,duration:.001}));churn.push(prepare('line 2',{cacheOnly:true}),prepare('line 0',{cacheOnly:true}),prepare('line 42'),complete(44,{length:16,duration:.001}),prepare('line 2',{cacheOnly:true}));
 cases.push(await trace('cache40 insertion FIFO and hits do not refresh',{},churn));
 cases.push(await trace('16MiB decoded budget excludes held playback',{},[prepare('long one'),complete(1,{length:1500000,channels:2,duration:20}),prepare('long two'),complete(2,{length:1500000,channels:2,duration:20}),prepare('long one',{cacheOnly:true}),prepare('long two',{cacheOnly:true}),{op:'cancel',id:1},{op:'cancel',id:3}]));
 cases.push(await trace('same pending request is not deduplicated and replacement keeps Map position',{},[prepare('same'),prepare('same'),complete(1,{voice:'first'}),complete(2,{voice:'second',length:8}),prepare('same',{cacheOnly:true})]));
 return cases;
});
