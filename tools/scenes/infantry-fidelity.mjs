// Comparable production infantry views. Performance samples precede all recordings.
export default { name: 'infantry-fidelity', seed: 1980, query: '?debug&auto&peace&res=0.45', run: async h => {
  const open = async (fixed = false) => {
    await h.goto('dev/infantry.html?debug&ui=0&res=1&seed=1980' + (fixed ? '&fixed' : ''));
    await h.waitFor('window.__I', 20000);
    await h.eval('(__I.scope=false, __I.aimTarget(100), __I.advance(0.5))');
  };
  await open();
  await h.benchmark('rifle-idle');
  await h.shot('rifle-idle');
  await h.expect('__I.W.key === "M16A1" && __I.vm.model.group.visible', 'Production rifle and hands are active');
  await h.eval('__I.input({ads:true})');
  await h.page.waitForFunction('__I.S.ads > .99');
  await h.benchmark('rifle-ads');
  await h.shot('rifle-ads');
  await h.eval('(__I.clear(), __I.input({ads:false}), __I.third=true)');
  await h.benchmark('marine-idle');
  await h.shot('marine-idle');
  await open(true);
  await h.eval('(__I.press("reload"), __I.advance(.55))');
  await h.shot('reload-withdraw');
  await h.eval('__I.advance(1.45)');
  await h.shot('reload-pouch');
  await h.eval('__I.advance(1.0)');
  await h.shot('reload-insert');
  await h.eval('__I.advance(1.5)');
  await h.expect('!__I.W.act && __I.W.mag && __I.W.mag.rounds > 0', 'Tactical reload completes with a magazine');
  await h.eval('(__I.press("inspect"), __I.advance(.7))');
  await h.shot('rifle-inspect');
  if (h.capture) {
    await open();
    await h.clip('idle-breathing', {durationMs: 5000});
    await h.clip('tactical-reload', {durationMs: 6500}, async () => { await h.eval('__I.press("reload")'); });
    await h.expect('!__I.W.act && __I.W.mag.rounds > 0', 'Recorded reload returns to ready');
    await h.clip('weapon-inspection', {durationMs: 4500}, async () => { await h.eval('__I.press("inspect")'); });
  }
} };
