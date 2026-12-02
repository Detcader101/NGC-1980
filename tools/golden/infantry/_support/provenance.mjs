import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import {fileURLToPath} from 'node:url';
const root=fileURLToPath(new URL('../../../../',import.meta.url));
// Canonical writer retains first-export provenance across unrelated JS changes.
// Compare the exporter's transitive source imports, not every file in the game.
export function sourcesFor(module) {
 const seen=new Set(),sources=new Set();
 function visit(file){
  file=path.resolve(file);if(seen.has(file)||!fs.existsSync(file))return;seen.add(file);
  if(file.startsWith(path.join(root,'game')+path.sep))sources.add(path.relative(root,file));
  const text=fs.readFileSync(file,'utf8');
  for(const m of text.matchAll(/(?:from\s*|import\s*(?:\(\s*)?)["']([^"']+)["']/g)){
   const ref=m[1];if(ref==='three')visit(path.join(root,'game/vendor/three.module.min.js'));
   else if(ref.startsWith('.'))visit(path.resolve(path.dirname(file),ref));
  }
  // Inspection of a nested function can read its literal source rather than execute the enclosing host factory.
  for(const m of text.matchAll(/readFileSync\(\s*new URL\(\s*["']([^"']+\.js)["']/g))if(m[1].startsWith('.'))visit(path.resolve(path.dirname(file),m[1]));
 }
 visit(path.join(root,'tools/golden',module+'.mjs'));
 assert(sources.size>0,'exporter has no oracle source imports: '+module);
 return [...sources].sort();
}
