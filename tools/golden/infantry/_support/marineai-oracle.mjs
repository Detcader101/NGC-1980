// Inspect closure state only. Simulation expressions remain the checked-in oracle's.
import {register} from 'node:module';
register('data:text/javascript,'+encodeURIComponent(`
export async function load(url,ctx,next){const out=await next(url,ctx);if(!url.endsWith('/units/runaway/rwworld.js')&&!url.endsWith('/units/groundwar/marineai.js'))return out;let source=typeof out.source==='string'?out.source:Buffer.from(out.source).toString('utf8');
if(url.endsWith('/rwworld.js')){const start=source.indexOf('export function rng(seed) {'),end=source.indexOf('\\n',start);let line=source.slice(start,end);if(!line.includes('return () =>')||!line.endsWith('}; }'))throw Error('rng inspection source changed');line=line.replace('return () =>','const f = () =>').replace(/; }$/, '; f.state=()=>a; f.load=n=>{a=n>>>0}; return f; }');source=source.slice(0,start)+line+source.slice(end);}
else{const needle='  return AI;';if(source.split(needle).length!==2)throw Error('AI closure insertion changed');source=source.replace(needle,'  AI.__inspect=()=>({R,byMember});\\n'+needle);}return {...out,source};}
`));
