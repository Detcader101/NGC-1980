// The clouds (clouds.rs): a slab of cumulus between 1,650 and 2,400 m, marched along each ray of the sky.
//
// A port of game/js/renderkit/atmosphere.js: `rkCov`, `rkCloudD` (a flat base, a domed top whose height follows the
// coverage, cauliflower tops and ragged sides from the detail octave), `rkClouds` (28 jittered steps, finer near the
// eye; one tap towards the sun for lit tops and shaded bases; a silver lining towards the sun; haze by `rkOD`) and
// the clear-sky colour `rkSkyBase` that the haze fades a far cloud into.
//
// **Departures.** The JS draws the clouds inside its own sky dome, in display values. Here the sky is the engine's
// atmosphere, and the clouds are a shell round the camera drawn over it (premultiplied), so: the JS's display colours
// are turned to linear and scaled by the engine's sun (its illuminance and exposure), with a cloud top as white as a
// sunlit matt white surface; the horizon colour the haze fades into is this file's guess at the engine's sky near
// the horizon, not the JS's fog colour; the wind's offset comes from the engine's clock (it wraps each hour: the
// field jumps then). Not here: the cloud floor seen from above (a jet over the tops), the clouds in the sea's
// reflection (`rkCloudRefl`), the weather (the coverage is the JS's fair-weather 0.42 and does not change), and the
// clouds' shadows on the ground (`rkCloudShade`).

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights, globals},
}

