use crate::error::{Error, Result};
use crate::time::{sample_to_t_ns, t_ns_to_sample, BeatGrid, NS_PER_S};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Interleaved stereo `f32` soundtrack on the film clock.
#[derive(Clone, Debug)]
pub struct AudioBuffer {
    sample_rate: u32,
    samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn silence(duration_ns: u64, sample_rate: u32) -> Result<Self> {
        if sample_rate == 0 {
            return Err(Error::audio("sample rate must be non-zero"));
        }
        let frames = t_ns_to_sample(duration_ns, sample_rate) as usize;
        Ok(Self {
            sample_rate,
            samples: vec![0.0; frames.saturating_mul(2)],
        })
    }

    /// Wrap interleaved stereo samples.
    pub fn from_samples(sample_rate: u32, samples: Vec<f32>) -> Result<Self> {
        if sample_rate == 0 {
            return Err(Error::audio("sample rate must be non-zero"));
        }
        if samples.len() % 2 != 0 {
            return Err(Error::audio("stereo audio needs an even sample count"));
        }
        Ok(Self {
            sample_rate,
            samples,
        })
    }

    pub fn samples_mut(&mut self) -> &mut [f32] {
        &mut self.samples
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn duration_ns(&self) -> u64 {
        sample_to_t_ns(self.frames() as u64, self.sample_rate)
    }

    pub fn mix_at(&mut self, t_ns: u64, voice: &AudioBuffer) -> Result<()> {
        if voice.sample_rate != self.sample_rate {
            return Err(Error::audio(
                "cannot mix buffers with different sample rates",
            ));
        }
        let start = t_ns_to_sample(t_ns, self.sample_rate) as usize;
        voice
            .samples
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .for_each(|(i, pair)| {
                let dst = start + i;
                if dst < self.frames() {
                    self.samples[dst * 2] += pair[0];
                    self.samples[dst * 2 + 1] += pair[1];
                }
            });
        Ok(())
    }

    pub fn apply_gain(&mut self, gain: f32) {
        self.samples.iter_mut().for_each(|s| *s *= gain);
    }

    pub fn peak(&self) -> f32 {
        self.samples.iter().map(|s| s.abs()).fold(0.0_f32, f32::max)
    }

    pub fn write_wav(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut writer = BufWriter::new(File::create(path)?);
        let frames = self.frames() as u32;
        let data_bytes = frames.saturating_mul(4);
        let riff_size = 36 + data_bytes;
        writer.write_all(b"RIFF")?;
        writer.write_all(&riff_size.to_le_bytes())?;
        writer.write_all(b"WAVE")?;
        writer.write_all(b"fmt ")?;
        writer.write_all(&16u32.to_le_bytes())?;
        writer.write_all(&1u16.to_le_bytes())?;
        writer.write_all(&2u16.to_le_bytes())?;
        writer.write_all(&self.sample_rate.to_le_bytes())?;
        let byte_rate = self.sample_rate.saturating_mul(4);
        writer.write_all(&byte_rate.to_le_bytes())?;
        writer.write_all(&4u16.to_le_bytes())?;
        writer.write_all(&16u16.to_le_bytes())?;
        writer.write_all(b"data")?;
        writer.write_all(&data_bytes.to_le_bytes())?;
        self.samples.iter().try_for_each(|sample| {
            let clipped = sample.clamp(-1.0, 1.0);
            let q = (clipped * 32767.0).round() as i16;
            writer.write_all(&q.to_le_bytes()).map_err(Error::from)
        })?;
        writer.flush()?;
        Ok(())
    }
}

/// Decaying harmonic tick, mixed equally to both channels.
pub fn harmonic_tick(
    sample_rate: u32,
    freq_hz: f32,
    duration_s: f32,
    gain: f32,
) -> Result<AudioBuffer> {
    voice(sample_rate, duration_s, |t, _i| {
        let env = (-t * 18.0).exp();
        let fund = (std::f32::consts::TAU * freq_hz * t).sin();
        let oct = 0.35 * (std::f32::consts::TAU * freq_hz * 2.0 * t).sin();
        (fund + oct) * env * gain
    })
}

/// Rising sine sweep used as anticipation into a hit.
pub fn anticipation_riser(
    sample_rate: u32,
    duration_s: f32,
    start_hz: f32,
    end_hz: f32,
    gain: f32,
) -> Result<AudioBuffer> {
    voice(sample_rate, duration_s, |t, _i| {
        let u = (t / duration_s.max(1.0e-4)).clamp(0.0, 1.0);
        let freq = start_hz + (end_hz - start_hz) * u * u;
        let env = u * u;
        (std::f32::consts::TAU * freq * t).sin() * env * gain
    })
}

/// Short noise burst for contact transients.
pub fn click(sample_rate: u32, duration_s: f32, gain: f32) -> Result<AudioBuffer> {
    voice(sample_rate, duration_s, |t, i| {
        let env = (-t * 80.0).exp();
        let n = hash_noise(i);
        n * env * gain
    })
}

/// Place a voice on the beat grid and mix it into `dest`.
pub fn mix_on_beat(
    dest: &mut AudioBuffer,
    grid: BeatGrid,
    beat: u64,
    voice: &AudioBuffer,
) -> Result<()> {
    dest.mix_at(grid.beat_ns(beat), voice)
}

fn voice(
    sample_rate: u32,
    duration_s: f32,
    mut sample_fn: impl FnMut(f32, u64) -> f32,
) -> Result<AudioBuffer> {
    if sample_rate == 0 {
        return Err(Error::audio("sample rate must be non-zero"));
    }
    if duration_s <= 0.0 {
        return Err(Error::audio("voice duration must be positive"));
    }
    let frames = ((duration_s * sample_rate as f32).round() as usize).max(1);
    let samples = (0..frames)
        .flat_map(|i| {
            let t = i as f32 / sample_rate as f32;
            let s = sample_fn(t, i as u64);
            [s, s]
        })
        .collect();
    Ok(AudioBuffer {
        sample_rate,
        samples,
    })
}

fn hash_noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x >> 40) as f32 / 16_777_215.0) * 2.0 - 1.0
}

/// Soft-clip the master so peaks stay inside `[-ceiling, ceiling]`.
pub fn master(buffer: &mut AudioBuffer, ceiling: f32) {
    let ceiling = ceiling.clamp(0.05, 1.0);
    buffer.samples.iter_mut().for_each(|s| {
        *s = (*s / ceiling).tanh() * ceiling;
    });
}

pub fn samples_for_duration(duration_ns: u64, sample_rate: u32) -> u64 {
    t_ns_to_sample(duration_ns, sample_rate)
}

pub fn ns_per_sample(sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        0
    } else {
        NS_PER_S / u64::from(sample_rate)
    }
}
