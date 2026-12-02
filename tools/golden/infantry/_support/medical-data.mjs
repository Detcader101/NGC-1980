// Only authored declarations; never loads golden output or invokes the simulation.
import {readFileSync,writeFileSync} from 'node:fs';import {createHash} from 'node:crypto';
import {MED,REGION,REGIONS,ZONES} from '../../../../game/js/units/infantry/medical.js';
const source=readFileSync(new URL('../../../../game/js/units/infantry/medical.js',import.meta.url));
const data={sha256:createHash('sha256').update(source).digest('hex'),MED,REGION,REGIONS,ZONES,zone_order:Object.fromEntries(Object.entries(REGION).map(([k,v])=>[k,Object.keys(v.zones)]))};
writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/medical.data.json',import.meta.url),JSON.stringify(data,null,2)+'\n');
