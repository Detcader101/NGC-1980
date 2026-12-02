import fs from 'node:fs';
import {createPlatforms} from '../../../../game/js/platform.js';
import {SURF} from '../../../../game/js/ground.js';
export {SURF};
// Execute the original bench's unchanged world fixture inside a fresh scope, not a reimplementation of its queries.
const source=fs.readFileSync(new URL('../../../footbench.mjs',import.meta.url),'utf8');
const body=source.slice(source.indexOf('const ship ='),source.indexOf('const DT ='));
if(!body||!body.includes('const env ='))throw Error('footbench fixture changed');
const make=new Function('createPlatforms','SURF',body+'\nreturn{ship,env};');
export function footWorld(){const x=make(createPlatforms,SURF);x.spec={};x.calls=[];
 const originalFloor=x.env.floor,originalSample=x.env.sample,originalCollide=x.env.collide;
 x.env.floor=(...args)=>x.spec.blockFloor?Infinity:originalFloor(...args);
 x.env.sample=(px,pz,out)=>{originalSample(px,pz,out);if(x.spec.surface)out.surface=x.spec.surface;return out;};
 x.env.collide=out=>{if(!x.spec.push)return originalCollide(out);out.x+=x.spec.push;out.nx=1;out.nz=0;return 1;};
 x.env.stairAt=()=>!!x.spec.stair;
 return x;
}
