// (ngc/look-terrain) the map: the minimap, the big map fitted to the zone, zoomed far out (the world streamed in tiles),
// panned 20+ km away by a drag, zoomed in, back with the ZONE button; fog of war on. Tile stats are logged.
//   node snap.mjs scenes/lookmap.mjs
export default { name: 'lookmap', seed: 1980, query: '?debug&auto&kb&peace&res=0.5', run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play'", 90000);
  await h.wait(15000);
  await h.shot('minimap');
  await h.key('tap', 'KeyM'); await h.wait(1500); await h.shot('map-zone');
  await h.expect("document.getElementById('radar').classList.contains('big')");
  const tilesDone = async (ms) => { await h.wait(ms); await h.eval('__mapTiles.stats()', 'tiles'); };
  for (let i = 0; i < 8; i++) await h.key('tap', 'Minus');
  await tilesDone(20000); await h.shot('map-far-out');
  for (let i = 0; i < 3; i++) await h.key('tap', 'Equal');
  await h.eval(`(() => { const c = document.getElementById('radar'), r = c.getBoundingClientRect(), m = (t, x, y) => (t === 'mousedown' ? c : window).dispatchEvent(new MouseEvent(t, { clientX: x, clientY: y, bubbles: true }));
    m('mousedown', r.x + 1000, r.y + 360); m('mousemove', r.x + 800, r.y + 360); m('mousemove', r.x + 500, r.y + 360); m('mouseup', r.x + 500, r.y + 360); return 1; })()`);
  await tilesDone(20000); await h.shot('map-panned-east');
  await h.eval(`(() => { const c = document.getElementById('radar'), r = c.getBoundingClientRect(), m = (t, x, y) => (t === 'mousedown' ? c : window).dispatchEvent(new MouseEvent(t, { clientX: x, clientY: y, bubbles: true }));
    m('mousedown', r.x + 600, r.y + 500); m('mousemove', r.x + 600, r.y + 300); m('mousemove', r.x + 600, r.y + 200); m('mouseup', r.x + 600, r.y + 200); return 1; })()`);
  for (let i = 0; i < 6; i++) await h.key('tap', 'Equal');
  await tilesDone(15000); await h.shot('map-zoomed-in-far-away');
  // the ZONE button (top right) brings the map home
  await h.eval(`(() => { const c = document.getElementById('radar'), r = c.getBoundingClientRect(), W = c.width, bx = W - 3 * 52 - 16 + 2 * 52 + 20, by = 16 + 17, sx = r.width / W;
    c.dispatchEvent(new MouseEvent('mousedown', { clientX: r.x + bx * sx, clientY: r.y + by * sx, bubbles: true })); window.dispatchEvent(new MouseEvent('mouseup', { clientX: r.x + bx * sx, clientY: r.y + by * sx, bubbles: true })); return 1; })()`);
  await h.wait(2500); await h.shot('map-back-home');
  await h.key('tap', 'KeyM'); await h.wait(800);
}};
