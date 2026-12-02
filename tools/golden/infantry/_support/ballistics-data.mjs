// Port constant declarations from the oracle source, never expected golden answers.
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {root} from './common.mjs';
import {ROUNDS,MATERIALS} from '../../../../game/js/units/infantry/ballistics.js';
const source=fs.readFileSync(root+'game/js/units/infantry/ballistics.js','utf8');
const table=name=>Function('return '+source.match(new RegExp('const '+name+' = (\\[[\\s\\S]*?\\]);'))[1])();
const number=n=>Number.isInteger(n)?n+'.0':String(n);
const optional=n=>n===undefined?'None':`Some(${number(n)})`;
const text=s=>JSON.stringify(s)+'.to_string()';
let out='// Generated from game/js/units/infantry/ballistics.js constant declarations.\n// Source SHA-256 '+createHash('sha256').update(source).digest('hex')+'\n';
for(const name of ['G1T','G7T'])out+=`const ${name}: &[[f64;2]] = &[\n${table(name).map(row=>'    ['+row.map(number).join(', ')+'],').join('\n')}\n];\n`;
out+='fn round_constants() -> Vec<Round> {vec![\n';
for(const [key,r] of Object.entries(ROUNDS))out+=`Round{key:${text(key)},name:${text(r.name)},cal:${number(r.cal)},mass:${number(r.mass)},cart:${number(r.cart)},mv:${number(r.mv)},mv_sd:${number(r.mvSd)},model:${text(r.model)},bc:${optional(r.bc)},cd:${optional(r.cd)},pen:${optional(r.pen)},dmg:${optional(r.dmg)},max_range:${optional(r.maxRange)},tracer:${optional(r.tracer)},arm:${r.arm?'Some(['+r.arm.map(number).join(',')+'])':'None'},blast:${r.blast?`Some(Blast{r:${number(r.blast.r)},r_max:${number(r.blast.rMax)},armour:${number(r.blast.armour)}})`:'None'},explosive:${!!r.explosive},area:0.0,bc_si:0.0,k_cd:0.0,k_g:0.0},\n`;
out+=']}\nfn material_constants() -> Vec<(String,Material)> {vec![\n';
for(const [key,m]of Object.entries(MATERIALS))out+=`(${text(key)}, Material{res:${number(m.res)},ricochet:${number(m.ricochet)},keep:${number(m.keep)}}),\n`;
out+=']}\n';fs.writeFileSync(root+'native/crates/ngc-infantry/src/ballistics_data.rs',out);
