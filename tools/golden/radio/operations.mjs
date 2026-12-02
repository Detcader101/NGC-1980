import {adapter,setup} from './_support/operations-fixture.mjs';
import {exportGolden,pure,trace,plain} from '../infantry/_support/common.mjs';
const send=(call,body)=>({op:'dispatch',call,body});
const patch=p=>({op:'patch',patch:p});
await exportGolden('radio/operations',()=>{
  const m=setup(),cases=[pure('station quotes','targets',[],m.net.targets().map(t=>({...plain(t,['identity']),status:t.status(),orders:t.orders.map(o=>({...plain(o),validation:o.validate()}))})))];
  cases.push(trace('CAP queue, patrol, return and recovery',{},[send('Air Boss','Request combat air patrol over SANDBAR'),patch({pending:[{type:'escort',side:1,name:'VICTORY 201',ai:{state:'cap'},sim:{}}]}),patch({pending:[{type:'escort',side:1,name:'VICTORY 201',ai:{state:'rtb'},sim:{}}]}),patch({pending:[{type:'escort',side:1,name:'VICTORY 201',ai:{recovered:true},dead:true,stowed:true}]})],adapter));
  for(const host of [{denied:['escort']},{carrierLost:true},{dispatch:'refuse'},{dispatch:'lateThrow'}])cases.push(trace(`CAP guard/${JSON.stringify(host)}`,{host},[send('Air Boss','Request combat air patrol over Albatross')],adapter));
  cases.push(trace('troops unloading and deployment',{host:{credit:20}},[send('Transport','Request troop lift to SANDBAR'),patch({units:[{type:'drone',side:1,rot:{AI:{phase:'ground'},deployed:false}}]}),patch({units:[{type:'drone',side:1,rot:{deployed:true},squadUnit:{}}]})],adapter));
  for(const destination of ['HOME ISLAND','CINDER'])cases.push(trace(`troop refusal/${destination}`,{},[send('Transport','Request troop lift to '+destination)],adapter));
  for(const dispatch of ['normal','refuse','throw','lateThrow'])cases.push(trace(`heavy drop/${dispatch}`,{host:{dispatch}},[send('Transport','Request air drop jeep at HOME ISLAND'),...(dispatch==='normal'||dispatch==='lateThrow'?[patch({runs:[{type:'m151',island:'HOME ISLAND',call:'RAIDER 22',phase:'down'}]}),patch({runs:[{type:'m151',island:'HOME ISLAND',call:'RAIDER 22',phase:'ready',vehicle:{}}]})]:[])],adapter));
  cases.push(trace('AA construction',{},[send('Supply','Request air defense at HOME ISLAND'),patch({islands:[{name:'HOME ISLAND',owner:1,pad:{x:0,z:0},structs:[{kind:'aa',side:1,building:0}]}]})],adapter));
  cases.push(trace('replacement',{},[send('Supply','Request replacement Huey')],adapter));
  cases.push(trace('logistics',{},[send('Supply','Request fuel and field repair'),patch({host:{logisticsPhase:'complete'}})],adapter));
  const research=m.net.targets().find(t=>t.call==='Operations').orders.find(o=>!o.validate());
  if(!research)throw Error('no available research fixture');
  cases.push(trace('research started then cancelled',{},[send('Operations',research.body),patch({tech:{...m.T.snapshot(),current:null,clock:1}})],adapter));
  return cases;
});
