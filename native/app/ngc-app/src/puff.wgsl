// The effects' sprites (fxdraw.rs): smoke, dust and spray lit as translucent balls (mode 0); the additive pool's
// flames, sparks and flashes and the RenderKit's fire, ember and spark slots (mode 1); the streaks: tracers, muzzle
// flashes, ricochets, burning fragments (mode 2).
//
// A port of game/js/renderkit/fxlook.js `MIX_FS`, `ADD_FS` and `SFS` (with `POINT_VS`'s fade for a puff about to
// swallow the camera and `rkSoft`'s fade against the scene behind), and of renderkit/effects.js's particle fragment
// (the round shape torn by turbulence). **Departures:** the JS draws point sprites and lights them in display values
// with its own sun and sky constants; here each particle is a quad that fxdraw.rs turns to the camera, and the light
// is the engine's sun (its illuminance and exposure) with the JS's sky / ground tints as the ambient, so a puff sits
// in the picture beside physically lit ground. What glows (flames, sparks, flashes, streaks) is given as the JS's
// display colour, linearised, times the sun's luminance (what a white matt surface in the sun returns) times
// `GLOW`: it outshines the sunlit ground and blooms. The flashes and fires fxdraw.rs gathers light the smoke round
// them (`lp` / `lc`; the JS lights nothing). The JS's haze on a sprite (`rkAerial`) is not here: the engine's
// atmosphere is not applied to transparent things.
//
// Blending: mode 0 is alpha blended (straight alpha); modes 1 and 2 are the engine's `AlphaMode::Add`, which is the
// premultiplied blend: the shader returns the colour times its alpha, with alpha 0, and the blend then adds it.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights, globals},
    view_transformations::depth_ndc_to_view_z,
}
#ifdef DEPTH_PREPASS
#import bevy_pbr::prepass_utils::prepass_depth
#endif

struct PuffParams {
    // x: 0 = the lit pool (smoke, dust, spray), 1 = the additive layer (flames, sparks, flashes), 2 = the streaks;
    // y: 1 = the JS's look (NGC_FX_JS=1: no torn fire)
    p0: vec4<f32>,
    // the lights of flashes and fires (fxdraw.rs `lights`): world position, the radius below which they do not grow
    lp: array<vec4<f32>, 4>,
    // linear colour times luminous power (lm); 0 = off
    lc: array<vec4<f32>, 4>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> puff: PuffParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var map_s: sampler;

const PI: f32 = 3.14159265;
// what glows, against a white matt surface in the sun
const GLOW: f32 = 3.0;
// a fireball's and a fire's hot puffs (self-luminous, but opaque: they hide what is behind instead of adding to it)
const HOT: f32 = 1.8;

// fxlook.js rkHot: the colour of burning fuel vapour by heat: soot, red, orange, white-yellow
fn rk_hot(h: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.03, 0.02, 0.02), vec3<f32>(0.85, 0.14, 0.02), smoothstep(0.0, 0.35, h));
    c = mix(c, vec3<f32>(1.0, 0.5, 0.1), smoothstep(0.35, 0.7, h));
    return mix(c, vec3<f32>(1.0, 0.92, 0.62), smoothstep(0.7, 1.0, h));
}

