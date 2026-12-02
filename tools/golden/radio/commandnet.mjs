import '../infantry/_support/oracle.mjs';
import {exportGolden,trace,plain,clone} from '../infantry/_support/common.mjs';
const {createCommandNet}=await import('../../../game/js/voice/commandnet.js');
const adapter={
  create(init){
    const host={time:0,allowed:true,mat:100,price:30,epoch:0,progress:'active',sent:0,alive:true,gate:'',feeds:[],speech:[],...clone(init.host||{})},identities=new Map();
    const identity=()=>{if(!identities.has(host.epoch))identities.set(host.epoch,{});return identities.get(host.epoch);};
    const watch=()=>({state:host.progress,detail:host.progress==='active'?'En route.':'Marines ashore.'});
    const station=()=>({id:'transport',call:'Transport',identity:identity(),who:'rto',net:'uhf',role:'command',status:()=>host.progress,
      orders:[{action:'lift',body:'Request troop lift to SANDBAR',cost:host.price,place:{name:'SANDBAR',x:0,z:0,pad:{x:25,z:30}},requiresReadback:true,
        validate:()=>host.gate||(host.mat<host.price?'Insufficient materiel.':''),execute:()=>{host.mat-=host.price;host.sent++;return{ok:true,detail:'Lift dispatched.',watch};}}]});
    const net=createCommandNet({war:{},roster:[],islands:[],allowed:()=>host.allowed,voices:{speak:o=>host.speech.push(plain(o))},feed:(text,kind)=>host.feeds.push({text,kind}),now:()=>host.time,operations:{targets:()=>host.alive?[station()]:[]}});
    return{host,net,watch};
  },
  read(m){return{host:plain(m.host),public:{last:plain(m.net.last),traffic:plain(m.net.traffic),marks:plain(m.net.marks),tasks:m.net.tasks.map(t=>({...plain(t,['_watch','_target']),...(t._watch?{_hasWatch:true}:{}),...(t._target?{_targetId:t._target.id}:{})}))},private:plain(m.net.__goldenState()),pending:plain(m.net.pending())};},
  restore(s,init){const m=this.create({...init,host:s.host});m.net.last=clone(s.public.last);m.net.traffic.push(...clone(s.public.traffic));m.net.marks.push(...clone(s.public.marks));m.net.tasks.push(...clone(s.public.tasks));m.net.__goldenRestore(s.private,()=>m.watch);return m;},
  step(m,c){Object.assign(m.host,clone(c.host||{}));switch(c.op){case 'send':m.net.receive([{transcript:`${c.call||'Transport'}, this is Command. ${c.body}. ${c.end||'Over'}.`,confidence:c.confidence??1}]);break;case 'update':m.net.update(c.dt);break;case 'mark':m.net.mark(c.x,c.z);break;case 'reset':m.net.reset();break;default:throw new Error(c.op);}},
};
const request={op:'send',body:'Request troop lift to SANDBAR'},correct={op:'send',body:'Correct'};
await exportGolden('radio/commandnet',()=>[
  trace('readback, duplicate, completion and cancellation',{},[request,request,{op:'send',body:'Say again'},{...correct,end:'Out'},correct,correct,request,{op:'update',dt:1},{op:'update',dt:1,host:{progress:'complete'}},request,{op:'send',body:'Disregard',end:'Out'},{op:'mark',x:15,z:20},{op:'reset'},request],adapter),
  ...[
    {price:31},{epoch:1},{gate:'Research required.'},{mat:29},{time:46},{alive:false},
  ].map(host=>trace(`revalidation/${JSON.stringify(host)}`,{},[request,{...correct,host}],adapter)),
  trace('closed net drops pending',{},[request,{op:'update',dt:1,host:{allowed:false}},{...correct,host:{allowed:true}}],adapter),
  trace('rejected and unclear calls',{},[{op:'send',body:'Correct'},{op:'send',body:'Radio check',confidence:.64},{op:'send',body:'Report status'},{op:'send',body:'Radio check',call:'Unknown'}],adapter),
]);
