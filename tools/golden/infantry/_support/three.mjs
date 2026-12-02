import {register} from 'node:module';
// Same vendored math implementation used by the existing Node figure benches.
register('data:text/javascript,'+encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../../../../game/vendor/three.module.min.js',import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
export const T=await import('../../../../game/vendor/three.module.min.js');
