// Scrolling time-frequency spectrogram shader with theme palette mapping.

struct Uniforms {
    primary: vec4<f32>,
    secondary: vec4<f32>,
    background: vec4<f32>,
    accent: vec4<f32>,
    scroll_offset: f32,
    contrast: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var spec_tex: texture_2d<f32>;
@group(0) @binding(2) var spec_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: VertexOutput;
    let p = pos[idx];
    out.clip_position = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 1.0 - (p.y * 0.5 + 0.5));
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample_u = fract(in.uv.x + u.scroll_offset);
    let sample_v = 1.0 - in.uv.y; // low frequencies at bottom, high at top
    let raw = textureSample(spec_tex, spec_sampler, vec2<f32>(sample_u, sample_v)).r;
    let val = clamp(pow(raw, 1.0 / max(u.contrast, 0.25)), 0.0, 1.0);

    var col = u.background.rgb;
    if val < 0.45 {
        col = mix(u.background.rgb, u.secondary.rgb, val / 0.45);
    } else if val < 0.8 {
        col = mix(u.secondary.rgb, u.primary.rgb, (val - 0.45) / 0.35);
    } else {
        col = mix(u.primary.rgb, u.accent.rgb, (val - 0.8) / 0.2);
    }
    return vec4<f32>(col, 1.0);
}
