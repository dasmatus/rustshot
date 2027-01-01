//! Loudness measurement and a mastering chain.
//!
//! Loudness follows ITU-R BS.1770 and EBU R128. The chain and its numbers follow
//! cinetic's `master.py` (MIT; see `NOTICE.md`).

use crate::audio::AudioBuffer;
use crate::error::{Error, Result};
use crate::plan::Finding;

/// What a finished soundtrack has to hit.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// Integrated loudness in LUFS.
    pub lufs: f32,
    /// Highest true peak the limiter lets through, in dBTP. AAC adds up to a
    /// decibel, so leave room below -1.
    pub true_peak: f32,
    /// Fade at the very end in seconds, after which the last 10 ms are silent.
    pub end_fade: f32,
}

impl Default for Target {
    fn default() -> Self {
        Self {
            lufs: -14.0,
            true_peak: -2.3,
            end_fade: 0.06,
        }
    }
}

/// Measured loudness of a soundtrack.
#[derive(Clone, Copy, Debug)]
pub struct Loudness {
    /// Gated integrated loudness in LUFS. -70 for silence.
    pub integrated: f32,
    /// True peak in dBTP, from four-times oversampling.
    pub true_peak: f32,
    /// Loudness range in LU.
    pub range: f32,
    /// The loudest 400 ms and when they are centred, in seconds.
    pub momentary_max: f32,
    pub momentary_at: f32,
}

impl Loudness {
    /// Delivery faults: loudness off target by over 0.5, peaks above -1.5 dBTP.
    pub fn check(&self, target: Target) -> Vec<Finding> {
        let mut out = Vec::new();
        if (self.integrated - target.lufs).abs() > 0.5 {
            out.push(Finding::error(
                "loudness",
                format!("{:.1} LUFS, target {:.1}", self.integrated, target.lufs),
            ));
        }
        if self.true_peak > -1.5 {
            out.push(Finding::error(
                "true-peak",
                format!("{:.1} dBTP is above -1.5", self.true_peak),
            ));
        }
        if !(3.0..=12.0).contains(&self.range) {
            out.push(Finding::warning(
                "range",
                format!("{:.1} LU; a film over 20 s wants 5 to 8", self.range),
            ));
        }
        out
    }
}

/// Direct-form biquad.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    const fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        Self { b, a, z: [0.0; 2] }
    }

    fn high_pass(hz: f64, rate: f64) -> Self {
        let (s, c) = (std::f64::consts::TAU * hz / rate).sin_cos();
        let alpha = s / std::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        Self::new(
            [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0],
            [-2.0 * c / a0, (1.0 - alpha) / a0],
        )
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// BS.1770 K-weighting, whose published coefficients are for 48 kHz.
const SHELF: Biquad = Biquad::new(
    [
        1.535_124_859_586_97,
        -2.691_696_189_406_38,
        1.198_392_810_852_85,
    ],
    [-1.690_659_293_182_41, 0.732_480_774_215_85],
);
const RLB: Biquad = Biquad::new(
    [1.0, -2.0, 1.0],
    [-1.990_047_454_833_98, 0.990_072_250_366_21],
);

/// Running sum of K-weighted power over both channels.
fn weighted_power(samples: &[f32]) -> Vec<f64> {
    let mut stages = [[SHELF, RLB]; 2];
    let mut sum = 0.0;
    let mut out = Vec::with_capacity(samples.len() / 2 + 1);
    out.push(0.0);
    for pair in samples.as_chunks::<2>().0 {
        for (x, [shelf, rlb]) in pair.iter().zip(&mut stages) {
            let y = rlb.run(shelf.run(f64::from(*x)));
            sum += y * y;
        }
        out.push(sum);
    }
    out
}

fn lufs(power: f64) -> f64 {
    -0.691 + 10.0 * power.max(1.0e-12).log10()
}

/// Mean power of blocks of `len` samples every 100 ms.
fn blocks(power: &[f64], rate: u32, len: usize) -> Vec<f64> {
    let hop = rate as usize / 10;
    (0..)
        .map(|i| i * hop)
        .take_while(|i| i + len < power.len())
        .map(|i| (power[i + len] - power[i]) / len as f64)
        .collect()
}

/// Mean power over blocks above -70 LUFS and above `relative` LU under the rest.
fn gated(blocks: &[f64], relative: f64) -> Vec<f64> {
    let loud: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|p| lufs(*p) > -70.0)
        .collect();
    if loud.is_empty() {
        return loud;
    }
    let gate = lufs(loud.iter().sum::<f64>() / loud.len() as f64) + relative;
    loud.into_iter().filter(|p| lufs(*p) > gate).collect()
}

fn integrated(samples: &[f32], rate: u32) -> f64 {
    let kept = gated(
        &blocks(&weighted_power(samples), rate, rate as usize * 2 / 5),
        -10.0,
    );
    if kept.is_empty() {
        -70.0
    } else {
        lufs(kept.iter().sum::<f64>() / kept.len() as f64)
    }
}

