// Production voice/main/basecraft integration with SCRIPTED aircraft states, not a flown sortie or listening test.
// Actual commander deployment, aircraft keys, endPass, handIn, feed routing and newGame reset are exercised.
// Each synchronous fixture finishes by resetting the game before a rendered frame can integrate injected states.
export default async function(h) {
  await h.goto('?debug&auto&kb&res=0.45&voices=silent');
  await h.waitFor('window.__G && __G.G.state === "play" && window.__AIRBASE && window.__voices && window.__radioCommands', 40000);
  const result = await h.eval(`(() => {
    const W = __G, V = __voices.V, C = __AIRBASE.c130C, B = __AIRBASE.sr71C;
    const results = {}, transcript = [], tick = () => V.update(0, {state:'play'});
    const lines = id => V.log.filter(e => e.src === 'aircraft' && e.role === id);
    const count = (id,cat) => lines(id).filter(e => e.cat === cat).length;
    const begin = id => { V.stop('fixture'); V.recent.clear(); if (!W.commander.deploy(id)) throw Error('Could not deploy '+id); tick(); };
    const close = D => { D.sortie.onBase = D.sortie.stopped = true; const why = D.handIn(); if (why) throw Error(why); };
    const savedMode = V.mode, savedBench = W.G.bench, savedRecon = {...B.P.recon}, savedStarting = B.P.starting;
    try {
      W.G.bench = true; V.setMode('on'); V.event('reset');
      const start = V.log.at(-1)?.i || 0;
      begin('c130');
      C.S.eng.forEach(e => {e.run = false;}); tick();
      const engineBefore = count('c130','engines');
      C.key('KeyK', {shiftKey:true}); tick(); tick();
      results.c130Engines = count('c130','engines') === engineBefore + 1;
      C.S.onGround = false; C.sortie.airborne = true; tick(); tick();
      const departure = lines('c130').find(e => e.cat === 'airborne' && e.i > start);
      results.c130Departure = !!departure && departure.net === 'uhf' && departure.who === 'c130:pilot';
      C.key('KeyN', {}); tick(); C.ap.final = true; C.ap.end = {num:24}; tick();
      results.c130Approach = lines('c130').some(e => e.cat === 'home' && e.i > start) && lines('c130').some(e => e.cat === 'final' && /two four/.test(e.text) && e.i > start);
      C.S.onGround = true; tick(); C.ap = null; close(C);
      const completed = count('c130','complete');
      W.feed('WESTGATE AFB: C-130H PARKED IN THE HANGAR  -  SORTIE COMPLETE', 'good');
      results.c130HandIn = completed > 0 && count('c130','complete') === completed && !C.present() && W.fleet.n.c130 === 1;

      begin('sr71');
      B.key('KeyI'); tick();
      B.sim.eng.forEach(e => {e.run = true;}); B.P.starting = false; tick();
      B.sim.onGround = false; B.sortie.airborne = true; tick();
      results.sr71Departure = lines('sr71').some(e => e.cat === 'start' && e.i > start) && lines('sr71').some(e => e.cat === 'engines' && e.i > start) && lines('sr71').some(e => e.cat === 'airborne' && e.i > start);
      const reconBefore = count('sr71','reconPhoto') + count('sr71','reconEmpty');
      B.key('KeyK'); tick();
      results.cameraOnly = count('sr71','reconPhoto') + count('sr71','reconEmpty') === reconBefore;
      const rec = B.P.recon, targets = W.war.islands.filter(i => i.owner === 2).slice(0,2).map(i => ({kind:'island',x:i.x,z:i.z,name:i.name}));
      rec.frames = 4; rec.last = B.P.time; rec.swath = 500;
      rec.pass = {t0:B.P.time,x0:B.sim.pos.x,z0:B.sim.pos.z,found:targets};
      B.key('KeyK'); tick(); // real endPass -> onRecon -> main feed -> production voice hook
      const film = lines('sr71').filter(e => e.cat === 'reconPhoto').at(-1), filmCount = count('sr71','reconPhoto');
      W.feed('RECON PASS COMPLETE: '+targets.length+' TARGETS PHOTOGRAPHED  -  FIXTURE REPEAT', 'info');
      results.recon = !!film && film.who === 'sr71:rso' && film.text.includes(targets.length+' targets on the film') && count('sr71','reconPhoto') === filmCount;
      B.key('KeyK'); tick(); rec.frames = 8; rec.last += 2;
      rec.pass = {t0:B.P.time,x0:B.sim.pos.x,z0:B.sim.pos.z,found:[]}; B.key('KeyK'); tick();
      results.emptyFilm = count('sr71','reconEmpty') === reconBefore + 1;
      B.key('KeyN'); tick(); B.home.final = true; B.home.end = {num:6}; tick();
      B.sim.onGround = true; B.sim.chute = 'deployed'; tick(); B.home = null; close(B);
      results.sr71Recovery = lines('sr71').some(e => e.cat === 'final' && /zero six/.test(e.text)) && lines('sr71').some(e => e.cat === 'chute') && lines('sr71').some(e => e.cat === 'complete' && e.who === 'westgate:operations') && !B.present() && W.fleet.n.sr71 === 1;
      const crew = V.log.filter(e => e.i > start && e.src === 'aircraft' && e.cat === 'engines');
      results.identities = crew.some(e => e.who === 'c130:engineer' && e.unit === 'c130' && e.net === 'ic') && crew.some(e => e.who === 'sr71:rso' && e.unit === 'sr71' && e.net === 'ic');
      results.queue = V.queue.length <= 8 && V.queue.every(e => V.log.includes(e)) && V.log.filter(e => e.i > start && e.src === 'aircraft').every(e => e.key.startsWith('aircraft:'));

      begin('tomcat');
      const station = __radioCommands.net.targets().find(t => t.id === 'tomcat');
      W.tomcatC.A.onGround = false; W.say('AIRBORNE  -  SCRIPTED VOICE FIXTURE');
      results.callsign = station?.call === 'Victory two zero one' && V.log.some(e => e.i > start && e.who === 'player' && e.text === station.call+', airborne.');
      transcript.push(...V.log.filter(e => e.i > start && (e.src === 'aircraft' || /Victory/.test(e.text))).map(e => ({who:e.who,cat:e.cat,net:e.net,text:e.text,state:e.state})));
      const beforeReset = V.log.filter(e => e.src === 'aircraft').length;
      W.newGame(); tick();
      results.reset = V.log.filter(e => e.src === 'aircraft').length === beforeReset && !C.present() && !B.present() && W.G.craft === 'heli';
      return {results,transcript,qualification:'Scripted state integration only; no flown-sortie, historical-procedure or audible-quality claim.'};
    } finally {
      V.stop('fixture done'); W.newGame();
      Object.assign(B.P.recon, savedRecon); B.P.starting = savedStarting;
      tick(); V.setMode(savedMode); W.G.bench = savedBench;
    }
  })()`, 'Production adapters with scripted states; game restored afterward');
  const labels = {
    c130Engines:'C-130 quick-start produces one all-four-running call',
    c130Departure:'C-130 scripted departure reaches its own radio identity',
    c130Approach:'C-130 home command and final phase reach the selected runway call',
    c130HandIn:'Actual C-130 hand-in restores reserve and deduplicates its completion feed',
    sr71Departure:'SR-71 start command, running engines and scripted departure reach production hooks',
    cameraOnly:'Camera power alone claims no photographs',
    recon:'Actual endPass reports scripted film through the RSO once',
    emptyFilm:'Actual empty endPass reports no targets on the film',
    sr71Recovery:'SR-71 final, chute and actual hand-in reach the correct crew/controller',
    identities:'C-130 engineer and SR-71 RSO retain separate intercom identities',
    queue:'Unit calls use the existing bounded global voice queue and log',
    callsign:'Player Tomcat and addressed radio station agree on Victory 201',
    reset:'Actual newGame clears observations without inventing departure or completion',
  };
  for (const [key,label] of Object.entries(labels)) await h.expect(result.results[key] === true, label);
  await h.shot('game-restored-after-unit-voice-fixture');
}
