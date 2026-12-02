// Exporter-only scratch inspection; the actual walker statements remain unchanged.
import {register} from 'node:module';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,ctx,next){const out=await next(url,ctx);if(!url.endsWith('/js/footsim.js'))return out;const s=typeof out.source==='string'?out.source:Buffer.from(out.source).toString('utf8'),needle='  return W;';if(s.split(needle).length!==2)throw Error('footsim closure insertion changed');return {...out,source:s.replace(needle,'  W.__nativeScratch=()=>({sample:_s,collision:_o});\\n'+needle)};}`));
