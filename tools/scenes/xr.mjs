// Real WebXR session/eyes/input events through Meta's IWER runtime. Emulator is injected only by this test.
import fs from 'node:fs';
import {frames,panelShot} from '../xr-harness.mjs';
const iwer=fs.readFileSync(new URL('../node_modules/iwer/build/iwer.min.js',import.meta.url),'utf8');
export default {name:'xr',query:'?debug&kb&peace&res=0.45&tech=all',run:async h=>{
  await h.page.evaluateOnNewDocument(iwer+';const xrContainer=document.createElement("div");xrContainer.dataset.xrIgnore="";xrContainer.style.pointerEvents="none";window.__xrDevice=new IWER.XRDevice(IWER.metaQuest3,{canvasContainer:xrContainer});__xrDevice.stereoEnabled=true;__xrDevice.installRuntime({forceInstall:true});');
  await h.goto('?debug&kb&peace&res=0.45&tech=all');
  if(!await h.waitFor('window.__G && __G.XR.state.supported',30000)) throw Error('emulated WebXR unavailable');
  await h.page.click('#enterVR');
  if(!await h.waitFor('__G.XR.active && __G.XR.state.frames>5',30000)) throw Error('VR entry failed');
  await h.expect('__G.G.state==="play" && __G.renderer.xr.isPresenting','VR entry starts a normal playable game');
  await h.expect('__G.renderer.xr.getCamera().cameras.length===2','WebXR supplies two eye cameras');
  await h.expect('__G.zCam.position.distanceTo(__G.H.pos)<4','seated head is in the aircraft, not at the world origin');
  await h.expect('__G.XR.state.controllers===2','both tracked controllers connected');
  await h.expect('__G.renderer.xr.getSession().enabledFeatures.includes("hand-tracking")','optional hand tracking negotiated');
  await h.expect(`(()=>{const X=__G.XR,T=__G.THREE,sky=X.rig.parent.children.find(o=>o.renderOrder===-10&&o.geometry?.type==='SphereGeometry'),eye=new T.Vector3().setFromMatrixPosition(__G.renderer.xr.getCamera().cameras.at(-1).matrixWorld);return sky&&sky.position.distanceTo(eye)<.01;})()`,'sky dome follows the rendered eye in world coordinates');
  await h.expect(`(()=>{const p=new __G.THREE.Vector3().setFromMatrixPosition(__G.renderer.xr.getCamera().cameras.at(-1).matrixWorld),u=__G.terrainUni.uNear.value;return Math.abs(u.x-Math.round(p.x/2.5)*2.5)<.01&&Math.abs(u.y-Math.round(p.z/2.5)*2.5)<.01;})()`,'near terrain window follows the world rig rather than tracking origin');
  await h.shot('vr-cockpit-stereo');await h.notblank();
  await h.eval('(__G.war.carrier.speed=0,__G.war.carrier.path=[],__G.G.state="paused",window.__head0=__G.zCam.position.clone(),window.__body0=__G.H.pos.clone(),1)');
  await h.eval('(__xrDevice.position.x+=.2,1)');await h.wait(800);
  await h.expect('Math.abs(__G.zCam.position.distanceTo(__head0)-.2)<.03 && __G.H.pos.distanceTo(__body0)<.001','head translation is 1:1 metres and does not move the craft');
  await h.eval('(__G.G.state="play",1)');
  await h.eval('(__xrDevice.controllers.right.updateAxes("thumbstick",.5,-.35),__xrDevice.controllers.left.updateAxes("thumbstick",.25,-.5),1)');await h.wait(500);
  await h.expect('__G.CTL.state.stick.x>.2 && __G.CTL.state.stick.y<-.1 && __G.CTL.state.rudder>.05','XR axes reach the ordinary flight input path');
  await h.eval('(__xrDevice.controllers.right.updateAxes("thumbstick",0,0),__xrDevice.controllers.left.updateAxes("thumbstick",0,0),1)');
  // Aimed ray click: the original DOM rectangle is projected onto the physical panel, then the controller points there.
  await h.eval(`(window.__pointVR=async(selector,hand=false)=>{
    const X=__G.XR,T=__G.THREE,head=await new Promise(resolve=>__G.renderer.xr.getSession().requestAnimationFrame((t,f)=>resolve(f.getViewerPose(__G.renderer.xr.getReferenceSpace()).transform.position))),r=typeof selector==='string'?document.querySelector(selector).getBoundingClientRect():{x:selector.x,y:selector.y,width:0,height:0};
    X.panel.mesh.updateMatrix();const p=new T.Vector3((r.x+r.width/2)/innerWidth-.5,.5-(r.y+r.height/2)/innerHeight,0).applyMatrix4(X.panel.mesh.matrix);
    // IWER poses use floor coordinates; the requested local reference space starts at the seated head.
    p.add(new T.Vector3(__xrDevice.position.x,__xrDevice.position.y,__xrDevice.position.z)).sub(head);
    const d=hand?__xrDevice.hands.right:__xrDevice.controllers.right;d.position.set(.25,1.25,-.35);const dir=p.sub(new T.Vector3(d.position.x,d.position.y,d.position.z)).normalize();d.quaternion.copy(new T.Quaternion().setFromUnitVectors(new T.Vector3(0,0,-1),dir));return p.toArray();},1)`);
  const click=async(selector,hand=false)=>{
    // Keep pose/press/release in one browser evaluation: protocol polling can consume a live readback's deadline.
    const result=await h.eval(`(async()=>{
      const session=__G.renderer.xr.getSession(),advance=async()=>{
        for(let i=0;i<2;i++)await new Promise(resolve=>session.requestAnimationFrame(()=>resolve()));
      };
      await __pointVR(${JSON.stringify(selector)},${hand});await advance();
      const input=${hand} ? __xrDevice.hands.right : __xrDevice.controllers.right;
      const select=value=>${hand} ? input.updatePinchValue(value) : input.updateButtonValue('trigger',value);
      select(1);try{await advance();}finally{select(0);}await advance();return true;
    })()`);
    if(result!==true)throw Error('XR ray click failed for '+JSON.stringify(selector)+': '+JSON.stringify(result));
  };
  // Reach scrollable radio controls through the spatial toolbar, as a headset user does.
  const reach=async(selector,hand=false)=>{
    for(let i=0;i<12;i++){
      const direction=await h.eval(`(()=>{const e=document.querySelector(${JSON.stringify(selector)}),r=e.getBoundingClientRect(),p=document.querySelector('#radioCommand .radio-pages').getBoundingClientRect(),y=r.y+r.height/2;return y<p.top+12?-1:y>p.bottom-12?1:0;})()`);
      if(!direction)return;
      await click(`#xrBar button:nth-child(${direction<0?7:8})`,hand);
    }
    throw Error('Radio control did not scroll into the XR panel: '+selector);
  };
  const radioRoute=async(hand=false)=>{
    const mode=hand?'hand':'controller';
    await click('#xrBar button:nth-child(2)',hand);
    await h.expect('__radioCommands.isOpen && !__G.commander.isOpen && __G.XR.panel.blocked()',mode+' ray opens the real radio desk as an XR modal');
    await h.expect(`(()=>{const d=document.querySelector('#radioCommand .radio-desk').getBoundingClientRect(),b=document.querySelector('#xrBar').getBoundingClientRect();return d.width>innerWidth*.9&&d.top>=0&&d.bottom<=b.top&&parseFloat(getComputedStyle(document.querySelector('#radioCommand [data-preview]')).fontSize)>=20;})()`,'radio desk has legible spatial type and leaves the toolbar reachable');
    await panelShot(h,'vr-'+mode+'-radio');
    // Point away from all UI, then hold flight/fire inputs: modal capture must still block them.
    if(hand){
      await h.eval('(__xrDevice.hands.right.quaternion.set(0,Math.SQRT1_2,0,Math.SQRT1_2),__xrDevice.hands.right.updatePinchValue(1),1)');await frames(h,3);
      await h.eval('(__xrDevice.hands.right.position.x+=.12,1)');await frames(h,3);
    }else{
      await h.eval('(__xrDevice.controllers.right.quaternion.set(0,Math.SQRT1_2,0,Math.SQRT1_2),__xrDevice.controllers.right.updateAxes("thumbstick",.8,-.7),__xrDevice.controllers.left.updateAxes("thumbstick",.6,-.7),__xrDevice.controllers.right.updateButtonValue("trigger",1),__xrDevice.controllers.left.updateButtonValue("trigger",1),1)');await frames(h,3);
    }
    await h.expect('__G.XR.input.stick.x===0 && __G.XR.input.stick.y===0 && __G.XR.input.rudder===0 && !__G.XR.input.engaged && !Object.values(__G.XR.input.actions).some(Boolean)',mode+' input outside the open radio desk cannot fly or fire');
    if(hand)await h.eval('(__xrDevice.hands.right.updatePinchValue(0),1)');
    else await h.eval('(__xrDevice.controllers.right.updateButtonValue("trigger",0),__xrDevice.controllers.left.updateButtonValue("trigger",0),__xrDevice.controllers.right.updateAxes("thumbstick",0,0),__xrDevice.controllers.left.updateAxes("thumbstick",0,0),1)');
    await frames(h,3);
    const sortie=hand?'sr71':'c130';
    await h.eval('(window.__radioReserve={c130:__G.fleet.n.c130,sr71:__G.fleet.n.sr71,craft:__G.G.craft},1)');
    await reach(`#radioCommand [data-sortie="${sortie}"]`,hand);await click(`#radioCommand [data-sortie="${sortie}"]`,hand);
    await h.expect('__radioCommands.net.pending().some(p=>p.station==="control:westgate")',mode+' ray submits a real WESTGATE sortie request for readback');
    await reach('#radioCommand [data-disregard="control:westgate"]',hand);
    await click('#radioCommand [data-disregard="control:westgate"]',hand);
    await h.expect('__radioCommands.net.last.ok && __radioCommands.net.last.action==="disregard" && __radioCommands.net.last.target==="control:westgate" && __radioCommands.net.tasks.filter(t=>t.station==="control:westgate").at(-1)?.detail==="Request disregarded before execution." && !__radioCommands.net.pending().some(p=>p.station==="control:westgate") && __G.fleet.n.c130===__radioReserve.c130 && __G.fleet.n.sr71===__radioReserve.sr71 && __G.G.craft===__radioReserve.craft',mode+' ray explicitly disregards the live readback without consuming reserves or changing aircraft');
    // Capture the resulting call/reply after cancellation, without spending the pending request's 45-second TTL.
    await click('#radioCommand [data-tab="traffic"]',hand);await panelShot(h,'vr-'+mode+'-westgate-disregarded');
    await click('#radioCommand [data-tab="orders"]',hand);
    if(!hand){
      await reach('#radioCommand [data-channel]');await click('#radioCommand [data-channel]');
      await h.expect(`!document.querySelector('#xrSelect').hidden && document.querySelectorAll('#xrSelect [data-xr-option]').length===document.querySelector('#radioCommand [data-channel]').options.length`,'controller opens the real station-group choices in the spatial panel');
      const support=await h.eval(`Array.from(document.querySelector('#radioCommand [data-channel]').options).findIndex(o=>o.value==='support')`);
      await click(`#xrSelect [data-xr-option="${support}"]`);
      await h.expect(`document.querySelector('#radioCommand [data-channel]').value==='support' && document.querySelector('#xrSelect').hidden && Array.from(document.querySelector('#radioCommand [data-station]').options).some(o=>o.value==='control:supply')`,'XR option choice uses the native select change handler and refreshes its live stations');
      await click('#radioCommand [data-channel]');await click('#xrSelect [data-xr-option="0"]');
      await h.eval('(window.__radioScroll=document.querySelector("#radioCommand .radio-pages").scrollTop,1)');
      await click('#xrBar button:nth-child(8)');
      await h.expect('document.querySelector("#radioCommand .radio-pages").scrollTop>__radioScroll','spatial scroll buttons reach radio content below the fold');
    }
    await click('#radioCommand [data-board]',hand);
    await h.expect('__G.commander.isOpen && !__radioCommands.isOpen && __G.XR.panel.blocked()',mode+' ray reaches the real Fleet board from the radio desk');
    await panelShot(h,'vr-'+mode+'-fleet');
    await click('#xrBar button:nth-child(2)',hand);
    await h.expect('__radioCommands.isOpen && !__G.commander.isOpen',mode+' ray returns from Fleet to radio through the spatial toolbar');
    if(!hand){
      await reach('#radioCommand [data-channel]');await click('#radioCommand [data-channel]');
      await click('#xrBar button:nth-child(2)');
      await h.expect('!__radioCommands.isOpen && document.querySelector("#xrSelect").hidden','closing radio from the toolbar cancels its XR select list');
      await click('#xrBar button:nth-child(2)');
    }
    await click('#radioCommand [data-close]',hand);
    await h.expect('!__radioCommands.isOpen && !__G.XR.panel.blocked()','closing the desk releases the modal; the ordinary radio dock does not block flight');
  };
  await radioRoute();
  await click('#xrBar button:nth-child(3)');
  await h.expect('__G.techUI.isOpen','controller ray opens the real research page');
  await h.waitFor('__G.XR.panel.captures>0',30000);await h.shot('vr-research-stereo');
  await h.expect('__G.XR.panel.captures>0 && __G.XR.panel.mesh.material.map.image.width>=800','research rendered into the spatial interface');
  const choice=await h.eval(`(()=>{const U=__G.techUI,T=__G.war.tech[1],cell=U.cells.find(c=>T.canResearch(c.n.id,__G.G)===true),cv=document.querySelector('#techBoard canvas'),r=cv.getBoundingClientRect();window.__research=cell.n.id;window.__mat0=__G.G.mat;return {x:r.x+(cell.x+cell.w/2)/cv.width*r.width,y:r.y+(cell.y+cell.h/2)/cv.height*r.height};})()`);
  await click(choice);await click(choice);
  await h.expect('__G.war.tech[1].current?.id===__research && __G.G.mat<__mat0','controller clicks select and fund a real research programme');
  await h.eval('(__G.techUI.close(),__xrDevice.primaryInputMode="hand",1)');await h.wait(1000);
  await h.expect('__G.XR.state.hands===2 && __G.XR.controls.some(c=>c.joints.count===25)','tracked hands have visible 25-joint representations');
  await h.eval('(__xrDevice.hands.right.quaternion.set(0,0,0,1),__xrDevice.hands.right.updatePinchValue(1),1)');await h.wait(300);
  await h.eval('(__xrDevice.hands.right.position.x+=.06,1)');await h.wait(300);
  await h.expect('__G.XR.input.stick.x>.35&&!__G.XR.input.actions.fire','right-hand pinch displacement flies without firing');
  await h.eval('(__xrDevice.hands.right.updatePinchValue(0),1)');await h.wait(300);
  await h.expect('__G.XR.input.stick.x===0','releasing the hand pinch centres the stick');
  await radioRoute(true);
  await h.eval('(__G.XR.end(),1)');await h.waitFor('!__G.XR.active',15000);
  await h.expect('!__G.renderer.xr.isPresenting && !__G.XR.input.active && !document.documentElement.classList.contains("ngc-vr")','session exit releases input and restores desktop UI');
  await h.shot('desktop-after-vr');await h.notblank();
}};
