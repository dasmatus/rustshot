//! Instruments and effects for a procedural score. Deterministic for a seed.
//!
//! The voices follow cinetic's `synth.py` (MIT; see `NOTICE.md`). Each one is a
//! mono [`Voice`] peaking near 1. Place them on a [`Bus`], then hand the sum to
//! [`crate::mastering::finish`].

use crate::audio::AudioBuffer;
use crate::error::{Error, Result};
use std::f32::consts::TAU;

/// Every voice renders at this rate.
pub const RATE: u32 = 48_000;
const SR: f32 = RATE as f32;

/// Mono samples at [`RATE`].
pub type Voice = Vec<f32>;

/// Equal-tempered frequency of a MIDI note. 69 is A4.
pub fn midi(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

fn render(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Voice {
    let n = (seconds * SR).round().max(1.0) as usize;
    (0..n).map(|i| f(i as f32 / SR)).collect()
}

/// White noise in `-1..1`.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// A sine whose phase is integrated, so a glide stays in tune.
#[derive(Default)]
struct Osc(f32);

impl Osc {
    fn sine(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / SR).fract();
        (self.0 * TAU).sin()
    }

    /// Band-limited saw (polyBLEP).
    fn saw(&mut self, hz: f32) -> f32 {
        let dt = hz / SR;
        self.0 = (self.0 + dt).fract();
        let p = self.0;
        let blep = if p < dt {
            let t = p / dt;
            t + t - t * t - 1.0
        } else if p > 1.0 - dt {
            let t = (p - 1.0) / dt;
            t * t + t + t + 1.0
        } else {
            0.0
        };
        2.0 * p - 1.0 - blep
    }
}

/// State-variable filter whose cutoff can move every sample.
#[derive(Clone, Copy, Default)]
struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    /// Low, band, and high outputs.
    fn run(&mut self, x: f32, hz: f32, q: f32) -> [f32; 3] {
        let g = (std::f32::consts::PI * hz.clamp(10.0, SR * 0.45) / SR).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        [v2, v1, x - k * v1 - v2]
    }
}

/// Kick whose pitch settles on `root`: tune it to the key.
pub fn kick(root: f32, seconds: f32) -> Voice {
    let (mut osc, mut noise, mut hp) = (Osc::default(), Noise::new(11), Svf::default());
    render(seconds, |t| {
        let hz = root + 110.0 * (-t / 0.035).exp() + 40.0 * (-t / 0.006).exp();
        let body = osc.sine(hz) * (-t / 0.2).exp();
        let click = hp.run(noise.next(), 2500.0, 0.7)[2] * (-t / 0.0025).exp() * 0.25;
        ((body * 1.1 + click) * 1.6).tanh() * 0.9
    })
}

/// Sub drop that glides onto `root`: the weight under a big hit.
pub fn boom(root: f32, seconds: f32) -> Voice {
    let (mut a, mut b) = (Osc::default(), Osc::default());
    let (mut noise, mut lp) = (Noise::new(12), Svf::default());
    render(seconds, |t| {
        let hz = root * (1.0 + (-t / 0.12).exp());
        let tone = a.sine(hz) * (-t / (seconds * 0.35)).exp()
            + b.sine(hz * 2.0) * (-t / 0.25).exp() * 0.25;
        let thump = lp.run(noise.next(), 180.0, 0.7)[0] * (-t / 0.05).exp() * 2.0;
        ((tone + thump) * 1.3).tanh() * (1.0 - (-t / 0.002).exp()) * 0.9
    })
}

/// Small wooden mallet. Tune it into octaves 5 and 6.
pub fn tick(hz: f32) -> Voice {
    modal(
        0.09,
        &[
            (hz, 0.011, 1.0),
            (hz * 2.76, 0.004, 0.22),
            (hz * 5.4, 0.0015, 0.06),
        ],
        0.25,
    )
}

/// Knock on wood for a landing.
pub fn knock(hz: f32) -> Voice {
    modal(
        0.25,
        &[
            (hz, 0.035, 0.7),
            (hz * 2.3, 0.012, 0.3),
            (140.0, 0.045, 0.6),
        ],
        0.5,
    )
}

