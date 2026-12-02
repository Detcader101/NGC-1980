// Exporter-only closure inspection. No checked-in game module is modified.
// These hooks expose counters / transaction state; simulation statements are
// copied verbatim by Node's loader. Import this before dynamically loading cores.
import {register} from 'node:module';
const netHook = `
  N.__goldenState=()=>({serial,tick,counts:{...counts},replies:[...replies],
    waiting:[...waiting].map(([id,w])=>({id,target:w.target.id,identityCurrent:w.target.identity===N.targets().find(t=>t.id===id)?.identity,body:w.order.body,key:w.key,signature:w.signature,task:w.task.id,expires:w.expires}))});
  N.__goldenRestore=(s,watchFor)=>{
    replies.clear();for(const [k,v] of s.replies)replies.set(k,v);
    for(const item of N.tasks){if(item._targetId){item._target=N.targets().find(t=>t.id===item._targetId);delete item._targetId;}if(item._hasWatch){item._watch=watchFor(item);delete item._hasWatch;}}
    waiting.clear();for(const w of s.waiting){let target=N.targets().find(t=>t.id===w.target);if(!w.identityCurrent)target={...target,identity:{}};
      const order=ordersFor(target,places()).find(o=>o.body===w.body);
      waiting.set(w.id,{target,order,key:w.key,signature:w.signature,task:N.tasks.find(t=>t.id===w.task),expires:w.expires});}
    serial=s.serial;tick=s.tick;counts={...s.counts};
  };
`;
register('data:text/javascript,'+encodeURIComponent(`
export async function load(url,ctx,next){
  const result=await next(url,ctx);
  let extra='';
  if(url.endsWith('/units/infantry/weapons.js'))extra=';export const __goldenAllocation={get:()=>ITEM_ID,set:n=>{ITEM_ID=n}};export const __goldenSightCache={get:()=>[...SIGHT_CACHE],set:s=>{SIGHT_CACHE.clear();for(const [k,v] of s)SIGHT_CACHE.set(k,v)}};';
  if(url.endsWith('/units/infantry/inventory.js'))extra=';export const __goldenAllocation={get:()=>UID,set:n=>{UID=n}};';
  if(extra)return {...result,source:(typeof result.source==='string'?result.source:Buffer.from(result.source).toString('utf8'))+extra};
  if(url.endsWith('/voice/commandnet.js')){
    const source=typeof result.source==='string'?result.source:Buffer.from(result.source).toString('utf8'),needle='  return N;';
    if(source.split(needle).length!==2)throw new Error('commandnet inspection insertion changed');
    return {...result,source:source.replace(needle,${JSON.stringify(netHook)}+needle)};
  }
  return result;
}
`));
