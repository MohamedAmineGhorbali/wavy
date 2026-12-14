use std::collections::VecDeque;
use wavy_core::BeatInfo;

const ENERGY_HISTORY_LEN: usize = 43; // ~0.7s at 60 FPS
const IOI_HISTORY_LEN: usize = 12;
const REFRACTORY_SECS: f64 = 0.22; // Max ~272 BPM, prevents double triggers on sustained bass

/// Adaptive real-time beat detector and approximate BPM estimator.
pub struct BeatDetector {
    energy_history: VecDeque<f32>,
    last_beat_time: f64,
    ioi_history: VecDeque<f64>,
    pulse: f32,
    bpm: f32,
    confidence: f32,
    sensitivity: f32,
}

impl BeatDetector {
    pub fn new(sensitivity: f32) -> Self {
        Self {
            energy_history: VecDeque::with_capacity(ENERGY_HISTORY_LEN),
            last_beat_time: -10.0,
            ioi_history: VecDeque::with_capacity(IOI_HISTORY_LEN),
            pulse: 0.0,
            bpm: 0.0,
            confidence: 0.0,
            sensitivity: sensitivity.clamp(0.8, 3.0),
        }
    }

    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.sensitivity = sensitivity.clamp(0.8, 3.0);
    }

    pub fn reset(&mut self) {
        self.energy_history.clear();
        self.ioi_history.clear();
        self.last_beat_time = -10.0;
        self.pulse = 0.0;
        self.bpm = 0.0;
        self.confidence = 0.0;
    }

    /// Updates beat state from the current low-frequency onset energy (`sub_bass + bass`).
    pub fn update(&mut self, bass_energy: f32, timestamp_secs: f64, delta_secs: f32) -> BeatInfo {
        // Decay visual beat pulse smoothly.
        let decay = (-delta_secs * 7.5).exp();
        self.pulse *= decay;

        let mean = if self.energy_history.is_empty() {
            0.0
        } else {
            self.energy_history.iter().sum::<f32>() / self.energy_history.len() as f32
        };

        let variance = if self.energy_history.len() > 1 {
            self.energy_history
                .iter()
                .map(|&e| (e - mean) * (e - mean))
                .sum::<f32>()
                / self.energy_history.len() as f32
        } else {
            0.0
        };
        let std_dev = variance.sqrt();

        // Higher sensitivity lowers the threshold multiplier.
        // sensitivity = 1.35 -> factor ~ 1.35; higher sensitivity => lower threshold.
        let c = (2.1 - self.sensitivity * 0.5).clamp(1.05, 1.85);
        let threshold = (mean * c + std_dev * 0.6).max(0.015);

        let since_last = timestamp_secs - self.last_beat_time;
        let is_beat = self.energy_history.len() >= 8
            && bass_energy > threshold
            && since_last >= REFRACTORY_SECS;

        if is_beat {
            if self.last_beat_time > 0.0 && since_last <= 2.0 {
                if self.ioi_history.len() == IOI_HISTORY_LEN {
                    self.ioi_history.pop_front();
                }
                self.ioi_history.push_back(since_last);
                self.recompute_bpm();
            }
            self.last_beat_time = timestamp_secs;
            self.pulse = 1.0;
        }

        if self.energy_history.len() == ENERGY_HISTORY_LEN {
            self.energy_history.pop_front();
        }
        self.energy_history.push_back(bass_energy);

        BeatInfo {
            is_beat,
            pulse: self.pulse.clamp(0.0, 1.0),
            bpm: self.bpm,
            confidence: self.confidence,
        }
    }

    fn recompute_bpm(&mut self) {
        if self.ioi_history.len() < 3 {
            self.confidence = 0.2;
            return;
        }

        let mut sorted: Vec<f64> = self.ioi_history.iter().copied().collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median_ioi = sorted[sorted.len() / 2];

        if median_ioi > 0.2 {
            let mut raw_bpm = (60.0 / median_ioi) as f32;
            while raw_bpm < 70.0 {
                raw_bpm *= 2.0;
            }
            while raw_bpm > 180.0 {
                raw_bpm *= 0.5;
            }
            self.bpm = if self.bpm == 0.0 {
                raw_bpm
            } else {
                self.bpm * 0.7 + raw_bpm * 0.3
            };

            let spread = (sorted[sorted.len() - 1] - sorted[0]) as f32;
            self.confidence = (1.0 - spread * 1.5).clamp(0.15, 0.95);
        }
    }
}
