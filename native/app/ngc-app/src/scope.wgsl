// The telescope's eyepiece (scope.rs, arms1): the second camera's picture seen through the ART II's eyepiece.
// Each fragment's view ray from the eye is turned into the telescope's frame (apparent tangents off the axis). From it:
//  - the picture: the image is at infinity, so it is looked up by the ray's direction, not by the place on the glass
//    (the picture does not swim when the eye moves); the camera renders the true field, which the eyepiece spreads
//    over the apparent field: uv = tan_apparent / tan(apparent half field);
//  - the field stop, the edge darkened, the picture slightly blurred and colour-fringed towards the rim;
//  - the eye box: the share of the eye's pupil the exit pupil lights for this direction (the overlap of two discs,
//    the eye's pupil carried to the exit pupil's plane along the ray: ngc_soldier::arms::Telescope::eye_box);
//  - the reticle in the second focal plane (fixed in the eye at every power): ART II's crosshair, two dots 30 in each
//    side of the vertical at the cam's range, the 1 m stadia, and the three thick posts (TC 23-14 fig. 2-17);
//  - beyond the field stop and where no light comes: the tube's dark inside.
// The colour written is the linear light the scope's camera rendered at the main camera's exposure (no tone mapping
// of its own): the main camera grades and tone-maps it with the world around it.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

