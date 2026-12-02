// Independent geometric acceptance probe, shared by the Node bench and browser fixture.
// Self-contained so the scene can install this exact function in its production-model page.
export function createContactProbe(T, sk, boneNames) {
  const p = new T.Vector3(), q = new T.Vector3();
  const boxes = [
    ['pelvis', [0,-.02,0], [.17,.1,.11]],
    ['spine', [0,.09,0], [.16,.12,.11]],
    ['chest', [0,.07,0], [.18,.16,.12]],
  ].map(([bone,c,h]) => ({bone,c,h,inv:new T.Matrix4()}));
  const handIndices = new WeakMap();
  const signedBox = (v,b) => {
    q.copy(v).applyMatrix4(b.inv);
    const x=Math.abs(q.x-b.c[0])-b.h[0],y=Math.abs(q.y-b.c[1])-b.h[1],z=Math.abs(q.z-b.c[2])-b.h[2];
    return Math.hypot(Math.max(0,x),Math.max(0,y),Math.max(0,z))+Math.min(0,Math.max(x,y,z));
  };
  return (height = () => 0) => {
    sk.root.updateMatrixWorld(true);
    for(const b of boxes)b.inv.copy(sk.bones[b.bone].matrixWorld).invert();
    const out={minBone:Infinity,minSole:Infinity,minHand:Infinity,minWeapon:Infinity,byBone:{},handsInTorso:0,handsInTorsoBySide:{L:0,R:0},weaponInTorso:0,handSamples:0,weaponSamples:0,finite:true};
    const gap = v => v.y-height(v.x,v.z);
    const crosses = v => boxes.some(b=>signedBox(v,b)<-.001);
    for(const [name,bone] of Object.entries(sk.bones)) {
      bone.getWorldPosition(p);out.byBone[name]=gap(p);out.minBone=Math.min(out.minBone,out.byBone[name]);
      out.finite&&=bone.matrixWorld.elements.every(Number.isFinite);
    }
    for(const side of ['L','R'])for(const x of [-.054,.054])for(const z of [-.189,.069]){
      p.set(x,-.071,z).applyMatrix4(sk.bones['foot'+side].matrixWorld);out.minSole=Math.min(out.minSole,gap(p));
    }
    const mesh=sk.person?.meshes[0];
    if(mesh){
      mesh.skeleton.update();const g=mesh.geometry;let ids=handIndices.get(g);
      if(!ids){ids=[];const si=g.attributes.skinIndex,sw=g.attributes.skinWeight;
        const hands=['handL','handR'].map(n=>boneNames.indexOf(n));
        for(let i=0;i<si.count;i++)for(let side=0;side<2;side++){let w=0;for(let k=0;k<4;k++)if(si.getComponent(i,k)===hands[side])w+=sw.getComponent(i,k);if(w>.99)ids.push([i,side?'R':'L']);}
        handIndices.set(g,ids);
      }
      for(const [i,side] of ids){mesh.getVertexPosition(i,p);p.applyMatrix4(mesh.matrixWorld);out.minHand=Math.min(out.minHand,gap(p));if(crosses(p)){out.handsInTorso++;out.handsInTorsoBySide[side]++;}out.handSamples++;}
    }
    sk.weaponModel?.group.traverseVisible(m=>{
      if(!m.isMesh)return;const a=m.geometry.attributes.position;
      for(let i=0;i<a.count;i++){p.fromBufferAttribute(a,i).applyMatrix4(m.matrixWorld);out.minWeapon=Math.min(out.minWeapon,gap(p));if(crosses(p))out.weaponInTorso++;out.weaponSamples++;}
    });
    out.minGap=Math.min(out.minBone,out.minSole,out.minHand,out.minWeapon);
    return out;
  };
}
