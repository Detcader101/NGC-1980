// What the people's vertex stages hand the people's surface (people.rs, person.wgsl): shared by person.wgsl's own
// vertex stage (a skinned, morphed or baked figure) and crew.wgsl's (the deck crew's limbs swung).
//
// The person's material channels (figgeo.js `aFig`: camouflage, Mitchell cover, skin, fold / hair; `aRM`:
// roughness, metalness; `aPaint`) travel in the mesh's TANGENT slot, which none of these meshes needs as a tangent:
// two channels a component, each as a whole number of 255ths (0 .. 1023, so values up to 4 survive), `hi * 1024 + lo`,
// exact in a 32-bit float. They are unpacked here, in the vertex stage: a packed number must not be interpolated.
// people.rs `pack` is the other half. KEEP IN STEP.
#define_import_path ngc1980::person

struct PersonVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    // figgeo.js vFig: x camouflage, y the Mitchell cover, z skin, w fold (on skin: hair)
    @location(3) fig: vec4<f32>,
    // figgeo.js vRM: x roughness, y metalness
    @location(4) rm: vec2<f32>,
    // figgeo.js vCP: the mesh's own position before skinning (the bind pose), which the patterns are glued to
    @location(5) cp: vec3<f32>,
    @location(6) @interpolate(flat) instance_index: u32,
#ifdef VISIBILITY_RANGE_DITHER
    @location(7) @interpolate(flat) visibility_range_dither: i32,
#endif
}

struct Channels {
    fig: vec4<f32>,
    rm: vec2<f32>,
    paint: f32,
}

fn unpack2(p: f32) -> vec2<f32> {
    let hi = floor(p / 1024.0);
    return vec2<f32>(hi, p - hi * 1024.0) / 255.0;
}

// the tangent slot: x = fig.xy, y = fig.zw, z = rm, w = aPaint (as it is)
fn channels(t: vec4<f32>) -> Channels {
    return Channels(vec4<f32>(unpack2(t.x), unpack2(t.y)), unpack2(t.z), t.w);
}
