// Rendered follow-up for body-overlay exit and empty-pistol slide timing.
import { fileURLToPath } from 'node:url';
import reach from './infantry-reach.mjs';
import stances from './infantry-stance-cycle.mjs';
export default {
  name: 'infantry-transitions', seed: 1980, query: reach.query,
  fixtureFiles: ['infantry-reach.mjs','infantry-stance-cycle.mjs','../infantrymeasure.mjs'].map(f=>fileURLToPath(new URL(f, import.meta.url))),
  run: async h => {
    await reach.run(h);
    const cancelAid = async () => {
      await h.eval('(__G.G.state=window.__reachResumeState||__G.G.state,delete window.__reachResumeState,true)');
      await h.wait(400);
      // Use the production cancellation method; the injury and treatment were started by the reach fixture.
      await h.eval('__G.marine.M.cancelTreatment()');
      await h.waitFor('__G.marine.BV.k === 0', 15000);
    };
    if (h.capture) await h.clip('self-aid-return-to-rifle', { durationMs: 4000 }, cancelAid);
    else await cancelAid();
    await h.expect('!__G.marine.M.action && __G.marine.BV.k === 0 && __G.marine.vm.model.group.visible', 'Cancelled self-aid returns to the ready weapon');
    await h.shot('self-aid-returned-to-rifle');

    const emptyPistol = async () => {
      await h.goto('dev/infantry.html?debug&fixed&nosway&ui=0&res=1&seed=1980&weapon=4');
      await h.waitFor('window.__I', 20000);
      // Scripted empty magazine and locked slide, then production reload input and timeline.
      await h.eval('(__I.scope=false, __I.aimTarget(25), __I.W.mag.rounds=0, __I.W.chamber=null, __I.W.bolt="locked", __I.advance(.1))');
      await h.expect('__I.W.key === "M1911A1" && __I.vm.state.slide === 1', 'Empty pistol starts with the rendered slide locked open');
    };
    await emptyPistol();
    await h.eval('(__I.press("reloadSpeed"), __I.advance(1/120))');
    await h.expect('__I.W.act?.name === "speed"', 'Empty pistol speed reload starts');
    await h.eval('__I.advance(__I.W.act.dur*.5-__I.W.act.t)');
    await h.expect('__I.vm.state.slide === 1 && __I.W.bolt === "locked"', 'Slide stays locked halfway through the empty reload');
    await h.shot('pistol-slide-held-during-reload');
    await h.eval('__I.advance(__I.W.act.dur*.8-__I.W.act.t)');
    await h.expect('__I.vm.state.slide === 1 && __I.W.mag.rounds > 0', 'Inserted magazine does not close the slide before release');
    await h.shot('pistol-mag-in-slide-locked');
    await h.eval('__I.advance(__I.W.act.dur*.94-__I.W.act.t)');
    await h.expect('__I.vm.state.slide === 0 && __I.W.bolt === "fwd" && __I.W.chamber?.state === "live"', 'Production release closes the slide and chambers a round');
    await h.shot('pistol-slide-released');
    if (h.capture) {
      await emptyPistol();
      await h.clip('pistol-empty-reload', { durationMs: 5000 }, async () => {
        await h.eval('(__I.press("reloadSpeed"), __I.advance(1/120))');
        await h.expect('__I.W.act?.name === "speed"', 'Recorded empty pistol reload actually starts');
        await h.eval('__I.playback.paused=false');
      });
      await h.expect('!__I.W.act && __I.W.chamber?.state === "live" && __I.vm.state.slide === 0', 'Recorded empty reload ends with the slide forward and a live chamber');
    }
    await stances.run(h);
  },
};
