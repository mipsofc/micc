use std::{f32::consts::TAU, sync::atomic::AtomicU32};
pub static PRESET: AtomicU32 = AtomicU32::new(0);
pub const NAMES: [&str; 6] = [
    "Natural",
    "Deep male",
    "Female",
    "Robot",
    "Chipmunk",
    "Radio",
];
pub struct Voice {
    ring: Vec<f32>,
    at: usize,
    phase: f32,
    rate: f32,
    bass: f32,
    mid: f32,
}
impl Voice {
    pub fn new(rate: u32) -> Self {
        Self {
            ring: vec![0.; (rate / 25) as usize + 4],
            at: 0,
            phase: 0.,
            rate: rate as f32,
            bass: 0.,
            mid: 0.,
        }
    }
    fn read(&self, phase: f32) -> f32 {
        let n = self.ring.len();
        let delay = phase * (n - 4) as f32;
        let a = (self.at + n - delay as usize) % n;
        let b = (a + n - 1) % n;
        self.ring[a] + (self.ring[b] - self.ring[a]) * delay.fract()
    }
    pub fn process(&mut self, x: f32, preset: u32) -> f32 {
        self.ring[self.at] = x;
        self.bass += (x - self.bass) * (1800. / self.rate).min(1.);
        self.mid += (x - self.mid) * (13000. / self.rate).min(1.);
        let out = match preset {
            1 | 2 | 4 => {
                // Crossfade two moving delay taps half a window apart.
                let ratio = match preset {
                    1 => 0.75,
                    2 => 1.26,
                    _ => 1.8,
                };
                self.phase =
                    (self.phase + (1. - ratio) / (self.ring.len() - 4) as f32).rem_euclid(1.);
                let t = self.phase;
                let mix = 0.5 - 0.5 * (TAU * t).cos();
                self.read(t) * mix + self.read((t + 0.5).fract()) * (1. - mix)
            }
            3 => {
                self.phase = (self.phase + 78. / self.rate).fract();
                x * (0.2 + 1.4 * (TAU * self.phase).sin())
            }
            5 => ((self.mid - self.bass) * 4.).tanh() * 0.75,
            _ => x,
        };
        self.at = (self.at + 1) % self.ring.len();
        out
    }
}
#[test]
fn pitch_direction() {
    for (id, expected) in [(0, 400), (1, 300), (2, 504), (4, 720)] {
        let mut voice = Voice::new(48000);
        let mut last = 0.;
        let mut crossings = 0i32;
        for i in 0..52800 {
            let y = voice.process((TAU * i as f32 / 120.).sin(), id);
            if i >= 4800 && last < 0. && y >= 0. {
                crossings += 1;
            }
            last = y;
        }
        assert!((crossings - expected).abs() < 15, "{id} {crossings}");
    }
}
