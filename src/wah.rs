//! The wah's engine, ported from Open Bass Pedalboard's `Wah` (its ADR 0037).
//!
//! A trapezoidal state-variable filter gives a low-pass and a band-pass from one pass. The
//! centre sweeps on a log curve from the range's bottom to its top with the pedal's position,
//! and Q falls as the sweep rises when `q_follow` is on. The wet signal is the band-pass
//! blended with the low-pass, plus a little dry bass, so the low E stays under the wah.

use std::f32::consts::PI;

/// The most channels the engine runs (mono or stereo).
pub const MAX_CHANNELS: usize = 2;

/// The ranges in Hz, from the bottom of the sweep to the top: bass, then guitar.
pub const RANGES: [(f32, f32); 2] = [(180.0, 1_600.0), (350.0, 2_200.0)];

/// How steeply Q falls as the sweep rises when `q_follow` is 1: Q ~ f^-0.3 (ADR 0037).
const Q_FOLLOW_EXPONENT: f32 = 0.3;

/// The centre frequency for a range and a pedal position (heel 0 to toe 1), on a log sweep.
pub fn hz_at(range: usize, position: f32) -> f32 {
    let (lo, hi) = RANGES[range.min(RANGES.len() - 1)];
    lo * (hi / lo).powf(position.clamp(0.0, 1.0))
}

/// The resonance Q for a base setting 0 to 1 (2 to 10).
pub fn base_q(q: f32) -> f32 {
    2.0 + q.clamp(0.0, 1.0) * 8.0
}

/// The Q at a centre frequency: the base Q, falling as the sweep rises by `q_follow`.
pub fn q_at(range: usize, base: f32, q_follow: f32, hz: f32) -> f32 {
    let (lo, _) = RANGES[range.min(RANGES.len() - 1)];
    base_q(base) * (hz / lo).powf(-Q_FOLLOW_EXPONENT * q_follow.clamp(0.0, 1.0))
}

/// Settings for the wah, as the editor and the host set them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WahSettings {
    /// The pedal's position, heel (0) to toe (1).
    pub position: f32,
    /// 0 is bass, 1 is guitar.
    pub range: usize,
    /// The base resonance, 0 to 1.
    pub q: f32,
    /// How far Q falls as the sweep rises, 0 to 1.
    pub q_follow: f32,
    /// The low-pass share of the wet signal, 0 to 1. Higher keeps the low E under the wah.
    pub lows: f32,
    /// The wet level against the dry, 0 to 1.
    pub mix: f32,
}

impl Default for WahSettings {
    /// The defaults match the pedalboard's researched sound (ADR 0037).
    fn default() -> Self {
        Self { position: 0.5, range: 0, q: 0.25, q_follow: 1.0, lows: 0.5, mix: 1.0 }
    }
}

/// The trapezoidal state-variable filter that returns its low-pass and band-pass together.
#[derive(Clone, Copy, Debug, Default)]
struct Svf2 {
    ic1: f32,
    ic2: f32,
}

impl Svf2 {
    /// Returns `(low_pass, band_pass)` for a centre `freq` and resonance `q`.
    #[inline]
    fn tick(&mut self, x: f32, sample_rate: f32, freq: f32, q: f32) -> (f32, f32) {
        let g = (PI * freq.clamp(10.0, sample_rate * 0.45) / sample_rate).tan();
        let k = 1.0 / q.max(0.1);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        (v2, v1 * k)
    }
}

/// Flushes denormals to zero, and non-finite values too, so a bad state cannot linger.
#[inline]
fn flush(x: f32) -> f32 {
    if x.is_finite() && x.abs() > 1e-20 { x } else { 0.0 }
}

pub struct Wah {
    sr: f32,
    filters: [Svf2; MAX_CHANNELS],
    /// The position the sweep is at, gliding to the one asked for so a jump sweeps, not clicks.
    position: f32,
    smooth: f32,
}

