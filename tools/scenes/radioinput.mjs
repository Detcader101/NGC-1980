// Production DOM input regression. A real RAIDER mission supplies the cockpit and switch raycast.
// Controlled input samples / short sim steps isolate key-release routing; this is not a flown-sortie test.
export default async function(h) {
  await h.goto('?debug&auto&kb&peace&tech=max&res=0.35&voices=silent');
  await h.waitFor('window.__G && __G.G.state === "play" && window.__radioCommands', 40000);
  await h.eval(`(() => { __G.G.bench=true; __G.HI.setCollective(0); if(!__G.HI.sas)__G.HI.toggleSas(); __radioCommands.close(); return true; })()`);
  await h.key('down','KeyW');
  await h.expect('Math.abs(__G.HI.read(.15,__G.H,{trim:false}).raw.cy)>.2', 'held W reaches the real flight-input controller');
  await h.eval(`(__radioCommands.open(), document.querySelector('#radioCommand input[name=call]').focus(), true)`);
  await h.key('up','KeyW');
  await h.expect('Math.abs(__G.HI.read(.4,__G.H,{trim:false}).raw.cy)<.001', 'release over focused radio input stops the previously held flight key');

  // Isolate the release listener as well as the clear-on-open behavior. The down event is deliberately
  // delivered to window, then its release to the focused UI, through the actual registered handlers.
  const release = await h.eval(`(() => {
    window.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyW',bubbles:true}));
    const held=__G.HI.read(.2,__G.H,{trim:false}).raw.cy;
    document.querySelector('#radioCommand input[name=call]').dispatchEvent(new KeyboardEvent('keyup',{code:'KeyW',bubbles:true}));
    const released=__G.HI.read(.4,__G.H,{trim:false}).raw.cy;
    return {held,released};
  })()`, 'Production key-release handler with radio focus');
  await h.expect(Math.abs(release.held)>.2 && Math.abs(release.released)<.001, 'captured keyup clears flight input even when radio stops bubbling');

  // Arrange the same off-pad repair need used by drop.json; launch through the radio request/readback path.
  await h.eval(`(() => {
    for(const n of __G.war.tech[1].nodes)__G.war.tech[1].done.add(n.id);
    const I=__G.ISLANDS.find(i=>i.name==='WELLSPRING'); let best=null;
    for(let a=0;a<6.28;a+=.3)for(let r=8;r<60;r+=4){const x=I.x+Math.cos(a)*r,z=I.z+Math.sin(a)*r,h=__G.terrainH(x,z);
      if(h>2&&Math.hypot(x-I.pad.x,z-I.pad.z)>18&&(!best||Math.abs(h-I.pad.h)<Math.abs(best.h-I.pad.h)))best={x,z,h};}
    if(!best)throw Error('No off-pad repair fixture site');
    __radioCommands.close(); __G.H.reset(new __G.THREE.Vector3(best.x,best.h+1.2,best.z),0,true,0);
    __G.HI.setCollective(0);__G.D.hp.rotor=.3;__G.G.fuel=8;return best;
  })()`);
  await h.waitFor('__G.H.landed && !__G.Z.svc', 15000);
  await h.eval(`(__radioCommands.open(), document.querySelector('#radioCommand [data-repair-drop]').click(), true)`);
  await h.expect('__radioCommands.net.pending().some(p=>p.station==="control:supply") && !__G.drop.active', 'repair request awaits readback before launching RAIDER');
  await h.eval(`(document.querySelector('#radioCommand [data-correct="control:supply"]').click(), true)`);
  await h.waitFor('__G.drop.flying && __G.drop.cockpitView && __G.G.rescue?.mission===__G.drop.state', 15000);

  const trim = await h.eval(`(() => {
    const D=__G.drop,M=D.state,S=M.plane.sim,old={trim:S.trim,ap:M.ap};
    const ctl={source:'HOTAS',cx:0,cy:0,pedal:0,coll:.5,fire:false};
    try {
      __radioCommands.close();window.dispatchEvent(new KeyboardEvent('keydown',{code:'BracketRight',bubbles:true}));
      M.ap=false;S.trim=0;D.update(.1,ctl,__G.H);const held=S.trim;
      __radioCommands.open();const input=document.querySelector('#radioCommand input[name=call]');input.focus();
      input.dispatchEvent(new KeyboardEvent('keyup',{code:'BracketRight',bubbles:true}));
      D.update(.1,ctl,__G.H);return {held,released:S.trim};
    } finally {window.dispatchEvent(new KeyboardEvent('keyup',{code:'BracketRight',bubbles:true}));S.trim=old.trim;M.ap=old.ap;}
  })()`, 'Actual RAIDER trim control receives UI-targeted key release');
  await h.expect(trim.held>.005 && Math.abs(trim.released-trim.held)<1e-6, 'RAIDER trim stops after release inside the radio desk');

  const pointer = await h.eval(`(async () => {
    const W=__G,D=W.drop,M=D.state,S=M.plane.sim,T=W.THREE;
    const {DECK_EYE,DECK_EYE_PITCH}=await import('./js/units/air/c130cockpit.js');
    const oldHead={yaw:W.head.yaw,pitch:W.head.pitch},oldGear=S.gearCmd;
    try {
      // Aim at the actual gear-lever hit box, then project it through the real drop camera and raycast it.
      M.plane.mesh.position.copy(S.pos);M.plane.mesh.quaternion.copy(S.q);M.plane.mesh.updateMatrixWorld(true);
      const box=D.deck.hitBoxes.find(o=>o.userData.sw==='gear'),world=box.getWorldPosition(new T.Vector3());
      const local=M.plane.mesh.worldToLocal(world.clone());
      const aim=new T.Euler().setFromRotationMatrix(new T.Matrix4().lookAt(DECK_EYE,local,new T.Vector3(0,1,0)),'YXZ');
      W.head.yaw=aim.y;W.head.pitch=aim.x-DECK_EYE_PITCH;
      const cam=new T.PerspectiveCamera(62,innerWidth/innerHeight,.05,1000);D.camera(cam,0);cam.updateMatrixWorld(true);
      const p=world.clone().project(cam),x=(p.x+1)*innerWidth/2,y=(1-p.y)*innerHeight/2;
      window.dispatchEvent(new MouseEvent('mousemove',{clientX:x,clientY:y,bubbles:true}));D.camera(cam,0);
      if(D.hover!=='gear')throw Error('Could not establish real gear-switch hover: '+D.hover);
      __radioCommands.open();const button=document.querySelector('#radioCommand [data-tab="tasks"]');
      let reached=0;const receive=()=>reached++;button.addEventListener('mousedown',receive,{once:true});
      const ui=new MouseEvent('mousedown',{button:0,clientX:x,clientY:y,bubbles:true,cancelable:true});button.dispatchEvent(ui);
      const untouched=S.gearCmd===oldGear;
      button.removeEventListener('mousedown',receive);button.click();
      const uiMenu=new MouseEvent('contextmenu',{button:2,clientX:x,clientY:y,bubbles:true,cancelable:true});button.dispatchEvent(uiMenu);
      const canvas=document.getElementById('gl'),down=new MouseEvent('mousedown',{button:0,clientX:x,clientY:y,bubbles:true,cancelable:true});
      canvas.dispatchEvent(down);
      const gameMenu=new MouseEvent('contextmenu',{button:2,clientX:x,clientY:y,bubbles:true,cancelable:true});canvas.dispatchEvent(gameMenu);
      return {hover:D.hover,reached,uiPrevented:ui.defaultPrevented,untouched,taskPage:!document.getElementById('radioTasks').hidden,
        uiContextPrevented:uiMenu.defaultPrevented,canvasChanged:S.gearCmd!==oldGear,canvasPrevented:down.defaultPrevented,canvasContextPrevented:gameMenu.defaultPrevented};
    } finally {S.gearCmd=oldGear;W.head.yaw=oldHead.yaw;W.head.pitch=oldHead.pitch;}
  })()`, 'Real cockpit hover with UI versus canvas event targets');
  await h.expect(pointer.hover==='gear', 'RAIDER cockpit has a real raycast gear-switch hover');
  await h.expect(pointer.reached===1 && !pointer.uiPrevented && pointer.untouched && pointer.taskPage, 'radio mouse press reaches the UI and changes its page without operating the hovered cockpit switch');
  await h.expect(!pointer.uiContextPrevented, 'cockpit handler does not cancel a radio-target context menu');
  await h.expect(pointer.canvasChanged && pointer.canvasPrevented && pointer.canvasContextPrevented, 'actual canvas click still operates the cockpit switch and consumes its context menu');
  await h.shot('raider-radio-input-isolation');
  await h.eval('(__G.newGame(),true)');
}
