#version 330
#extension GL_ARB_separate_shader_objects : require

uniform sampler2D InSampler;

layout(location = 0) in vec2 texCoord;

// Saturation, contrast, brightness, and the hue's turn in radians.
layout(std140) uniform HorizonModEffect {
    vec4 Cue;
};

layout(location = 0) out vec4 fragColor;

void main() {
    vec4 texel = texture(InSampler, texCoord);
    vec3 colour = (texel.rgb * Cue.z - 0.5) * Cue.y + 0.5;
    float luma = dot(colour, vec3(0.3, 0.59, 0.11));
    colour = mix(vec3(luma), colour, Cue.x);
    vec3 axis = vec3(0.57735026);
    float c = cos(Cue.w);
    colour = colour * c + cross(axis, colour) * sin(Cue.w) + axis * dot(axis, colour) * (1.0 - c);
    fragColor = vec4(max(colour, vec3(0.0)), 1.0);
}