/// Measure a 48 kHz soundtrack.
pub fn measure(audio: &AudioBuffer) -> Result<Loudness> {
    let rate = audio.sample_rate();
    if rate != 48_000 {
        return Err(Error::audio("loudness is measured at 48 kHz"));
    }
    let power = weighted_power(audio.samples());
    let moment = blocks(&power, rate, rate as usize * 2 / 5);
    let (at, top) = moment
        .iter()
        .enumerate()
        .fold((0, 0.0), |m, (i, p)| if *p > m.1 { (i, *p) } else { m });
    let mut short = gated(&blocks(&power, rate, rate as usize * 3), -20.0);
    short.sort_by(f64::total_cmp);
    let pick = |q: f64| lufs(short[((short.len() - 1) as f64 * q).round() as usize]);
    let peak = peaks(audio.samples()).into_iter().fold(0.0, f32::max);
    Ok(Loudness {
        integrated: integrated(audio.samples(), rate) as f32,
        true_peak: 20.0 * peak.max(1.0e-6).log10(),
        range: if short.is_empty() {
            0.0
        } else {
            (pick(0.95) - pick(0.10)) as f32
        },
        momentary_max: lufs(top) as f32,
        momentary_at: at as f32 * 0.1 + 0.2,
    })
}

/// Taps each side of the centre of the oversampling filter.
const REACH: usize = 12;

/// Largest true magnitude at or just after each sample, over both channels.
fn peaks(samples: &[f32]) -> Vec<f32> {
    // Windowed sinc at the three points between samples.
    let taps: [[f32; 2 * REACH]; 3] = std::array::from_fn(|phase| {
        let shift = (phase + 1) as f32 / 4.0;
        let mut taps: [f32; 2 * REACH] = std::array::from_fn(|i| {
            let x = i as f32 - (REACH as f32 - 1.0) - shift;
            let sinc = (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x);
            sinc * (std::f32::consts::FRAC_PI_2 * x / (REACH as f32 + 0.5))
                .cos()
                .powi(2)
        });
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        taps
    });
    let n = samples.len() / 2;
    (0..n)
        .map(|i| {
            let here = samples[i * 2].abs().max(samples[i * 2 + 1].abs());
            if i + 1 < REACH || i + REACH >= n {
                return here;
            }
            let window = &samples[(i + 1 - REACH) * 2..(i + 1 + REACH) * 2];
            taps.iter().fold(here, |m, taps| {
                let (mut l, mut r) = (0.0_f32, 0.0_f32);
                for (tap, pair) in taps.iter().zip(window.as_chunks::<2>().0) {
                    l += tap * pair[0];
                    r += tap * pair[1];
                }
                m.max(l.abs()).max(r.abs())
            })
        })
        .collect()
}

/// Look-ahead limiter on true peaks: 4 ms of warning, 80 ms of release.
fn limit(samples: &mut [f32], ceiling: f32, rate: u32) {
    let look = rate as usize / 250;
    let need: Vec<f32> = peaks(samples)
        .into_iter()
        .map(|p| (ceiling / p.max(1.0e-9)).min(1.0))
        .collect();
    let n = need.len();
    // Lowest gain wanted in the next `look` samples, then a release.
    let mut window = std::collections::VecDeque::new();
    let mut hold = vec![1.0_f32; n];
    for i in (0..n).rev() {
        while window.back().is_some_and(|j: &usize| need[*j] >= need[i]) {
            window.pop_back();
        }
        window.push_back(i);
        while window.front().is_some_and(|j| *j > i + look) {
            window.pop_front();
        }
        hold[i] = window.front().map_or(1.0, |j| need[*j]);
    }
    let release = (-1.0 / (0.08 * rate as f32)).exp();
    let mut gain = 1.0_f32;
    for h in &mut hold {
        gain = if *h < gain {
            *h
        } else {
            *h + (gain - *h) * release
        };
        *h = gain;
    }
    // Averaging over the look-ahead turns each step down into a ramp that
    // reaches the needed gain exactly when the peak arrives.
    // Before the film starts the gain is already where the first peak needs it.
    let first = hold.first().copied().unwrap_or(1.0);
    let mut sum = f64::from(first) * look as f64;
    for i in 0..n {
        let leaving = if i >= look { hold[i - look] } else { first };
        sum += f64::from(hold[i]) - f64::from(leaving);
        let g = ((sum / look as f64) as f32).min(need[i]);
        samples[i * 2] *= g;
        samples[i * 2 + 1] *= g;
    }
}

