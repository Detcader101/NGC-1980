// correct.mjs - undo the scan's anisotropy in the C-130 T.O. three-view, then rotate its top view nose-left.
// The scan (Commons "Lockheed C-130A Hercules (late) 3-view line drawing.png", 1797 x 2566) is squashed along its
// vertical axis: three labelled checks read short vertically while the horizontal ones are exact -
//   height 38 ft 4 in (11.684 m): 449 px ground to fin tip against 462.3 at the 39.57 px/m the 97 ft 9 in length gives (1.030)
//   the 15 ft 1 in prop circle in the front view: 175.3 px tall against 180 px wide (1.027)
//   the top view's length (vertical in the scan) 28.8 m against 29.79 (1.034)
// so the image is stretched vertically by K = 1.029 (one scale for both axes afterwards: 39.6 px/m).
//   CHROME_PATH=... node blueprint/c130h/correct.mjs
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath, pathToFileURL } from 'node:url'; import { createRequire } from 'node:module';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const D = path.dirname(fileURLToPath(import.meta.url)), R = path.resolve(D, '../../../docs/ngc1980/reference/c130h'), K = 1.029;
const src = 'data:image/png;base64,' + fs.readFileSync(path.join(R, 'usaf-c130a-late-3view.png')).toString('base64');
const br = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] }); const pg = await br.newPage();
const [a, b] = await pg.evaluate(async (d, K) => {
  const im = new Image(); im.src = d; await im.decode();
  const c = document.createElement('canvas'); c.width = im.width; c.height = Math.round(im.height * K); const x = c.getContext('2d');
  x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); x.imageSmoothingQuality = 'high'; x.drawImage(im, 0, 0, c.width, c.height);
  const r = document.createElement('canvas'); r.width = c.height; r.height = c.width; const y = r.getContext('2d');
  y.fillStyle = '#fff'; y.fillRect(0, 0, r.width, r.height); y.translate(c.height, 0); y.rotate(Math.PI / 2); y.drawImage(c, 0, 0);
  return [c.toDataURL('image/png'), r.toDataURL('image/png')];
}, src, K);
fs.writeFileSync(path.join(R, 'usaf-c130a-late-3view-corrected.png'), Buffer.from(a.split(',')[1], 'base64'));
fs.writeFileSync(path.join(R, 'usaf-c130a-late-3view-corrected-top.png'), Buffer.from(b.split(',')[1], 'base64'));
await br.close(); console.log('wrote corrected + corrected-top, K', K);