/// A key press. Vary `seed` so a typed word does not machine-gun.
pub fn key(seed: u32) -> Voice {
    let bend = 1.0 + 0.12 * (crate::motion::rand(seed) - 0.5);
    modal(
        0.08,
        &[
            (310.0 * bend, 0.012, 0.6),
            (1180.0 * bend, 0.005, 0.35),
            (2650.0 * bend, 0.003, 0.2),
        ],
        0.55,
    )
}

fn modal(seconds: f32, modes: &[(f32, f32, f32)], strike: f32) -> Voice {
    let (mut noise, mut lp) = (Noise::new(21), Svf::default());
    render(seconds, |t| {
        let ring: f32 = modes
            .iter()
            .map(|(hz, tau, gain)| gain * (TAU * hz * t).sin() * (-t / tau).exp())
            .sum();
        let felt = lp.run(noise.next(), 4200.0, 0.7)[0] * (-t / 0.0012).exp() * strike;
        (ring + felt) * (1.0 - (-t / 0.0003).exp())
    })
}

/// Soft mallet with a bell partial: the voice for a motif.
pub fn mallet(hz: f32, seconds: f32) -> Voice {
    let tau = seconds * 0.28;
    render(seconds, |t| {
        let bend = (TAU * hz * 2.0 * t).sin() * (-t / (tau * 0.3)).exp() * 0.9;
        let body = (TAU * hz * t + bend).sin() * (-t / tau).exp();
        let bell = (TAU * hz * 4.0 * t).sin() * (-t / (tau * 0.16)).exp() * 0.16;
        (body + bell) * 0.85 * (1.0 - (-t / 0.0015).exp())
    })
}

/// A failed, damped string: the mallet with the life taken out.
pub fn dead(hz: f32) -> Voice {
    let (mut noise, mut lp) = (Noise::new(31), Svf::default());
    let mut osc = Osc::default();
    render(0.45, |t| {
        let sag = hz * (1.0 - 0.12 * (1.0 - (-t / 0.09).exp()));
        let tone = (osc.sine(sag) * 2.2).tanh() * (-t / 0.07).exp();
        let thud = lp.run(noise.next(), 420.0, 0.8)[0] * (-t / 0.04).exp() * 1.4;
        (tone * 0.7 + thud) * (1.0 - (-t / 0.001).exp())
    })
}

/// Detuned saws through a low-pass that opens from `dark` to `bright` Hz.
pub fn pad(
    notes: &[f32],
    seconds: f32,
    attack: f32,
    release: f32,
    dark: f32,
    bright: f32,
) -> Voice {
    let mut voices: Vec<(f32, Osc)> = notes
        .iter()
        .enumerate()
        .flat_map(|(i, note)| {
            [(0, -0.07), (1, 0.0), (2, 0.08)].map(|(k, detune)| {
                let start = crate::motion::rand(i as u32 * 3 + k);
                (midi(note + detune), Osc(start))
            })
        })
        .collect();
    let gain = 1.0 / (voices.len() as f32).sqrt();
    let (mut one, mut two) = (Svf::default(), Svf::default());
    render(seconds, |t| {
        let sum: f32 = voices.iter_mut().map(|(hz, osc)| osc.saw(*hz)).sum();
        let hz = dark * (bright / dark).powf((t / seconds).min(1.0));
        let low = two.run(one.run(sum, hz, 0.6)[0], hz, 0.6)[0];
        let env = (t / attack).min(1.0) * ((seconds - t) / release).clamp(0.0, 1.0);
        low * gain * env * env.sqrt()
    })
}

/// Round bass note.
pub fn bass(hz: f32, seconds: f32) -> Voice {
    let (mut sub, mut saw, mut lp) = (Osc::default(), Osc::default(), Svf::default());
    render(seconds, |t| {
        let cutoff = 180.0 + 500.0 * (-t / 0.09).exp();
        let tone = sub.sine(hz) * 0.8 + lp.run(saw.saw(hz), cutoff, 0.8)[0] * 0.5;
        let env = (1.0 - (-t / 0.004).exp()) * ((seconds - t) / 0.05).clamp(0.0, 1.0);
        (tone * 1.3).tanh() * env * (-t / (seconds * 1.6)).exp()
    })
}