struct LensParams {
    o: vec4<f32>,
    f: vec4<f32>,
    r: vec4<f32>,
    u: vec4<f32>,
    ret: vec4<f32>,
    look: vec4<f32>,
    live: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: LensParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;

const PI: f32 = 3.14159265;

// the area common to two discs of radii r1, r2 whose centres are d apart
fn overlap(d: f32, r1: f32, r2: f32) -> f32 {
    if d >= r1 + r2 {
        return 0.0;
    }
    if d <= abs(r1 - r2) {
        let r = min(r1, r2);
        return PI * r * r;
    }
    let a = acos(clamp((d * d + r1 * r1 - r2 * r2) / (2.0 * d * r1), -1.0, 1.0));
    let b = acos(clamp((d * d + r2 * r2 - r1 * r1) / (2.0 * d * r2), -1.0, 1.0));
    return r1 * r1 * (a - sin(a) * cos(a)) + r2 * r2 * (b - sin(b) * cos(b));
}

// coverage of a band |x| < w, antialiased over aa
fn band(x: f32, w: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(w - aa, w + aa, abs(x));
}

fn boxc(q: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>, aa: f32) -> f32 {
    let c = (lo + hi) * 0.5;
    let h = (hi - lo) * 0.5;
    let d = abs(q - c) - h;
    return 1.0 - smoothstep(-aa, aa, max(d.x, d.y));
}

fn pic(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let o = p.o.xyz;
    let f = p.f.xyz;
    let r = p.r.xyz;
    let u = p.u.xyz;
    let eye = view.world_position;
    let d = normalize(in.world_position.xyz - eye);
    let fz = max(dot(d, f), 1e-4);
    // the apparent direction's tangents off the axis
    let t = vec2<f32>(dot(d, r), dot(d, u)) / fz;
    let tf = p.r.w;
    let rr = length(t) / tf;                 // 0 at the centre, 1 at the field stop
    // the eye: across the axis and behind the eyepiece
    let e = eye - o;
    let dist = -dot(e, f);
    let off = vec2<f32>(dot(e, r), dot(e, u));
    let s = dist - p.o.w;
    let c = off + s * t;
    let re = p.ret.x;
    let rp = p.u.w;
    let lit = overlap(length(c), re, rp) / (PI * re * re);
    // the tube's dark inside: a faint grey that falls off from the field stop
    let dark = vec3<f32>(0.0015) * (1.0 - smoothstep(1.0, 1.6, rr));
    if p.live.x < 0.5 {
        return vec4<f32>(dark * 0.3, 1.0);
    }
    // the field stop (a sharp edge softened by a pixel and a little more: the stop is a little out of focus)
    let px = length(fwidth(t)) / tf;
    let field = 1.0 - smoothstep(1.0 - 0.012 - px, 1.0 + px, rr);
    // the picture: uv from the direction; towards the rim a blur and a colour fringe (lateral colour)
    let q = t / tf;
    let uv = vec2<f32>(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y);
    let k = rr * rr * rr * rr;
    let side = p.live.y;
    let blur = p.look.x * k / side;
    let fr = p.look.y * k;
    var col = vec3<f32>(0.0);
    let dir = select(vec2<f32>(0.0), normalize(q), rr > 1e-4);
    let off_r = vec2<f32>(dir.x, -dir.y) * fr;
    col.r = pic(uv + off_r).r;
    col.g = pic(uv).g;
    col.b = pic(uv - off_r).b;
    if blur > 1e-5 {
        let a = blur;
        let ring = pic(uv + vec2<f32>(a, 0.0)) + pic(uv - vec2<f32>(a, 0.0)) + pic(uv + vec2<f32>(0.0, a)) + pic(uv - vec2<f32>(0.0, a));
        col = mix(col, ring * 0.25, clamp(k, 0.0, 0.6));
    }
    // the edge darker (the eyepiece's own vignetting), the glass's transmission
    col = col * (1.0 - p.look.z * k) * p.look.w;
    // the reticle (second focal plane: apparent angles, fixed in the eye); dark wire and posts
    let aa = max(length(fwidth(t)), 1e-6);
    let wire = 0.00028;                         // the crosshair's apparent half width (tan)
    var ink = 0.0;
    if p.ret.y > 0.5 {
        ink = max(ink, band(t.y, wire, aa) * step(abs(t.x), tf));
        ink = max(ink, band(t.x, wire, aa) * step(abs(t.y), tf));
        let st = p.ret.z;                        // the 1 m stadia's height (ART II) / 30 in (ART I)
        let dots = p.ret.w;
        if p.ret.y > 1.5 {
            // ART II: two dots on the horizontal line, the 1 m stadia (a short vertical bar left of the centre), the
            // posts from the figure: horizontal ones from 0.45 of the field's radius out, thickness 0.075 of it; the
            // bottom one from 0.52 out, width 0.13 of it
            let dr = 0.0012;
            ink = max(ink, 1.0 - smoothstep(dr - aa, dr + aa, length(t - vec2<f32>(dots, 0.0))));
            ink = max(ink, 1.0 - smoothstep(dr - aa, dr + aa, length(t - vec2<f32>(-dots, 0.0))));
            ink = max(ink, boxc(t, vec2<f32>(-dots * 1.9 - wire * 2.0, -st * 0.5), vec2<f32>(-dots * 1.9 + wire * 2.0, st * 0.5), aa));
            let th = 0.0375 * tf;
            ink = max(ink, boxc(t, vec2<f32>(0.45 * tf, -th), vec2<f32>(1.2 * tf, th), aa));
            ink = max(ink, boxc(t, vec2<f32>(-1.2 * tf, -th), vec2<f32>(-0.45 * tf, th), aa));
            ink = max(ink, boxc(t, vec2<f32>(-0.065 * tf, -1.2 * tf), vec2<f32>(0.065 * tf, -0.52 * tf), aa));
        } else {
            // ART I: stadia 15 in above and below the horizontal, 30 in either side of the vertical
            ink = max(ink, boxc(t, vec2<f32>(-dots * 0.4, st * 0.5 - wire), vec2<f32>(dots * 0.4, st * 0.5 + wire), aa));
            ink = max(ink, boxc(t, vec2<f32>(-dots * 0.4, -st * 0.5 - wire), vec2<f32>(dots * 0.4, -st * 0.5 + wire), aa));
            ink = max(ink, boxc(t, vec2<f32>(dots - wire, -st * 0.4), vec2<f32>(dots + wire, st * 0.4), aa));
            ink = max(ink, boxc(t, vec2<f32>(-dots - wire, -st * 0.4), vec2<f32>(-dots + wire, st * 0.4), aa));
        }
    }
    col = col * (1.0 - 0.96 * ink);
    let lit_col = col * lit * field;
    return vec4<f32>(lit_col + dark * (1.0 - lit * field), 1.0);
}
