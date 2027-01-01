use crate::error::{Error, Result};

/// Nanoseconds in one millisecond.
pub const NS_PER_MS: u64 = 1_000_000;
/// Nanoseconds in one second.
pub const NS_PER_S: u64 = 1_000_000_000;

/// Convert milliseconds to nanoseconds.
pub const fn ms(millis: u64) -> u64 {
    millis.saturating_mul(NS_PER_MS)
}

/// Convert seconds to nanoseconds.
pub const fn secs(seconds: u64) -> u64 {
    seconds.saturating_mul(NS_PER_S)
}

/// Frames per second. Integer rates keep frame timestamps exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fps {
    numer: u32,
    denom: u32,
}

impl Fps {
    pub fn new(fps: u32) -> Result<Self> {
        Self::rational(fps, 1)
    }

    pub fn rational(numer: u32, denom: u32) -> Result<Self> {
        if numer == 0 || denom == 0 {
            return Err(Error::spec(
                "fps numerator and denominator must be non-zero",
            ));
        }
        Ok(Self { numer, denom })
    }

    pub fn numer(self) -> u32 {
        self.numer
    }

    pub fn denom(self) -> u32 {
        self.denom
    }

    /// Timestamp of frame `index` from the start of the film.
    pub fn t_ns(self, index: u64) -> u64 {
        index
            .saturating_mul(u64::from(self.denom))
            .saturating_mul(NS_PER_S)
            / u64::from(self.numer)
    }

    /// Number of frames covering `[0, duration_ns)`.
    pub fn frame_count(self, duration_ns: u64) -> u64 {
        if duration_ns == 0 {
            return 0;
        }
        let numer = u128::from(duration_ns) * u128::from(self.numer);
        let denom = u128::from(NS_PER_S) * u128::from(self.denom);
        numer.div_ceil(denom) as u64
    }

    /// Fractional frame at `t_ns`, for motion that moves between frames.
    pub fn frame_at(self, t_ns: u64) -> f32 {
        (t_ns as f64 * f64::from(self.numer) / f64::from(self.denom) / NS_PER_S as f64) as f32
    }

    /// The frame showing at `t_ns`: the last one whose [`Self::t_ns`] is not
    /// after it. Timestamps are rounded down, so a plain division would put the
    /// start of many frames in the frame before.
    pub fn frame_index(self, t_ns: u64) -> u64 {
        let numer = (u128::from(t_ns) + 1) * u128::from(self.numer);
        let denom = u128::from(NS_PER_S) * u128::from(self.denom);
        (numer.div_ceil(denom) - 1) as u64
    }
}

/// Half-open interval `[from_ns, to_ns)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from_ns: u64,
    pub to_ns: u64,
}

impl Span {
    pub fn new(from_ns: u64, to_ns: u64) -> Result<Self> {
        if to_ns < from_ns {
            return Err(Error::timeline("span to_ns must be >= from_ns"));
        }
        Ok(Self { from_ns, to_ns })
    }

    pub fn duration_ns(self) -> u64 {
        self.to_ns.saturating_sub(self.from_ns)
    }

    pub fn contains(self, t_ns: u64) -> bool {
        t_ns >= self.from_ns && t_ns < self.to_ns
    }

    /// Normalized position of `t_ns` in the span, clamped to `0..=1`.
    pub fn progress(self, t_ns: u64) -> f32 {
        let duration = self.duration_ns();
        if duration == 0 {
            return if t_ns >= self.to_ns { 1.0 } else { 0.0 };
        }
        if t_ns <= self.from_ns {
            0.0
        } else if t_ns >= self.to_ns {
            1.0
        } else {
            (t_ns - self.from_ns) as f32 / duration as f32
        }
    }
}

/// Shared picture/sound clock. Beat `n` lands at `n * 60 / bpm` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeatGrid {
    bpm: f64,
}

impl BeatGrid {
    pub fn new(bpm: f64) -> Result<Self> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(Error::spec("bpm must be a positive finite number"));
        }
        Ok(Self { bpm })
    }

    pub fn bpm(self) -> f64 {
        self.bpm
    }

    pub fn beat_ns(self, beat: u64) -> u64 {
        ((beat as f64) * 60.0 * (NS_PER_S as f64) / self.bpm).round() as u64
    }

    pub fn beat_s(self, beat: u64) -> f64 {
        (beat as f64) * 60.0 / self.bpm
    }

    pub fn duration_ns(self, beats: u64) -> u64 {
        self.beat_ns(beats)
    }

    /// Sample index of `beat` at `sample_rate`, rounded to nearest sample.
    pub fn beat_sample(self, beat: u64, sample_rate: u32) -> u64 {
        let ns = self.beat_ns(beat);
        let rounded = ((ns as u128) * u128::from(sample_rate) + u128::from(NS_PER_S / 2))
            / u128::from(NS_PER_S);
        rounded as u64
    }
}

/// Linear 0→1 ramp starting at `start_ns` and lasting `duration_ns`.
pub fn ramp(t_ns: u64, start_ns: u64, duration_ns: u64) -> f32 {
    if duration_ns == 0 {
        return if t_ns >= start_ns { 1.0 } else { 0.0 };
    }
    if t_ns <= start_ns {
        0.0
    } else if t_ns >= start_ns.saturating_add(duration_ns) {
        1.0
    } else {
        (t_ns - start_ns) as f32 / duration_ns as f32
    }
}

/// 1 at `at_ns`, then linear decay to 0 over `duration_ns`.
pub fn flash(t_ns: u64, at_ns: u64, duration_ns: u64) -> f32 {
    1.0 - ramp(t_ns, at_ns, duration_ns)
}

/// Convert a timestamp to a sample index at `sample_rate`.
pub fn t_ns_to_sample(t_ns: u64, sample_rate: u32) -> u64 {
    ((t_ns as u128) * u128::from(sample_rate) / u128::from(NS_PER_S)) as u64
}

/// Convert a sample index to nanoseconds at `sample_rate`.
pub fn sample_to_t_ns(sample: u64, sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    ((sample as u128) * u128::from(NS_PER_S) / u128::from(sample_rate)) as u64
}
