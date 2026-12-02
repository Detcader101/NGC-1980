import {register} from 'node:module';
import {gzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {plain,clone} from '../../infantry/_support/common.mjs';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,c,next){const r=await next(url,c);if(!url.endsWith('/voice/samples.js'))return r;let s=typeof r.source==='string'?r.source:Buffer.from(r.source).toString('utf8');s=s.replace('  return S;',\`  S.__read=()=>({ready:S.ready,failed,load_started:!!pending,index,pcm:pcm?Array.from(pcm):null,cache:[...cache].map(([k,b])=>[k,globalThis.__sampleReadBuffer(b)])});
  S.__restore=(s,revive)=>{index=s.index;pcm=s.pcm?new Uint8Array(s.pcm):null;failed=s.failed;pending=s.load_started?Promise.resolve(s.ready):null;cache.clear();for(const[k,b]of s.cache)cache.set(k,revive(b));};
  return S;\`);return {...r,source:s+';export {DECODE as __decode};'};}`));
export const S=await import('../../../../game/js/voice/samples.js');
export function readBuffer(b){return{id:b.id,rate:b.sampleRate,length:b.length,bits:Array.from(new Uint32Array(b.data.buffer))};}
globalThis.__sampleReadBuffer=readBuffer;
function context(m){return{createBuffer(ch,n,rate){const b={id:m.next++,sampleRate:rate,length:n,data:new Float32Array(n),getChannelData(){return this.data;}};m.calls.push({f:'createBuffer',a:[ch,n,rate],id:b.id});return b;}};}
export function create(init){const m={samples:S.createSamples(new URL('http://source/voices/')),next:1,calls:[],last:null,init};m.ctx=context(m);return m;}
export function read(m){return plain({samples:m.samples.__read(),next:m.next,calls:m.calls,last:m.last});}
export function restore(state,init){const m=create(init);m.next=state.next;m.calls=clone(state.calls);m.last=clone(state.last);m.samples.__restore(clone(state.samples),s=>{const data=new Float32Array(s.length);new Uint32Array(data.buffer).set(s.bits);return{id:s.id,sampleRate:s.rate,length:s.length,data,getChannelData(){return this.data;}};});return m;}
export async function step(m,c){m.calls.length=0;
 if(c.op==='load'){
  const old=globalThis.fetch;globalThis.fetch=async url=>{const file=new URL(url).pathname.split('/').at(-1);m.calls.push({f:'fetch',a:[file]});if(file==='index.json')return new Response(JSON.stringify(m.init.index),{status:m.init.indexHttp===false?404:200});return new Response(m.init.badGzip?Uint8Array.from([1,2,3]):gzipSync(Uint8Array.from(m.init.pcm)),{status:m.init.pcmHttp===false?404:200});};
  try{const first=m.samples.load(),second=m.samples.load();m.last={ok:await first,same:first===second};}finally{globalThis.fetch=old;}
 }else{const b=m.samples.buffer(m.ctx,c.text,!!c.female);m.last=b?readBuffer(b):null;}
}
export async function trace(name,init,commands){const m=create(init),steps=[];
 for(const command of commands){const state=read(m);await step(m,command);const next=read(m);const r=restore(state,init);assert.deepEqual(read(r),state);await step(r,command);assert.deepEqual(read(r),next);steps.push({state,input:command,next});}
 return{name,input:init,steps,output:read(m)};
}
