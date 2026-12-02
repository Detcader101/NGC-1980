#!/usr/bin/env node
// Unchanged oracle assertions; the browser radiodesk bench is deliberately excluded.
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {root} from './common.mjs';
const benches=['infantry','medinv','buddyaid','embark','foot','infantrymotion','infantryanimation','infantryhost','infantrypresentation','infantryterrain','infantrytransition','people','face','firstperson','thirdpersongrip','tpgripprofile','figurequality','figuresurface','figurecrowd','voice','voicecommand','voicebank','radionet','radiooperations','baseradio','ptt','speech','livevoice','unitvoice'];
const dir=path.join(root,'tools/golden/infantry/evidence');fs.mkdirSync(dir,{recursive:true});
const results=[];
for(const bench of benches){const args=[`tools/${bench}bench.mjs`];if(bench==='figurecrowd')args.push('--out',path.join(dir,'figurecrowd.json'));
  const r=spawnSync(process.execPath,args,{cwd:root,encoding:'utf8',timeout:600000,maxBuffer:16*1024*1024});
  const log=(r.stdout||'')+(r.stderr||'');fs.writeFileSync(path.join(dir,bench+'.log'),log);
  const lines=log.trim().split('\n'),summary=lines.filter(s=>/passed|failed|PASS .*checks|PASS .*bench|SUMMARY|SUMMARY:/i.test(s)).slice(-3);
  results.push({bench:bench+'bench',exit:r.status,signal:r.signal,passLines:lines.filter(s=>/^PASS\b/.test(s)).length,failLines:lines.filter(s=>/^FAIL\b/.test(s)).length,summary,log:'evidence/'+bench+'.log'});
  console.log(`${r.status===0?'PASS':'FAIL'} ${bench}bench exit=${r.status}${r.signal?' '+r.signal:''}`);
}
const report={schema:1,js_commit:execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim(),node:process.version,results,excluded:[{bench:'radiodeskbench',reason:'Uses Puppeteer/Chromium; task A forbids browsers.'}]};
fs.writeFileSync(path.join(root,'tools/golden/infantry/bench-results.json'),JSON.stringify(report,null,2)+'\n');
console.log(`${results.filter(r=>r.exit===0).length}/${results.length} unchanged Node benches passed`);process.exitCode=results.some(r=>r.exit!==0)?1:0;
