// RENDERKIT fx (ngc/look-fx): the look of fire, smoke, explosions, tracers and muzzle flashes. Only used by fx.js when
// RK.on('fx'); with ?rk=0 fx.js builds its classic shaders and none of this runs (pixel-identical classic build).
//
// What is here:
// - the lit point-sprite shaders for the fx.js pools: smoke / dust sprites are shaded as translucent balls (a normal from
//   the point coordinate, a wrapped sun term + a sky / ground hemisphere), so a column is bright on the sun side and in
//   shadow on the far side; a per-particle HEAT value turns the same sprite into a self-luminous fireball (white-yellow
//   core through orange and red to soot) that rolls into smoke as the heat decays, and its hot core is what the post's
//   bloom threshold picks up; the sky's aerial perspective (rkAerial, the same function as the fog chunk) replaces the
//   one-colour fog mix when the sky area is on; soft depth against the previous frame's scene depth (the post target's
//   depth texture) so sprites no longer cut into the ground;
// - Streaks: one instanced draw of oriented quads (tracers as light-emitting streaks with a glow, muzzle flashes, ricochet
//   sparks, burning fragments) with a generated atlas;
// - WEAPON: explosion presets by weapon (M16 round, 20 mm, 105 mm, Mk 82, SAM warhead, a fuel tank, a vehicle wreck).
import * as THREE from 'three';
import { RK_HAZE_GLSL, HAZE } from './atmosphere.js';

// rkOD / rkSkyBase / rkAerial only (the far land / far sea parts need the terrain's textures)
const HAZE_GLSL = RK_HAZE_GLSL.split('vec3 rkFarSeaCol')[0];

// uniforms every fx shader shares (the HAZE arrays are the same Float32Arrays atmosphere.js updates each frame)
export function lookUniforms() {
  return {
    rkHaze: { value: HAZE.haze }, rkHazeSun: { value: HAZE.sun }, rkHazeSea: { value: HAZE.sea }, rkHazeZen: { value: HAZE.zenith }, rkHazeSunC: { value: HAZE.sunCol },
    uSunW: { value: new THREE.Vector3(0.4, 0.8, 0.24) }, uSunC: { value: new THREE.Vector3(1, 0.94, 0.82) },
    uAmbU: { value: new THREE.Vector3(0.5, 0.58, 0.72) }, uAmbD: { value: new THREE.Vector3(0.36, 0.34, 0.3) },
    uDepth: { value: null }, uDepthOn: { value: 0 }, uNear: { value: 0.5 }, uFar: { value: 1000 }, uRes: { value: new THREE.Vector2(1, 1) }, uCheap: { value: 0 },
  };
}

export const POINT_VS = /* glsl */`
attribute float aSize; attribute vec4 aCol; attribute float aHeat;
varying vec4 vCol; varying float vFog, vHeat, vZ, vSz; varying vec3 vRay, vSunV, vUpV;
uniform float uScale, uFogNear, uFogFar; uniform vec3 uSunW;
void main(){
  vCol=aCol; vHeat=aHeat; vec4 wp=modelMatrix*vec4(position,1.); vec4 mv=viewMatrix*wp; gl_Position=projectionMatrix*mv;
  vSunV=(viewMatrix*vec4(uSunW,0.)).xyz; vUpV=(viewMatrix*vec4(0.,1.,0.,0.)).xyz;   // the sun and the world's up in view space (the sprite normal lives there), whatever camera draws this
  float z=-mv.z, near=smoothstep(aSize*.6,aSize*.6+5.,z);   // fade out puffs about to swallow the camera
  vCol.a*=near; gl_PointSize=near<.01?0.:min(aSize*uScale/max(z,.1),500.); vFog=smoothstep(uFogNear,uFogFar,z);
  vRay=wp.xyz-cameraPosition; vZ=z; vSz=aSize;
}`;

const SOFT = /* glsl */`
uniform sampler2D uDepth; uniform float uDepthOn, uNear, uFar; uniform vec2 uRes;
float rkSoft(float z, float sz){   // 0..1: how far in front of the scene this sprite is, over about half its size
  if(uDepthOn<.5) return 1.;
  float d=texture2D(uDepth,gl_FragCoord.xy/uRes).x; float sc=uNear*uFar/(uFar-(uFar-uNear)*d);
  return clamp((sc-z)/(sz*.45+.25),0.,1.);
}`;

