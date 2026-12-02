#!/usr/bin/env node
// Golden traces for game/js/hueyhifi.js buildTextures (with hueygeo.js bake / vnoise / fbm / hash2 / glyphs): the
// UH-1H's baked skin textures, byte for byte.
//   <variant>        one bake of the five textures (skin, dog, fin, door, glassMask; map + aux each, in bake order):
//                    per texture its size, sampler settings and colour space, the SHA-256 of its RGBA bytes, the
//                    SHA-256 of each band of columns (BANDS bands: the bake runs column by column) and a coarse grid of
//                    texels (GRID x GRID, all four bytes) to locate a mismatch
//     desktop        buildHueyHiFi(HUEY) as the game builds it under Node: R = 1.5, no `document`, so glyphs() samples
//                    nothing (no stencilled lettering)
//     xr             buildHueyHiFi(HUEY, { xr: true }): R = 1
//     glyphs         the desktop bake with a stub `document` whose canvas getImageData returns a fixed alpha pattern
//                    (glyphPattern below; the Rust test makes the same planes): exercises the lettering path
//   noise            vnoise / fbm / hash2 at sample points (the per-texel building blocks)
// buildTextures keeps its result in a module variable (TEX: baked once per process), so each variant imports its own
// instance of hueyhifi.js (a query string on the URL). The textures are found by hooking DataTexture's needsUpdate
// setter (bake sets it last): the bake creates them in order skin.map, skin.aux, dog.map ... glassMask.aux.
// TEXDUMP=<dir> also writes every texture's raw bytes to <dir>/<variant>.<name>.rgba (local debugging: the Rust test
// compares them byte by byte when NGC_TEXDUMP points there).
// Rust: native/crates/ngc-models-air/tests/hueytex.rs.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { useThree, game, writeGolden, report, sha256, ROOT } from '../lib.mjs';

useThree();
const THREE = await import('three');
const { HUEY } = await game('hueymodel.js');
const HG = await game('hueygeo.js');

const NAMES = ['skin.map', 'skin.aux', 'dog.map', 'dog.aux', 'fin.map', 'fin.aux', 'door.map', 'door.aux', 'glassMask.map', 'glassMask.aux'];
const BANDS = 16, GRID = 32;
const WRAP = { [THREE.RepeatWrapping]: 'repeat', [THREE.ClampToEdgeWrapping]: 'clamp', [THREE.MirroredRepeatWrapping]: 'mirror' };
const FILTER = {
  [THREE.NearestFilter]: 'nearest', [THREE.NearestMipmapNearestFilter]: 'nearest-mipmap-nearest', [THREE.NearestMipmapLinearFilter]: 'nearest-mipmap-linear',
  [THREE.LinearFilter]: 'linear', [THREE.LinearMipmapNearestFilter]: 'linear-mipmap-nearest', [THREE.LinearMipmapLinearFilter]: 'linear-mipmap-linear',
};

// every DataTexture in the order its needsUpdate is first set
let rec = [];
const base = Object.getOwnPropertyDescriptor(THREE.Texture.prototype, 'needsUpdate');
Object.defineProperty(THREE.DataTexture.prototype, 'needsUpdate', {
  configurable: true,
  get() { return base.get ? base.get.call(this) : undefined; },
  set(v) { if (v && !this.__hyRec) { this.__hyRec = true; rec.push(this); } base.set.call(this, v); },
});

// the stub glyph alpha: a fixed function of the texel and the canvas size (Rust: tests/hueytex.rs glyph_pattern)
function glyphPattern(x, y, W, H) {
  const h = (Math.imul(x + 1, 0x9e3779b1) ^ Math.imul(y + W * 131 + H, 0x85ebca6b)) >>> 0, a = h >>> 24;
  return a < 110 ? 0 : a;
}
function stubDocument() {
  globalThis.document = {
    createElement: () => {
      const c = { width: 300, height: 150 };
      const ctx = new Proxy({ canvas: c }, {
        get: (t, k) => (k in t ? t[k] : k === 'getImageData' ? (x0, y0, w, h) => {
          const data = new Uint8ClampedArray(w * h * 4);
          for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) data[(y * w + x) * 4 + 3] = glyphPattern(x, y, w, h);
          return { data, width: w, height: h };
        } : () => {}),
        set: (t, k, v) => { t[k] = v; return true; },
      });
      c.getContext = () => ctx;
      return c;
    },
  };
}