/// Air moving past. Loudest at `apex` of its length, where the picture is fastest.
pub fn whoosh(seconds: f32, apex: f32, low: f32, high: f32, seed: u32) -> Voice {
    let (mut noise, mut band, mut soft) = (Noise::new(seed), Svf::default(), Svf::default());
    render(seconds, |t| {
        let u = t / seconds;
        let near = if u < apex {
            (u / apex).powi(2)
        } else {
            (1.0 - (u - apex) / (1.0 - apex)).max(0.0).powi(2)
        };
        let hz = low * (high / low).powf(near);
        let air = band.run(noise.next(), hz, 1.1)[1];
        soft.run(air, hz * 2.0, 0.6)[0] * near * 2.2
    })
}

/// Closed hat.
pub fn hat(tau: f32, seed: u32) -> Voice {
    let (mut noise, mut hp) = (Noise::new(seed), Svf::default());
    render(tau * 7.0, |t| {
        hp.run(noise.next(), 7500.0, 0.7)[2] * (-t / tau).exp() * 0.5
    })
}

/// Stereo sum at [`RATE`] with placement by time in seconds.
#[derive(Clone, Debug)]
pub struct Bus {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Bus {
    pub fn new(seconds: f64) -> Self {
        let n = (seconds * f64::from(RATE)).round() as usize;
        Self {
            left: vec![0.0; n],
            right: vec![0.0; n],
        }
    }

    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / f64::from(RATE)
    }

    /// Add `voice` at `t` seconds. `pan` runs from -1 (left) to 1 (right). The
    /// last 6 ms fade so a voice never clicks where it stops.
    pub fn place(&mut self, voice: &[f32], t: f64, gain: f32, pan: f32) {
        let start = (t * f64::from(RATE)).round() as i64;
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let (r, l) = angle.sin_cos();
        let fade = (0.006 * SR) as usize;
        for (i, s) in voice.iter().enumerate() {
            let Ok(at) = usize::try_from(start + i as i64) else {
                continue;
            };
            if at >= self.left.len() {
                break;
            }
            let tail = ((voice.len() - i) as f32 / fade as f32).min(1.0);
            let s = s * gain * tail;
            self.left[at] += s * l;
            self.right[at] += s * r;
        }
    }

    /// Place a swell so the point at `apex` of its length lands on `t`.
    pub fn place_apex(&mut self, voice: &[f32], apex: f32, t: f64, gain: f32, pan: f32) {
        let lead = f64::from(apex) * voice.len() as f64 / f64::from(RATE);
        self.place(voice, t - lead, gain, pan);
    }

    pub fn add(&mut self, other: &Bus, gain: f32) {
        for (a, b) in self.left.iter_mut().zip(&other.left) {
            *a += b * gain;
        }
        for (a, b) in self.right.iter_mut().zip(&other.right) {
            *a += b * gain;
        }
    }

    /// Scale by a gain that depends on time in seconds.
    pub fn shape(&mut self, gain: impl Fn(f64) -> f32) {
        for (i, (l, r)) in self.left.iter_mut().zip(&mut self.right).enumerate() {
            let g = gain(i as f64 / f64::from(RATE));
            *l *= g;
            *r *= g;
        }
    }

    /// Pull the level down at each hit and let it recover: the kick makes room.
    pub fn duck(&mut self, hits: &[f64], depth: f32, recover: f64) {
        self.shape(|t| {
            let deepest = hits
                .iter()
                .filter(|h| t >= **h && t - **h < recover * 6.0)
                .map(|h| (-(t - h) / recover).exp() as f32)
                .fold(0.0, f32::max);
            1.0 - depth * deepest
        });
    }

