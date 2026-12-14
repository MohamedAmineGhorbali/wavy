use std::f32::consts::TAU;
use wavy_core::{Result, VisualizationContext, VisualizationKind};
use wavy_graphics::{ParticleInstance, ParticleRenderer, Visualization};

struct Particle {
    pos: [f32; 2],
    vel: [f32; 2],
    band_idx: usize,
    base_size: f32,
    phase: f32,
}

/// GPU-instanced audio-reactive particle field with beat impulses and attraction/repulsion.
pub struct ParticleUniverseViz {
    renderer: Option<ParticleRenderer>,
    particles: Vec<Particle>,
    instances: Vec<ParticleInstance>,
}

impl ParticleUniverseViz {
    pub fn new() -> Self {
        let max_particles = 1200;
        let mut particles = Vec::with_capacity(max_particles);
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next_f32 = || -> f32 {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            ((seed.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32) / ((1u32 << 24) as f32)
        };

        for i in 0..max_particles {
            let angle = next_f32() * TAU;
            let radius = 0.08 + next_f32() * 0.82;
            let (sin, cos) = angle.sin_cos();
            particles.push(Particle {
                pos: [cos * radius, sin * radius],
                vel: [-sin * 0.08, cos * 0.08],
                band_idx: i % 6,
                base_size: 0.008 + next_f32() * 0.022,
                phase: next_f32() * TAU,
            });
        }

        Self {
            renderer: None,
            particles,
            instances: Vec::with_capacity(max_particles),
        }
    }
}

impl Default for ParticleUniverseViz {
    fn default() -> Self {
        Self::new()
    }
}

impl Visualization for ParticleUniverseViz {
    fn kind(&self) -> VisualizationKind {
        VisualizationKind::ParticleUniverse
    }

    fn name(&self) -> &'static str {
        "Particle Universe"
    }

    fn init(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<()> {
        self.renderer = Some(ParticleRenderer::new(device, format));
        Ok(())
    }

    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &VisualizationContext<'_>,
    ) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        let active_count = ((self.particles.len() as f32)
            * ctx.settings.particle_density.clamp(0.1, 1.0)) as usize;
        let dt = ctx.delta_secs.min(0.05) * ctx.settings.animation_speed;
        let bands = &ctx.analysis.bands;
        let band_vals = [
            bands.sub_bass,
            bands.bass,
            bands.low_mid,
            bands.midrange,
            bands.high_mid,
            bands.treble,
        ];

        let beat_kick = if ctx.analysis.beat.is_beat { 1.0 } else { 0.0 };
        let sens = ctx.settings.sensitivity * ctx.settings.intensity;

        self.instances.clear();
        for p in self.particles.iter_mut().take(active_count) {
            let energy = (band_vals[p.band_idx] * sens).clamp(0.0, 2.0);
            let x = p.pos[0];
            let y = p.pos[1];
            let dist_sq = (x * x + y * y).max(0.005);
            let dist = dist_sq.sqrt();
            let dir_x = x / dist;
            let dir_y = y / dist;

            // Gentle central attraction vs high-energy / beat repulsion.
            let radial_force = -0.35 * (dist - 0.35) + (energy * 0.45 + beat_kick * 1.6);
            // Tangential swirl.
            let swirl = 0.25 + energy * 0.4;

            p.vel[0] += (dir_x * radial_force - dir_y * swirl) * dt;
            p.vel[1] += (dir_y * radial_force + dir_x * swirl) * dt;

            // Damping.
            let damping = (-dt * 1.8).exp();
            p.vel[0] *= damping;
            p.vel[1] *= damping;

            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;

            // Soft boundary wrap/bounce.
            if p.pos[0].abs() > 1.05 {
                p.pos[0] = p.pos[0].signum() * 1.02;
                p.vel[0] *= -0.7;
            }
            if p.pos[1].abs() > 1.05 {
                p.pos[1] = p.pos[1].signum() * 1.02;
                p.vel[1] *= -0.7;
            }

            let t = p.band_idx as f32 / 5.0;
            let base_col = ctx.palette.primary.lerp(ctx.palette.secondary, t);
            let col = base_col.lerp(
                ctx.palette.accent,
                (energy * 0.5 + ctx.analysis.beat.pulse * 0.4).min(1.0),
            );
            let radius = p.base_size
                * (0.8 + energy * 0.9 + ctx.analysis.beat.pulse * 0.45)
                * (1.0 + 0.15 * (ctx.time_secs as f32 * 2.0 + p.phase).sin());

            self.instances.push(ParticleInstance {
                center: p.pos,
                radius: radius.clamp(0.004, 0.09),
                _pad: 0.0,
                color: col.with_alpha((0.55 + energy * 0.35).min(1.0)).to_array(),
            });
        }

        renderer.prepare(
            device,
            queue,
            ctx.width,
            ctx.height,
            ctx.settings.glow_strength,
            &self.instances,
        );
    }

    fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if let Some(renderer) = &self.renderer {
            renderer.render(pass, self.instances.len() as u32);
        }
    }
}
