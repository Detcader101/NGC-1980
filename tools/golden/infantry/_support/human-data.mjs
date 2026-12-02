// Runtime data copied only from authored source declarations / the source's shipped head-bank asset.
// No built geometry, simulation result or golden answer is used to generate these files.
import'./three.mjs';import fs from'node:fs';import{createHash}from'node:crypto';
const root=new URL('../../../../',import.meta.url);const H=await import('../../../../game/js/units/infantry/humanfig.js');const {HEAD_BANK}=await import('../../../../game/js/units/infantry/headbank.js');
const file=new URL('game/js/units/infantry/humanfig.js',root),src=fs.readFileSync(file,'utf8'),rig=src.slice(src.indexOf('const RIG = ')+12,src.indexOf('\n];',src.indexOf('const RIG = '))+3);const RIG=Function('return ('+rig.replace(/;$/,'')+')')();
const matName=v=>Object.entries(H.M).find(([,m])=>m===v)?.[0]??v;
const outfits=Object.fromEntries(Object.entries(H.OUTFITS).map(([n,o])=>[n,Object.fromEntries(Object.entries(o).map(([k,v])=>[k,matName(v)]))]));
const data={source:'game/js/units/infantry/humanfig.js',sha256:createHash('sha256').update(src).digest('hex'),M:H.M,OUTFITS:outfits,ROLES:H.ROLES,LODS:H.LODS,FACES:H.FACES,RIG,headKey:H.headKey(),headBankKey:HEAD_BANK.key};
fs.writeFileSync(new URL('native/crates/ngc-infantry/src/humanfig.data.json',root),JSON.stringify(data)+'\n');fs.writeFileSync(new URL('native/crates/ngc-infantry/src/headbank.data.json',root),JSON.stringify(HEAD_BANK)+'\n');console.log(JSON.stringify({headKey:data.headKey,bankKey:HEAD_BANK.key,faces:HEAD_BANK.faces.length,bytes:fs.statSync(new URL('native/crates/ngc-infantry/src/headbank.data.json',root)).size}));
