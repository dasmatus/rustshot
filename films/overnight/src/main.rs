//! Overnight. I built an operating system and deleted it. LosOS deletes itself
//! every night and keeps your files.
//!
//! `BRIEF.md` has the facts behind each line and `TREATMENT.md` the beat sheet.

mod picture;
mod score;
mod timeline;

use rustshot::{run_film, AudioBuffer, FilmSpec, Fps, Frame, Params, Plan, Raster, Result, Scene};

#[derive(Clone)]
struct Overnight {
    spec: FilmSpec,
    params: Params,
    art: picture::Art,
}

impl Overnight {
    fn new() -> Result<Self> {
        let fps = Fps::new(timeline::FPS)?;
        let spec = FilmSpec {
            title: "Overnight".to_string(),
            width: 1920,
            height: 1080,
            fps,
            duration_ns: fps.t_ns(u64::from(timeline::TOTAL)),
            sample_rate: rustshot::synth::RATE,
        };
        spec.validate()?;
        Ok(Self {
            spec,
            params: Params::new(),
            art: picture::Art::load()?,
        })
    }
}

impl Scene for Overnight {
    fn spec(&self) -> &FilmSpec {
        &self.spec
    }

    fn params(&self) -> &Params {
        &self.params
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame> {
        let mut frame = Frame::new(self.spec.width, self.spec.height)?;
        let mut raster = Raster::new();
        picture::draw(
            &self.art,
            &mut frame,
            &mut raster,
            self.spec.fps.frame_at(t_ns),
        )?;
        Ok(frame)
    }

    fn soundtrack(&mut self) -> Result<AudioBuffer> {
        score::compose()
    }

    fn fork(&self) -> Option<Box<dyn Scene + Send>> {
        Some(Box::new(self.clone()))
    }

    fn shutter_samples(&self, t_ns: u64) -> u32 {
        timeline::shutter(self.spec.fps.frame_at(t_ns))
    }

    fn plan(&self) -> Option<Plan> {
        Some(timeline::plan())
    }
}

fn main() {
    let result = Overnight::new().and_then(|mut film| run_film(&mut film));
    if let Err(err) = result {
        rustshot::runtime::report(err);
    }
}
