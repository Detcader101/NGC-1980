// RenderKit adoption switch: one place that says which game areas use the Continuum RenderKit.
// Areas: 'surface' (vehicles/units/structures), 'world' (terrain/water/sky), 'fx' (particles), 'sky' (atmosphere:
// clouds, sun, aerial perspective, the land past the draw distance; renderkit/atmosphere.js),
// 'post' (desktop post pipeline), 'ui' (design.css menus/overlays + GPU HUD/text), 'figures' (people and the first-
// person hands / weapons: smooth rounded geometry, skin / fabric / metal materials, LODs; units/infantry/meshkit.js),
// 'light' (sun shadows + light balance, renderkit/light.js), 'nature' (trees, scrub, ground clutter, terrain near detail:
// renderkit/nature.js; its terrain part needs 'world'), 'terrain' (texture-based ground: generated layers, splatting,
// smooth normals, rock outcrops; renderkit/terrainmat.js; needs 'world'), 'sea' (the ocean's small waves, sky + cloud
// reflection, glitter path, foam: renderkit/ocean.js; needs 'world', the clouds in the water need 'sky'), 'light2' (cloud
// shadows on built-in materials, sky light from the atmosphere, interiors lit by their own lights: renderkit/light2.js;
// needs 'light', the cloud shade needs 'sky').
// ?rk=0 turns everything off, ?rk=1 / ?rk=all everything on, ?rk=surface,fx only those.
// Without the query the saved pause-menu choice (localStorage tz_rk) applies, default on.
// Materials are built at load, so a change applies after reload. Nothing here touches the DOM.
/** @typedef {'surface' | 'world' | 'fx' | 'post' | 'ui' | 'figures' | 'sky' | 'light' | 'nature' | 'terrain' | 'sea' | 'light2'} RKArea */
/** @type {RKArea[]} */
export const RK_AREAS = ['surface', 'world', 'fx', 'post', 'ui', 'figures', 'sky', 'light', 'nature', 'terrain', 'sea', 'light2'];   // (nature: RENDERKIT nature, ngc/depth-nature; terrain: RENDERKIT terrain, ngc/look-terrain; sea: RENDERKIT sea, ngc/look-sea-2; light2: RENDERKIT light2, ngc/look-light-2)

/** @returns {Set<RKArea>} */
function read() {
  let q = null, saved = null;
  try { q = new URLSearchParams(location.search).get('rk'); } catch (e) {}
  try { saved = localStorage.getItem('tz_rk'); } catch (e) {}
  const v = (q ?? saved ?? 'all').trim().toLowerCase();
  if (v === '0' || v === 'off' || v === 'none') return new Set();
  if (v === '1' || v === 'on' || v === 'all' || v === '') return new Set(RK_AREAS);
  return new Set(v.split(',').map(s => s.trim()).filter(/** @returns {s is RKArea} */ s => RK_AREAS.includes(/** @type {RKArea} */ (s))));
}

const on = read();
/**
 * The adoption switch every RenderKit hook asks: RK.on('nature'). A misspelt area is a type error.
 * @type {{ on: (area: RKArea) => boolean, readonly any: boolean, readonly label: string, save: (all: boolean) => void }}
 */
export const RK = {
  on: area => on.has(area),
  get any() { return on.size > 0; },
  get label() { return on.size === RK_AREAS.length ? 'ON' : on.size === 0 ? 'OFF' : [...on].join('+').toUpperCase(); },
  // Saves the choice for the next load (the menu shows "RELOAD TO APPLY").
  save(all) { try { localStorage.setItem('tz_rk', all ? 'all' : '0'); } catch (e) {} },
};
