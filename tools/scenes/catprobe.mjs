// (ngc/catfix) probe: the Hornet (5) off cat 1 hands off; log every airframe event and the loss record
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.35');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 30000); await h.wait(1200);
  await h.key('tap', 'Digit5'); await h.wait(800);
  await h.eval('({ craft: __G.G.craft, cat: __G.JP.J && __G.JP.J.cat && __G.JP.J.cat.state })', 'Hornet');
  await h.eval(`(() => { const J = window.J = __G.JP.J, P = __G.JP; window.__log = []; const st = J.step.bind(J);
    J.step = (dt, c, env) => { const ev = st(dt, c, env); const cr = __G.war.carrier, co = Math.cos(cr.yaw), si = Math.sin(cr.yaw);
      const lz = (J.pos.x - cr.p.x) * si + (J.pos.z - cr.p.z) * co, lx = (J.pos.x - cr.p.x) * co - (J.pos.z - cr.p.z) * si;
      if (J.cat && J.cat.state === 'stroke' || !J.cat) { if (__log.length < 400) __log.push({ t: +__G.war.time.toFixed(2), lx: +lx.toFixed(1), lz: +lz.toFixed(1), y: +J.pos.y.toFixed(2), vy: +J.vel.y.toFixed(2), cat: J.cat ? J.cat.state : '-', ev: ev.map(e => e.e).join(','), dead: J.dead || '', gy: +env.groundY(J.pos.x, J.pos.z).toFixed(2) }); }
      return ev; };
    return 1; })()`);
  await h.key('down', 'ShiftLeft'); await h.waitFor('J.cat && J.cat.state === "stroke" || !J.cat', 60000); await h.key('up', 'ShiftLeft');
  await h.waitFor('!J.cat || J.dead', 20000);
  await h.eval('(window.__t1 = __G.war.time, 1)'); await h.waitFor('__G.war.time - __t1 >= 3 || J.dead || __G.JP.alive === false', 20000);
  await h.shot('hornet-after');
  await h.eval('({ dead: J.dead, alive: __G.JP.alive, loss: __G.JP.lastLoss, y: J.pos.y, vy: J.vel.y })', 'result');
  await h.eval('JSON.stringify(__log.filter((r, i, a) => r.ev || r.dead || i % 6 === 0 || i > a.length - 15))', 'log');
}
