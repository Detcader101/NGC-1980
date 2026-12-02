// Independent contact geometry for the low-stance terrain bench and rendered fixture.
export function createTerrainProbe(T,sk){
  const p=new T.Vector3(),a=new T.Vector3(),b=new T.Vector3(),normal=new T.Vector3();
  return (height,stance)=>{
    sk.root.updateMatrixWorld(true);const points=[],parts={};
    const add=(part,v)=>{const ground=height(v.x,v.z),r={part,x:v.x,y:v.y,z:v.z,ground,gap:v.y-ground};points.push(r);parts[part]=Math.min(parts[part]??Infinity,r.gap);};
    const sphere=(part,v,radius)=>{
      let gx=(height(v.x+.01,v.z)-height(v.x-.01,v.z))/.02,gz=(height(v.x,v.z+.01)-height(v.x,v.z-.01))/.02;
      const slope=Math.hypot(gx,gz);if(slope>.75){gx*=.75/slope;gz*=.75/slope;}normal.set(-gx,1,-gz).normalize();
      add(part,p.copy(v).addScaledVector(normal,-radius));
      for(const [x,z] of [[radius,0],[-radius,0],[0,radius],[0,-radius]])add(part,p.set(v.x+x,v.y-radius*.25,v.z+z));
    };
    for(const side of ['L','R']){
      const foot=sk.bones['foot'+side];for(const x of [-.054,.054])for(const z of [-.189,.069])add('sole'+side,p.set(x,-.071,z).applyMatrix4(foot.matrixWorld));
      sk.bones['shin'+side].getWorldPosition(a);foot.getWorldPosition(b);sphere('knee'+side,a,.065);
      for(const t of [.2,.4,.6,.8])sphere('shin'+side,p.lerpVectors(a,b,t).clone(),.055);
      if(stance==='prone'){sk.bones['forearm'+side].getWorldPosition(a);sphere('elbow'+side,a,.045);}
    }
    if(stance==='prone')for(const x of [-.13,0,.13])add('hips',p.set(x,-.04,-.19).applyMatrix4(sk.bones.pelvis.matrixWorld));
    return {stance,points,parts,minGap:Math.min(...points.map(p=>p.gap)),finite:Object.values(sk.bones).every(b=>b.matrixWorld.elements.every(Number.isFinite)),fit:sk.state.lowContact?{active:sk.state.lowContact.active,correction:sk.state.lowContact.correction,maxCorrection:sk.state.lowContact.maxCorrection,gradient:sk.state.lowContact.gradient}:null};
  };
}
