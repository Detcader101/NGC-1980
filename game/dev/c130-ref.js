// C-130 blueprint preview (ngc/look-units): ?ref=side|top over the USAF T.O. three-view (docs/ngc1980/reference/c130h,
// stretched 2.9 % vertically by tools/blueprint/c130h/correct.mjs) at its calibration (side 39.57 px/m: nose px 359.5 =
// z -12.78, ground py 2501.5 = y -2.64; top, rotated nose-left: 39.64 px/m, nose px 1391.8, centre py 960), drawing lines
// in red; &sil=1 the model as a translucent silhouette; &mask=1 the airframe flat black on white for tools/blueprint/fit.mjs
// (props, gear, antennas, wire, pitots, lights, crew and decals hidden: the trace masks them too);
// ?ref= omitted: a turntable, &cam=yaw,pitch,dist,tx,ty,tz &s={animate state}.
import * as THREE from 'three';
import { buildC130Mesh } from '../js/units/air/c130model.js';
const Q = new URLSearchParams(location.search);
const renderer = new THREE.WebGLRenderer({ antialias: true }); renderer.setPixelRatio(1); document.body.prepend(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x9cc2e0);
scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6a6a60, 1.0)); const sun = new THREE.DirectionalLight(0xfff0d0, 1.2); sun.position.set(0.5, 1, 0.3); scene.add(sun);
const M = buildC130Mesh(); scene.add(M.group);
const S = Object.assign({ eng: [0, 1, 2, 3].map(() => ({ N: 0, beta: 92.5 })), gear: 1 }, Q.get('s') ? JSON.parse(Q.get('s')) : {}); M.animate(S, 0, 0);
let camera = new THREE.PerspectiveCamera(+(Q.get('fov') || 40), 1, 0.05, 3000);
const [cy, cp, cd, tx = 0, ty = 0, tz = 0] = (Q.get('cam') || '0.8,0.25,60').split(',').map(Number);
camera.position.set(Math.sin(cy) * Math.cos(cp), Math.sin(cp), Math.cos(cy) * Math.cos(cp)).multiplyScalar(cd).add(new THREE.Vector3(tx, ty, tz)); camera.lookAt(tx, ty, tz);
const REF = Q.get('ref'), REFV = {
  side: { img: 'ref/c130h-to-3view.png', W: 1797, H: 2640, map: (px, py) => [(px - 359.5) / 39.57 - 12.78, (2501.5 - py) / 39.57 - 2.64], view: [1, 0, 0], up: [0, 1, 0] },
  top: { img: 'ref/c130h-to-top.png', W: 2640, H: 1797, map: (px, py) => [(px - 1391.8) / 39.64 - 12.78, -(py - 960) / 39.64], view: [0, -1, 0], up: [1, 0, 0] },
}[REF];
if (REFV) {
  scene.background = new THREE.Color(0xf4f4ee);
  const { W, H } = REFV, [a0, b0] = REFV.map(0, 0), [a1, b1] = REFV.map(W, H);
  const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200);
  const tex = new THREE.TextureLoader().load(REFV.img); tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 0.85) } }, transparent: true, depthTest: false, depthWrite: false,
    vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'uniform sampler2D map; uniform float k; varying vec2 vUv; void main(){ float l = dot(texture2D(map, vUv).rgb, vec3(0.333)); gl_FragColor = vec4(0.9, 0.05, 0.05, (1.0 - smoothstep(0.35, 0.75, l)) * k); }' });
  const plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), mat); plane.renderOrder = 99; plane.frustumCulled = false; scene.add(plane);
  const Vd = new THREE.Vector3(...REFV.view), U = new THREE.Vector3(...REFV.up), Rt = new THREE.Vector3().crossVectors(Vd, U);
  const at = (a, b) => REF === 'side' ? new THREE.Vector3(0, b, a) : new THREE.Vector3(b, 0, a);
  const c00 = at(a0, b0), c11 = at(a1, b1), ctr = c00.clone().add(c11).multiplyScalar(0.5);
  const w = Math.abs(c11.clone().sub(c00).dot(Rt)), h = Math.abs(c11.clone().sub(c00).dot(U));
  ortho.position.copy(ctr).addScaledVector(Vd, -60); ortho.up.copy(U); ortho.lookAt(ctr);
  ortho.left = -w / 2; ortho.right = w / 2; ortho.top = h / 2; ortho.bottom = -h / 2; ortho.updateProjectionMatrix();
  plane.scale.set(w, h, 1); plane.position.copy(ctr).addScaledVector(Vd, -30); plane.quaternion.copy(ortho.quaternion);
  const dA = Rt.dot(at(a1, b0).sub(at(a0, b0))), dB = U.dot(at(a0, b0).sub(at(a0, b1)));
  tex.repeat.set(dA > 0 ? 1 : -1, dB > 0 ? 1 : -1); tex.offset.set(dA > 0 ? 0 : 1, dB > 0 ? 0 : 1); tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
  const skip = /^(prop\d|spin|spinner|spinnerAft|arm|pitch|blade|bladeTip|cuff|propDisc|mainGear\d|strut|wheel|tyre|hub|oleo|cylinder|noseGear|noseStrut|noseSteer|noseWheels|noseOleo|noseDoor|noseDoorSkin|beacon|navLight|jumpRed|jumpGreen|hfWire|jumpPlatform|airDeflector|marines|usmc|insignia|tailCode|buno|rescue|insigniaWing|insigniaWingLow|noStep|propWarning|walkway|flightDeckExterior|farBody)$/;
  const hideCol = new Set([0x16181a, 0x6d7175, 0x1b1b1b, 0x8a8e90, 0x9a9fa3, 0x7d8184, 0x8e9295, 0x2f2c29]);   // antennas, pitots, tyres, hubs, gear legs, door / hatch outlines, tailpipes
  M.group.traverse(o => { if (skip.test(o.name) || o.isLine || (o.isMesh && o.material && !Array.isArray(o.material) && o.material.color && hideCol.has(o.material.color.getHex()))) o.visible = false; });
  if (Q.get('mask') === '1') { plane.visible = false; scene.background = new THREE.Color(0xffffff); const bm = new THREE.MeshBasicMaterial({ color: 0, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh) o.material = bm; }); }
  if (Q.get('sil') === '1') { const sm = new THREE.MeshBasicMaterial({ color: 0x5a6a90, transparent: true, opacity: 0.55, depthWrite: false }); M.group.traverse(o => { if (o.isMesh) o.material = sm; }); }
  camera = ortho;
}
function size() { renderer.setSize(innerWidth, innerHeight); if (camera.isPerspectiveCamera) { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); } }
addEventListener('resize', size); size();
renderer.setAnimationLoop(() => renderer.render(scene, camera));
window.__T = { M, scene, camera, renderer, THREE };
