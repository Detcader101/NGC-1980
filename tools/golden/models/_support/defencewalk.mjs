// Shared by the air-defence model exporters (tools/golden/models/ground-defence-*.mjs): a built defence model walked
// (objects, geometries) with its userData contract as row indices and numbers, then one posed state (every moving
// handle turned, the lamps and flashes shown) walked again. Rust side: native/crates/ngc-models-ground/tests/defence.rs.
import { recorder } from './groundwalk.mjs';

// the carrier's lofted hull shell and the smooth bakes (ZSU-23-4, VADS): their normals come out of loftkit's and the
// lathe's sin / cos (hash-equal only by luck): every value
export const R = recorder({ fullGeo: o => o.name === 'hullShell' || (o.name === 'baked' && !o.material.flatShading) });
const vec = v => [v.x, v.y, v.z];
export function index(root) { const m = new Map(); let i = 0; root.traverse(o => m.set(o, i++)); return o => (o ? (m.has(o) ? m.get(o) : -1) : null); }

/** The build case of a defence unit (models.js contract): objects, geometries, handles, numbers, stats. */
export function buildCase(name, g, input) {
  const b = R.walk(g, true), ix = index(g), u = g.userData;
  return { name, input, output: {
    objects: b.rows, geometries: b.geoList,
    ud: { type: u.type, yaw: ix(u.yaw), pitch: ix(u.pitch), spin: (u.spin || []).map(ix), radar: ix(u.radar), dish: ix(u.dish), lamp: ix(u.lamp),
      flashes: (u.flashes || []).map(ix), cells: (u.cells || []).map(c => ({ cover: ix(c.cover), pos: vec(c.pos) })), muzzles: (u.muzzles || []).map(vec),
      lens: u.lens ? vec(u.lens) : null, vents: (u.vents || []).map(vec), h: u.h, carrier: u.carrier ? ix(u.carrier.group) : null, stats: g.userData.stats || null },
  } };
}

/** A posed state: yaw / pitch / spin / radar / dish turned (`p` = the angles), the lamp and flashes shown. */
export function poseCase(name, g, p) {
  const u = g.userData;
  u.yaw.rotation.y = p.yaw; u.pitch.rotation.x = p.pitch;
  for (const s of u.spin || []) s.rotation.z = p.spin;
  if (u.radar) u.radar.rotation.y = p.radar;
  if (u.dish) u.dish.rotation.x = p.dish;
  if (u.lamp) u.lamp.visible = false;
  for (const f of u.flashes || []) f.visible = true;
  for (const c of u.cells || []) c.cover.visible = false;
  return { name, input: p, output: { objects: R.walk(g, false).rows, materials: R.colours() } };
}