// smoke / dust / spray (normal blending): lit, hot or sooty, hazed
export const MIX_FS = /* glsl */`
uniform sampler2D map; uniform vec3 uFogCol, uSunC, uAmbU, uAmbD; uniform float uCheap;
varying vec4 vCol; varying float vFog, vHeat, vZ, vSz; varying vec3 vRay, vSunV, vUpV;
${HAZE_GLSL}
${SOFT}
vec3 rkHot(float h){   // the colour of burning fuel vapour by heat: soot, red, orange, white-yellow
  vec3 c=mix(vec3(.03,.02,.02),vec3(.85,.14,.02),smoothstep(0.,.35,h));
  c=mix(c,vec3(1.,.5,.1),smoothstep(.35,.7,h));
  return mix(c,vec3(1.,.92,.62),smoothstep(.7,1.,h));
}
void main(){
  float t=texture2D(map,gl_PointCoord).a, a=t*vCol.a; if(a<.004) discard;
  vec2 q=vec2(gl_PointCoord.x*2.-1.,1.-gl_PointCoord.y*2.); float r2=min(dot(q,q),1.);
  vec3 n=normalize(vec3(q,sqrt(1.-r2)*.7+.1));   // the sprite as a ball facing the eye (view space); flatter so the limbs face sideways
  a*=1.-smoothstep(.7,1.,sqrt(r2));   // soft silhouette whatever the texture does at the sprite edge
  // a translucent ball: wrapped sun term (light leaks a little round the limb) + sky above / ground below
  // smoke scatters forward: a side-lit puff is lit over most of its face, not only at the limb (a solid-ball term left a
  // sun at 90 deg to the view lighting only the fading edge: run 17-08-18 lit-puff). Wide wrap: the gradient spans the ball.
  float sun=clamp((dot(n,normalize(vSunV))+.75)/1.75,0.,1.);
  // display-referred: the sunlit side of grey smoke reads ~0.65-0.8, the shadow side ~0.1-0.15
  vec3 light=mix(uAmbD,uAmbU,dot(n,normalize(vUpV))*.5+.5)*.5+uSunC*sun*1.9;
  vec3 col=vCol.rgb*light;
  if(vHeat>.001){   // a fireball: self-luminous, opaque, hotter in its lumps and at the core
    float h=vHeat*(.85+.4*t)*(1.-.2*r2);
    col=mix(col,rkHot(h),smoothstep(.1,.45,h)); a=min(1.,a*(1.+.5*vHeat));   // below ~0.3 heat the puff shows its lit smoke colour (no black phase on the way from red to grey)
  }
  a*=rkSoft(vZ,vSz);
  if(uCheap<.5 && rkHaze.z>.5) col=rkAerial(col,vRay,uFogCol);   // the sky's aerial perspective, the same function as the fog chunk
  else { col=mix(col,uFogCol,vFog); a*=1.-vFog*.7; }
  gl_FragColor=vec4(col,a);
}`;

// flames, sparks, flashes (additive): extinction only (the in-scatter is already in what is behind), soft against the scene
export const ADD_FS = /* glsl */`
uniform sampler2D map; uniform float uCheap;
varying vec4 vCol; varying float vFog, vHeat, vZ, vSz; varying vec3 vRay;
${HAZE_GLSL}
${SOFT}
void main(){
  float a=texture2D(map,gl_PointCoord).a*vCol.a; if(a<.003) discard;
  a*=rkSoft(vZ,vSz);
  vec3 c=vCol.rgb*a;
  if(uCheap<.5 && rkHaze.z>.5){ float d=length(vRay); c*=exp(-rkOD(cameraPosition.y,vRay.y,d)*vec3(.80,.95,1.16)); }
  else c*=1.-vFog;
  gl_FragColor=vec4(c,1.);
}`;

