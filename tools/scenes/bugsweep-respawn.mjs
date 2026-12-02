// (ngc/bugsweep-2) RESPAWN: nothing duplicated or orphaned when the player's Huey is lost and the fleet gives another, and
// when vehicles are spawned and removed. Counts the scene graph, the war's units, the pool and the crafts before and after.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-respawn.mjs --no-benchmark
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 160000);
  await h.eval(`(window.__SCN = (() => { let s = __G.war.carrier.mesh; while (s.parent) s = s.parent; return s; })(), window.__C = () => { let n = 0, vis = 0, huey = 0; __SCN.traverse(o => { n++; if (o.visible) vis++; if (/huey|uh1|rotor/i.test(o.name || '')) huey++; }); return { nodes: n, visible: vis, hueyNamed: huey, warUnits: __G.war.units.length, pool: __G.pool.list.filter(V => V.exists).length, poolAll: __G.pool.list.length, lives: __G.G.lives, alive: __G.Z.alive, craft: __G.G.craft, state: __G.G.state, mat: __G.G.mat }; }, 1)`);
  await h.eval('(window.__c0 = __C(), __c0)', 'counts at the start');
  await h.shot('before');
  // the Huey is lost by the game's own loss path (killPlayerZ: what a crash, a ditching or a rotor strike calls), then the
  // game's own timer brings the next one from the fleet. (ngc/bugsweep-2) hits alone never kill it: damage.js makes every
  // failure a survivable state, and on the deck the ship repairs it (60 hits of 0.5: alive, FUEL TANK HIT - LEAKING)
  await h.eval(`(__G.killPlayerZ('TEST: HUEY LOST'), { alive: __G.Z.alive, lives: __G.G.lives, why: __G.Z.lastDeath && __G.Z.lastDeath.why, msg: document.getElementById('msg').textContent })`, 'the Huey lost (killPlayerZ)');
  await h.expect('!__G.Z.alive', 'the Huey is lost');
  await h.wait(1500); await h.shot('lost');
  await h.waitFor('__G.Z.alive && __G.G.state === "play"', 60000); await h.wait(2000);
  await h.eval('(window.__c1 = __C(), __c1)', 'counts after the respawn');
  await h.shot('respawned');
  await h.expect('__c1.alive && __c1.craft === "heli" && __G.H.landed', 'back in a Huey on the deck');
  await h.expect('__c1.lives === __c0.lives - 1 || __c1.lives === __c0.lives', 'one life gone (or the fleet counter, not lives)');
  await h.expect('Math.abs(__c1.nodes - __c0.nodes) <= 40 && __c1.warUnits <= __c0.warUnits + 4 && __c1.poolAll === __c0.poolAll', 'no orphaned scene nodes, units or vehicles after the respawn');
  // vehicles: spawn two, remove them, spawn one again
  await h.eval(`(() => { const P = __G.pool, I = __G.ISLANDS.find(I => I.owner === 1 && I.pad); const a = P.spawnM151(I), b = P.spawnM35(I); window.__sp = [a, b]; return { a: a && a.id, b: b && b.id, ...__C() }; })()`, 'two vehicles spawned');
  await h.wait(1200);
  await h.eval(`(() => { const P = __G.pool; const r = __sp.map(V => V ? P.remove(V) : null); return { removed: r, ...__C() }; })()`, 'both removed');
  await h.wait(800);
  await h.eval('(window.__c2 = __C(), __c2)', 'counts after spawn + remove');
  await h.expect('__c2.poolAll === __c1.poolAll && Math.abs(__c2.nodes - __c1.nodes) <= 40', 'the pool and the scene are back where they were');
  // the Huey respawn a second time: still the same counts (no growth per cycle)
  await h.eval(`(__G.killPlayerZ('TEST: HUEY LOST AGAIN'), __G.Z.alive)`, 'lost again');
  await h.expect('!__G.Z.alive', 'the Huey is lost again');
  await h.waitFor('__G.Z.alive && __G.G.state === "play"', 60000); await h.wait(2000);
  await h.eval('(window.__c3 = __C(), __c3)', 'counts after the second respawn');
  await h.expect('Math.abs(__c3.nodes - __c1.nodes) <= 40 && __c3.poolAll === __c1.poolAll', 'no growth per respawn cycle');
  await h.shot('respawned-twice');
}
