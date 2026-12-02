// MQ-9 photo-fit preview (ngc/look-units): ?ref=side over the near side-on USAF photograph of an MQ-9 at Kandahar, 27 Dec
// 2009 (public domain; docs/ngc1980/reference/mq9), in grey, under the model's right side
// seen square-on (orthographic). No public dimensioned drawing exists, so the photo stands in for one: calibrated at
// 172.7 px/m on the fact sheet's 11.0 m (nose tip to spinner tip), the nose tip at px 1925 = z -5.45, the wing root's mean
// line at py 385 (of this crop) = y 0.18. A photograph has perspective: read the fit to ~0.1 m. &sil=1 the model as a
// translucent silhouette; &mask=1 flat black on white; &refa= the photo's opacity. Without ?ref a turntable (&cam=).
import * as THREE from 'three';
import { buildReaperModel } from '../js/units/air/rwmodel.js';
const Q = new URLSearchParams(location.search);
const renderer = new THREE.WebGLRenderer({ antialias: true }); renderer.setPixelRatio(1); document.body.prepend(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x9cc2e0);
scene.add(new THREE.HemisphereLight(0xdfe8f0, 0x6a6a60, 1.0)); const sun = new THREE.DirectionalLight(0xfff0d0, 1.2); sun.position.set(0.5, 1, 0.3); scene.add(sun);
const M = buildReaperModel(); scene.add(M.group); M.animate({ gear: 1, prop: 0 }, 0, 0); M.parts.ball.rotation.y = 0;
let camera = new THREE.PerspectiveCamera(+(Q.get('fov') || 40), 1, 0.05, 3000);
const [cy, cp, cd, tx = 0, ty = 0, tz = 0] = (Q.get('cam') || '0.8,0.25,24').split(',').map(Number);
camera.position.set(Math.sin(cy) * Math.cos(cp), Math.sin(cp), Math.cos(cy) * Math.cos(cp)).multiplyScalar(cd).add(new THREE.Vector3(tx, ty, tz)); camera.lookAt(tx, ty, tz);
const PXM = 172.7, REF = Q.get('ref'), REFV = {
  side: { map: (px, py) => [-5.45 + (1925 - px) / PXM, 0.18 + (385 - py) / PXM], at: (a, b) => new THREE.Vector3(0, b, a), view: [-1, 0, 0], up: [0, 1, 0] },
}[REF];
if (REFV) {
  const W = 2100, H = 760;
  scene.background = new THREE.Color(0xf4f4ee);
  const [a0, b0] = REFV.map(0, 0), [a1, b1] = REFV.map(W, H);
  const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 200);
  const tex = new THREE.TextureLoader().load('ref/mq9-side-kandahar-2009.jpg'); tex.colorSpace = THREE.SRGBColorSpace;
  const mat = new THREE.ShaderMaterial({ uniforms: { map: { value: tex }, k: { value: Number(Q.get('refa') || 1) } }, transparent: true, depthTest: false, depthWrite: false,
    vertexShader: 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'uniform sampler2D map; uniform float k; varying vec2 vUv; void main(){ vec3 c = texture2D(map, vUv).rgb; float l = dot(c, vec3(0.333)); gl_FragColor = vec4(vec3(l), k); }' });
  const plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), mat); plane.renderOrder = -1; plane.frustumCulled = false; scene.add(plane);   // the photo (greyscale) first, the model's silhouette over it
  const Vd = new THREE.Vector3(...REFV.view), U = new THREE.Vector3(...REFV.up), Rt = new THREE.Vector3().crossVectors(Vd, U);
  const c00 = REFV.at(a0, b0), c11 = REFV.at(a1, b1), ctr = c00.clone().add(c11).multiplyScalar(0.5);
  const w = Math.abs(c11.clone().sub(c00).dot(Rt)), h = Math.abs(c11.clone().sub(c00).dot(U));
  ortho.position.copy(ctr).addScaledVector(Vd, -60); ortho.up.copy(U); ortho.lookAt(ctr);
  ortho.left = -w / 2; ortho.right = w / 2; ortho.top = h / 2; ortho.bottom = -h / 2; ortho.updateProjectionMatrix();
  plane.scale.set(w, h, 1); plane.position.copy(ctr).addScaledVector(Vd, -30); plane.quaternion.copy(ortho.quaternion);
  const dA = Rt.dot(REFV.at(a1, b0).sub(REFV.at(a0, b0))), dB = U.dot(REFV.at(a0, b0).sub(REFV.at(a0, b1)));
  tex.repeat.set(dA > 0 ? 1 : -1, dB > 0 ? 1 : -1); tex.offset.set(dA > 0 ? 0 : 1, dB > 0 ? 0 : 1); tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
  M.group.traverse(o => { if (/^(propDisc|blade)$/.test(o.name)) o.visible = false; });
  if (Q.get('mask') === '1') { plane.visible = false; scene.background = new THREE.Color(0xffffff); const bm = new THREE.MeshBasicMaterial({ color: 0, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh) o.material = bm; }); }
  if (Q.get('sil') === '1') { const sm = new THREE.MeshBasicMaterial({ color: 0xe02020, transparent: true, opacity: 0.4, depthWrite: false, depthTest: false, side: THREE.DoubleSide }); M.group.traverse(o => { if (o.isMesh || o.isLine) o.material = sm; }); }
  camera = ortho;
}
function size() { renderer.setSize(innerWidth, innerHeight); if (camera.isPerspectiveCamera) { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); } }
addEventListener('resize', size); size();
renderer.setAnimationLoop(() => renderer.render(scene, camera));
window.__T = { M, scene, camera, renderer, THREE };