const url = pathToFileURL(path.join(ROOT, 'game', 'js', 'hueyhifi.js')).href;
const dump = process.env.TEXDUMP || '';
const cases = [];

async function variant(name, xr, glyphs) {
  if (glyphs) stubDocument();
  rec = [];
  const HF = await import(url + '?tex=' + name);
  const built = HF.buildHueyHiFi(HUEY, xr ? { xr: true } : {});
  if (glyphs) delete globalThis.document;
  // the first ten are the bake's (gamemats.js then makes its 64 x 32 fallback environment)
  const tex = rec.filter(t => t.image && t.image.data instanceof Uint8Array).slice(0, NAMES.length);
  if (tex.length !== NAMES.length) throw new Error(`${name}: ${tex.length} data textures, expected ${NAMES.length}`);
  // the materials must reference them as named (all but glassMask.map, which the model does not use)
  const used = new Set();
  built.group.traverse(o => { if (o.material) for (const m of [].concat(o.material)) for (const k of ['map', 'bumpMap', 'roughnessMap', 'alphaMap']) if (m[k]) used.add(m[k]); });
  NAMES.forEach((n, i) => { if ((n !== 'glassMask.map') !== used.has(tex[i])) throw new Error(`${name}: texture ${n} use`); });
  const out = tex.map((t, i) => {
    const { width: W, height: H, data } = t.image, bw = W / BANDS;
    if (dump) { fs.mkdirSync(dump, { recursive: true }); fs.writeFileSync(path.join(dump, `${name}.huey.${NAMES[i]}.rgba`), data); }
    const bands = [];
    for (let b = 0; b < BANDS; b++) {
      const part = new Uint8Array(bw * H * 4);
      for (let j = 0; j < H; j++) part.set(data.subarray((j * W + b * bw) * 4, (j * W + (b + 1) * bw) * 4), j * bw * 4);
      bands.push(sha256(part));
    }
    const grid = [];
    for (let gj = 0; gj < GRID; gj++) for (let gi = 0; gi < GRID; gi++) {
      const x = Math.floor((gi + 0.5) * W / GRID), y = Math.floor((gj + 0.5) * H / GRID), k = (y * W + x) * 4;
      grid.push(data[k], data[k + 1], data[k + 2], data[k + 3]);
    }
    return {
      name: 'huey.' + NAMES[i], width: W, height: H, srgb: t.colorSpace === THREE.SRGBColorSpace,
      wrapS: WRAP[t.wrapS], wrapT: WRAP[t.wrapT], magFilter: FILTER[t.magFilter], minFilter: FILTER[t.minFilter],
      generateMipmaps: t.generateMipmaps, flipY: t.flipY, anisotropy: t.anisotropy, format: t.format === THREE.RGBAFormat ? 'rgba' : String(t.format),
      type: t.type === THREE.UnsignedByteType ? 'u8' : String(t.type), unpackAlignment: t.unpackAlignment,
      sha: sha256(data), bands, grid,
    };
  });
  cases.push({ name, input: { xr, glyphs, bands: BANDS, grid: GRID }, output: { textures: out } });
}

await variant('desktop', false, false);
await variant('xr', true, false);
await variant('glyphs', false, true);

// the building blocks
{
  const pts = [];
  for (let i = 0; i < 400; i++) { const a = i * 0.7371 - 140.3, b = Math.sin(i * 1.7) * 90 + i * 0.013; pts.push([+a.toFixed(6), +b.toFixed(6)]); }
  pts.push([0, 0], [-0.5, -0.5], [255.5, 255.5], [256, -256], [1e6 + 0.25, -3e5 + 0.75], [-1e9, 7.5]);
  const ints = [];
  for (let i = 0; i < 200; i++) ints.push([Math.floor(Math.sin(i) * 1000), Math.floor(Math.cos(i * 1.3) * 300) + (i % 3 === 0 ? 50 : i % 3 === 1 ? 90 : -20)]);
  ints.push([0, 0], [-1, -1], [2147483647, -2147483648], [3e9, -3e9], [-7.5e9, 1e12]);
  cases.push({ name: 'noise', input: { pts, ints }, output: { vnoise: pts.map(([x, y]) => HG.vnoise(x, y)), fbm: pts.map(([x, y]) => HG.fbm(x, y)), hash2: ints.map(([a, b]) => HG.hash2(a, b)) } });
}

report(writeGolden('models/hueytex.json', { module: 'game/js/hueyhifi.js buildTextures + game/js/hueygeo.js bake / vnoise / fbm / hash2 / glyphs', cases }));