impl Wah {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sr: sample_rate,
            filters: [Svf2::default(); MAX_CHANNELS],
            position: WahSettings::default().position,
            smooth: one_pole(sample_rate, 0.01),
        }
    }

    pub fn reset(&mut self) {
        self.filters = [Svf2::default(); MAX_CHANNELS];
    }

    /// Processes one sample of each channel in place.
    #[inline]
    pub fn process_frame(&mut self, frame: &mut [f32], s: &WahSettings) {
        self.position += (s.position.clamp(0.0, 1.0) - self.position) * self.smooth;
        let hz = hz_at(s.range, self.position);
        let q = q_at(s.range, s.q, s.q_follow, hz);
        let lows = s.lows.clamp(0.0, 1.0);
        let mix = s.mix.clamp(0.0, 1.0);
        for (x, f) in frame.iter_mut().zip(&mut self.filters) {
            let input = if x.is_finite() { *x } else { 0.0 };
            let (lp, bp) = f.tick(input, self.sr, hz, q);
            // The low-pass is scaled by 1/sqrt(Q) so its peak stays near the band-pass's.
            let lp = lp / q.sqrt();
            let wet = ((1.0 - lows) * bp + lows * lp) * 1.6 + input * 0.25;
            *x = input + (wet - input) * mix;
        }
    }
}

/// The one-pole smoothing coefficient for a time constant in seconds.
fn one_pole(sample_rate: f32, seconds: f32) -> f32 {
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// The steady level of a sine through the wah at fixed settings, after it has settled.
    fn level(s: WahSettings, hz: f32) -> f32 {
        let mut w = Wah::new(SR);
        let mut peak = 0.0f32;
        let n = (SR * 0.4) as usize;
        for i in 0..n {
            let x = (2.0 * PI * hz * i as f32 / SR).sin() * 0.1;
            let mut frame = [x];
            w.process_frame(&mut frame, &s);
            if i > n - (SR * 0.1) as usize {
                peak = peak.max(frame[0].abs());
            }
        }
        peak
    }

    #[test]
    fn the_sweep_runs_from_the_range_bottom_to_its_top() {
        assert!((hz_at(0, 0.0) - 180.0).abs() < 0.01);
        assert!((hz_at(0, 1.0) - 1_600.0).abs() < 0.01);
        assert!((hz_at(1, 0.0) - 350.0).abs() < 0.01);
        assert!((hz_at(1, 1.0) - 2_200.0).abs() < 0.01);
    }

    #[test]
    fn the_wah_peaks_near_its_position() {
        let s = |position| WahSettings { position, q: 0.5, q_follow: 0.0, lows: 0.0, ..Default::default() };
        let heel = level(s(0.0), 180.0);
        assert!(heel > level(s(0.0), 1_200.0), "heel should peak low");
        let toe = level(s(1.0), 1_600.0);
        assert!(toe > level(s(1.0), 180.0), "toe should peak high");
    }

    #[test]
    fn the_low_pass_share_keeps_the_low_e_under_the_wah() {
        let band_only = WahSettings { position: 0.0, lows: 0.0, ..Default::default() };
        let with_lows = WahSettings { position: 0.0, lows: 0.5, ..Default::default() };
        assert!(level(with_lows, 41.2) > level(band_only, 41.2));
    }

    #[test]
    fn mix_zero_is_a_bit_exact_dry_signal() {
        let mut w = Wah::new(SR);
        let s = WahSettings { mix: 0.0, ..Default::default() };
        for i in 0..1_000 {
            let x = (i as f32 * 0.01).sin();
            let mut frame = [x];
            w.process_frame(&mut frame, &s);
            assert_eq!(frame[0], x);
        }
    }

    #[test]
    fn stays_finite_at_the_extremes() {
        for range in 0..RANGES.len() {
            for &position in &[0.0, 1.0] {
                for &q in &[0.0, 1.0] {
                    let mut w = Wah::new(SR);
                    let s = WahSettings { position, range, q, q_follow: 1.0, lows: 1.0, mix: 1.0 };
                    for i in 0..SR as usize / 10 {
                        let x = if i % 97 == 0 { f32::NAN } else { (i as f32 * 0.3).sin() };
                        let mut frame = [x, x];
                        w.process_frame(&mut frame, &s);
                        assert!(frame.iter().all(|v| v.is_finite()));
                    }
                }
            }
        }
    }
}
