#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {execFileSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {root,plain,SEED} from './common.mjs';
import {sourcesFor} from './provenance.mjs';
const files=[];
for(const domain of ['infantry','radio'])for(const name of fs.readdirSync(path.join(root,'native/golden',domain)).sort()){
  assert(/^[a-z]+(?:-[a-z]+)*\.reference\.json(?:\.gz)?$/.test(name),`unexpected fixture filename ${name}`);
  const file=path.join(root,'native/golden',domain,name),bytes=fs.readFileSync(file),raw=name.endsWith('.gz')?gunzipSync(bytes):bytes,j=JSON.parse(raw);
  plain(j);assert.equal(j.schema,1);assert.equal(j.module,domain+'/'+name.split('.')[0]);assert.equal(j.seed,SEED);assert(/^[a-f0-9]{40}$/.test(j.js_commit));
  const sources=sourcesFor(j.module);
  execFileSync('git',['diff','--exit-code',j.js_commit,'--',...sources],{cwd:root,stdio:'pipe'});
  assert.equal(raw.length>(1<<20),name.endsWith('.gz'),`${name}: compression threshold`);
  assert.equal(new Set(j.cases.map(c=>c.name)).size,j.cases.length,`${name}: duplicate case name`);
  let steps=0;for(const c of j.cases){assert.equal(typeof c.name,'string');assert(Object.hasOwn(c,'input'));assert(Object.hasOwn(c,'output'));for(const s of c.steps||[]){for(const k of ['state','input','next'])assert(Object.hasOwn(s,k),`${name}/${c.name}: missing ${k}`);steps++;}}
  files.push({file:'native/golden/'+domain+'/'+name,module:j.module,js_commit:j.js_commit,sources,cases:j.cases.length,steps,bytes:bytes.length,json_bytes:raw.length,sha256:createHash('sha256').update(bytes).digest('hex')});
}
const exporters=['infantry','radio'].flatMap(d=>fs.readdirSync(path.join(root,'tools/golden',d)).filter(f=>f.endsWith('.mjs')));
assert.equal(files.length,exporters.length);
const report={schema:1,exporter_commit:execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim(),files,totals:{files:files.length,cases:files.reduce((s,f)=>s+f.cases,0),steps:files.reduce((s,f)=>s+f.steps,0),bytes:files.reduce((s,f)=>s+f.bytes,0)}};
fs.writeFileSync(path.join(root,'tools/golden/infantry/golden-manifest.json'),JSON.stringify(report,null,2)+'\n');
console.log('PASS golden schema, finite numbers, provenance, compression and unique cases: '+JSON.stringify(report.totals));
