// The UH-1H pilot's reflex sight's reticle in its combining glass (reticle.rs): a port of game/js/hueysight.js
// `FRAG`, the collimating shader. Each fragment's view ray is turned into the aircraft's frame and compared with the
// sight line, so the pattern is fixed to the airframe at infinity, does not swim with the head and is seen only
// through the glass. The pattern in mils (FM 1-40 figs 4-1 / 4-3): a 50 mil circle, a 2.5 mil pipper, ticks at
// 10 / 20 / 30 mil above and below, bars 11-21 and 30-40 mil out each side.
//
// **Departures:** the JS writes display values with tone mapping off; here the colour goes into the engine's HDR
// picture before its tone mapping, so the lamp is given a gain (`p0.y`) that keeps it readable against a bright sky
// as a lit reticle is; the glass tint is the JS's.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

struct ReticleParams {
    // the world-to-aircraft rotation (hueysight.js `uToLocal`), its three columns
    to_local_x: vec4<f32>,
    to_local_y: vec4<f32>,
    to_local_z: vec4<f32>,
    // the sight line and its frame in the aircraft's frame (`uBore`, `uRight`, `uUp`)
    bore: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    // rgb: the lamp's colour (`uColor`), a: the lamp (`uLamp`: 0 off, else the rheostat)
    color: vec4<f32>,
    // x: the glass's tint (`uGlass`), y: the lamp's gain in the HDR picture
    p0: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> r: ReticleParams;

fn band(d: f32, w: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(w - aa, w + aa, abs(d));
}

fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32, aa: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return 1.0 - smoothstep(w - aa, w + aa, length(pa - ba * h));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_local = mat3x3<f32>(r.to_local_x.xyz, r.to_local_y.xyz, r.to_local_z.xyz);
    let d = normalize(to_local * normalize(in.world_position.xyz - view.world_position));
    let mil = 6400.0 / 6.2831853;
    // angles off the sight line
    let fwd = dot(d, r.bore.xyz);
    let p = vec2<f32>(atan2(dot(d, r.right.xyz), fwd), atan2(dot(d, r.up.xyz), fwd)) * mil;
    let aa = max(fwidth(p.x), fwidth(p.y)) * 0.8 + 0.05;
    let w = 0.85;
    let rr = length(p);
    var m = band(rr - 50.0, w, aa) + (1.0 - smoothstep(2.5 - aa, 2.5 + aa, rr));
    for (var i = 1; i <= 3; i++) {
        let v = f32(i) * 10.0;
        m += seg(p, vec2<f32>(-4.0, v), vec2<f32>(4.0, v), w, aa) + seg(p, vec2<f32>(-4.0, -v), vec2<f32>(4.0, -v), w, aa);
    }
    for (var s = -1; s <= 1; s += 2) {
        let sx = f32(s);
        m += seg(p, vec2<f32>(11.0 * sx, 0.0), vec2<f32>(21.0 * sx, 0.0), w, aa)
            + seg(p, vec2<f32>(30.0 * sx, 0.0), vec2<f32>(40.0 * sx, 0.0), w, aa);
    }
    m = clamp(m, 0.0, 1.0) * r.color.a;
#ifdef VERTEX_UVS_A
    let uv = in.uv;
#else
    let uv = vec2<f32>(0.5, 0.5);
#endif
    // the round glass
    let edge = smoothstep(0.5, 0.47, length(uv - vec2<f32>(0.5, 0.5)));
    let tint = vec3<f32>(0.55, 0.62, 0.58);
    let glass = r.p0.x;
    return vec4<f32>(tint * glass + r.color.rgb * m * r.p0.y, (glass * 0.6 + m) * edge);
}
