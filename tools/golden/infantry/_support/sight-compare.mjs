// Compare independent live Source/native measurements at the existing DEFAULT tolerance.
import fs from 'node:fs';
import assert from 'node:assert/strict';
const dir=new URL('../evidence/rs4-native-sights/',import.meta.url);
const read=name=>JSON.parse(fs.readFileSync(new URL(name,dir),'utf8'));
const source=read('source.json'),all=read('native.json');
const native=all.filter(r=>r.profile==='Source').map(({profile,...r})=>r);
let values=0,exact=0,worstAbs=0;
function compare(a,b,path=''){
 if(Array.isArray(a)){assert.equal(a.length,b.length,path);a.forEach((v,i)=>compare(v,b[i],path+'/'+i));}
 else if(a!==null&&typeof a==='object'){assert.deepEqual(Object.keys(a).sort(),Object.keys(b).sort(),path);for(const k of Object.keys(a))compare(a[k],b[k],path+'/'+k);}
 else {values++;if(a===b){exact++;return;}assert.equal(typeof a,typeof b,path);if(typeof a==='number'){const d=Math.abs(a-b);worstAbs=Math.max(worstAbs,d);assert(d<=Math.max(1e-12,1e-9*Math.max(Math.abs(a),Math.abs(b))),`${path}: ${a} != ${b}`);}else assert.equal(a,b,path);}
}
compare(source,native);
const summary={sourceComparison:{rows:source.length,values,exact,outsideDefault:0,worstAbs},weapons:[]};
for(const key of ['M16A1','M203','M60','M72A2','M1911A1']){
 const a=source.filter(r=>r.key===key),b=all.filter(r=>r.key===key&&r.profile==='NativeAligned');
 const max=(rows,f)=>Math.max(...rows.map(f));
 summary.weapons.push({key,settings:a.length,nominalEyeRelief:a[0].eyeRelief,sourceMaxRearOffAxis:max(a,r=>r.rearOffAxis),sourceMaxFrontOffAxis:max(a,r=>r.frontOffAxis),sourceRearDistanceRange:[Math.min(...a.map(r=>r.rearDistance)),max(a,r=>r.rearDistance)],nativeMaxRearOffAxis:max(b,r=>r.rearOffAxis),nativeMaxMeshFrontOffAxis:max(b,r=>Math.hypot(r.meshFront[0],r.meshFront[1])),nativeMaxEyeReliefError:max(b,r=>Math.abs(r.rearDistance-r.eyeRelief))});
}
fs.writeFileSync(new URL('summary.json',dir),JSON.stringify(summary,null,2)+'\n');
console.log(JSON.stringify(summary,null,2));
