// Vision's colour correction (after ColorSaturation) and motion blur (after PolyBlur), over the
// frame before the HUD. Every pass is one triangle.
struct Params {
    // This frame's clip space to the last one's, by the camera's turn alone.
    turned: mat4x4<f32>,
    // The same with how far the camera moved.
    moved: mat4x4<f32>,
    a: vec4<f32>,
    b: vec4<f32>,
}
@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var other: texture_2d<f32>;
@group(0) @binding(2) var world: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> params: Params;
@group(0) @binding(5) var depth: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Out;
    out.clip = vec4(p * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2(p.x, 1.0 - p.y);
    return out;
}

// a: saturation, contrast, brightness, hue in radians.
@fragment fn fs_grade(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(frame, samp, in.uv, 0.0);
    var colour = (texel.rgb * params.a.z - 0.5) * params.a.y + 0.5;
    let luma = dot(colour, vec3(0.3, 0.59, 0.11));
    colour = mix(vec3(luma), colour, params.a.x);
    let axis = vec3(0.57735026);
    let c = cos(params.a.w);
    colour = colour * c + cross(axis, colour) * sin(params.a.w)
        + axis * dot(axis, colour) * (1.0 - c);
    return vec4(max(colour, vec3(0.0)), texel.a);
}

// The last frame (`prev`) shining on in this one. a: how much of it is left, the mode.
fn phosphor(now: vec3<f32>, prev: vec3<f32>) -> vec3<f32> {
    let left = clamp(params.a.x, 0.0, 0.99);
    if params.a.y < 0.5 { return max(prev * left, now); }
    if params.a.y < 1.5 { return mix(now, prev, left); }
    return mix(now, prev, max(0.0, min(0.675, left * 0.95)));
}
@fragment fn fs_phosphor(in: Out) -> @location(0) vec4<f32> {
    let now = textureSampleLevel(frame, samp, in.uv, 0.0);
    return vec4(phosphor(now.rgb, textureSampleLevel(other, samp, in.uv, 0.0).rgb), now.a);
}
// The same over the hand alone, which is what `world` doesn't have.
@fragment fn fs_hand(in: Out) -> @location(0) vec4<f32> {
    let now = textureSampleLevel(frame, samp, in.uv, 0.0);
    let behind = textureSampleLevel(world, samp, in.uv, 0.0).rgb;
    let mask = smoothstep(0.003, 0.02, length(now.rgb - behind));
    let blended = phosphor(now.rgb, textureSampleLevel(other, samp, in.uv, 0.0).rgb);
    return vec4(mix(behind, blended, mask), now.a);
}

fn noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}
// `n` samples along `velocity`, those near the pixel the strongest.
fn smear(in: Out, velocity: vec2<f32>, n: i32) -> vec4<f32> {
    let jitter = noise(in.clip.xy) - 0.5;
    var sum = vec3(0.0);
    var total = 0.0;
    for (var i = 0; i < n; i++) {
        let t = (f32(i) + 0.5 + jitter) / f32(n) - 0.5;
        let weight = 1.0 - abs(t) * 2.0;
        sum += textureSampleLevel(frame, samp, in.uv + velocity * t, 0.0).rgb * weight;
        total += weight;
    }
    let here = textureSampleLevel(frame, samp, in.uv, 0.0);
    if total <= 0.0 { return here; }
    return vec4(sum / total, here.a);
}
// a: the velocity of the whole picture, the samples.
@fragment fn fs_turn(in: Out) -> @location(0) vec4<f32> {
    return smear(in, params.a.xy, i32(params.a.z));
}
// a: the longest smear, the most samples, the velocities' unit, the frame's width; b.x its height.
@fragment fn fs_moved(in: Out) -> @location(0) vec4<f32> {
    var velocity = textureSampleLevel(other, samp, in.uv, 0.0).rg * params.a.z;
    var long = length(velocity);
    if long < params.a.z * 4.0 / 255.0 {
        return textureSampleLevel(frame, samp, in.uv, 0.0);
    }
    if long > params.a.x {
        velocity *= params.a.x / long;
        long = params.a.x;
    }
    let pixels = length(velocity * vec2(params.a.w, params.b.x));
    let wanted = min(long / max(params.a.x, 1e-6) * params.a.y, pixels);
    return smear(in, velocity, i32(clamp(wanted, 2.0, params.a.y)));
}
// How far each pixel's surface moved, eased over the last frames. a: the velocities' unit, the
// time scale, how much of this frame is taken.
@fragment fn fs_velocity(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let d = textureLoad(depth, vec2<i32>(min(in.uv * size, size - 1.0)), 0).r;
    let here = vec4(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, d, 1.0);
    // The depth is reversed: 0 is the sky, which only turns.
    var before: vec4<f32>;
    if d <= 1e-6 {
        before = params.turned * vec4(here.xy, 1e-6, 1.0);
    } else {
        before = params.moved * here;
    }
    let from_uv = vec2(before.x, -before.y) / before.w * 0.5 + 0.5;
    let velocity = clamp((in.uv - from_uv) * params.a.y / params.a.x, vec2(-1.0), vec2(1.0));
    let last = textureSampleLevel(other, samp, in.uv, 0.0).rg;
    return vec4(mix(last, velocity, params.a.z), 0.0, 1.0);
}
