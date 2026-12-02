import {register} from 'node:module';
import assert from 'node:assert/strict';
import {plain,clone} from '../../infantry/_support/common.mjs';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,c,next){const r=await next(url,c);if(!url.endsWith('/voice/localvoices.js'))return r;let s=typeof r.source==='string'?r.source:Buffer.from(r.source).toString('utf8');
const start=s.indexOf('const job={')+'const job='.length,end=s.indexOf(';\\n    jobs.add(job)',start);if(start<10||end<0)throw Error('local job literal changed');const job=s.slice(start,end);
const saved="{state:'ready',...saved,cancel(){}}";if(!s.includes(saved))throw Error('local saved literal changed');
s=s.replace('jobs.add(job);queue.push(job);','globalThis.__localRegister(job,false);jobs.add(job);queue.push(job);').replace('return '+saved,'return globalThis.__localRegister('+saved+',true)');
const extra=\`L.__jobs=()=>[...jobs];L.__read=()=>({available,voices:[...voices],bytes,active,queue:queue.map(j=>j.__id),jobs:[...jobs].map(j=>j.__id),cache:[...cache].map(([k,v])=>[k,{buffer:globalThis.__localReadBuffer(v.buffer),voice:v.voice}])});
L.__newJob=(key,request,ctx,pri)=>(\`+job+\`);L.__newSaved=saved=>(\`+saved+\`);
L.__restore=(s,tickets)=>{available=s.available;voices=[...s.voices];bytes=s.bytes;active=0;cache.clear();for(const[k,v]of s.cache)cache.set(k,v);jobs.clear();queue.length=0;for(const id of s.jobs)jobs.add(tickets.get(id));const running=s.jobs.filter(id=>!s.queue.includes(id)).map(id=>tickets.get(id)),old=running.map(j=>j.state);for(const j of running){j.state='pending';queue.push(j);}pump();running.forEach((j,i)=>j.state=old[i]);for(const id of s.queue)queue.push(tickets.get(id));};\`;
if(!s.includes('  return L;'))throw Error('local inspection point changed');return {...r,source:s.replace('  return L;',extra+'  return L;')};}`));
export const {createLocalVoices}=await import('../../../../game/js/voice/localvoices.js');
export const readBuffer=b=>({id:b.id,length:b.length,channels:b.numberOfChannels,duration:b.duration});
globalThis.__localReadBuffer=readBuffer;
const reviveBuffer=s=>({id:s.id,length:s.length,numberOfChannels:s.channels,duration:s.duration});
const tick=()=>new Promise(resolve=>setImmediate(resolve));
function decodedBuffer(m,c){return{id:m.nextBuffer++,length:c.length??16000,numberOfChannels:c.channels??1,duration:c.duration??1};}
function base(init={}) {
 const m={next:1,nextBuffer:1,tickets:new Map(),pending:new Map(),decoding:new Map(),calls:[],last:null,init};
 m.register=globalThis.__localRegister=(j,cached)=>{j.__id=m.next++;j.__cached=cached;m.tickets.set(j.__id,j);if(j.abort)j.abort.signal.addEventListener('abort',()=>m.calls.push({fn:'abort',id:j.__id}));return j;};
 m.ctx={id:1,decodeAudioData:async data=>{m.calls.push({fn:'decode',id:data.id,bytes:data.byteLength,context:1});if(data.command.decodeError)throw Error('bad audio');if(data.command.holdDecode)return await new Promise((resolve,reject)=>m.decoding.set(data.id,{data,resolve,reject}));return decodedBuffer(m,data.command);}};
 m.fetcher=async(url,opt)=>{
  if(url==='/version.json')return {ok:true,json:async()=>({speech:'windows'})};
  if(!opt.method)return {ok:true,json:async()=>({available:init.available??true,voices:init.voices??['Local David','Local Zira']})};
  const j=m.L.__jobs().find(j=>j.key===opt.body&&!m.pending.has(j.__id));if(!j)throw Error('no actual pending job for request');
  m.calls.push({fn:'POST',id:j.__id,key:opt.body,context:j.ctx.id,timeout:init.timeout??5000,headers:opt.headers});
  return new Promise((resolve,reject)=>m.pending.set(j.__id,{resolve,reject}));
 };
 m.L=createLocalVoices({fetcher:m.fetcher,timeout:init.timeout??5000});return m;
}
export async function create(init={}){const m=base(init);await m.L.ready;return m;}
function request(r){if(!r)return null;const{who,...other}=r;return{...plain(other),whoUnits:Array.from({length:who.length},(_,i)=>who.charCodeAt(i))};}
function readTicket(j){return{id:j.__id,cached:j.__cached,state:j.state,buffer:j.buffer?readBuffer(j.buffer):null,voice:j.voice??null,...(!j.__cached?{key:j.key,request:request(j.request),context:j.ctx.id,pri:j.pri,aborted:j.abort.signal.aborted}:{})};}
export function read(m){return{local:m.L.__read(),next:m.next,nextBuffer:m.nextBuffer,tickets:[...m.tickets.values()].map(readTicket),calls:plain(m.calls),last:m.last,...(m.decoding.size?{decoding:[...m.decoding].map(([id,p])=>[id,plain(p.data)])}:{})};}
export async function restore(s,init){const m=await create(init);m.tickets.clear();m.pending.clear();const saved=s.local.cache.map(([k,v])=>[k,{buffer:reviveBuffer(v.buffer),voice:v.voice}]);
 for(const t of s.tickets){let j;if(t.cached){j=m.L.__newSaved({buffer:t.buffer?reviveBuffer(t.buffer):null,voice:t.voice});}else{const r={text:t.request.text,who:String.fromCharCode(...t.request.whoUnits),...(Object.hasOwn(t.request,'role')?{role:clone(t.request.role)}:{}),urgent:clone(t.request.urgent)};j=m.L.__newJob(t.key,r,m.ctx,t.pri);j.state=t.state;j.buffer=t.buffer?reviveBuffer(t.buffer):null;if(t.voice!==null)j.voice=t.voice;}
 j.__id=t.id;j.__cached=t.cached;m.tickets.set(t.id,j);if(j.abort)j.abort.signal.addEventListener('abort',()=>m.calls.push({fn:'abort',id:j.__id}));
 }
 m.L.__restore({...clone(s.local),cache:saved},m.tickets);for(const[id,data]of s.decoding||[]){m.tickets.get(id).state='pending';await step(m,data.command);}for(const t of s.tickets)m.tickets.get(t.id).state=t.state;for(const t of s.tickets)if(t.aborted)m.tickets.get(t.id).abort.abort();m.next=s.next;m.nextBuffer=s.nextBuffer;m.calls=clone(s.calls);m.last=clone(s.last);return m;
}
export async function step(m,c){globalThis.__localRegister=m.register;m.calls.length=0;
 if(c.op==='prepare'){const ctx=c.context===false?null:c.canDecode===false?{id:1}:m.ctx;const t=m.L.prepare(ctx,c.request);m.last=t?t.__id:null;}
 else if(c.op==='cancel'){m.tickets.get(c.id).cancel();m.last=null;}
 else if(c.op==='stop'){m.L.stop();m.last=null;}
 else if(c.op==='complete'){
  const p=m.pending.get(c.id);assert(p,'completion needs an actual fetch');m.pending.delete(c.id);
  if(c.error)p.reject(Error('request failed'));else p.resolve({ok:c.ok??true,headers:{get:key=>key==='Content-Length'?String(c.count??100):key==='X-NGC-Voice-Name'?(c.voice??null):null},arrayBuffer:async()=>{m.calls.push({fn:'body',id:c.id});return {id:c.id,byteLength:c.bytes??100,command:c};}});
  await tick();m.last=null;
 }else if(c.op==='decoded'){const p=m.decoding.get(c.id);assert(p);m.decoding.delete(c.id);if(c.error)p.reject(Error('decode failed'));else p.resolve(decodedBuffer(m,p.data.command));await tick();m.last=null;
 }else throw Error(c.op);
}
export async function trace(name,init,commands){const m=await create(init),steps=[];for(const c of commands){const state=read(m);await step(m,c);const next=read(m);const r=await restore(state,init);assert.deepEqual(read(r),state,name+' restore');await step(r,c);assert.deepEqual(read(r),next,name+' independent step');steps.push({state,input:c,next});}return {name,input:init,steps,output:read(m)};}
