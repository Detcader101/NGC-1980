import {T} from './_support/three.mjs';
import {exportGolden,pure} from './_support/common.mjs';
const P=await import('../../../game/js/units/infantry/stancepath.js');
await exportGolden('infantry/stancepath',()=>{
 const cases=[];
 for(const from of ['stand','crouch','prone','sit'])for(const to of ['stand','crouch','prone','down'])for(const t of [-.2,0,.01,.2,.49,.5,.51,.73,.99,1,1.1])cases.push(pure(`${from}>${to}/${t}`,'stanceRoute',[from,to,t],P.stanceRoute(from,to,t)));
 for(const dir of [[0,-1,0],[0,1,0],[1,0,0],[.1,-.7,.5],[-.8,.1,.2]])for(const desired of [[0,1,0],[0,-1,0],[0,0,0],[.2,.3,-.4]])for(const exact of [false,true])for(const axis of [null,[0,1,0],[.2,1,-.3]])for(const radius of [0,.1,.3]){
 const d=new T.Vector3().fromArray(dir).normalize(),pole=new T.Vector3().fromArray(desired).normalize(),up=axis?new T.Vector3().fromArray(axis).normalize():null;
 const args=[d.toArray(),pole.toArray(),.08,radius,.075,exact,up?.toArray()??null];P.floorPole(d,pole,.08,radius,.075,exact,up);cases.push(pure(`pole/${cases.length}`,'floorPole',args,pole.toArray()));
 }
 return cases;
});
