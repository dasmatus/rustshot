use crate::audio::AudioBuffer;
use crate::error::{Error, Result};
use crate::frame::Frame;
use crate::params::Params;
use crate::plan::Plan;
use crate::time::Fps;

/// Canvas, clock, and duration for a film.
#[derive(Clone, Debug)]
pub struct FilmSpec {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub fps: Fps,
    pub duration_ns: u64,
    pub sample_rate: u32,
}

impl FilmSpec {
    pub fn validate(&self) -> Result<()> {
        if self.width == 0 || self.height == 0 {
            return Err(Error::spec("width and height must be non-zero"));
        }
        if self.width % 2 != 0 || self.height % 2 != 0 {
            return Err(Error::spec("width and height must be even for yuv420p MP4"));
        }
        if self.duration_ns == 0 {
            return Err(Error::spec("duration_ns must be non-zero"));
        }
        if self.sample_rate == 0 {
            return Err(Error::spec("sample_rate must be non-zero"));
        }
        Ok(())
    }

    pub fn frame_count(&self) -> u64 {
        self.fps.frame_count(self.duration_ns)
    }
}

/// A film is a pure function from a nanosecond timestamp to a frame,
/// paired with a soundtrack on the same clock.
pub trait Scene {
    fn spec(&self) -> &FilmSpec;

    fn params(&self) -> &Params {
        static EMPTY: std::sync::OnceLock<Params> = std::sync::OnceLock::new();
        EMPTY.get_or_init(Params::new)
    }

    fn apply_params(&mut self, _params: &Params) -> Result<()> {
        Ok(())
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame>;

    fn soundtrack(&mut self) -> Result<AudioBuffer>;

    /// An independent copy for another render thread. It must draw the same
    /// pixels for the same `t_ns`. `None` renders on one thread.
    fn fork(&self) -> Option<Box<dyn Scene + Send>> {
        None
    }

    /// Instants to average for motion blur around `t_ns`. Ask for more only while
    /// something moves over 12 px a frame, about one per 3 px of travel.
    fn shutter_samples(&self, _t_ns: u64) -> u32 {
        1
    }

    /// Acts, cues, and copy for `--check`.
    fn plan(&self) -> Option<Plan> {
        None
    }
}

/// Wrap a pure `t_ns -> Frame` function as a silent scene.
pub struct FnScene<F>
where
    F: FnMut(u64) -> Result<Frame>,
{
    spec: FilmSpec,
    params: Params,
    render: F,
}

impl<F> FnScene<F>
where
    F: FnMut(u64) -> Result<Frame>,
{
    pub fn new(spec: FilmSpec, render: F) -> Self {
        Self {
            spec,
            params: Params::new(),
            render,
        }
    }
}

impl<F> Scene for FnScene<F>
where
    F: FnMut(u64) -> Result<Frame>,
{
    fn spec(&self) -> &FilmSpec {
        &self.spec
    }

    fn params(&self) -> &Params {
        &self.params
    }

    fn apply_params(&mut self, params: &Params) -> Result<()> {
        self.params = params.clone();
        Ok(())
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame> {
        (self.render)(t_ns)
    }

    fn soundtrack(&mut self) -> Result<AudioBuffer> {
        AudioBuffer::silence(self.spec.duration_ns, self.spec.sample_rate)
    }
}
