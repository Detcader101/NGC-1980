// Ship damage in the game (ngc/look-damage): the ALBATROSS (the player's carrier) hit - a fire on deck, holed forward to
// port (she takes water, trims by the bow and lists), an engine room out (slower); the feed's damage reports; damage
// control putting the fire out. Seen from the Huey on her deck and from off her bow.
//   CHROME_PATH=... node snap.mjs scenes/navaldmg.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.5');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.war && __G.war.carrier", 120000); await h.wait(1500);
  await h.eval(`(() => { const W = __G.war, u = W.carrier; window.__u = u; W.damage(u, 1, 2); const N = u.dmgN; const up = N.update; window.__ev = []; N.update = dt => { const ev = up(dt); window.__ev.push(...ev.map(e => e.e)); return ev; }; N.hit(0.6, [-12, -1, -100]); N.hit(0.6, [-12, -1, -90]); N.hit(0.6, [-6, 2, 30]); N.state.fires.push({ x: 4, z: -40, k: 0.8, t: 0 }, { x: -6, z: 20, k: 0.6, t: 0 }); return { hp: u.hp, plants: N.state.plants }; })()`);
  await h.wait(4000);   // (the war's tick reports the hits to the feed)
  await h.expect("window.__ev.includes('holed')", 'the war tick delivered the damage events (to the feed: HOLED FORWARD - TAKING WATER)');
  // the flooding over two minutes of ship time, run in the page (headless frames are slow; waits on game time are not evidence under load)
  await h.eval('(() => { const N = __u.dmgN; for (let i = 0; i < 1200; i++) N.update(0.1); return { water: N.state.comp.map(c => +c.water.toFixed(2)) }; })()');
  await h.eval(`({ list: +(__u.dmgN.state.list * 57.3).toFixed(1), trim: +(__u.dmgN.state.trim * 57.3).toFixed(1), speedK: __u.dmgN.state.speedK, fires: __u.dmgN.state.fires.length, feed: [...document.querySelectorAll('#feed div')].slice(-5).map(d => d.textContent) })`);
  await h.expect('__u.dmgN.state.trim < 0 && __u.dmgN.state.list < 0 && __u.dmgN.state.speedK < 1', 'trimmed by the bow, listing to port, slower');
  await h.shot('albatross-damaged-from-the-deck');
  await h.eval(`(() => { const C = __G.zCam || null; window.__cam = !!C; return !!C; })()`);
  await h.wait(1500);
  await h.eval('(() => { const N = __u.dmgN; let out = 0; for (let i = 0; i < 6000 && N.state.fires.length; i++) out += N.update(0.1).filter(e => e.e === \'fireOut\').length; return { fires: N.state.fires.length, out }; })()');
  await h.expect('__u.dmgN.state.fires.length === 0', 'damage control: the fires out (within 10 min of ship time)');
  await h.wait(3000);
  await h.shot('albatross-fires-out');
}