// ------------------------------------------------------------------------------------------- streaks
// One instanced draw: quads stretched from a tail to a head along a direction, billboarded about that axis (a tracer, a
// ricochet spark, a burning fragment), or a camera-facing star (a muzzle flash). Additive. Atlas 2 x 1: tile 0 the
// streak (a thin white-hot core with a wider soft glow, bright at the head fading to the tail), tile 1 the star.
function streakAtlas() {
  const W = 512, H = 128, c = document.createElement('canvas'); c.width = W; c.height = H; const x = c.getContext('2d');
  const img = x.createImageData(W, H), d = img.data;
  for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
    const k = (j * W + i) * 4, dy = (j - H / 2) / (H / 2);
    let r = 0, a = 0;
    if (i < W / 2) {   // streak: u = 0 tail, u = 1 head
      const u = i / (W / 2 - 1), along = Math.pow(u, 1.6) * (1 - Math.pow(Math.max(0, (u - 0.9) / 0.1), 2));
      const core = Math.exp(-(dy * dy) * 140), glow = Math.exp(-(dy * dy) * 7);
      r = core * along; a = Math.min(1, (glow * 0.55 + core) * along);
    } else {   // star: a soft disc with 6 spikes
      const u = (i - W / 2) / (W / 2 - 1) * 2 - 1, rr = Math.hypot(u, dy), an = Math.atan2(dy, u);
      const spikes = Math.pow(Math.abs(Math.cos(an * 3)), 14) * Math.exp(-rr * 3) + Math.pow(Math.abs(Math.sin(an * 2 + 0.4)), 24) * Math.exp(-rr * 4) * 0.6;
      const disc = Math.exp(-rr * rr * 18);
      r = Math.min(1, disc * 1.2); a = Math.min(1, disc + spikes * 0.9 + Math.exp(-rr * rr * 5) * 0.25);
    }
    d[k] = Math.round(255 * Math.min(1, r)); d[k + 1] = d[k + 2] = 255; d[k + 3] = Math.round(255 * Math.min(1, a));
  }
  x.putImageData(img, 0, 0);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.NoColorSpace; t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping; return t;
}
const SVS = /* glsl */`
attribute vec3 aP; attribute vec4 aD; attribute vec4 aCol; attribute float aW;   // aD.xyz: tail -> head (metres), aD.w: tile
varying vec2 vUv; varying vec4 vCol; varying float vFog, vCore; varying vec3 vRay;
uniform float uFogNear, uFogFar;
void main(){
  vCol=aCol; float tile=aD.w;
  vec3 head=aP, dir=aD.xyz; float L=length(dir);
  vec3 view=normalize(cameraPosition-head);
  vec3 p;
  if(tile<.5){   // streak: x along the axis (uv.x 0 tail .. 1 head), y across, facing the eye
    vec3 ax=L>1e-4?dir/L:vec3(0.,1.,0.); vec3 side=cross(ax,view); float sl=length(side); side=sl>1e-4?side/sl:vec3(1.,0.,0.);
    p=head-dir*(1.-uv.x)+side*aW*(uv.y-.5);
  } else {   // star: camera-facing square of side aW
    vec3 up=abs(view.y)<.99?vec3(0.,1.,0.):vec3(1.,0.,0.); vec3 rt=normalize(cross(up,view)); vec3 u2=cross(view,rt);
    p=head+rt*aW*(uv.x-.5)+u2*aW*(uv.y-.5);
  }
  vUv=vec2(uv.x*.5+tile*.5,uv.y);
  vec4 mv=viewMatrix*vec4(p,1.); gl_Position=projectionMatrix*mv; vFog=smoothstep(uFogNear,uFogFar,-mv.z); vRay=p-cameraPosition;
}`;
const SFS = /* glsl */`
uniform sampler2D map; uniform float uCheap;
varying vec2 vUv; varying vec4 vCol; varying float vFog; varying vec3 vRay;
${HAZE_GLSL}
void main(){
  vec4 s=texture2D(map,vUv); float a=s.a*vCol.a; if(a<.003) discard;
  vec3 c=mix(vCol.rgb,vec3(1.,.97,.9),s.r*.85)*a;   // the core goes white-hot, the glow keeps the round's colour
  if(uCheap<.5 && rkHaze.z>.5){ float d=length(vRay); c*=exp(-rkOD(cameraPosition.y,vRay.y,d)*vec3(.80,.95,1.16)); }
  else c*=1.-vFog;
  gl_FragColor=vec4(c,1.);
}`;
export class Streaks {
  constructor(scene, max, shared) {
    this.max = max; this.n = 0;
    this.p = new Float32Array(max * 3); this.d = new Float32Array(max * 4); this.col = new Float32Array(max * 4); this.w = new Float32Array(max);
    this.v = new Float32Array(max * 3); this.life = new Float32Array(max); this.L = new Float32Array(max); this.a0 = new Float32Array(max); this.grav = new Float32Array(max); this.fade = new Float32Array(max);
    const base = new THREE.PlaneGeometry(1, 1), g = this.geo = new THREE.InstancedBufferGeometry();
    g.index = base.index.clone(); g.setAttribute('uv', base.getAttribute('uv').clone()); g.setAttribute('position', base.getAttribute('position').clone()); base.dispose();
    const att = (arr, n) => { const a = new THREE.InstancedBufferAttribute(arr, n); a.setUsage(THREE.DynamicDrawUsage); return a; };
    g.setAttribute('aP', att(this.p, 3)); g.setAttribute('aD', att(this.d, 4)); g.setAttribute('aCol', att(this.col, 4)); g.setAttribute('aW', att(this.w, 1));
    g.instanceCount = 0;
    this.uni = { ...shared, map: { value: streakAtlas() }, uFogNear: { value: 125 }, uFogFar: { value: 250 } };
    this.obj = new THREE.Mesh(g, new THREE.ShaderMaterial({ name: 'RenderKit/fx-streaks', uniforms: this.uni, vertexShader: SVS, fragmentShader: SFS, transparent: true, depthWrite: false,
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, side: THREE.DoubleSide }));
    this.obj.frustumCulled = false; this.obj.renderOrder = 4; scene.add(this.obj);
  }
  // head x,y,z; tail offset dx,dy,dz (head - tail); width; colour; alpha; life (s); tile 0 streak / 1 star;
  // vx,vy,vz: the head's velocity (sparks); grav; fade: 1 = alpha falls linearly over the life, 0 = constant
  spawn(x, y, z, dx, dy, dz, w, r, g, b, a, life, tile = 0, vx = 0, vy = 0, vz = 0, grav = 0, fade = 1) {
    const i = this.n < this.max ? this.n++ : (Math.random() * this.max) | 0, i3 = i * 3, i4 = i * 4;
    this.p[i3] = x; this.p[i3 + 1] = y; this.p[i3 + 2] = z; this.d[i4] = dx; this.d[i4 + 1] = dy; this.d[i4 + 2] = dz; this.d[i4 + 3] = tile;
    this.col[i4] = r; this.col[i4 + 1] = g; this.col[i4 + 2] = b; this.col[i4 + 3] = a; this.w[i] = w;
    this.v[i3] = vx; this.v[i3 + 1] = vy; this.v[i3 + 2] = vz; this.life[i] = this.L[i] = life; this.a0[i] = a; this.grav[i] = grav; this.fade[i] = fade;
  }
  update(dt) {
    const { p, v } = this;
    for (let i = this.n - 1; i >= 0; i--) {
      this.life[i] -= dt;
      if (this.life[i] <= 0) { this.kill(i); continue; }
      const i3 = i * 3, i4 = i * 4;
      if (this.grav[i] !== 0 || v[i3] !== 0 || v[i3 + 1] !== 0 || v[i3 + 2] !== 0) {
        v[i3 + 1] -= this.grav[i] * dt; p[i3] += v[i3] * dt; p[i3 + 1] += v[i3 + 1] * dt; p[i3 + 2] += v[i3 + 2] * dt;
        const sp = Math.hypot(v[i3], v[i3 + 1], v[i3 + 2]);   // a moving spark's tail follows its velocity
        if (sp > 1e-3) { const L = Math.hypot(this.d[i4], this.d[i4 + 1], this.d[i4 + 2]) / sp; this.d[i4] = v[i3] * L; this.d[i4 + 1] = v[i3 + 1] * L; this.d[i4 + 2] = v[i3 + 2] * L; }
      }
      const t = 1 - this.life[i] / this.L[i];
      this.col[i4 + 3] = this.a0[i] * (1 - t * this.fade[i]);
    }
    this.geo.instanceCount = this.n;
    for (const k of ['aP', 'aD', 'aCol', 'aW']) this.geo.attributes[k].needsUpdate = true;
  }
  kill(i) {
    const j = --this.n; if (i === j) return;
    for (let k = 0; k < 3; k++) { this.p[i * 3 + k] = this.p[j * 3 + k]; this.v[i * 3 + k] = this.v[j * 3 + k]; }
    for (let k = 0; k < 4; k++) { this.d[i * 4 + k] = this.d[j * 4 + k]; this.col[i * 4 + k] = this.col[j * 4 + k]; }
    for (const A of [this.w, this.life, this.L, this.a0, this.grav, this.fade]) A[i] = A[j];
  }
  clear() { this.n = 0; this.geo.instanceCount = 0; }
}

