// (ngc/look-tomcat-2) the RIO's view ahead on the preview page: is the pilot's helmet visible over his seat? Prints the
// pilot figure's visibility and the world y of the helmet top and the seat back top from the RIO's eye, shots looking level and up.
export default async function (h) {
  await h.goto('dev/tomcat.html?ui=0&seat=1&look=0,0.16'); await h.waitFor('window.__T', 15000); await h.wait(900); await h.shot('rio-level');
  await h.eval(`(async () => { const __G_THREE = await import('three'); const T = __T, g = T.cockpit.group; let pf = null, helm = null; g.traverse(o => { if (o.name === 'rioFig') return; });
    const P = g.children.find(o => o.isGroup && o.children.length === 2 && o.children[1].isMesh && o.children[1].geometry.type === 'SphereGeometry'); pf = P;
    let person = null; g.traverse(o => { if (o.name === 'pilotPerson') person = o; });   // (ngc/qa-sweep) RENDERKIT figures on: the shared person, not the sphere
    const v = new __G_THREE.Vector3(); const out = { pilotFigVisible: pf ? pf.visible : person ? person.parent.visible : 'not found', person: !!person };
    if (pf) { pf.children[1].getWorldPosition(v); out.helmetY = +v.y.toFixed(3); out.helmetZ = +v.z.toFixed(3); }
    else if (person) { const pos = person.geometry.attributes.position; let top = -9, tz = 0; for (let i = 0; i < pos.count; i++) if (pos.getY(i) > top) { top = pos.getY(i); tz = pos.getZ(i); } v.set(0, top, tz).applyMatrix4(person.matrix); person.parent.localToWorld(v); out.helmetY = +v.y.toFixed(3); out.helmetZ = +v.z.toFixed(3); }
    const seat = g.children.find(o => o.name === 'seat'); if (seat) { const b = new __G_THREE.Box3().setFromObject(seat); out.seatTopY = +b.max.y.toFixed(3); out.seatZ = [+b.min.z.toFixed(2), +b.max.z.toFixed(2)]; }
    out.eye = T.cockpit.TEYE[1].toArray().map(n => +n.toFixed(3)); return out; })()`, 'rio-view');
  await h.goto('dev/tomcat.html?ui=0&seat=1&look=0,0.45'); await h.waitFor('window.__T', 15000); await h.wait(900); await h.shot('rio-up');
}
