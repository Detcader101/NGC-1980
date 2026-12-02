# Findings: ngc/native-geo (the geometry kit: three.js r170's geometry layer in Rust)

Branch `ngc/native-geo` off `ngc/native` 424a7b0. Crate `native/crates/ngc-geo` (engine-free; depends on ngc-core
only). Contract: `docs/ngc1980/NATIVE.md`. Exporters `tools/golden/geo/<module>.mjs` (shared digest in
`tools/golden/geo/_support/digest.mjs`), goldens `native/golden/geo/`, tests `native/crates/ngc-geo/tests/`.

**The oracle is three itself** (game/vendor/three.module.min.js, r170). Each golden geometry records the index (array
type, count, SHA-256 of the values as Uint32), every attribute in three's order (name, item size, normalized, array
type, count, SHA-256 of the typed array's bytes, the first 240 values, and all bytes in base64 so a test can compare
value by value when a hash differs), the groups, the draw range and the bounds when computed. The Rust checker
(`tests/common/mod.rs`) demands identical index, groups, types and counts always, equal attribute hashes for anything
without a transcendental inside, and `Tol::F32` value by value (bit-identical share printed) elsewhere.

## Status

**2026-11-10: the whole brief is done (steps 1-4).** three r170's geometry layer and the game's shared geometry
kits are in `ngc-geo`, at parity with the JS: 8 exporters (all deterministic under `node tools/golden/all.mjs geo/`),
8 golden files, 15 Rust tests. **Every geometry buffer of every golden case hashes equal to the JS** (1,131 buffers,
transcendental cases included: the f32 rounding absorbs libm's last-bit differences everywhere it was tested);
every index buffer, group list and Earcut face identical. Doubles that are not stored in a typed array (curve points,
loft surface points and normals, Frenet frames, the world kit's raw arrays) are bit-identical without a
transcendental upstream and within Tol::DEFAULT (worst 1.8e-12 relative: a central-difference normal) with one.
No tolerance was loosened anywhere. `cargo fmt --check` and `cargo clippy -p ngc-geo --all-targets` clean.

### three.js r170

| Piece | three (r170) | Rust | Golden cases | Bit-identical | Status |
|---|---|---|---|---|---|
| BufferAttribute (typed arrays F32 / F64 / U8 / I8 / U16 / I16 / U32 / I32, normalized read / write, applyMatrix3 / 4, applyNormalMatrix, transformDirection) | `cs`, `_s` | src/attribute.rs | through buffergeometry.json | 100 % | done |
| BufferGeometry: setIndex (Uint16 / Uint32 rule), setAttribute (insertion order), addGroup, applyMatrix4 (normal matrix, tangents, bounds refresh), applyQuaternion, rotateX / Y / Z, translate, scale, lookAt, center, setFromPoints, computeVertexNormals (indexed and not; f32 accumulation in the attribute), normalizeNormals, computeBoundingBox / Sphere, toNonIndexed, clone | `Es` | src/geometry.rs | buffergeometry.json: 5 scripts, 55 steps, each replayed from the JS state before it (full indexed geometry with tangent and Uint8-normalized colour; triangle soup; Int8-normalized normals; the index type rule; setFromPoints) | **210 / 210 buffers hash-equal, 75,558 values, 100 %** (rotateX / Y / Z included) | done |
| Box3, Sphere (as far as the geometry needs), Triangle.getNormal | `Li`, `Ji` | src/bounds.rs | through the bounds in every digest | 100 % | done |
| BoxGeometry | `ks` | src/primitives.rs | 15 (defaults, game sizes, segments, floored segments, negative and zero sides, + ops) | 59 / 59 buffers hash-equal | done |
| CylinderGeometry | `pu` | src/primitives.rs | 16 (defaults, game sets, open-ended, zero radius at either end and both, height segments, partial theta, one segment, floored, + ops) | 64 / 64 hash-equal | done |
| ConeGeometry | `mu` | src/primitives.rs | 8 | 32 / 32 hash-equal | done |
| SphereGeometry | `id` | src/primitives.rs | 14 (defaults, game sets, raised minimums, partial phi, a band, theta past pi, floored, dome, + ops) | 56 / 56 hash-equal | done |
| PlaneGeometry | `ha` | src/primitives.rs | 8 | 32 / 32 hash-equal | done |
| TorusGeometry | `sd` | src/primitives.rs | 7 | 27 / 27 hash-equal | done |
| CircleGeometry | `du` | src/primitives.rs | 7 (incl. segments 2 -> 3 and 7.5 not floored) | 28 / 28 hash-equal | done |
| RingGeometry | `ed` | src/primitives.rs | 7 (incl. fractional segments) | 28 / 28 hash-equal | done |
| PolyhedronGeometry: Tetrahedron, Octahedron, Icosahedron, Dodecahedron | `fu`, `rd`, `td`, `Qu`, `gu` | src/primitives.rs | 20 (defaults, detail 0 to 3) | 60 / 60 hash-equal (atan2 UVs and seam fixes included) | done |
| LatheGeometry | `hu` | src/primitives.rs | 7 (default profile, game profiles, partial phi, floored / clamped, + rotateX) | 28 / 28 hash-equal | done |
| EdgesGeometry | `Mu` | src/primitives.rs | 11 (unit box as the cockpits use it, segmented box, cylinders, spheres at 1 and 20 degrees, plane, torus, non-indexed, icosahedron, ring) | 11 / 11 hash-equal (edge table in JS key order) | done |
| Curve (getPoints, getSpacedPoints, getLength(s) and the arc-length cache, getPointAt, getUtoTmapping, getTangent(At)), LineCurve(3), QuadraticBezierCurve(3), CubicBezierCurve(3), EllipseCurve / ArcCurve, SplineCurve, CatmullRomCurve3 (centripetal, chordal, catmullrom; open, closed), computeFrenetFrames | `Hh`, `nu` `iu` `ru` `su` `tu` `eu` `Gh` `Wh` `au` `Jh`, `Xh` | src/curves.rs | curves.json: 36 curves x 11 queries, frames open and closed on 12 | without a transcendental: 2,778 values 100 %; ellipses / centripetal / chordal: 3,146 values 97.7 % (worst 8.5e-13 rel); Frenet frames 3,942 values 99.8 % (worst 2.7e-16) | done |
| CurvePath (getPoint, getCurveLengths, getPoints with dedupe, getSpacedPoints, closePath, autoClose), Path (moveTo, lineTo, quadraticCurveTo, bezierCurveTo, splineThru, arc, absarc, ellipse, absellipse, setFromPoints), Shape (holes, extractPoints) | `lu`, `cu`, `Su` | src/path.rs | curves.json: 9 paths and curve paths | in the shares above | done |
| ShapeUtils (area, isClockWise, triangulateShape with its in-place pop) and **Earcut** as three bundles it | `Yu`, `bu` and helpers | src/path.rs, src/earcut.rs | shapes.json: 25 polygons (convex, concave, star, holes, 150 / 120+holes / 200 points through the z-order hash, collinear, repeated, closing point, figure-eight, comb, touching hole, 9 random self-intersecting walks through the cure and split passes, 2-point and degenerate) | **730 triangles, every face identical in order**; contour / hole lengths after the pop identical | done |
| ShapeGeometry | `nd` | src/extrude.rs | 12 (one shape and an array with groups, holes either winding, CW outline, quadratic + Bezier lip, circle, ring, rounded rect, star, 100-point shape) | 48 / 48 hash-equal | done |
| ExtrudeGeometry (depth, steps, bevel on / off / 1 segment / offset, holes, CW outline, several shapes, extrudePath along CatmullRom / line / quadratic, default UV generator) | `Ku`, `$u` | src/extrude.rs | 22 (incl. the game's option sets: lip, panel, rounded box) | 66 / 66 hash-equal | done |
| TubeGeometry | `od` | src/extrude.rs | 10 (Catmull-Rom open / closed / tension / chordal, line, quadratic, cubic, straight, curve path) | 40 / 40 hash-equal | done |
| CapsuleGeometry | `uu` | src/extrude.rs | 5 | 20 / 20 hash-equal | done |

### The game's shared geometry helpers (step 4)

| JS file | Lines | Rust | Golden cases | Bit-identical | Bench assertions | Status |
|---|---|---|---|---|---|---|
| world/kit.js (`Geo`: push / pop / at, triW with weathering, weatherAll, tri / quad / quadW / faceW / upW, box with skips and the occlusion bytes, gable, hip, pyramid, cyl, cylX, blob, strut, build; `col` with its cache, `shade`, `mixc`, `surf`) + renderkit/surfclass.js | 181 + 35 | src/worldkit.rs | worldkit.json: 5 scripts (colours, boxes and roofs, rotated frames / cylinders / blobs / struts, weather, weatherAll) | raw positions 100 % but 8 of 2,835 doubles (1 ulp, sines) in the rotated script, colours 100 %; **every build() buffer identical** (Float32 positions by hash, Int8 normals, Uint8 colours, surface / occlusion bytes) | none exists (the world benches test the ground, not the kit) | done |
| units/air/loftkit.js (all: sampler with median / override, frontSampler, pl, smooth01, stationList, stationKeys, track, secPt, bodySurface with at / normal / params / yToPhi / xToPhi, gridArrays with default / arc / function UVs, mirrorLeft, keep, flip, off) | 184 | src/loftkit.rs, src/jsfmt.rs | loftkit.json: 12 cases on a synthetic three-view | samplers, stationList, track, keys, params 100 % (EXACT); secPt 96.8 %, surface points 97.0 %, normals 86.3 % (worst 1.8e-12: central differences amplify 1-ulp sines by 500); **every gridArrays buffer hash-equal**, indices identical; toFixed(5) on 600 numbers identical | none | done |
| units/air/meshkit.js, geometry half (soup with the inside-out fix, slab, loft with sparse material groups and the end cap, merge, cylZ, boxG, arch, tube, wheel, rod pose, hinged frame) | 122 | src/airkit.rs | kits.json: 21 cases | **64 / 64 buffers hash-equal**; rod poses and hinge frames bit-identical; arch points 95 % (DEFAULT) | none | done |
| units/wheeled/modelkit.js, geometry half (box with Euler rotation, cylX / Y / Z, sphere, rod, tube, extrudeX / Y / Z, fixWinding, loft with caps, mirrorX, merge / toNI, wear, plainColor, builder, wheelGeo for every rim and tread) | 294 | src/wheelkit.rs | kits.json: 34 cases | **95 / 95 buffers hash-equal** (wear colours, pow and sin inside, included) | none | done |
| renderkit/merge.js, geometry side (bakeList, attrSig, the mergeStatic grouping: frames by mover, hidden / noMerge / keep / learned parts, size classes, the key, minParts, names, the merged nodes added under their frames, the parts frozen; check() and sigOf; MOVER_RX; keyOf; mergeUnit's mover rule) | 262 | src/merge.rs | merge.json: a 37-node model scene through mergeStatic (default classes; none + minParts 3; two classes) and mergeUnit with handles, check() after moving and hiding parts; MOVER_RX on 300 names | **128 / 128 merged buffers hash-equal**; counts, names, frames, part lists, keys, check() and MOVER_RX identical | tools/scenes/mergecheck.mjs's assertion (check() empty after exercising a unit) is a browser scene on whole units: next milestone; check() itself is tested | done |

## JS defects carried

1. **three r170 CatmullRomCurve3.getPoint: both extrapolated end points share one scratch vector.** For an open
   curve, the point before the first (`p0`) and the point after the last (`p3`) are both computed into the
   module-level `tmp` vector; when both are needed in the same call, `p0` is the same object as `p3` and takes its
   value. That happens on every point of a curve with two control points (the curve bends towards the far
   extrapolation instead of being a straight segment). The port keeps it (`curves.rs`, `a_scratch`). Found by the
   golden: 21 of 27 values of `catmull-2pts` off by up to 12 % before the fix.

## Left out, and why

- **Renderer milestone (M3):** materials and everything that makes them (meshkit `M`, `B`, `addM`, `glass`; modelkit
  `mat`, `glassMat`, `lampMat`, the RenderKit roles), decals and canvas textures (`canvasTex`, `decal`, `drawStarBar`,
  `drawRunawayMark`, `decalTex`, `starTex`, `stencilTex`: their wear uses `Math.random`), `mesh` / groups / `wheelMesh`
  (scene-graph glue; the geometry each returns is ported), modelkit `lookFrom` (animation input from the vehicle
  sim: the wheeled domain) and `charModel` (material swap). merge.js: `mergedMaterial` (shader views), layer masks,
  `detail` (lod.js), the per-frame watchdog (`rec.watch`, `watchMerges`, which re-bakes after a part moves and
  learns the part for the session) and `rec.undo`; `refsOf` (walks a JS API object; the caller passes the handles).
  The merge rule's renderer-side tests (instanced, skinned, line, points, sprite, multi-material, frustumCulled,
  render callbacks, material visible, layer mask 1) arrive as one `eligible` flag per mesh.
- `units/infantry/meshkit.js`: another agent's domain (not touched).

- Custom `UVGenerator`s for ExtrudeGeometry (the game passes none): only three's WorldUVGenerator.
- `Curve.clone` / `copy` / JSON for boxed curves (a `CurvePath` holds `Box<dyn Curve>`); the concrete curve types
  are `Clone` (the clone starts with an empty arc-length cache, as three's `copy` does).
- BufferGeometry: morph attributes (no geometry code in the game sets any), interleaved buffers, `computeTangents`
  (no caller in the game), `toJSON` / `fromJSON`, ids, uuids, events, `userData`.

## Notes

- **Arc-length cache.** three caches a curve's cumulative chord lengths on the first query and reuses them while the
  division count matches, so a curve whose points are moved after a length query keeps answering with the old lengths
  until `updateArcLengths()`. The port keeps the same cache (`CurveBase`, interior mutability) with the same
  staleness (tested). `CurvePath` keeps its own curve-length cache keyed by the number of curves, as three does.
- **triangulateShape mutates.** It pops a closing point equal to the first from the contour and every hole, and
  ShapeGeometry / ExtrudeGeometry go on with the shortened arrays (the vertex count depends on it): the port takes
  `&mut` and does the same.
- ExtrudeGeometry reverses the holes' winding only inside its "outline was counter-clockwise" branch; ShapeGeometry
  always. Both kept.

- The sign of a zero is part of a hash: three writes `-0` where it multiplies a zero by a negative direction (Box's
  `x * udir`, Plane's `-y`). The port keeps the same arithmetic so the same zeros come out signed.
- `computeVertexNormals` reads and writes the normal attribute for every face, so each partial sum is rounded to the
  attribute's type (f32, or a normalized Int8 in world/ambient.js) as it goes; the port does the same through the
  attribute, not in a separate f64 accumulator.
- **JSON cannot carry a negative zero**, so an exporter's *inputs* must not contain one (an output is compared by its
  bytes, an input is not): kits.mjs adds `+ 0` to its ring coordinates after a first run lost the sign of a
  `cos(t) * 0`. Exporters for the model ports should do the same.
- `Number.prototype.toFixed` is reproduced exactly (`jsfmt::to_fixed`: the exact decimal expansion, ties to the larger
  magnitude, the sign kept on a rounded-away negative: `(-1e-9).toFixed(5)` is `"-0.00000"`). loftkit's station
  lists go through it, and so will any key or label a model port builds with toFixed.
- world/kit.js `col()` caches by `hex * 7 + k`; two different (hex, k) pairs with the same key would share an entry. The
  port keeps the same keyed cache (primed with GRIME, as the module load does), so even such a collision would give
  the JS result.
- Circle and Ring raise their segment counts to a minimum but do not floor them: loop bounds and index values with a
  fractional count are reproduced (`index_from_js`: three's Uint16 / Uint32 choice made on the doubles, then the typed
  array's conversion).

## Requests (orchestrator)

- `ngc-geo` in `[workspace.dependencies]` (`ngc-geo = { path = "crates/ngc-geo" }`) so the model crates can take
  `ngc-geo.workspace = true`. The crate is picked up by `members = ["crates/*"]` already; nothing else is needed.
- Move `jsfmt::to_fixed` / `to_fixed_num` into `ngc_core::jsutil` beside `js_num_str` (marked `TODO(ngc-core)`); it
  has its own unit test and 600 golden values in geo/loftkit.json.
- No new three maths was needed: ngc_core::three had every method (makeRotationAxis, setFromUnitVectors, compose,
  getNormalMatrix, makeRotationFromEuler...). No clippy lint had to be switched off.

## Next on this domain

1. The model ports (M3) build on this crate: start with a model whose recipe uses only ported kits (a wheeled
   vehicle on modelkit, a town house on world/kit.js through world/models.js, the Hornet on loftkit + meshkit), export
   the whole model's geometry per mesh (digest() of every mesh in traversal order plus its world matrix) and compare
   the same way; then mergeUnit on it and tools/scenes/mergecheck.mjs's assertion as a Rust test.
2. Port what the model files call that is not here yet as it comes up: `BufferGeometryUtils` is not used by the game;
   `computeTangents`, morph attributes and interleaved buffers are not either. hueygeo.js / stationtable.js have their
   own copies of the loft code (bodySurface, gridGeo, airfoilLoft...): port them with the Huey model, against their
   own goldens, reusing loftkit where the JS is the same.
3. The renderer adapter: `BufferGeometry` hands out typed slices (`Array::F32` etc., `index_u32()`, groups, draw range)
   for the GPU buffers; materials are still to be designed (M3).