// ------------------------------------------------------------------------------------------- weapons
// explosion presets (s: the fx.explode scale; the rest are its options). References: 1980 gun-camera and news film: a
// small round's impact is a puff of dust and a spark, a 105 mm HE round a sharp flash and a dirt column, a Mk 82 a
// white flash, an orange fireball for under a second rolling into a black and brown column with a dust skirt, a SAM a
// dark airburst with a brief flash and fragments, a fuel tank an orange, sooty, slow fireball that keeps burning.
export const WEAPON = Object.freeze({
  m16: { s: 0.25, debris: 0, crater: 0.5, shake: 0 },
  cannon20: { s: 0.55, debris: 1, crater: 1.2, shake: 0.2 },
  shell105: { s: 2.4, debris: 5, crater: 3, fire: 0, dust: 1.6, heat: 0.75 },
  mk82: { s: 2.8, debris: 8, crater: 3.6, fire: 20, dust: 2.2, heat: 1 },
  sam: { s: 2.2, debris: 3, air: true, heat: 0.6, soot: 0.8 },
  fuel: { s: 2.6, fire: 120, debris: 6, heat: 1.1, soot: 1.6, slow: true },
  wreck: { s: 1.6, fire: 70, debris: 10, heat: 0.9, soot: 1.2 },
});
