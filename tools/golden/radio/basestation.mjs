import {createBaseStation} from '../../../game/js/voice/basestation.js';
import {exportGolden,trace,plain,clone} from '../infantry/_support/common.mjs';
function setup(init={}) {
 const host={name:'WESTGATE',roster:['c130','sr71'],defs:['c130','sr71'],types:{c130:{cost:300},sr71:{cost:400}},out:{c130:false,sr71:false},has:{c130:true,sr71:true},can:{c130:'',sr71:''},gate:'',mat:1000,accept:true,status:{c130:'IN THE HANGAR',sr71:'IN THE HANGAR'},deployed:0,...clone(init)},calls=[];
 const record=(fn,args,value)=>{calls.push({fn,args});return value;};
 const baseOps={L:{name:host.name},get defs(){return Object.fromEntries(host.defs.map(id=>[id,{}]));},status:id=>record('status',[id],host.status[id])};
 const fleet={has:id=>record('has',[id],host.has[id]),type:id=>record('type',[id],host.types[id])};
 const roster=['c130','sr71'].map(id=>({id,out:()=>record('out',[id],host.out[id]),can:place=>record('can',[id,place],host.can[id])}));
 const liveRoster=new Proxy(roster,{get(target,key){if(key==='find')return fn=>target.filter(r=>host.roster.includes(r.id)).find(fn);return target[key];}});
 const store={get mat(){return host.mat;}};
 const build=createBaseStation({baseOps,fleet,roster:liveRoster,store,gate:id=>record('gate',[id],host.gate),deploy:id=>{record('deploy',[id],null);host.deployed++;if(!host.accept)return false;host.out[id]=true;host.status[id]='ON THE RAMP';return true;}});
 return {host,calls,build,station:build(),result:null};
}
const adapter={
 create:setup,
 read:m=>({host:plain(m.host),calls:plain(m.calls),station:plain(m.station,['identity']),result:plain(m.result)}),
 restore(s){const m=setup(s.host);m.calls.splice(0,m.calls.length,...clone(s.calls));m.result=clone(s.result);const functions=m.station;m.station={...clone(s.station),status:functions.status,orders:s.station.orders.map((o,i)=>({...clone(o),validate:functions.orders[i].validate,execute:functions.orders[i].execute}))};return m;},
 step(m,c){m.calls.length=0;if(c.patch)Object.assign(m.host,clone(c.patch));const o=m.station.orders.find(o=>o.action==='sortie:'+c.id);if(c.op==='quote'){m.station=m.build();m.result=null;}else if(c.op==='status')m.result=m.station.status();else if(c.op==='validate')m.result=o.validate();else if(c.op==='execute')m.result=o.execute();else if(c.op==='patch')m.result=null;else throw Error(c.op);}
};
await exportGolden('radio/basestation',()=>{
 const cases=[];
 for(const id of ['c130','sr71']) {
  cases.push(trace(id+'/reserve then assigned live revalidation',{},[{op:'quote'},{op:'status'},{op:'validate',id},{op:'execute',id},{op:'execute',id},{op:'status'}],adapter));
  for(const [name,patch]of Object.entries({replacement:{has:{c130:false,sr71:false}},funds:{has:{c130:false,sr71:false},mat:0},gate:{gate:'Research unavailable'},can:{can:{c130:'Cannot depart',sr71:'No airfield'}},noRoster:{roster:[]},noDefinition:{defs:[]},noType:{types:{}},rejected:{accept:false},zeroMatReserve:{mat:0},negativeMat:{mat:-1},falseMat:{mat:false},stringMat:{mat:'399'},absentCost:{types:{c130:{},sr71:{}},has:{c130:false,sr71:false}}})) {
   cases.push(trace(id+'/'+name,{},[{op:'quote'},{op:'patch',patch},{op:'validate',id},{op:'execute',id},{op:'quote'}],adapter));
  }
 }
 return cases;
});
