use crate::dsp::AudioAnalysisFrame;
use serde::{Deserialize, Serialize};

/// RGBA floating-point color (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0) as u8,
            (self.g.clamp(0.0, 1.0) * 255.0) as u8,
            (self.b.clamp(0.0, 1.0) * 255.0) as u8,
            (self.a.clamp(0.0, 1.0) * 255.0) as u8,
        ]
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    /// Converts HSV (`h` in `0.0..=1.0`, `s` in `0.0..=1.0`, `v` in `0.0..=1.0`) to RGB.
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(1.0) * 6.0;
        let i = h.floor() as i32;
        let f = h - i as f32;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i % 6 {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::rgb(r, g, b)
    }
}

/// Built-in visual identities for WAVY.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThemeKind {
    Minimalist,
    #[default]
    DarkCinematic,
    Cyberpunk,
    DynamicReactive,
}

impl ThemeKind {
    pub const ALL: [Self; 4] = [
        Self::Minimalist,
        Self::DarkCinematic,
        Self::Cyberpunk,
        Self::DynamicReactive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Minimalist => "Minimalist",
            Self::DarkCinematic => "Dark Cinematic",
            Self::Cyberpunk => "Cyberpunk",
            Self::DynamicReactive => "Dynamic Reactive",
        }
    }
}

/// Complete theme definition used by both the desktop UI and GPU visualizations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub kind: ThemeKind,
    pub name: String,
    pub primary: Color,
    pub secondary: Color,
    pub background: Color,
    pub surface: Color,
    pub accent: Color,
    pub text: Color,
    pub text_muted: Color,
    pub glow_strength: f32,
    pub is_dynamic: bool,
}

impl Theme {
    pub fn from_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Minimalist => Self {
                kind,
                name: "Minimalist".to_string(),
                primary: Color::from_rgb8(232, 236, 242),
                secondary: Color::from_rgb8(138, 152, 174),
                background: Color::from_rgb8(14, 16, 20),
                surface: Color::from_rgb8(22, 25, 31),
                accent: Color::from_rgb8(96, 165, 250),
                text: Color::from_rgb8(240, 244, 248),
                text_muted: Color::from_rgb8(148, 158, 172),
                glow_strength: 0.18,
                is_dynamic: false,
            },
            ThemeKind::DarkCinematic => Self {
                kind,
                name: "Dark Cinematic".to_string(),
                primary: Color::from_rgb8(245, 158, 11),
                secondary: Color::from_rgb8(217, 70, 50),
                background: Color::from_rgb8(9, 10, 14),
                surface: Color::from_rgb8(18, 20, 27),
                accent: Color::from_rgb8(251, 191, 36),
                text: Color::from_rgb8(245, 242, 235),
                text_muted: Color::from_rgb8(156, 149, 140),
                glow_strength: 0.55,
                is_dynamic: false,
            },
            ThemeKind::Cyberpunk => Self {
                kind,
                name: "Cyberpunk".to_string(),
                primary: Color::from_rgb8(0, 240, 255),
                secondary: Color::from_rgb8(192, 38, 255),
                background: Color::from_rgb8(7, 6, 18),
                surface: Color::from_rgb8(16, 14, 34),
                accent: Color::from_rgb8(255, 42, 133),
                text: Color::from_rgb8(236, 248, 255),
                text_muted: Color::from_rgb8(144, 156, 196),
                glow_strength: 0.85,
                is_dynamic: false,
            },
            ThemeKind::DynamicReactive => Self {
                kind,
                name: "Dynamic Reactive".to_string(),
                primary: Color::from_rgb8(56, 189, 248),
                secondary: Color::from_rgb8(244, 114, 182),
                background: Color::from_rgb8(10, 12, 19),
                surface: Color::from_rgb8(19, 22, 33),
                accent: Color::from_rgb8(167, 139, 250),
                text: Color::from_rgb8(242, 245, 250),
                text_muted: Color::from_rgb8(152, 160, 182),
                glow_strength: 0.72,
                is_dynamic: true,
            },
        }
    }

    /// Resolves effective palette colors for the current frame, applying audio-reactive
    /// shifts when `is_dynamic` is enabled and respecting optional user overrides.
    pub fn resolve_palette(
        &self,
        frame: &AudioAnalysisFrame,
        primary_override: Option<Color>,
        secondary_override: Option<Color>,
        background_override: Option<Color>,
        accent_override: Option<Color>,
    ) -> ResolvedPalette {
        let mut primary = primary_override.unwrap_or(self.primary);
        let mut secondary = secondary_override.unwrap_or(self.secondary);
        let background = background_override.unwrap_or(self.background);
        let mut accent = accent_override.unwrap_or(self.accent);

        if self.is_dynamic && primary_override.is_none() {
            let centroid_norm = (frame.spectral.centroid_hz / 6000.0).clamp(0.0, 1.0);
            let time_hue = (frame.timestamp_secs as f32 * 0.04) % 1.0;
            let hue_p = (time_hue + centroid_norm * 0.35 + frame.bands.bass * 0.12) % 1.0;
            let hue_s = (hue_p + 0.28 + frame.bands.high_mid * 0.15) % 1.0;
            let hue_a = (hue_p + 0.55) % 1.0;
            let val = (0.82 + frame.beat.pulse * 0.18).clamp(0.0, 1.0);

            primary = Color::from_hsv(hue_p, 0.85, val);
            if secondary_override.is_none() {
                secondary = Color::from_hsv(hue_s, 0.88, val);
            }
            if accent_override.is_none() {
                accent = Color::from_hsv(hue_a, 0.92, 1.0);
            }
        }

        ResolvedPalette {
            primary,
            secondary,
            background,
            accent,
            glow_strength: self.glow_strength,
        }
    }
}

/// Frame-resolved color palette passed into GPU visualizations.
#[derive(Debug, Clone, Copy)]
pub struct ResolvedPalette {
    pub primary: Color,
    pub secondary: Color,
    pub background: Color,
    pub accent: Color,
    pub glow_strength: f32,
}