struct CloudParams {
    // coverage, grey (0 fair .. 1 storm), 1 = look step 16 (the clouds shade themselves: see `sun_depth`), unused
    p0: vec4<f32>,
    // the slab's base (m), its thickness (m), the noise's tile (m), unused
    p1: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> cloud: CloudParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cloud_t: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var cloud_s: sampler;

const STEPS: i32 = 28;
// atmosphere.js ATMO.wind (m/s) and HAZE: density, 1 / scale height; the zenith and the sun's colour (display)
const WIND: vec2<f32> = vec2<f32>(5.5, 2.2);
const HAZE: vec2<f32> = vec2<f32>(0.001, 0.003125);
const ZENITH: vec3<f32> = vec3<f32>(0.39, 0.55, 0.86);
const SUN_C: vec3<f32> = vec3<f32>(1.0, 0.94, 0.82);
// (a guess at the sky just over the horizon, display: the JS passes its fog colour)
const HORIZON: vec3<f32> = vec3<f32>(0.74, 0.82, 0.92);
// step 16: a cloud's own shade, lit by the sky alone (display: about a third of a sunlit top in light)
const SKY_LIT: vec3<f32> = vec3<f32>(0.56, 0.61, 0.70);

fn wind_offset() -> vec2<f32> {
    return WIND * globals.time;
}

// rkCov: 0..1 column strength
fn cov_at(xz: vec2<f32>) -> f32 {
    let n = textureSampleLevel(cloud_t, cloud_s, (xz + wind_offset()) / cloud.p1.z, 0.0).r;
    return smoothstep(1.0 - cloud.p0.x, 1.0 - cloud.p0.x + 0.3, n);
}

// rkCloudD: the density at a point (`lod`: the detail octave's mip, by the distance)
fn density(p: vec3<f32>, lod: f32) -> f32 {
    let h = (p.y - cloud.p1.x) / cloud.p1.y;
    if h < 0.0 || h > 1.0 {
        return 0.0;
    }
    let uv = (p.xz + wind_offset()) / cloud.p1.z;
    let n = textureSampleLevel(cloud_t, cloud_s, uv, 0.0);
    let cov = smoothstep(1.0 - cloud.p0.x, 1.0 - cloud.p0.x + 0.35, n.r);
    if cov <= 0.0 {
        return 0.0;
    }
    var top = cov * (0.5 + 0.5 * n.b);
    // cauliflower tops, ragged sides
    let dn = textureSampleLevel(cloud_t, cloud_s, uv * 5.3 + vec2<f32>(0.37, 0.11), lod);
    top += (dn.b - 0.5) * 0.24 * cov;
    let side = (dn.g - 0.5) * 0.2;
    return smoothstep(0.0, 0.2, top - h + side) * smoothstep(0.0, 0.07, h) * (0.45 + 0.55 * cov);
}

// The density without the detail octave (one sample): what the taps towards the sun use.
fn density_coarse(p: vec3<f32>) -> f32 {
    let h = (p.y - cloud.p1.x) / cloud.p1.y;
    if h < 0.0 || h > 1.0 {
        return 0.0;
    }
    let n = textureSampleLevel(cloud_t, cloud_s, (p.xz + wind_offset()) / cloud.p1.z, 0.0);
    let cov = smoothstep(1.0 - cloud.p0.x, 1.0 - cloud.p0.x + 0.35, n.r);
    if cov <= 0.0 {
        return 0.0;
    }
    return smoothstep(0.0, 0.2, cov * (0.5 + 0.5 * n.b) - h) * smoothstep(0.0, 0.07, h) * (0.45 + 0.55 * cov);
}

// Look step 16 (not the JS's): how much cloud lies between a point and the sun, as an optical depth. Two taps,
// each standing for a stretch of the way (the first 220 m, the next 420 m), with the extinction the march itself
// uses. The JS takes one tap 120 m off, with the detail octave, and so shades only a cloud's skin: a cumulus 700 m
// deep stays white all through. Two taps without the detail read the texture as often as that one tap did.
fn sun_depth(p: vec3<f32>, sun: vec3<f32>) -> f32 {
    return (density_coarse(p + sun * 110.0) * 220.0 + density_coarse(p + sun * 430.0) * 420.0) * 0.011;
}

// rkOD: the haze's optical depth along d metres from height y0 rising dy (closed form)
fn rk_od(y0: f32, dy: f32, d: f32) -> f32 {
    let b = HAZE.y;
    let a = max(y0, 0.0);
    let e0 = exp(-b * a);
    let y1 = max(y0 + dy, 0.0);
    let q = b * (y1 - a);
    if abs(q) < 1e-3 {
        return HAZE.x * d * e0 * (1.0 - 0.5 * q);
    }
    return HAZE.x * d * (e0 - exp(-b * y1)) / q;
}

// rkSkyBase: the clear sky along v (display): the gradient, the milky band over the horizon, forward scatter round
// the sun
fn sky_base(v: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let y = max(v.y, 0.0);
    let mu = max(dot(v, sun), 0.0);
    let mu2 = mu * mu;
    let mu4 = mu2 * mu2;
    let mu8 = mu4 * mu4;
    var mu32 = mu8 * mu8;
    mu32 *= mu32;
    var c = mix(HORIZON, ZENITH, sqrt(smoothstep(0.0, 1.0, y)));
    c = mix(c, HORIZON * 1.03 + 0.02, exp(-y * 28.0) * 0.35);
    return c + SUN_C * (0.05 * mu4 + 0.10 * mu8 * (1.0 - y * 0.5) + 0.22 * mu32 * mu8);
}

// rkClouds: the cloud's colour along the ray from c towards v (display, premultiplied) and its alpha
fn clouds(c: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, sun: vec3<f32>) -> vec4<f32> {
    let base = cloud.p1.x;
    let top_y = base + cloud.p1.y;
    var t0: f32;
    var t1: f32;
    if c.y < base {
        if v.y <= 0.004 {
            return vec4<f32>(0.0);
        }
        t0 = (base - c.y) / v.y;
        t1 = (top_y - c.y) / v.y;
    } else if c.y > top_y {
        if v.y >= -0.004 {
            return vec4<f32>(0.0);
        }
        t0 = (top_y - c.y) / v.y;
        t1 = (base - c.y) / v.y;
    } else {
        t0 = 0.0;
        if v.y > 0.004 {
            t1 = (top_y - c.y) / v.y;
        } else if v.y < -0.004 {
            t1 = (base - c.y) / v.y;
        } else {
            t1 = 6000.0;
        }
    }
    t1 = min(t1, t0 + 3200.0);
    if t0 > 34000.0 || t1 <= t0 {
        return vec4<f32>(0.0);
    }
    // a short crossing (looking up from below, down from above) that finds no column at its ends and middle is
    // clear sky
    let pa = c + v * t0;
    let pb = c + v * t1;
    if length(pb.xz - pa.xz) < 900.0 && cov_at(pa.xz) + cov_at(pb.xz) + cov_at((pa.xz + pb.xz) * 0.5) <= 0.0 {
        return vec4<f32>(0.0);
    }
    // a per-pixel jitter of the steps (white: no structured hatching)
    var q = fract(vec3<f32>(frag.x, frag.y, frag.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    let len = t1 - t0;
    let j = 0.5 + (fract((q.x + q.y) * q.z) - 0.5) * 0.7;
    var tr = 1.0;
    var tw = 0.0;
    var ws = 0.0;
    var acc = vec3<f32>(0.0);
    let grey = cloud.p0.y;
    let top = SUN_C * mix(1.05, 0.8, grey);
    let shade = mix(vec3<f32>(0.66, 0.7, 0.76), ZENITH, 0.18) * mix(1.0, 0.66, grey);
    let mu = max(dot(v, sun), 0.0);
    let silver = pow(mu, 8.0) * 0.3;
    for (var i = 0; i < STEPS; i++) {
        let s = (f32(i) + j) / f32(STEPS);
        // finer steps near the eye
        let t = t0 + len * s * (0.4 + 0.6 * s);
        let dt = len * (0.4 + 1.2 * s) / f32(STEPS);
        let p = c + v * t;
        // the detail octave's mip: its texel is 8 m, a pixel about a thousandth of the distance
        let lod = clamp(log2(max(t * 0.001 / 8.1, 1.0)), 0.0, 5.0);
        let d = density(p, lod);
        if d > 0.002 {
            let h = clamp((p.y - base) / cloud.p1.y, 0.0, 1.0);
            // one tap towards the sun: lit tops, shaded bases
            var sc: vec3<f32>;
            if cloud.p0.z > 0.5 {
                // step 16: Beer's law along the way to the sun, with a floor for the light that reaches the inside by
                // many scatterings (without it a deep cloud is slate); what the sun does not reach is lit by the
                // sky, less at the base than at the top
                let od = sun_depth(p, sun) + d * 0.5;
                let lit = max(exp(-od), 0.3 * exp(-od * 0.22));
                let sky = SKY_LIT * mix(0.74, 1.0, h) * mix(1.0, 0.7, grey);
                sc = mix(sky, top, lit) + top * silver * (1.0 - d);
            } else {
                let lit = exp(-density(p + sun * 120.0, lod) * 1.8);
                sc = mix(shade * mix(0.8, 1.0, h), top, lit * (0.3 + 0.7 * h)) + top * silver * (1.0 - d);
            }
            let a = 1.0 - exp(-d * min(dt, 300.0) * 0.011);
            acc += tr * a * sc;
            tw += tr * a * t;
            ws += tr * a;
            tr *= 1.0 - a;
            if tr < 0.03 {
                break;
            }
        }
    }
    if ws <= 0.0 {
        return vec4<f32>(0.0);
    }
    let tm = tw / ws;
    let through = exp(-rk_od(c.y, v.y * tm, tm) * 0.95);
    let alpha = (1.0 - tr) * (1.0 - smoothstep(20000.0, 32000.0, tm));
    let col = acc / max(1.0 - tr, 1e-3);
    return vec4<f32>((col * through + sky_base(v, sun) * (1.0 - through)) * alpha, alpha);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position;
    let v = normalize(in.world_position.xyz - eye);
    let sun = normalize(lights.directional_lights[0].direction_to_light);
    let c = clouds(eye, v, in.position.xy, sun);
    if c.a <= 0.0 {
        discard;
    }
    // display to linear, then to the scene's light: a display white is a sunlit matt white surface
    let sun_light = lights.directional_lights[0].color.rgb * view.exposure / 3.14159265;
    let sun_lum = dot(sun_light, vec3<f32>(0.2126, 0.7152, 0.0722));
    // (premultiplied: un-premultiply before the power, and back)
    let disp = c.rgb / c.a;
    let lin = pow(max(disp, vec3<f32>(0.0)), vec3<f32>(2.2)) * sun_lum * 0.8;
    return vec4<f32>(lin * c.a, c.a);
}
