// Exporter-only access to closure-owned spoon physics and object handles.
// The loader adds an inspection function before return; all production statements stay unchanged.
import {register} from 'node:module';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,ctx,next){const out=await next(url,ctx);if(!url.endsWith('/units/infantry/throwvm.js'))return out;const s=typeof out.source==='string'?out.source:Buffer.from(out.source).toString('utf8'),needle='  return TV;';if(s.split(needle).length!==2)throw Error('throw closure insertion changed');return {...out,source:s.replace(needle,'  TV.__inspect=()=>({fsV,fsW,flySpoon,spoon,ring,ringL});\\n'+needle)};}`));
