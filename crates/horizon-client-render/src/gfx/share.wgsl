// Live POV's small picture of the finished frame.

@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

// One triangle that covers all of it.
@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    let at = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), at);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4<f32> {
    // Four smooth samples take in up to four by four of the frame's pixels for one of these.
    let off = fwidth(corner.at) * 0.25;
    let sum = textureSampleLevel(frame, smooth_sampler, corner.at + vec2<f32>(-off.x, -off.y), 0.0)
        + textureSampleLevel(frame, smooth_sampler, corner.at + vec2<f32>(off.x, -off.y), 0.0)
        + textureSampleLevel(frame, smooth_sampler, corner.at + vec2<f32>(-off.x, off.y), 0.0)
        + textureSampleLevel(frame, smooth_sampler, corner.at + vec2<f32>(off.x, off.y), 0.0);
    return vec4<f32>(sum.rgb * 0.25, 1.0);
}
