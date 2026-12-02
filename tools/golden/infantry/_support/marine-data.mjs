import {readFileSync,writeFileSync} from 'node:fs';import {createHash} from 'node:crypto';
import {MARINE} from '../../../../game/js/units/groundwar/marine.js';
const src=readFileSync(new URL('../../../../game/js/units/groundwar/marine.js',import.meta.url));
writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/marine.data.json',import.meta.url),JSON.stringify({sha256:createHash('sha256').update(src).digest('hex'),MARINE},null,2)+'\n');
