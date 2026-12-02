import {simplifySurface,cutSurface} from '../../../game/js/units/infantry/sdfsimplify.js';
import {fixtureSurface} from './_support/surface.mjs';
import {exportGolden,pure,plain} from './_support/common.mjs';
await exportGolden('infantry/sdfsimplify',()=>{
  const cases=[];
  for(const kind of ['sphere','box','mixed']) {
    const surface=fixtureSurface(kind);
    for(const fraction of [1,.75,.3]) {const target=Math.floor(surface.tris*fraction);cases.push(pure(`${kind}/simplify/${fraction}`,'simplifySurface',[plain(surface),target],simplifySurface(surface,target)));}
    cases.push(pure(`${kind}/cut`,'cutSurface',[plain(surface),{predicate:'y>0'}],cutSurface(surface,(x,y,z)=>y>0)));
  }return cases;
});
