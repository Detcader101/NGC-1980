// Wheeled-vehicle blueprint preview (ngc/look-wheels-naval): ?unit=m151|m35|landrover|hilux|beetle|lada
//   &ref=side|top|front  an orthographic camera on the unit's trace calibration (tools/blueprint/polytrace.mjs output,
//                        game/js/units/wheeled/<unit>trace.json), the reference image registered under it in red
//                        (refa=opacity), the traced outline in green;
//   &sil=1               the model as a translucent silhouette;
//   &mask=1              the body flat black on white for tools/blueprint/fit.mjs (wheels, glass, crew, seats, tops,
//                        guns, spare, antenna, mirrors and decals hidden: the trace leaves them out too);
//   &s={variant json}    model variant; ?ref omitted: a turntable, &cam=yaw,pitch,dist,tx,ty,tz.
import * as THREE from 'three';
import { WHEELED } from '../js/units/wheeled/index.js';
const Q = new URLSearchParams(location.search), UNIT = Q.get('unit') || 'm151', E = WHEELED[UNIT];
const renderer = new THREE.WebGLRenderer({ antialias: Q.get('mask') !== '1' }); renderer.setPixelRatio(1); document.body.prepend(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x9cc2e0);
scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6a6a60, 1.0)); const sun = new THREE.DirectionalLight(0xfff0d0, 1.2); sun.position.set(0.5, 1, 0.3); scene.add(sun);
const mod = await import('../js/units/wheeled/' + (Q.get('model') || E.model[0].slice(2)));   // &model=<file in units/wheeled> (e.g. a saved earlier version for the before fit)
const variant = Q.get('s') ? JSON.parse(Q.get('s')) : {};
const M = mod[E.model[1]]({ spec: E.spec, ...variant }); scene.add(M.group);
let camera = new THREE.PerspectiveCamera(+(Q.get('fov') || 35), 1, 0.05, 3000);
const [cy, cp, cd, tx = 0, ty = 0.8, tz = 0] = (Q.get('cam') || '0.8,0.25,9').split(',').map(Number);
camera.position.set(Math.sin(cy) * Math.cos(cp), Math.sin(cp), Math.cos(cy) * Math.cos(cp)).multiplyScalar(cd).add(new THREE.Vector3(tx, ty, tz)); camera.lookAt(tx, ty, tz);
const REF = Q.get('ref');
// the same image px -> model map as polytrace.mjs (a similarity from two registered points, optional mirror)
function sim(a, b, A, B, flip) {
  if (flip) { const F = p => [-p[0], p[1]], g = sim(F(a), F(b), A, B); return p => g(F(p)); }
  const dx = b[0] - a[0], dy = -(b[1] - a[1]), dU = B[0] - A[0], dV = B[1] - A[1], den = dx * dx + dy * dy, re = (dU * dx + dV * dy) / den, im = (dV * dx - dU * dy) / den;
  return p => { const px = p[0] - a[0], py = -(p[1] - a[1]); return [A[0] + re * px - im * py, A[1] + im * px + re * py]; };
}
if (REF) {
  const T = await (await fetch('../js/units/wheeled/' + UNIT + 'trace.json')).json(), C = T.calibration[REF];
  scene.background = new THREE.Color(0xf4f4ee);
  // world point of a virtual-drawing coordinate pair (u along the view's horizontal model axis, v its vertical one)
  const P = REF === 'side' ? (u, v) => new THREE.Vector3(0, v, u) : REF === 'top' ? (u, v) => new THREE.Vector3(v, 0, u) : (u, v) => new THREE.Vector3(u, v, 0);
  const view = { side: [1, 0, 0], top: [0, -1, 0], front: [0, 0, -1] }[REF], up = { side: [0, 1, 0], top: [1, 0, 0], front: [0, 1, 0] }[REF];
  const u0 = REF === 'front' ? -C.centrePx / C.s : REF === 'top' ? C.zRef : C.zAtX0, u1 = u0 + C.W / C.s;
  const v1 = REF === 'top' ? C.centrePx / C.s : C.groundPx / C.s, v0 = v1 - C.H / C.s;
  const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200), Vd = new THREE.Vector3(...view), U = new THREE.Vector3(...up);
  const ctr = P((u0 + u1) / 2, (v0 + v1) / 2), w = u1 - u0, h = v1 - v0;
  ortho.position.copy(ctr).addScaledVector(Vd, -60); ortho.up.copy(U); ortho.lookAt(ctr);
  ortho.left = -w / 2; ortho.right = w / 2; ortho.top = h / 2; ortho.bottom = -h / 2; ortho.updateProjectionMatrix();
  // the reference image as a parallelogram in model space (its own registration), drawn in red
  if (Q.get('mask') !== '1') {
    const tex = await new THREE.TextureLoader().loadAsync(C.image); tex.colorSpace = THREE.SRGBColorSpace;
    const photo = Q.get('photo') === '1';   // the reference as it is (a photo), instead of its dark lines in red
    const frag = 'uniform sampler2D map; uniform float k; uniform float photo; vec4 shade(vec2 uv){ if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) return vec4(0.0); vec3 c = texture2D(map, uv).rgb; float l = dot(c, vec3(0.333)); return photo > 0.5 ? vec4(c, k) : vec4(0.9, 0.05, 0.05, (1.0 - smoothstep(0.35, 0.75, l)) * k); }\n';
    if (C.pose) {
      // an oblique photo registered by camera pose (polytrace pts3): each pixel of the view is a model point on the plane
      // x = x0 (the registration plane), projected through the photo's camera
      const { R, T: Tv, K } = C.pose, [W2, H2] = C.imageSize || [tex.image.width, tex.image.height];   // (pixel coordinates are the original image's)
      const pm = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 0.85) }, photo: { value: photo ? 1 : 0 }, R: { value: new THREE.Matrix3().set(...R) }, Tv: { value: new THREE.Vector3(...Tv) }, Kf: { value: new THREE.Vector4(K.f, K.cx, K.cy, C.xPlane ?? 0) }, sz: { value: new THREE.Vector2(W2, H2) } },
        transparent: true, depthTest: photo, depthWrite: false, side: THREE.DoubleSide,
        vertexShader: 'varying vec3 vP; void main(){ vP = (modelMatrix * vec4(position, 1.0)).xyz; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
        fragmentShader: frag + 'uniform mat3 R; uniform vec3 Tv; uniform vec4 Kf; uniform vec2 sz; varying vec3 vP; void main(){ vec3 X = vec3(Kf.w, vP.y, vP.z); vec3 c = R * X + Tv; vec2 px = vec2(Kf.x * c.x / c.z + Kf.y, Kf.x * c.y / c.z + Kf.z); gl_FragColor = shade(vec2(px.x / sz.x, 1.0 - px.y / sz.y)); }' });
      const quad = new THREE.Mesh(new THREE.PlaneGeometry(w, h), pm); quad.position.copy(ctr).addScaledVector(Vd, photo ? 20 : -20); quad.quaternion.copy(ortho.quaternion); quad.renderOrder = photo ? -1 : 99; quad.frustumCulled = false; scene.add(quad);
    } else {
    const pair = REF === 'side' ? [[C.za, C.ya], [C.zb, C.yb]] : REF === 'top' ? [[C.za, C.xa], [C.zb, C.xb]] : [[C.xa, C.ya], [C.xb, C.yb]];
    const f = sim(C.a, C.b, pair[0], pair[1], C.flip);
    const iw = tex.image.width, ih = tex.image.height, c00 = f([0, 0]), c10 = f([iw, 0]), c01 = f([0, ih]), c11 = f([iw, ih]);
    const g = new THREE.BufferGeometry(), Pp = (q, d) => P(q[0], q[1]).addScaledVector(Vd, d);
    const dz = Q.get('photo') === '1' ? 20 : -20, pts = [Pp(c00, dz), Pp(c10, dz), Pp(c01, dz), Pp(c11, dz)];
    g.setAttribute('position', new THREE.Float32BufferAttribute(pts.flatMap(p => [p.x, p.y, p.z]), 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute([0, 1, 1, 1, 0, 0, 1, 0], 2)); g.setIndex([0, 2, 1, 1, 2, 3]);
    const m = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 0.85) }, photo: { value: photo ? 1 : 0 } }, transparent: true, depthTest: false, depthWrite: false, side: THREE.DoubleSide,
      vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
      fragmentShader: frag + 'varying vec2 vUv; void main(){ gl_FragColor = shade(vUv); }' });
    const plane = new THREE.Mesh(g, m); plane.renderOrder = photo ? -1 : 99; plane.frustumCulled = false; scene.add(plane);
    if (photo) m.depthTest = true;
    }
    // the traced outline (polytrace's polylines in model metres) in green
    const L = T.lines?.[REF], lm = new THREE.LineBasicMaterial({ color: 0x00b000, depthTest: false });
    for (const set of Object.values(L || {})) for (const line of set) {
      const pts2 = line.map(q => REF === 'front' ? P(q[0], q[1]) : P(q[0], q[1])).map(p => p.addScaledVector(Vd, -25));
      const ln = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts2), lm); ln.renderOrder = 100; scene.add(ln);
      if (REF !== 'side') { const mir = new THREE.Line(new THREE.BufferGeometry().setFromPoints(line.map(q => REF === 'front' ? P(-q[0], q[1]) : P(q[0], -q[1])).map(p => p.addScaledVector(Vd, -25))), lm); mir.renderOrder = 100; if (REF === 'top') scene.add(mir); }
    }
  }
  const skip = M.maskSkip || /^(wheel|tyre|spare|glass|screen|windscreen|top|m60mount|m60|antenna|mirror|crew|driver|seat|decal|cover|bows|ring|gun)/i;
  M.group.traverse(o => { if (skip.test(o.name) || (Q.get('skip') && new RegExp(Q.get('skip')).test(o.name))) o.visible = false; });   // (&skip=regex: more parts to leave out, e.g. for an older model without maskSkip)
  M.group.traverse(o => { if (o.isMesh && o.material && !Array.isArray(o.material) && ((o.material.transparent && !(M.maskGlass || Q.get('glass') === '1')) || o.material.map)) o.visible = false; });   // glass (unless the trace's outline includes it: maskGlass) and decals
  if (M.wheels) for (const W of M.wheels) for (const k of ['corner', 'arm', 'spring']) if (W[k]) W[k].visible = false;
  if (Q.get('mask') === '1') { scene.background = new THREE.Color(0xffffff); const bm = new THREE.MeshBasicMaterial({ color: 0, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh) o.material = bm; }); }
  if (Q.get('sil') === '1') { const sm = new THREE.MeshBasicMaterial({ color: 0x5a6a90, transparent: true, opacity: 0.55, depthWrite: false }); M.group.traverse(o => { if (o.isMesh) o.material = sm; }); }
  camera = ortho;
  window.__REF = { W: C.W, H: C.H };
}
function size() { renderer.setSize(innerWidth, innerHeight); if (camera.isPerspectiveCamera) { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); } }
addEventListener('resize', size); size();
renderer.setAnimationLoop(() => renderer.render(scene, camera));
window.__T = { M, scene, camera, renderer, THREE };
