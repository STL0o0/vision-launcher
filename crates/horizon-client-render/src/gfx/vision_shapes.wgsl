// Vision's flat-coloured shapes in the world (gfx/vision_shapes.rs): camera-relative triangles
// under the world's fog. A blend mode fades towards the colour that leaves the picture as it is.

struct Globals {
    view_proj: mat4x4<f32>,
    // Spherical start and end, cylindrical start and end.
    fog: vec4<f32>,
    fog_color: vec4<f32>,
    world_warp: array<vec4<f32>, 2>,
}
@group(0) @binding(0) var<uniform> globals: Globals;

// Below 0: the fog's own colour. Otherwise the blend mode's neutral grey.
override NEUTRAL: f32 = -1.0;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) at: vec3<f32>,
}

@vertex fn vs(@location(0) at: vec3<f32>, @location(1) argb: vec4<f32>) -> Out {
    var out: Out;
    out.clip = globals.view_proj * vec4(horizon_warp(at, globals.world_warp), 1.0);
    // ARGB in a little-endian u32 reads as B, G, R, A.
    out.color = argb.zyxw;
    out.at = at;
    return out;
}

fn share(distance: f32, start: f32, end: f32) -> f32 {
    if distance <= start { return 0.0; }
    if distance >= end { return 1.0; }
    return (distance - start) / (end - start);
}

@fragment fn fs(in: Out) -> @location(0) vec4<f32> {
    let round = length(in.at);
    let tall = max(length(in.at.xz), abs(in.at.y));
    let fog = max(share(round, globals.fog.x, globals.fog.y), share(tall, globals.fog.z, globals.fog.w))
        * globals.fog_color.a;
    let into = select(globals.fog_color.rgb, vec3(NEUTRAL), NEUTRAL >= 0.0);
    return frame_stored(vec4(mix(in.color.rgb, into, fog), in.color.a));
}
