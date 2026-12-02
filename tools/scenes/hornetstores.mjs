// The Hornet's stores (storesgeo.js: AIM-9L on the tip rails, four Mk 82s on stations 2, 3, 7, 8) on the turntable,
// for the side-by-side with the period photographs.   node snap.mjs scenes/hornetstores.mjs
export default async function (h) {
  for (const [n, cam] of [['stores_front34', '-2.5,0.12,10,-4.5,-0.4,0.8'], ['aim9l_side', '-1.5708,0.0,4.2,-5.86,-0.1,0.9'], ['aim9l_front34', '-2.3,0.15,3.4,-5.86,-0.1,0.3'],
    ['mk82_side', '1.5708,-0.12,4.5,3.9,-0.47,0.95'], ['mk82_below', '2.2,-0.55,6,3.2,-0.5,0.9'], ['whole_jet', '-2.3,0.3,22,0,0,0']]) {
    await h.goto(`dev/jet-preview.html?ui=0&auto=0&cam=${cam}`); await h.waitFor('document.querySelector("canvas")', 20000); await h.wait(1500); await h.shot(n);
  }
}