    /// Room made from this bus, wet only. `seconds` is the decay time.
    pub fn reverb(&self, seconds: f32) -> Self {
        Self {
            left: room(&self.left, seconds, 0),
            right: room(&self.right, seconds, 23),
        }
    }

    pub fn into_audio(self) -> Result<AudioBuffer> {
        let pairs = self.left.iter().zip(&self.right);
        AudioBuffer::from_samples(RATE, pairs.flat_map(|(l, r)| [*l, *r]).collect())
    }
}

/// Schroeder reverb: eight damped combs into four allpasses, after a high-pass
/// that keeps the low end dry.
fn room(input: &[f32], seconds: f32, spread: usize) -> Vec<f32> {
    const COMBS: [usize; 8] = [1215, 1293, 1390, 1476, 1548, 1623, 1695, 1760];
    const PASSES: [usize; 4] = [605, 480, 371, 245];
    let mut combs: Vec<(Vec<f32>, usize, f32, f32)> = COMBS
        .iter()
        .map(|n| {
            let n = n + spread;
            let feedback = 10.0_f32.powf(-3.0 * n as f32 / SR / seconds);
            (vec![0.0; n], 0, 0.0, feedback)
        })
        .collect();
    let mut passes: Vec<(Vec<f32>, usize)> =
        PASSES.iter().map(|n| (vec![0.0; n + spread], 0)).collect();
    let mut hp = Svf::default();
    input
        .iter()
        .map(|x| {
            let x = hp.run(*x, 250.0, 0.7)[2] * 0.12;
            let mut sum = 0.0;
            for (line, at, damp, feedback) in &mut combs {
                let out = line[*at];
                *damp = out * 0.72 + *damp * 0.28;
                line[*at] = x + *damp * *feedback;
                *at = (*at + 1) % line.len();
                sum += out;
            }
            for (line, at) in &mut passes {
                let held = line[*at];
                let kept = sum + held * 0.5;
                line[*at] = kept;
                *at = (*at + 1) % line.len();
                sum = held - kept * 0.5;
            }
            sum
        })
        .collect()
}

/// Guard for films that hand a [`Bus`] to a spec with another sample rate.
pub fn require_rate(sample_rate: u32) -> Result<()> {
    if sample_rate == RATE {
        Ok(())
    } else {
        Err(Error::audio(format!(
            "synth voices run at {RATE} Hz, not {sample_rate}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_are_finite_bounded_and_repeatable() {
        let all = || {
            vec![
                kick(55.0, 0.5),
                boom(41.0, 1.5),
                tick(1100.0),
                knock(500.0),
                key(3),
                mallet(440.0, 1.0),
                dead(220.0),
                pad(&[62.0, 65.0, 69.0], 1.0, 0.2, 0.3, 300.0, 1800.0),
                bass(73.4, 0.4),
                whoosh(1.0, 0.6, 200.0, 2400.0, 5),
                hat(0.02, 9),
            ]
        };
        for (i, voice) in all().iter().enumerate() {
            let peak = voice.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!((0.1..2.5).contains(&peak), "voice {i} peaks at {peak}");
        }
        assert_eq!(all(), all());
    }

    #[test]
    fn a_swell_lands_its_apex() {
        let voice = vec![1.0; RATE as usize];
        let mut bus = Bus::new(3.0);
        bus.place_apex(&voice, 0.5, 2.0, 1.0, 0.0);
        assert_eq!(bus.left[(1.49 * SR) as usize], 0.0);
        assert!(bus.left[(1.51 * SR) as usize] > 0.5);
    }

    #[test]
    fn reverb_decays() {
        let mut bus = Bus::new(3.0);
        bus.place(&tick(900.0), 0.0, 1.0, 0.0);
        let wet = bus.reverb(1.0);
        let rms = |a: f32, b: f32| {
            let s = &wet.left[(a * SR) as usize..(b * SR) as usize];
            (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
        };
        assert!(rms(0.05, 0.3) > 0.0);
        assert!(rms(1.1, 1.3) < rms(0.1, 0.3) * 0.01);
    }
}
