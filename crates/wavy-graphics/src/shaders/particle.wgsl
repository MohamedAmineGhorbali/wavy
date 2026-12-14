// Instanced soft-glow particle shader.

struct Uniforms {
    resolution: vec2<f32>,
    glow: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

struct VertexInput {
    @location(0) quad_pos: vec2<f32>,
};

struct InstanceInput {
    @location(1) center: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput, inst: InstanceInput) -> VertexOutput {
    var out: VertexOutput;
    let aspect = uniforms.resolution.x / max(uniforms.resolution.y, 1.0);
    let offset = vec2<f32>(v.quad_pos.x * inst.radius / aspect, v.quad_pos.y * inst.radius);
    out.clip_position = vec4<f32>(inst.center + offset, 0.0, 1.0);
    out.uv = v.quad_pos;
    out.color = inst.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let dist = length(in.uv);
    if dist > 1.0 {
        discard;
    }
    let core = smoothstep(1.0, 0.15, dist);
    let halo = exp(-dist * dist * (3.2 - uniforms.glow * 1.1));
    let alpha = clamp((core * 0.75 + halo * 0.65) * in.color.a, 0.0, 1.0);
    return vec4<f32>(in.color.rgb * (1.0 + halo * uniforms.glow * 0.5), alpha);
}
