import {createLocalVoices} from './_support/localvoices-state.mjs';
import {exportGolden,pure} from '../infantry/_support/common.mjs';
export async function probe(init){
 const calls=[],timeout=AbortSignal.timeout,timer=globalThis.setTimeout;let attempt=-1;
 AbortSignal.timeout=ms=>{calls.push({fn:'timeout',ms});return new AbortController().signal;};
 globalThis.setTimeout=(fn,ms)=>{calls.push({fn:'wait',ms});queueMicrotask(fn);return 1;};
 try{
  const fetcher=async(url,options)=>{if(url==='/version.json')attempt++;const cfg=(init.attempts??[{}])[attempt]??{};calls.push({fn:'fetch',url,...(options.headers?{headers:options.headers}:{})});const cap=url==='/__voice';if(cap?cfg.capError:cfg.versionError)throw Error('network');return{ok:(cap?cfg.capOk:cfg.versionOk)??true,json:async()=>{calls.push({fn:'json',url});if(cap?cfg.capJsonError:cfg.versionJsonError)throw Error('json');return cap?(cfg.cap??{available:true,voices:['Local David']}):{speech:cfg.speech??'windows'};}};}
  const L=createLocalVoices({fetcher:init.noFetcher?null:fetcher});const ready=await L.ready;return{ready,available:L.available,voices:L.voices,queued:L.queued,active:L.active,calls};
 }finally{AbortSignal.timeout=timeout;globalThis.setTimeout=timer;}
}
if(process.argv[1]?.endsWith('/local-probe.mjs'))await exportGolden('radio/local-probe',async()=>{
 const cases=[];for(const [name,init] of Object.entries({normal:{},noFetcher:{noFetcher:true},notAdvertised:{attempts:[{speech:'static'}]},version404:{attempts:[{versionOk:false}]},cap404:{attempts:[{capOk:false}]},unavailable:{attempts:[{cap:{available:false,voices:['David']}}]},empty:{attempts:[{cap:{available:true,voices:[]}}]},nonStrings:{attempts:[{cap:{available:true,voices:[1,null]}}]},filtered:{attempts:[{cap:{available:true,voices:['David',1,'Zira']}}]},versionRetry:{attempts:[{versionError:true},{}]},capRetry:{attempts:[{capError:true},{}]},badVersionJson:{attempts:[{versionJsonError:true},{}]},badCapJson:{attempts:[{capJsonError:true},{}]},bothAttemptsFail:{attempts:[{versionError:true},{capError:true}]}}))cases.push(pure(name,'probe',[init],await probe(init)));return cases;
});
