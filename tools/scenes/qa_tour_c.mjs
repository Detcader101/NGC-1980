// QA TOUR C (ngc/qa-sweep): the VR views of the sweep, both eyes side by side (the emulated Quest 3 of xr-harness.mjs):
// on foot first person on the ALBATROSS deck (ahead, down at the body, turned), the UH-1H cockpit (ahead, the
// instruments, the left seat, aft into the cabin), the F-14 pilot and RIO, the F/A-18, the CH-46 cockpit, the M60A3
// driver and the M113 driver.   from tools/:  CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/qa_tour_c.mjs --no-benchmark
import { setupXR, frames } from '../xr-harness.mjs';
import { install, look, unhold } from '../qa-tourkit.mjs';
export default { name: 'qa_tour_c', query: '?debug&kb&peace&res=0.45&tech=all', run: async h => {
  await setupXR(h);
  await install(h);
  await h.eval('(__G.war.carrier.path = [], __G.war.carrier.speed = 0, __G.war.carrier.v.set(0, 0, 0), 1)');
  // on foot on the deck
  await h.key('tap', 'KeyY'); await frames(h, 4);
  await h.expect('__G.G.craft === "foot" && __G.marine.firstPerson()', 'VR entry into infantry uses the eye view');
  await frames(h, 3); await h.shot('vr-foot-deck-ahead'); await h.notblank();
  await h.eval('(__xrDevice.position.set(__xrDevice.position.x, __xrDevice.position.y, __xrDevice.position.z), __xrDevice.quaternion.set(-0.6, 0, 0, 0.8), 1)'); await frames(h, 3); await h.shot('vr-foot-look-down-at-body');
  await h.eval('(__xrDevice.quaternion.set(0, 0.7071, 0, 0.7071), 1)'); await frames(h, 3); await h.shot('vr-foot-turned-left');
  await h.eval('(__xrDevice.quaternion.set(0, 0, 0, 1), 1)'); await frames(h, 2);
  await h.eval('(__xrDevice.controllers.left.updateAxes("thumbstick", 0, -0.7), 1)'); await frames(h, 6); await h.eval('(__xrDevice.controllers.left.updateAxes("thumbstick", 0, 0), 1)'); await frames(h, 2); await h.shot('vr-foot-after-a-walk');
  // the Huey cockpit
  await h.eval('(__G.toHeli(), __G.cockpitCam = true, 1)'); await frames(h, 8);
  await h.expect('__G.G.craft === "heli" && __G.cockpit.group.visible && !__G.XR.state.flat', 'the Huey VR cockpit in stereo');
  await h.shot('vr-huey-cockpit-ahead'); await h.notblank();
  await h.eval('(__xrDevice.quaternion.set(-0.35, 0, 0, 0.94), 1)'); await frames(h, 3); await h.shot('vr-huey-cockpit-instruments');
  await h.eval('(__xrDevice.quaternion.set(0, 0.6, 0, 0.8), 1)'); await frames(h, 3); await h.shot('vr-huey-cockpit-left-seat');
  await h.eval('(__xrDevice.quaternion.set(0, 1, 0, 0), 1)'); await frames(h, 3); await h.shot('vr-huey-cockpit-aft-into-the-cabin');
  await h.eval('(__xrDevice.quaternion.set(0, 0, 0, 1), 1)'); await frames(h, 2);
  // the CH-46 cockpit, the Hornet, the Tomcat pilot and RIO
  await h.eval('(__G.G.mat = 1000, __G.commander.deploy("ch46", "ship"), 1)'); await frames(h, 4);
  await h.expect('__G.G.craft === "ch46" && __G.ch46C.view === "cockpit"', 'the CH-46 VR cockpit'); await frames(h, 3); await h.shot('vr-ch46-cockpit');
  await h.eval('(__G.ch46C.view = "cabin", 1)'); await frames(h, 4); await h.shot('vr-ch46-cabin'); await h.eval('(__G.ch46C.view = "cockpit", 1)');
  await h.eval('(__G.toHeli(), __G.commander.deploy("jet", "ship"), 1)'); await frames(h, 4);
  await h.expect('__G.G.craft === "jet" && __G.cockpitCam', 'the Hornet VR cockpit'); await frames(h, 3); await h.shot('vr-hornet-cockpit');
  await h.eval('(__xrDevice.quaternion.set(-0.35, 0, 0, 0.94), 1)'); await frames(h, 3); await h.shot('vr-hornet-cockpit-panel'); await h.eval('(__xrDevice.quaternion.set(0, 0, 0, 1), 1)');
  await h.eval('(__G.toHeli(), __G.commander.standDown(__G.roster.findIndex(r => r.id === "jet")), __G.commander.deploy("tomcat", "ship"), 1)'); await frames(h, 4);
  await h.expect('__G.G.craft === "tomcat" && __G.cockpitCam', 'the Tomcat VR cockpit'); await frames(h, 3); await h.shot('vr-tomcat-pilot');
  await h.eval('(__xrDevice.quaternion.set(0, 0.9, 0, 0.44), 1)'); await frames(h, 3); await h.shot('vr-tomcat-pilot-over-the-shoulder'); await h.eval('(__xrDevice.quaternion.set(0, 0, 0, 1), 1)');
  await h.eval('(__G.crafts.cycleSeat(1), 1)'); await frames(h, 4);
  await h.expect('__G.crafts.seat === 1', 'the RIO seat'); await h.shot('vr-tomcat-rio');
  await h.eval('(__xrDevice.quaternion.set(-0.3, 0, 0, 0.95), 1)'); await frames(h, 3); await h.shot('vr-tomcat-rio-panel'); await h.eval('(__xrDevice.quaternion.set(0, 0, 0, 1), 1)');
  // the M60A3 and the M113 drivers
  await h.eval('(__G.toHeli(), 1)'); await frames(h, 3);
  await h.eval('(__G.m60C.spawnAt({ ...__G.GR.motorPool(__G.HOME_B.isl, 4.6), state: "hot" }), __G.crafts.control("m60", 0, "swap"), 1)'); await frames(h, 4);
  await h.expect('__G.m60C.firstPerson() && !__G.XR.state.flat', 'the tank driver in stereo'); await h.shot('vr-m60-driver');
  await h.eval('(__G.m60C.setSeat(2), 1)'); await frames(h, 4); await h.shot('vr-m60-commander');
  await h.eval('(__G.m113C.spawnAt({ ...__G.GR.motorPool(__G.HOME_B.isl, 3), state: "hot" }), __G.crafts.control("m113", 0, "swap"), 1)'); await frames(h, 4);
  await h.expect('__G.G.craft === "m113" && __G.m113C.firstPerson()', 'the M113 driver'); await h.shot('vr-m113-driver');
  await h.eval('(__G.m113C.setSeat(2), 1)'); await frames(h, 4); await h.shot('vr-m113-troop-bay');
  await h.eval('(__G.XR.end(), 1)'); await h.waitFor('!__G.XR.active', 15000);
  await h.expect('!__G.renderer.xr.isPresenting', 'the XR session released');
} };
