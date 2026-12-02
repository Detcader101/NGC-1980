// Copy authored dialogue tables into the native crate; no golden output is read.
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {root} from '../../infantry/_support/common.mjs';
import {PHRASES,RW_SIGNALS} from '../../../../game/js/voice/phrases.js';
const dir=root+'native/crates/ngc-radio/src/data/';fs.mkdirSync(dir,{recursive:true});
fs.writeFileSync(dir+'phrases.json',JSON.stringify(PHRASES,null,2)+'\n');
fs.writeFileSync(dir+'rw-signals.json',JSON.stringify(RW_SIGNALS,null,2)+'\n');
fs.writeFileSync(dir+'source.json',JSON.stringify({source:'game/js/voice/phrases.js',sha256:createHash('sha256').update(fs.readFileSync(root+'game/js/voice/phrases.js')).digest('hex')},null,2)+'\n');
