// Weapon-specific production handling. All performance samples precede recordings.
export default { name: 'infantry-handling', seed: 1980, run: async h => {
  const cases = [
    ['pistol', 4, '', 'reload', 5000],
    ['machine-gun', 2, '', 'reload', 11500],
    ['launcher', 1, '__I.press("gl"); __I.advance(.1);', 'reload', 5500],
    ['law', 3, '', 'law', 4500],
  ];
  const open = async (slot, setup) => {
    await h.goto(`dev/infantry.html?debug&fixed&ui=0&res=1&seed=1980&weapon=${slot}`);
    await h.waitFor('window.__I', 20000);
    await h.eval(`(() => { __I.scope=false; __I.aimTarget(100); __I.advance(.5); ${setup} })()`);
    // The range loadout's only belt is already in the M60. Give this scripted reload one spare.
    if (slot === 2) await h.eval('(async () => { const {makeItem}=await import("/js/units/infantry/weapons.js"); __I.R.inv.add(makeItem("M60-belt")); })()');
  };
  for (const [name, slot, setup] of cases) {
    await open(slot, setup);
    await h.eval('__I.playback.paused=false');
    await h.benchmark(name + '-idle');
    await h.shot(name + '-idle');
    await h.expect('__I.vm.root.visible && Number.isFinite(__I.vm.model.group.position.length())', name + ': production model is visible and finite');
  }
  // A fixed sample covers the formerly hidden M203 round while held by the support hand.
  await open(1, cases[2][2]);
  await h.eval('(__I.press("reload"), __I.advance(1/120), __I.advance(__I.W.act.dur*.68-__I.W.act.t))');
  await h.expect('__I.vm.handRound.visible && __I.vm.handRound.parent.visible && !__I.vm.handMagazine.visible', 'M203 held round is visible without an extra rifle magazine');
  await h.shot('launcher-round-in-hand');
  if (h.capture) for (const [name, slot, setup, action, durationMs] of cases) {
    await open(slot, setup);
    await h.clip(name + '-handling', { durationMs }, async () => {
      await h.eval(`(__I.press(${JSON.stringify(action)}), __I.advance(1/120))`);
      const expected = name === 'pistol' ? 'tactical' : name === 'law' ? 'extend' : 'reload';
      await h.expect(`__I.W.act?.name === ${JSON.stringify(expected)}`, name + ': requested handling actually starts');
      await h.eval('__I.playback.paused=false');
    });
    await h.expect('!__I.W.act', name + ': recorded handling returns to ready');
    if (name === 'law') await h.expect('__I.W.law === "extended"', 'LAW extension completes');
    else if (name === 'launcher') await h.expect('__I.W.chamber?.state === "live"', 'M203 reload chambers a round');
    else await h.expect('__I.W.mag?.rounds > 0', name + ': reload leaves ammunition in the weapon');
  }
} };
