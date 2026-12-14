// Procedural audio-reactive fluid / domain-warped shader field.

struct FluidUniforms {
    primary: vec4<f32>,
    secondary: vec4<f32>,
    background: vec4<f32>,
    accent: vec4<f32>,
    resolution: vec2<f32>,
    time: f32,
    beat_pulse: f32,
    bass: f32,
    mid: f32,
    treble: f32,
    intensity: f32,
    glow: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> u: FluidUniforms;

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
    out.uv = p;
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u2.x), mix(c, d, u2.x), u2.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 4; i++) {
        v += a * noise(p);
        p = rot * p * 2.02;
        a *= 0.5;
    }
    return v;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var uv = vec2<f32>(in.uv.x * aspect, in.uv.y);

    let t = u.time * 0.35;
    let warp_scale = 1.4 + u.bass * 1.1 * u.intensity;
    let q = vec2<f32>(
        fbm(uv * warp_scale + vec2<f32>(t * 0.6, t * 0.3)),
        fbm(uv * warp_scale + vec2<f32>(5.2 - t * 0.4, 1.3 + t * 0.5))
    );

    let r = vec2<f32>(
        fbm(uv * 1.6 + 2.2 * q + vec2<f32>(1.7 + u.mid * 0.8, 9.2 - t * 0.3)),
        fbm(uv * 1.6 + 2.2 * q + vec2<f32>(8.3 - t * 0.25, 2.8 + u.treble * 0.8))
    );

    let f = fbm(uv * 1.3 + r * (1.4 + u.beat_pulse * 0.6));

    // Radial beat ripple.
    let dist = length(uv);
    let ripple = sin(dist * (8.0 - u.bass * 3.0) - u.time * 4.0) * 0.5 + 0.5;
    let energy_ring = exp(-abs(dist - (0.35 + u.beat_pulse * 0.35)) * 7.0) * u.beat_pulse;

    var col = mix(u.background.rgb, u.secondary.rgb, clamp(f * 1.15, 0.0, 1.0));
    col = mix(col, u.primary.rgb, clamp(length(q) * 0.85 + u.mid * 0.25, 0.0, 1.0));
    col = mix(col, u.accent.rgb, clamp(energy_ring * (0.7 + u.glow * 0.5) + ripple * u.treble * 0.35, 0.0, 1.0));

    // Subtle vignette so UI overlays remain crisp.
    let vig = 1.0 - smoothstep(0.65, 1.65, dist) * 0.45;
    return vec4<f32>(col * vig, 1.0);
}
