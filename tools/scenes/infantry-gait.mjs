// Production range movement, followed by isolated production special-pose previews.
// Flat ground and scripted inputs: this does not establish terrain IK or mission performance.
export default { name: 'infantry-gait', seed: 1980, query: '?debug&auto&peace&res=0.45', run: async h => {
  await h.goto('dev/infantry.html?debug&fixed&ui=0&res=1&seed=1980');
  await h.waitFor('window.__I', 20000);
  const movements = [
    ['walk', { move: [0, 1], walk: true }, '__I.S.gait === "walk" && __I.S.speed > 1.4'],
    ['run', { move: [0, 1], walk: false }, '__I.S.gait === "run" && __I.S.speed > 2.4'],
    ['strafe', { move: [1, 0], walk: true }, '__I.S.gait === "walk" && __I.S.pose().moveR > 1'],
  ];
  const setup = async input => {
    await h.eval(`(() => {
      __I.playback.paused = true; __I.clear(); __I.teleport(0, -30, 0);
      __I.S.headYaw = __I.S.headPitch = 0;
      __I.third = true; __I.scope = false;
      __I.advance(1.2, ${JSON.stringify({ ...input, freeLook: true, look: [0.65, -0.08] })});
      __I.playback.paused = false;
    })()`);
  };
  for (const [name, input, condition] of movements) {
    await setup(input);
    await h.benchmark('third-' + name);
    await h.expect(condition, `${name}: production soldier reaches the requested gait`);
    await h.expect('Object.values(__I.me.bones).every(b => b.matrixWorld.elements.every(Number.isFinite))', `${name}: posed skeleton stays finite`);
    await h.shot('third-' + name);
  }
  // Capture only after every performance sample has finished.
  if (h.capture) for (const [name, input, condition] of movements) {
    await setup(input);
    await h.clip('third-' + name, { durationMs: 4500 });
    await h.expect(condition, `${name}: recorded movement remains active`);
  }
  await h.eval('(__I.playback.paused = true, __I.clear(), __I.advance(1, {move:[0,0]}))');
  await h.eval('__I.advance(2, {stance:"crouch"})');
  await h.expect('__I.S.stance === "crouch" && __I.S.stanceT === 1', 'Standing solve permits the crouch transition');
  await h.shot('third-crouch');
  await h.eval('__I.advance(2.5, {stance:"prone"})');
  await h.expect('__I.S.stance === "prone" && __I.S.stanceT === 1', 'Standing solve permits the prone transition');
  await h.shot('third-prone');

  // These are posed gallery models, explicitly separate from the live movement above.
  await h.goto('dev/infantry.html?view=model&ui=0&res=1');
  await h.waitFor('window.__I?.marines', 20000);
  for (const name of ['seated', 'climb', 'swim', 'selfaid']) {
    await h.eval(`(() => {
      const i = __I.POSES.findIndex(([name]) => name === ${JSON.stringify(name)});
      __I.marines.forEach((m, j) => { m.root.visible = i === j; });
      __I.models.forEach(m => { m.group.visible = false; });
      __I.cam.t.set(i * 2.4, .9, 0); __I.cam.yaw = 2.5; __I.cam.pitch = .12; __I.cam.dist = 4.4; __I.render();
    })()`);
    await h.expect('__I.marines.every(m => Object.values(m.bones).every(b => b.matrixWorld.elements.every(Number.isFinite)))', `${name}: special-pose skeleton stays finite`);
    await h.shot('preview-' + name);
  }
} };
