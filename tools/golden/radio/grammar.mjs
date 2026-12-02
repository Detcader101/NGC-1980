import {commandPhrases} from '../../../game/js/voice/localrecognition.js';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/grammar',()=>[
 [[],[]],
 [[{id:'1',call:'Hotel one',actions:['check','status','hold','move','defend','correct','disregard']},{id:'2',call:'Falcon one one',actions:['check','status','rtb']}],[{name:'SANDBAR'},{name:'CINDER'}]],
 [[{call:'Transport',orders:[{action:'a',body:'Request lift',destination:'SANDBAR'},{action:'b',body:'Report status'},{action:'c',body:'Request lift',destination:'SANDBAR'},{action:'d',body:'Disregard',ending:'Out'}]}],[]],
 [Array.from({length:2100},(_,i)=>({call:'Hotel '+i,actions:['move','correct','disregard','status']})),[{name:'SANDBAR'},{name:'CINDER'}]],
].map(([targets,places],i)=>pure('grammar/'+i,'commandPhrases',[targets,places],commandPhrases(targets,places))));