/// Master `audio` in place: rumble filter, glue compression, soft saturation,
/// loudness to target under a true-peak ceiling, clean edges.
pub fn finish(audio: &mut AudioBuffer, target: Target) -> Result<Loudness> {
    let rate = audio.sample_rate();
    if rate != 48_000 {
        return Err(Error::audio("mastering runs at 48 kHz"));
    }
    let samples = audio.samples_mut();
    let mut rumble = [Biquad::high_pass(28.0, f64::from(rate)); 2];
    let attack = (-1.0 / (0.015 * rate as f32)).exp();
    let release = (-1.0 / (0.12 * rate as f32)).exp();
    let detect = (-1.0 / (0.005 * rate as f32)).exp();
    let (mut power, mut cut) = (0.0_f32, 0.0_f32);
    for pair in samples.as_chunks_mut::<2>().0 {
        for (x, hp) in pair.iter_mut().zip(&mut rumble) {
            *x = hp.run(f64::from(*x)) as f32;
        }
        let now = (pair[0] * pair[0] + pair[1] * pair[1]) * 0.5;
        power = now + (power - now) * detect;
        // 2:1 above -14 dBFS.
        let over = (10.0 * power.max(1.0e-12).log10() + 14.0).max(0.0) * 0.5;
        cut = over + (cut - over) * if over > cut { attack } else { release };
        let gain = 10.0_f32.powf(-cut / 20.0);
        for x in pair {
            *x = (*x * gain * 1.035).tanh() / 1.15_f32.tanh();
        }
    }
    let ceiling = 10.0_f32.powf(target.true_peak / 20.0);
    for _ in 0..8 {
        let now = integrated(samples, rate);
        if now <= -70.0 {
            break;
        }
        let miss = target.lufs - now as f32;
        let gain = 10.0_f32.powf(miss / 20.0);
        samples.iter_mut().for_each(|s| *s *= gain);
        limit(samples, ceiling, rate);
        if miss.abs() < 0.05 {
            break;
        }
    }
    edges(samples, rate, target.end_fade);
    measure(audio)
}

/// Raised-cosine fades from and to exact silence.
fn edges(samples: &mut [f32], rate: u32, end: f32) {
    let n = samples.len() / 2;
    let head = (rate as usize * 3 / 1000).min(n);
    let quiet = (rate as usize / 100).min(n);
    let tail = ((end * rate as f32) as usize).clamp(1, n.max(1));
    let curve = |u: f32| 0.5 - 0.5 * (std::f32::consts::PI * u.clamp(0.0, 1.0)).cos();
    for (i, pair) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let left = (n - i).saturating_sub(quiet + 1);
        let g = curve(i as f32 / head.max(1) as f32) * curve(left as f32 / tail as f32);
        pair.iter_mut().for_each(|s| *s *= g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_can_open_on_a_loud_hit() {
        let mut samples: Vec<f32> = (0..9_600)
            .flat_map(|i| {
                let s = 2.0 * (std::f32::consts::TAU * 200.0 * i as f32 / 48_000.0).cos();
                [s, s]
            })
            .collect();
        let before = samples.clone();
        limit(&mut samples, 0.5, 48_000);
        // One gain for the whole of a steady tone: nothing is clipped.
        for (after, before) in samples.iter().zip(&before).filter(|(_, b)| b.abs() > 0.1) {
            assert!((after / before - 0.25).abs() < 0.01, "{}", after / before);
        }
    }

    fn sine(hz: f32, amp: f32, seconds: usize) -> AudioBuffer {
        let samples = (0..48_000 * seconds)
            .flat_map(|i| {
                let s = amp * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
                [s, s]
            })
            .collect();
        AudioBuffer::from_samples(48_000, samples).expect("audio")
    }

    #[test]
    fn reference_tone_reads_its_level() {
        // EBU Tech 3341, case 1: a stereo 1 kHz sine at -23 dBFS reads -23 LUFS.
        let tone = sine(1000.0, 10.0_f32.powf(-23.0 / 20.0), 20);
        let got = measure(&tone).expect("measure");
        assert!((got.integrated + 23.0).abs() < 0.1, "{got:?}");
        assert!((got.true_peak + 23.0).abs() < 0.2, "{got:?}");
        assert!(got.range < 0.1, "{got:?}");
    }

    #[test]
    fn true_peak_sees_between_samples() {
        // A quarter-rate sine sampled at 45 degrees hides 3 dB of its peak.
        let samples = (0..48_000)
            .flat_map(|i| {
                let s = 0.5
                    * (std::f32::consts::FRAC_PI_2 * i as f32 + std::f32::consts::FRAC_PI_4).sin();
                [s, s]
            })
            .collect();
        let audio = AudioBuffer::from_samples(48_000, samples).expect("audio");
        let got = measure(&audio).expect("measure").true_peak;
        assert!((got + 6.02).abs() < 0.3, "{got}");
    }

    #[test]
    fn finishing_hits_the_target_and_ends_silent() {
        let mut audio = sine(220.0, 0.05, 6);
        for (i, s) in audio.samples_mut().iter_mut().enumerate() {
            if i % 48_000 < 600 {
                *s *= 18.0;
            }
        }
        let got = finish(&mut audio, Target::default()).expect("master");
        assert!((got.integrated + 14.0).abs() < 0.3, "{got:?}");
        assert!(got.true_peak < -2.0, "{got:?}");
        let samples = audio.samples();
        assert!(samples[samples.len() - 900..].iter().all(|s| *s == 0.0));
        assert_eq!(samples[0], 0.0);
    }
}