// renderkit/glsl.js rkHash / rkNoise / rkFBM, as effects.js's fragment uses them
fn rk_hash(q: vec3<f32>) -> f32 {
    var p = fract(q * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}
fn rk_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(rk_hash(i), rk_hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
                   mix(rk_hash(i + vec3<f32>(0.0, 1.0, 0.0)), rk_hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
               mix(mix(rk_hash(i + vec3<f32>(0.0, 0.0, 1.0)), rk_hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
                   mix(rk_hash(i + vec3<f32>(0.0, 1.0, 1.0)), rk_hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y), f.z);
}
fn rk_fbm(p: vec3<f32>) -> f32 {
    return rk_noise(p) * 0.57 + rk_noise(p * 2.03 + 7.1) * 0.28 + rk_noise(p * 4.11 + 19.7) * 0.15;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let mode = puff.p0.x;
    // the sun as the engine has it: its illuminance times the exposure, as a perfectly white matt surface would
    // return it
    let sun_light = lights.directional_lights[0].color.rgb * view.exposure / PI;
    let sun_lum = dot(sun_light, vec3<f32>(0.2126, 0.7152, 0.0722));
    // every colour handed in is one of the JS's display values
    let base = pow(max(in.color.rgb, vec3<f32>(0.0)), vec3<f32>(2.2));

    if mode > 1.5 {
        // ---- a streak (fxlook.js SFS): the core goes white-hot, the glow keeps the round's colour
        // a streak a pixel or two wide samples its profile far off the core (where it is nearly nothing): as the
        // quad thins, sample toward the core row at about the profile's average strength across.
        // fxdraw.rs holds far streaks at 4.5 pixels wide (uv_b.x: how far it widened one); with this they read as a
        // thin bar of light. Not in the JS
        // (its far tracers flicker out: NGC_FX_JS=1 keeps that)
        let thin = max(clamp(fwidth(in.uv.y) * 1.2 - 0.2, 0.0, 1.0), clamp(in.uv_b.x * 1.3, 0.0, 1.0)) * (1.0 - puff.p0.y);
        let s = textureSample(map, map_s, vec2<f32>(in.uv.x, mix(in.uv.y, 0.5, thin)));
        let a = s.a * in.color.a * mix(1.0, 0.7, thin);
        if a < 0.003 {
            discard;
        }
        // (a widened far streak is its core: whitened less, it keeps the round's colour, a15-tracer400)
        let c = mix(base, vec3<f32>(1.0, 0.94, 0.79), s.r * 0.85 * (1.0 - 0.6 * thin)) * a * sun_lum * GLOW;
        return vec4<f32>(c, 0.0);
    }

    // the quad's corner (0..1, y down: the JS's gl_PointCoord), the particle's heat (or code) and size in metres
    let pc = in.uv;
    let heat = in.uv_b.x;
    let size = in.uv_b.y;
    let t = textureSample(map, map_s, pc).a;

    // the distance in front of the eye; a puff about to swallow the camera fades out
    let z = -(view.view_from_world * vec4<f32>(in.world_position.xyz, 1.0)).z;
    var fade = smoothstep(size * 0.6, size * 0.6 + 5.0, z);
    // soft against the scene: how far in front of what is behind this sprite is, over about half its size
#ifdef DEPTH_PREPASS
    let scene_z = -depth_ndc_to_view_z(prepass_depth(in.position, 0u));
    fade *= clamp((scene_z - z) / (size * 0.45 + 0.25), 0.0, 1.0);
#endif

    if mode > 0.5 {
        // ---- flames, sparks, flashes: they add their own light
        var a = t * in.color.a;
        if heat >= 0.5 {
            // a RenderKit emitter's particle: effects.js's round shape; a flame's torn by its turbulence
            let p = pc * 2.0 - 1.0;
            var shape = 1.0 - smoothstep(0.1, 1.0, length(p));
            var core = 0.0;
            if heat >= 1.5 {
                let code = heat - 2.0;
                let seed = floor(code) / 1000.0;
                let age = fract(code);
                if puff.p0.y > 0.5 {
                    shape *= smoothstep(0.18, 0.7, rk_fbm(vec3<f32>(p * 3.0 + seed * 17.0, age * 2.0)));
                } else {
                    // a tongue of flame (not in the JS, whose flames are torn round dots): wide and solid at its
                    // root, narrowing upward and torn into licks by turbulence that rises through it (the flicker);
                    // its core white-yellow while it is young and low, its tips orange-red
                    let fy = -p.y;
                    let hgt = clamp(fy * 0.5 + 0.5, 0.0, 1.0);
                    let wide = mix(1.0, 0.42, hgt);
                    let dd = length(vec2<f32>(p.x / wide, fy * 0.85 + 0.12));
                    shape = 1.0 - smoothstep(0.12, 1.0, dd);
                    let lick = rk_fbm(vec3<f32>(
                        p.x * 2.2 + seed * 17.0,
                        fy * 1.6 - globals.time * 3.4 - seed * 9.0,
                        age * 2.5 + seed * 3.0,
                    ));
                    shape *= smoothstep(0.3, 0.55, lick + 0.32 * (1.0 - hgt) - 0.08);
                    core = clamp(shape * 1.5 * (1.0 - 0.7 * age) * (1.0 - 0.45 * hgt), 0.0, 1.0);
                }
            }
            a = shape * in.color.a * fade;
            if a < 0.003 {
                discard;
            }
            let hi = max(base.r, max(base.g, base.b));
            // (28 overlapping additive flames: at more than this their roots add up to white, a14-wreck)
            let fc = mix(base, hi * vec3<f32>(1.0, 0.8, 0.45), core * 0.6) * (0.4 + 0.4 * core);
            return vec4<f32>(fc * sun_lum * GLOW * a, 0.0);
        }
        a *= fade;
        if a < 0.003 {
            discard;
        }
        return vec4<f32>(base * sun_lum * GLOW * a, 0.0);
    }

    // ---- smoke, dust, spray
    let js = puff.p0.y > 0.5;
    let q = vec2<f32>(pc.x * 2.0 - 1.0, 1.0 - pc.y * 2.0);
    let r2 = min(dot(q, q), 1.0);
    // the puff's own seed and age (fxdraw.rs `seed_normal`: the seed as the angle about z, the age as the elevation)
#ifdef VERTEX_NORMALS
    let sn = in.world_normal;
#else
    let sn = vec3<f32>(1.0, 0.0, 0.0);
#endif
    let seed = fract(atan2(sn.y, sn.x) / (2.0 * PI) + 1.0);
    let age = clamp((asin(clamp(sn.z, -1.0, 1.0)) / 1.2 + 1.0) * 0.5, 0.0, 1.0);
    // billows (not in the JS: NGC_FX_JS=1 keeps its one lumpy sprite for every puff): the puff turned by its seed and
    // its edge eaten in and pushed out by turbulence that rolls as it ages, so no two puffs and no two moments of a
    // column are the same cauliflower; the turbulence's slope bends the normal, so the billows catch the sun
    let ang = seed * 2.0 * PI;
    let qr = vec2<f32>(q.x * cos(ang) - q.y * sin(ang), q.x * sin(ang) + q.y * cos(ang));
    let nz = rk_fbm(vec3<f32>(qr * 2.4 + seed * 37.0, seed * 11.0 + age * 1.4));
    // (screen derivatives, in the uniform flow: the sprite faces the eye, so screen x / y are its own)
    let du = max(fwidth(q.x) + fwidth(q.y), 1e-5) * 0.5;
    let slope = vec2<f32>(dpdx(nz), -dpdy(nz)) / du;
    let tr = textureSample(map, map_s, vec2<f32>(qr.x * 0.5 + 0.5, 0.5 - qr.y * 0.5)).a;
    var dens = t;
    if !js {
        dens = smoothstep(0.06, 0.45, tr - (1.0 - nz) * 0.6);
    }
    var a = dens * in.color.a * fade;
    if a < 0.004 {
        discard;
    }
    // the sprite as a ball facing the eye (view space), flatter so the limbs face sideways
    var n = normalize(vec3<f32>(q, sqrt(1.0 - r2) * 0.7 + 0.1));
    if !js {
        n = normalize(n - vec3<f32>(clamp(slope * 0.3, vec2<f32>(-0.9), vec2<f32>(0.9)), 0.0));
    }
    // a soft silhouette whatever the texture does at the sprite's edge
    a *= 1.0 - smoothstep(0.7, 1.0, sqrt(r2));
    let sun_v = normalize((view.view_from_world * vec4<f32>(lights.directional_lights[0].direction_to_light, 0.0)).xyz);
    let up_v = normalize((view.view_from_world * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz);
    // a translucent ball: smoke scatters forward, so a side-lit puff is lit over most of its face (a wide wrap); the
    // native wrap is narrower, so that a column has a lit side and a shaded side
    var sun = clamp((dot(n, sun_v) + 0.75) / 1.75, 0.0, 1.0);
    if !js {
        sun = clamp((dot(n, sun_v) + 0.45) / 1.45, 0.0, 1.0);
        // looking toward the sun through a thin edge, the smoke glows (forward scattering, Henyey-Greenstein g 0.6):
        // the silver rim of a backlit column
        let mu = -sun_v.z;
        let ph = 0.64 / pow(1.36 - 1.2 * mu, 1.5);
        sun += max(ph - 1.0, 0.0) * (1.0 - dens) * 0.3;
    }
    if heat < 0.0 {
        // in the shadow of the smoke between it and the sun (fxdraw.rs self_shadow)
        sun *= 1.0 + heat;
    }
    // the sky above and the ground below (the JS's uAmbU / uAmbD), at the share of the sun the JS gives them; native:
    // a bluer sky at a larger share (the shaded side of a column is blue-grey under a clear sky, not brown) and the
    // ground's green-brown bounce below
    var amb = mix(vec3<f32>(0.36, 0.34, 0.30), vec3<f32>(0.5, 0.58, 0.72), dot(n, up_v) * 0.5 + 0.5) * 0.26;
    if !js {
        amb = mix(vec3<f32>(0.30, 0.31, 0.26), vec3<f32>(0.50, 0.62, 0.82), dot(n, up_v) * 0.5 + 0.5) * 0.46;
    }
    var light = sun_light * sun + sun_lum * amb;
    // the flashes and fires near it, wrapped as the sun is (their power spread over a sphere, as the engine's point
    // lights are: illuminance = lm / (4 pi d^2), returned by a white matt surface over pi)
    for (var k = 0u; k < 4u; k++) {
        let c = puff.lc[k].rgb;
        if dot(c, c) <= 0.0 {
            continue;
        }
        let d = puff.lp[k].xyz - in.world_position.xyz;
        let r = puff.lp[k].w;
        let e = c / (4.0 * PI * max(dot(d, d), r * r)) * view.exposure / PI;
        let l_v = normalize((view.view_from_world * vec4<f32>(d, 0.0)).xyz);
        light += e * clamp((dot(n, l_v) + 0.75) / 1.75, 0.0, 1.0);
    }
    var col = base * light;
    if heat > 0.001 {
        // a fireball: self-luminous, opaque, hotter in its lumps and at the core
        let h = heat * (0.85 + 0.4 * t) * (1.0 - 0.2 * r2);
        // torn by turbulence the hotter it is (effects.js's flame noise; each puff's own pattern from its heat, which
        // differs puff to puff and falls as it burns out): a ragged tongue of fire, not a soft glowing ball. Not in
        // the JS (its hot puffs are the smoke's round sprite)
        var hh = h;
        if js {
            let tear = smoothstep(0.22, 0.62, rk_fbm(vec3<f32>(q * 2.6 + heat * 13.0, globals.time * 1.3 + heat * 5.0)));
            a *= mix(1.0, tear, smoothstep(0.2, 0.6, heat) * (1.0 - puff.p0.y));
        } else {
            // native: the flames lick upward (the turbulence rises through the puff at 2.2 / s), torn sharper; the
            // puff hottest (yellow-orange, never white) where it is whole and darkening through red into soot at its
            // torn edges, as burning fuel does
            let fl = rk_fbm(vec3<f32>(q.x * 3.2 + seed * 19.0, q.y * 2.2 - globals.time * 2.6, seed * 7.0 + age * 3.0));
            let tear = smoothstep(0.4, 0.62, fl + 0.2 * (1.0 - r2) - 0.08);
            // a tongue: wide at its root, narrowing upward (a round puff of fire reads as a ball, a8-wreck)
            let hgt = clamp(q.y * 0.5 + 0.5, 0.0, 1.0);
            let tongue = 1.0 - smoothstep(0.35, 1.0, length(vec2<f32>(q.x / mix(1.0, 0.5, hgt), q.y * 0.85 + 0.1)));
            // (whatever its heat: a cooling puff of fire is torn as much, a14-wreck: the blob kept its round edge)
            a *= mix(1.0, tear * tongue, smoothstep(0.03, 0.2, heat));
            // (to 0.75: rk_hot's white-yellow at the engine's exposure burns white, a8-wreck)
            hh = heat * mix(0.35, 1.0, tear) * (1.0 - 0.3 * r2) * 0.75;
        }
        col = mix(col, rk_hot(hh) * sun_lum * select(1.25, HOT, js), smoothstep(0.1, 0.45, hh));
        a = min(1.0, a * (1.0 + 0.5 * heat));
    }
    return vec4<f32>(col, a);
}
