// MV-22B blueprint preview (ngc/look-units): ?ref=side|top|front over the V-22 three-view in the 1990 NPS thesis
// (docs/ngc1980/reference/mv22: Program Office / Bell-Boeing diagrams, measured only), drawing lines in red over the
// model; &sil=1 the model as a translucent silhouette; &mask=1 flat black on white. Each view on its own calibration
// (the figure's views differ by ~2 %): side 35.7 px/m (57 ft 4 in nose to tail, 624 px), rotor shaft px 1347, ground
// py 1288; top 36.5 px/m (the shaft spacing 84 ft 7 in - 38 ft = 14.2 m, 518 px), shafts py 629, centre px 596; front
// 35.9 px/m (the same 14.2 m, 510 px), centre px 600, ground py 1287. The drawing's shafts sit at the model's z -0.05
// (the nacelle pivots), its ground at MV22M.GROUND. Nacelles at 90 deg, rotors stopped (&s={animate state}).
import * as THREE from 'three';
import { buildMV22Mesh, MV22M } from '../js/units/air/rotary/mv22model.js';
const Q = new URLSearchParams(location.search);
const renderer = new THREE.WebGLRenderer({ antialias: true }); renderer.setPixelRatio(1); document.body.prepend(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x9cc2e0);
scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6a6a60, 1.0)); const sun = new THREE.DirectionalLight(0xfff0d0, 1.2); sun.position.set(0.5, 1, 0.3); scene.add(sun);
const M = buildMV22Mesh(); scene.add(M.group);
const S = Object.assign({ nr: 0, nac: Math.PI / 2, gear: 1, ramp: 0, run: false }, Q.get('s') ? JSON.parse(Q.get('s')) : {}); M.animate(S, 0, 0);
let camera = new THREE.PerspectiveCamera(+(Q.get('fov') || 40), 1, 0.05, 3000);
const [cy, cp, cd, tx = 0, ty = 0, tz = 0] = (Q.get('cam') || '0.8,0.25,34').split(',').map(Number);
camera.position.set(Math.sin(cy) * Math.cos(cp), Math.sin(cp), Math.cos(cy) * Math.cos(cp)).multiplyScalar(cd).add(new THREE.Vector3(tx, ty, tz)); camera.lookAt(tx, ty, tz);
const G = MV22M.GROUND, Z0 = -0.05, REF = Q.get('ref'), REFV = {
  side: { map: (px, py) => [(px - 1347) / 35.7 + Z0, (1288 - py) / 35.7 + G], at: (a, b) => new THREE.Vector3(0, b, a), view: [1, 0, 0], up: [0, 1, 0] },
  top: { map: (px, py) => [(px - 596) / -36.5, -(py - 629) / 36.5 + Z0], at: (a, b) => new THREE.Vector3(a, 0, b), view: [0, -1, 0], up: [0, 0, 1] },
  front: { map: (px, py) => [(px - 600) / -35.9, (1287 - py) / 35.9 + G], at: (a, b) => new THREE.Vector3(a, b, 0), view: [0, 0, 1], up: [0, 1, 0] },
}[REF];
if (REFV) {
  const W = 2237, H = 1436;
  scene.background = new THREE.Color(0xf4f4ee);
  const [a0, b0] = REFV.map(0, 0), [a1, b1] = REFV.map(W, H);
  const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200);
  const tex = new THREE.TextureLoader().load('ref/mv22-nps1990-3view.png'); tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 0.9) } }, transparent: true, depthTest: false, depthWrite: false,
    vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'uniform sampler2D map; uniform float k; varying vec2 vUv; void main(){ float l = dot(texture2D(map, vUv).rgb, vec3(0.333)); gl_FragColor = vec4(0.9, 0.05, 0.05, (1.0 - smoothstep(0.35, 0.75, l)) * k); }' });
  const plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), mat); plane.renderOrder = 99; plane.frustumCulled = false; scene.add(plane);
  const Vd = new THREE.Vector3(...REFV.view), U = new THREE.Vector3(...REFV.up), Rt = new THREE.Vector3().crossVectors(Vd, U);
  const c00 = REFV.at(a0, b0), c11 = REFV.at(a1, b1), ctr = c00.clone().add(c11).multiplyScalar(0.5);
  const w = Math.abs(c11.clone().sub(c00).dot(Rt)), h = Math.abs(c11.clone().sub(c00).dot(U));
  ortho.position.copy(ctr).addScaledVector(Vd, -60); ortho.up.copy(U); ortho.lookAt(ctr);
  ortho.left = -w / 2; ortho.right = w / 2; ortho.top = h / 2; ortho.bottom = -h / 2; ortho.updateProjectionMatrix();
  plane.scale.set(w, h, 1); plane.position.copy(ctr).addScaledVector(Vd, -30); plane.quaternion.copy(ortho.quaternion);
  const dA = Rt.dot(REFV.at(a1, b0).sub(REFV.at(a0, b0))), dB = U.dot(REFV.at(a0, b0).sub(REFV.at(a0, b1)));
  tex.repeat.set(dA > 0 ? 1 : -1, dB > 0 ? 1 : -1); tex.offset.set(dA > 0 ? 0 : 1, dB > 0 ? 0 : 1); tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
  M.group.traverse(o => { if (/^(disc|beacon)$/.test(o.name)) o.visible = false; });
  if (Q.get('mask') === '1') { plane.visible = false; scene.background = new THREE.Color(0xffffff); const bm = new THREE.MeshBasicMaterial({ color: 0, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh) o.material = bm; }); }
  if (Q.get('sil') === '1') { const sm = new THREE.MeshBasicMaterial({ color: 0x5a6a90, transparent: true, opacity: 0.5, depthWrite: false, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh || o.isLine) o.material = sm; }); }
  camera = ortho;
}
function size() { renderer.setSize(innerWidth, innerHeight); if (camera.isPerspectiveCamera) { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); } }
addEventListener('resize', size); size();
renderer.setAnimationLoop(() => renderer.render(scene, camera));
window.__T = { M, scene, camera, renderer, THREE };
