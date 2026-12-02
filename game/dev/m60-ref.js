// M60A3 TTS blueprint preview (ngc/look-armor): ?ref=side|front over MS52223(AT) sheet 1 (TACOM, 1985) at its calibration,
// drawing lines in red (the per-view crops in dev/ref, resampled isotropic: side 165.04 px/m, hull front crop x 96 =
// z -3.4428, ground crop y 697.7; front 164.65 px/m, centre crop x 375, ground crop y 622.4); &sil=1 the model as a
// translucent silhouette; &mask=1 the vehicle flat black on white for tools/blueprint/fit.mjs (hidden as in the traced
// copy: the gun tube forward of the shield, the M85 barrel, antennas, decals); ?ref= omitted: a turntable,
// &cam=yaw,pitch,dist,tx,ty,tz &s={animate state}; &model=m113 for the M113A2.
import * as THREE from 'three';
import { buildM60A3Mesh } from '../js/units/armor/tankmodel.js';
const Q = new URLSearchParams(location.search);
const renderer = new THREE.WebGLRenderer({ antialias: Q.get('mask') !== '1' }); renderer.setPixelRatio(1); document.body.prepend(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x9cc2e0);
scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6a6a60, 1.0)); const sun = new THREE.DirectionalLight(0xfff0d0, 1.4); sun.position.set(-0.6, 1, -0.4); scene.add(sun);
let M;
if (Q.get('model') === 'shilka' || Q.get('model') === 'vads') { const { buildDefence } = await import('../js/units/defence/models.js'); const g = buildDefence(Q.get('model'), 1); M = { group: g, animate: () => {} }; }   // the air defence units (units/defence/models.js)
else if (Q.get('model') === 'm113base') { const b = await import('../js/units/armor/_base_m60/m113model.js'); M = b.buildM113Mesh(); }   // (uncommitted pre-blueprint copy, for the before overlays)
else if (Q.get('model') === 'm113') { const { buildM113Mesh } = await import('../js/units/armor/m113model.js'); M = buildM113Mesh({ variant: Q.get('variant') || undefined }); }
else if (Q.get("model") === "base") { const b = await import("../js/units/armor/_base_m60/tankmodel.js"); M = b.buildM60A3Mesh(); }   // (uncommitted copy of the pre-blueprint model, for the before overlays)
else M = buildM60A3Mesh();
scene.add(M.group);
const S = Object.assign({}, Q.get('s') ? JSON.parse(Q.get('s')) : {}); M.animate(S);
let camera = new THREE.PerspectiveCamera(+(Q.get('fov') || 35), 1, 0.05, 3000);
const [cy, cp, cd, tx = 0, ty = 1.4, tz = 0] = (Q.get('cam') || '-2.2,0.18,13').split(',').map(Number);
camera.position.set(Math.sin(cy) * Math.cos(cp), Math.sin(cp), Math.cos(cy) * Math.cos(cp)).multiplyScalar(cd).add(new THREE.Vector3(tx, ty, tz)); camera.lookAt(tx, ty, tz);
const REF = Q.get('ref'), REFV = {
  side: { img: 'ref/m60a3-ms52223-side.png', W: 1370, H: 744, map: (px, py) => [(px - 96) / 165.04 - 3.4428, (697.7 - py) / 165.04], view: [1, 0, 0], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(0, b, a) },
  front: { img: 'ref/m60a3-ms52223-front.png', W: 850, H: 688, map: (px, py) => [(375 - px) / 164.65, (622.4 - py) / 164.65], view: [0, 0, 1], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(a, b, 0) },
  // M113A2 (&model=m113): TM 55-2350-224-14 fig. 1-4 crops (90.04 px/m; side: wheel mid crop x 232.5, ground 236.5; rear view: centre 136.5, ground 201.5)
  m113side: { img: 'ref/m113a2-tm55-fig1-4-side.png', W: 540, H: 250, map: (px, py) => [(px - 232.5) / 90.04, (236.5 - py) / 90.04], view: [1, 0, 0], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(0, b, a) },
  m113rear: { img: 'ref/m113a2-tm55-fig1-4-rear.png', W: 320, H: 215, map: (px, py) => [(px - 136.5) / 90.04, (201.5 - py) / 90.04], view: [0, 0, -1], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(a, b, 0) },
  // ZSU-23-4 (&model=shilka): the Commons recognition graphic (35.2 px/m; wheel centre x 215.5, ground 143.5); M163 (&model=vads): TM 55 fig. 1-16 (181.1 px/m; wheel centre 764.5, ground 772)
  zsuside: { img: 'ref/zsu234-commons-graphic.gif', W: 427, H: 277, map: (px, py) => [(px - 215.5) / 35.2, (143.5 - py) / 35.2], view: [1, 0, 0], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(0, b, a) },
  m741side: { img: 'ref/m741a1-tm55-fig1-16.png', W: 2440, H: 3168, map: (px, py) => [(px - 764.5) / 181.1, (772 - py) / 181.1], view: [1, 0, 0], up: [0, 1, 0], at: (a, b) => new THREE.Vector3(0, b, a) },
}[REF];
if (REFV) {
  scene.background = new THREE.Color(0xf4f4ee);
  const { W, H, at } = REFV, [a0, b0] = REFV.map(0, 0), [a1, b1] = REFV.map(W, H);
  const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200);
  const tex = new THREE.TextureLoader().load(REFV.img); tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 0.85) } }, transparent: true, depthTest: false, depthWrite: false,
    vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'uniform sampler2D map; uniform float k; varying vec2 vUv; void main(){ float l = dot(texture2D(map, vUv).rgb, vec3(0.333)); gl_FragColor = vec4(0.9, 0.05, 0.05, (1.0 - smoothstep(0.35, 0.75, l)) * k); }' });
  const plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), mat); plane.renderOrder = 99; plane.frustumCulled = false; scene.add(plane);
  const Vd = new THREE.Vector3(...REFV.view), U = new THREE.Vector3(...REFV.up), Rt = new THREE.Vector3().crossVectors(Vd, U);
  const c00 = at(a0, b0), c11 = at(a1, b1), ctr = c00.clone().add(c11).multiplyScalar(0.5);
  const w = Math.abs(c11.clone().sub(c00).dot(Rt)), h = Math.abs(c11.clone().sub(c00).dot(U));
  ortho.position.copy(ctr).addScaledVector(Vd, -60); ortho.up.copy(U); ortho.lookAt(ctr);   // (rear view: Vd -z, the camera behind the hull)
  ortho.left = -w / 2; ortho.right = w / 2; ortho.top = h / 2; ortho.bottom = -h / 2; ortho.updateProjectionMatrix();
  plane.scale.set(w, h, 1); plane.position.copy(ctr).addScaledVector(Vd, 30); plane.quaternion.copy(ortho.quaternion);
  const dA = Rt.dot(at(a1, b0).sub(at(a0, b0))), dB = U.dot(at(a0, b0).sub(at(a0, b1)));
  tex.repeat.set(dA > 0 ? 1 : -1, dB > 0 ? 1 : -1); tex.offset.set(dA > 0 ? 0 : 1, dB > 0 ? 0 : 1); tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
  // what the traced copy whitened: the tube forward of the shield (recoil group), the M85 barrel (thin black rods), antennas, decals
  if (M.recoil) M.recoil.visible = false;
  M.group.traverse(o => { if (o.isMesh && o.material && (o.material.transparent || (o.geometry.type === 'CylinderGeometry' && o.geometry.parameters.height > 2))) o.visible = false; });
  if (M.mg50) M.mg50.traverse(o => { if (o.isMesh && o.geometry.type === 'CylinderGeometry') o.visible = false; });
  // the drawings draw the running gear filled to the ground run (wheels, arms and the track as one solid band); the model
  // has the real gaps between the dual roadwheels, so the mask fills the same band (between the outer roadwheels, from
  // the ground to the wheel tops) to measure like for like
  if (M.gear && (Q.get('mask') === '1' || Q.get('sil') === '1')) for (const G of M.gear) {
    const zs = G.wheels.map(w => w.z), r = G.wheels[0].r, x = G.def.x, hub = G.def.hubY0;
    const fill = new THREE.Mesh(new THREE.BoxGeometry(G.def.track.width, hub + r, Math.max(...zs) - Math.min(...zs)), new THREE.MeshBasicMaterial({ color: 0x5a6a90 }));
    fill.position.set(x, (hub + r) / 2, (Math.max(...zs) + Math.min(...zs)) / 2); M.group.add(fill);
    // ngc/look-armor shape pass: the drawings' tracer floods from the border, so the whole inside of the track loop (the
    // belt round the idler and sprocket too, not only between the outer roadwheels) is silhouette; fill the belt path
    const sh = new THREE.Shape(G.path.pts.map(([y, z]) => new THREE.Vector2(z, y))), loop = new THREE.Mesh(new THREE.ShapeGeometry(sh).rotateY(-Math.PI / 2).translate(x, 0, 0), new THREE.MeshBasicMaterial({ color: 0x5a6a90, side: THREE.DoubleSide }));
    M.group.add(loop);
  }
  if (Q.get('mask') === '1') { plane.visible = false; scene.background = new THREE.Color(0xffffff); const bm = new THREE.MeshBasicMaterial({ color: 0, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh || o.isInstancedMesh) o.material = bm; }); }
  if (Q.get('sil') === '1') { const sm = new THREE.MeshBasicMaterial({ color: 0x5a6a90, transparent: true, opacity: 0.55, depthWrite: false }); M.group.traverse(o => { if (o.isMesh || o.isInstancedMesh) o.material = sm; }); }
  camera = ortho;
}
function size() { if (REFV) renderer.setSize(REFV.W, REFV.H); else renderer.setSize(innerWidth, innerHeight); if (camera.isPerspectiveCamera) { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); } }
addEventListener('resize', size); size();
renderer.setAnimationLoop(() => renderer.render(scene, camera));
window.__T = { M, scene, camera, renderer, THREE };
