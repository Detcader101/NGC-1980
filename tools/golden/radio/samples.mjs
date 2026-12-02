import {S,trace} from './_support/samples-state.mjs';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/samples',async()=>{
 const cases=[];
 for(const text of ['', 'Radio check.','VICTORY 201','  Hotel\tone\nNINER! ','C-130 / SR-71','You’re here; we\'re ready.','‘Left’ "right"','KELVIN İSTANBUL','日本語 🔊','A0B9','***'])cases.push(pure('speech/'+JSON.stringify(text),'speechKey',[text],S.speechKey(text)));
 cases.push(pure('log8 table / all Float32 bits','decode',[],{values:Array.from(S.__decode),bits:Array.from(new Uint32Array(S.__decode.buffer))}));
 const pcm=Array.from({length:256},(_,i)=>i),male={'radio check':[0,4],radio:[4,3],check:[7,2],'hotel one':[9,5],one:[14,1],niner:[15,1]},female={'radio check':[128,4]};
 for(let i=0;i<26;i++)male[String.fromCharCode(97+i)]=[16+i,1];
 male[Array(32).fill('one').join(' ')]=[48,3];male[Array(33).fill('one').join(' ')]=[50,4];
 const index={format:'log8-gzip',file:'speech.logpcm.gz',rate:16000,samples:pcm.length,clips:{male,female}};
 const load=[{op:'load'},{op:'load'},{op:'buffer',text:'Radio check.'}];
 for(const [name,init]of Object.entries({absent:{index:{available:false},pcm:[]},index404:{index,pcm,indexHttp:false},pcm404:{index,pcm,pcmHttp:false},badGzip:{index,pcm,badGzip:true},incomplete:{index:{...index,samples:257},pcm}}))cases.push(await trace('load/'+name,init,load));
 cases.push(await trace('phrases/greedy/letters/genders/identity',{index,pcm},[{op:'buffer',text:'Radio check.'},...load,{op:'buffer',text:'RADIO CHECK!'},{op:'buffer',text:'Radio check.',female:true},{op:'buffer',text:'Hotel one, AB9.'},{op:'buffer',text:'***'},{op:'buffer',text:Array(33).fill('one').join(' ')}]));
 cases.push(await trace('female fallback uses male bank but keeps female cache key',{index:{...index,clips:{male}},pcm},[{op:'load'},{op:'buffer',text:'radio check',female:true},{op:'buffer',text:'radio check',female:false}]));
 cases.push(await trace('present empty female bank is truthy, no male fallback',{index:{...index,clips:{male,female:{}}},pcm},[{op:'load'},{op:'buffer',text:'radio check',female:true}]));
 const cmds=[{op:'load'},...Array.from({length:51},(_,i)=>({op:'buffer',text:'radio '+i})),{op:'buffer',text:'radio 3'},{op:'buffer',text:'radio 0'},{op:'buffer',text:'radio 51'}];
 cases.push(await trace('cache48 insertion FIFO, hits do not refresh position',{index,pcm},cmds));
 return cases;
});
