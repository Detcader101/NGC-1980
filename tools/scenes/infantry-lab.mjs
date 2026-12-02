// Range-only review UI: real clicks, real weapon actions, deterministic pause/step.
export default async function (h) {
  await h.goto('dev/infantry.html?lab&fixed&ui=0&res=1');
  await h.waitFor('window.__I && document.querySelector("#animation-lab")', 20000);
  await h.expect('__I.playback.paused', 'Review starts paused when requested');
  await h.expect('__I.vm.model?.group.visible', 'Paused review opens with a posed weapon');
  await h.page.click('[data-action="reload"]');
  await h.expect('__I.W.act?.name === "tactical"', 'Review button starts the production reload');
  await h.eval('window.__labTime=__I.W.act.t');
  await h.page.click('#lab-step');
  await h.expect('Math.abs(__I.W.act.t-window.__labTime-1/60)<1e-6', 'Single step advances exactly 1/60 second');
  await h.page.select('#lab-rate', '0.25');
  await h.expect('__I.playback.rate === .25', 'Quarter-speed playback is selected');
  await h.page.click('#lab-third');
  await h.expect('__I.third', 'Review can show the same action in third person');
  await h.page.click('#lab-third');
  await h.eval('__I.advance(.55)');
  await h.shot('animation-review-desk');
  await h.eval('__I.advance(5)');
  await h.page.click('#lab-gl');
  await h.expect('__I.R.glMode && __I.W.key === "M203"', 'Launcher control selects the production M203');
  await h.page.click('#lab-gl');
  await h.expect('!__I.R.glMode', 'Launcher control returns to the rifle');
  await h.page.select('#lab-weapon', '3');
  await h.expect('__I.W.key === "M1911A1" && __I.vm.model.group.name === "M1911A1"', 'Weapon selection changes production simulation and model');
  await h.page.click('#lab-aim');
  await h.eval('__I.advance(.6)');
  await h.expect('__I.S.ads>.99', 'Review aim control reaches iron sights');
  await h.page.setViewport({width:390,height:844});
  await h.shot('animation-review-narrow');
  await h.expect('document.querySelector("#animation-lab").getBoundingClientRect().right <= innerWidth', 'Review controls fit a narrow viewport');
}
