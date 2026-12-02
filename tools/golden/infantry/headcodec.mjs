import {packSurface,unpackSurface,sourceKey} from '../../../game/js/units/infantry/headcodec.js';
import {fixtureSurface} from './_support/surface.mjs';
import {exportGolden,pure,plain} from './_support/common.mjs';
await exportGolden('infantry/headcodec',()=>{
  const cases=[];
  for(const kind of ['sphere','capsule','mixed']){
    const s=fixtureSurface(kind),centre=[0,.03,0],bones=['root'];const packed=packSurface(s,centre,bones);
    cases.push(pure(`${kind}/pack`,'packSurface',[plain(s),centre,bones],packed));cases.push(pure(`${kind}/unpack`,'unpackSurface',[packed,bones,.035],unpackSurface(packed,bones,.035)));
  }
  for(const parts of [[],[''],['abc','xyz'],['head','Ω','😀'],['ab','c'],['a','bc']])cases.push(pure(`key/${JSON.stringify(parts)}`,'sourceKey',[parts],sourceKey(parts)));
  return cases;
});
