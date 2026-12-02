#!/usr/bin/env node
// Conservative method intersection, plus exact new THREE.X / new T.X sites.
import fs from 'node:fs';
import path from 'node:path';
import {root} from './common.mjs';
import {T} from './three.mjs';
const files=[...fs.readdirSync(path.join(root,'game/js/units/infantry')).filter(f=>f.endsWith('.js')).map(f=>'units/infantry/'+f),'interiors/crewfig.js','units/air/rotary/figures.js',...fs.readdirSync(path.join(root,'game/js/voice')).filter(f=>f.endsWith('.js')).map(f=>'voice/'+f)];
const sources=files.map(file=>({file,text:fs.readFileSync(path.join(root,'game/js',file),'utf8')}));
const classes={};
for(const {file,text}of sources)for(const m of text.matchAll(/new\s+(?:THREE|T)\.([A-Za-z0-9_]+)\s*\(/g)){
  (classes[m[1]]||=[]).push({file,line:text.slice(0,m.index).split('\n').length});
}
const core=['Vector2','Vector3','Vector4','Quaternion','Euler','Matrix3','Matrix4','Box3','Sphere','Ray','Plane','Triangle','Line3','Color'];
const math=core.filter(name=>classes[name]).map(name=>{
  const methods=new Set();for(let p=T[name].prototype;p&&p!==Object.prototype;p=Object.getPrototypeOf(p))for(const k of Object.getOwnPropertyNames(p)){const d=Object.getOwnPropertyDescriptor(p,k);if(k!=='constructor'&&typeof d?.value==='function')methods.add(k);}
  const calls={};for(const {file,text}of sources)for(const m of text.matchAll(/\.([A-Za-z0-9_]+)\s*\(/g))if(methods.has(m[1]))(calls[m[1]]||=new Set()).add(file);
  return{name,construction_sites:classes[name],methods:Object.fromEntries(Object.keys(calls).sort().map(k=>[k,[...calls[k]].sort()]))};
});
const report={schema:1,source:'game/js, 57 assigned files',note:'Construction sites are exact grep matches. Per-class methods are a conservative intersection of source call names with the vendored class prototype, not receiver type inference.',math,render_or_graph:Object.fromEntries(Object.entries(classes).filter(([k])=>!core.includes(k)).sort())};
fs.writeFileSync(path.join(root,'tools/golden/infantry/evidence/three-usage.json'),JSON.stringify(report,null,2)+'\n');
for(const c of math)console.log(c.name+': '+Object.keys(c.methods).join(', '));
console.log('Other constructed types: '+Object.keys(report.render_or_graph).join(', '));
