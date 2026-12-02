import'./_support/three.mjs';import{exportGolden,pure,plain}from'./_support/common.mjs';
const H=await import('../../../game/js/units/infantry/humanfig.js');
await exportGolden('infantry/humanfig-leaves',()=>{const cases=[pure('bind','bindPose',[],Object.fromEntries(Object.entries(H.bindPose()).map(([k,m])=>[k,m.toArray()])))];for(const outfit of Object.keys(H.OUTFITS))for(const build of [0,1]){const o={outfit,build,sleeves:build?'down':'rolled'};cases.push(pure(`body/${outfit}/${build}`,'bodySdf',[o,.055],H.bodySdf(o).mesh(.055)));}return cases;});
