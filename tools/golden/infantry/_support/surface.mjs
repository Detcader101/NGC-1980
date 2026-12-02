import {SdfKit,mat} from '../../../../game/js/units/infantry/sdfmesh.js';
export function fixtureKit(kind='mixed'){
  const k=new SdfKit(),o={mat:mat(0x668855,{erdl:.7,rough:.8,fold:.3}),skin:'root',k:.015};
  if(kind==='sphere')k.sphere([0,0,0],.1,o);
  else if(kind==='capsule')k.capsule([0,0,0],[0,.2,0],.06,.035,o);
  else if(kind==='box')k.rbox([0,0,0],[.1,.08,.06],.01,[.1,.2,-.1],o);
  else {
    k.ellip([0,0,0],[.1,.16,.08],[.1,.2,.3],o);
    k.capsule([0,0,0],[.15,.1,0],.045,.025,o);
    k.torus([0,-.1,0],.08,.015,[.2,0,0],o);
    k.ecyl([0,.12,0],.05,.06,.06,.006,null,o);
    k.band([0,.05,0],.08,.09,.02,.008,null,o);
    k.sphere([0,.05,.08],.025,{...o,sub:true});
    k.plane([0,-.145,0],[0,-1,0],[-.2,-.3,-.2,.2,-.1,.2],{k:.002});
  }
  return k;
}
export const fixtureSurface=(kind='mixed',cell=.035)=>fixtureKit(kind).mesh(cell);
