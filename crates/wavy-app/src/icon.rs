use winit::window::Icon;

/// Generates a 64x64 RGBA application window icon with WAVY's stylized wave emblem.
pub fn create_wavy_icon() -> Option<Icon> {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let nx = (x as f32 / size as f32) * 2.0 - 1.0;
            let ny = (y as f32 / size as f32) * 2.0 - 1.0;

            let dist = (nx * nx + ny * ny).sqrt();
            if dist > 0.96 {
                rgba[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            // Deep dark circular badge background.
            let mut r = 12.0f32;
            let mut g = 15.0f32;
            let mut b = 24.0f32;

            // Subtle outer ring.
            if dist > 0.85 {
                let ring = 1.0 - ((dist - 0.905).abs() / 0.055).min(1.0);
                r += ring * 45.0;
                g += ring * 180.0;
                b += ring * 235.0;
            }

            // Stylized 5-bar waveform in the center.
            let bars = [-0.45f32, -0.22, 0.0, 0.22, 0.45];
            let heights = [0.22f32, 0.42, 0.58, 0.36, 0.24];
            for (bi, (&bx, &bh)) in bars.iter().zip(heights.iter()).enumerate() {
                if (nx - bx).abs() < 0.065 && ny.abs() < bh {
                    let t = bi as f32 / 4.0;
                    r = 40.0 + t * 205.0;
                    g = 210.0 - t * 60.0;
                    b = 255.0 - t * 140.0;
                }
            }

            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }

    Icon::from_rgba(rgba, size, size).ok()
}
