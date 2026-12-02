// TOMCAT look 2 (ngc/look-tomcat-2): the geometry and both cockpits on the preview page (game/dev/tomcat.html: no war,
// no world, fast). Outside: the wings at 20 / 35 / 50 / 68 / 75 deg from above, front-left and below (sweep pivots,
// glove vanes, z-fighting), gear down close, hook and speedbrakes out, the vanes out (M 1.5); inside: the pilot's seat
// ahead / panel / left console / right console, the RIO's seat ahead / TID / DDD / left console / right console.
//   CHROME_PATH=... node snap.mjs scenes/looktomcat2.mjs
const S = o => encodeURIComponent(JSON.stringify(o));
export default async function (h) {
  const go = async (q, name, wait = 900) => { await h.goto('dev/tomcat.html?ui=0&' + q); await h.waitFor('window.__T', 15000); await h.wait(wait); await h.shot(name); };
  const cam = (y, p, d) => `cam=${y},${p},${d}`;
  const OUT = { kias: 330, alt: 600, rpm: 92, cautions: '', mc: false };
  for (const sw of [20, 35, 50, 68, 75]) {
    await go(`${cam(0.01, 1.4, 30)}&s=${S({ ...OUT, sweep: sw })}`, `sweep${sw}-above-30m`);
    await go(`${cam(-2.3, 0.2, 26)}&s=${S({ ...OUT, sweep: sw })}`, `sweep${sw}-front-left-26m`);
  }
  await go(`${cam(0.6, -0.9, 28)}&s=${S({ ...OUT, sweep: 20 })}`, 'sweep20-below-28m');
  await go(`${cam(0.6, -0.9, 28)}&s=${S({ ...OUT, sweep: 68 })}`, 'sweep68-below-28m');
  await go(`${cam(-2.3, 0.2, 200)}&s=${S({ ...OUT, sweep: 20 })}`, 'sweep20-front-left-200m');
  await go(`${cam(-2.3, 0.2, 200)}&s=${S({ ...OUT, sweep: 68 })}`, 'sweep68-front-left-200m');
  await go(`${cam(-2.6, 0.05, 12)}&s=${S({ ...OUT, kias: 140, sweep: 20, gear: 1, flap: 1, hook: 1 })}`, 'gear-flaps-hook-12m');
  await go(`${cam(0.4, -0.5, 14)}&s=${S({ ...OUT, kias: 140, sweep: 20, gear: 1, flap: 1, hook: 1 })}`, 'gear-flaps-hook-below-14m');
  await go(`${cam(0.01, 1.4, 24)}&s=${S({ ...OUT, kias: 980, alt: 9000, sweep: -1, ab: 1, rpm: 102 })}`, 'vanes-out-m1.5-above-24m');
  await go(`${cam(2.6, 0.3, 22)}&s=${S({ ...OUT, sweep: 68, ab: 1, rpm: 102 })}`, 'burner-rear-22m');
  // cockpits
  await go('look=0,-0.14', 'pilot-ahead');
  await go('look=0,-0.62', 'pilot-panel');
  await go('look=0.95,-0.7', 'pilot-left-console');
  await go('look=1.3,-0.95', 'pilot-left-console-aft');
  await go('look=-0.95,-0.7', 'pilot-right-console');
  await go('look=-1.3,-0.95', 'pilot-right-console-aft');
  await go('seat=1&look=0,-0.2', 'rio-ahead');
  await go('seat=1&look=0,-0.5', 'rio-tid');
  await go('seat=1&look=0,0.05', 'rio-ddd');
  await go('seat=1&look=0.95,-0.75', 'rio-left-console');
  await go('seat=1&look=-0.95,-0.75', 'rio-right-console');
  await go('seat=1&look=2.4,-0.1', 'rio-check-six');
  const lv = await levels(h); await h.expect(`${lv.far.tris} < 5000 && ${lv.far.meshes} <= 4`, 'the far level is under 5 k triangles in at most 4 meshes');
}
// the levels' cost on the preview page: triangles and meshes under each skin level and the far level (no merge here: the game applies mergeUnit)
export async function levels(h) {
  await h.goto('dev/tomcat.html?ui=0&view=orbit'); await h.waitFor('window.__T', 15000); await h.wait(500);
  return h.eval(`(() => { const L = __T.model.lodLevels, tri = o => { let t = 0, n = 0; o.traverse(m => { if (m.isMesh) { n++; const g = m.geometry; t += (g.index ? g.index.count : g.attributes.position.count) / 3; } }); return { meshes: n, tris: Math.round(t) }; };
    const all = tri(__T.model.group); return { lod0: tri(L.lod[0]), lod1: tri(L.lod[1]), far: tri(L.far), whole: all }; })()`, 'levels');
}
