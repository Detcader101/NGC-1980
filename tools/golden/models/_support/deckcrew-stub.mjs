// Stands in for game/js/units/naval/deckcrew.js under the naval model exporters (tools/golden/models/naval-*.mjs):
// the deck crew are figures (another agent's port), so a ship model is compared with the crew's group empty and the
// placements the ship hands to createCrew recorded instead (globalThis.__crewCalls: one entry per call, the members as
// the ship passed them, a seated member's at() read at build time, and the number of update() calls).
import * as THREE from 'three';

export const JERSEY = { yellow: 0xe8c21c, blue: 0x2a52b8, green: 0x2f8a3a, red: 0xc0281e, purple: 0x6a2c8c, brown: 0x6b4423, white: 0xe8e8e2, cyan: 0x40d8ff };
export function createCrew(members, { seed = 5 } = {}) {
  const group = new THREE.Group(); group.name = 'deckcrew';
  const rec = {
    seed, updates: 0,
    members: members.map(p => {
      const o = {};
      for (const k of ['x', 'y', 'z', 'yaw', 'jersey', 'mode', 'hands', 'speed', 'director']) if (p[k] !== undefined) o[k] = p[k];
      if (p.path) o.path = p.path;
      if (p.at) o.at = p.at();
      return o;
    }),
  };
  (globalThis.__crewCalls ||= []).push(rec);
  return { group, members, update() { rec.updates++; } };
}
