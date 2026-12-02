import {chainWeights,top4} from '../../../game/js/units/infantry/sdfmesh.js';
import {fixtureKit} from './_support/surface.mjs';
import {exportGolden,pure,plain} from './_support/common.mjs';
await exportGolden('infantry/sdfmesh',()=>{
  const cases=[];
  for(const kind of ['sphere','capsule','box','mixed'])for(const cell of [.035,.05]){const kit=fixtureKit(kind);cases.push(pure(`${kind}/${cell}`,'SdfKit.mesh',[{primitives:plain(kit.prims)},cell],kit.mesh(cell)));}
  const chain={bones:['upper','lower','hand'],joints:[{p:[0,0,0],ax:[0,-1,0],r:.03},{p:[0,-.2,0],ax:[0,-1,0],r:.02}]};
  for(const y of [.04,.03,0,-.03,-.18,-.2,-.22,-.3])cases.push(pure(`chain/${y}`,'chainWeights',[chain,0,y,0],chainWeights(chain,0,y,0,{})));
  const acc={a:.1,b:.2,c:.3,d:.25,e:.15},indices=[],weights=[];top4(acc,{a:0,b:1,c:2,d:3,e:4},indices,weights,0);cases.push(pure('top4','top4',[acc,{a:0,b:1,c:2,d:3,e:4}],{indices,weights}));
  return cases;
});
