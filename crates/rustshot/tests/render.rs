//! Rendering on several cores, and through a shutter.

use rustshot::render::{each_frame, expose, RenderOptions};
use rustshot::runtime::parse_range;
use rustshot::{
    fill_circle, AudioBuffer, Cli, Color, FilmSpec, FnScene, Fps, Frame, Params, Result, Scene,
    Vec2,
};

struct Dot {
    spec: FilmSpec,
    params: Params,
    samples: u32,
    forks: bool,
}

fn dot(samples: u32, forks: bool) -> Dot {
    Dot {
        spec: FilmSpec {
            title: "dot".into(),
            width: 96,
            height: 48,
            fps: Fps::new(60).expect("fps"),
            duration_ns: 500_000_000,
            sample_rate: 48_000,
        },
        params: Params::new(),
        samples,
        forks,
    }
}

impl Scene for Dot {
    fn spec(&self) -> &FilmSpec {
        &self.spec
    }

    fn params(&self) -> &Params {
        &self.params
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame> {
        let mut frame = Frame::filled(96, 48, Color::rgb(0, 0, 0))?;
        let x = 10.0 + t_ns as f32 / 1.0e9 * 150.0;
        fill_circle(
            &mut frame,
            Vec2::new(x, 24.0),
            6.0,
            Color::rgb(255, 255, 255),
        );
        Ok(frame)
    }

    fn soundtrack(&mut self) -> Result<AudioBuffer> {
        AudioBuffer::silence(self.spec.duration_ns, 48_000)
    }

    fn fork(&self) -> Option<Box<dyn Scene + Send>> {
        self.forks
            .then(|| Box::new(dot(self.samples, true)) as Box<dyn Scene + Send>)
    }

    fn shutter_samples(&self, _t_ns: u64) -> u32 {
        self.samples
    }
}

fn frames(scene: &mut Dot, range: std::ops::Range<u64>) -> Vec<(u64, Vec<u8>)> {
    let mut out = Vec::new();
    each_frame(scene, range, false, |index, frame| {
        out.push((index, frame.pixels().to_vec()));
        Ok(())
    })
    .expect("render");
    out
}

#[test]
fn every_core_draws_the_same_film_in_order() {
    let serial = frames(&mut dot(4, false), 0..30);
    let parallel = frames(&mut dot(4, true), 0..30);
    assert_eq!(serial.len(), 30);
    assert!(serial.iter().map(|(i, _)| *i).eq(0..30));
    assert!(serial == parallel);
}

#[test]
fn a_range_matches_the_same_frames_of_the_whole_film() {
    let all = frames(&mut dot(4, true), 0..30);
    assert!(frames(&mut dot(4, true), 7..13) == all[7..13]);
}

#[test]
fn the_shutter_smears_motion_and_a_draft_skips_it() {
    let grey = |frame: &Frame| {
        frame
            .pixels()
            .chunks(4)
            .filter(|p| p[0] > 20 && p[0] < 235)
            .count()
    };
    let sharp = expose(&mut dot(1, false), 10, false).expect("sharp");
    let blurred = expose(&mut dot(8, false), 10, false).expect("blurred");
    let draft = expose(&mut dot(8, false), 10, true).expect("draft");
    assert!(grey(&blurred) > grey(&sharp));
    assert_eq!(draft.pixels(), sharp.pixels());
}

#[test]
fn blur_keeps_the_colour_of_an_edge_over_nothing() {
    let mut scene = FnScene::new(dot(1, false).spec, |t_ns| {
        let mut frame = Frame::new(96, 48)?;
        let x = 10.0 + t_ns as f32 / 1.0e9 * 600.0;
        fill_circle(
            &mut frame,
            Vec2::new(x, 24.0),
            6.0,
            Color::rgb(255, 255, 255),
        );
        Ok(frame)
    });
    struct Blurred<S>(S);
    impl<S: Scene> Scene for Blurred<S> {
        fn spec(&self) -> &FilmSpec {
            self.0.spec()
        }
        fn params(&self) -> &Params {
            self.0.params()
        }
        fn frame(&mut self, t_ns: u64) -> Result<Frame> {
            self.0.frame(t_ns)
        }
        fn soundtrack(&mut self) -> Result<AudioBuffer> {
            self.0.soundtrack()
        }
        fn shutter_samples(&self, _t_ns: u64) -> u32 {
            8
        }
    }
    let _ = scene.frame(0).expect("plain");
    let frame = expose(&mut Blurred(scene), 5, false).expect("blurred");
    let soft: Vec<_> = frame
        .pixels()
        .chunks(4)
        .filter(|p| p[3] > 16 && p[3] < 240)
        .collect();
    assert!(!soft.is_empty());
    assert!(soft.iter().all(|p| p[0] > 200), "{soft:?}");
}

#[test]
fn preview_flags_parse() {
    let cli = Cli::parse([
        "film", "--sheet", "s.png", "--step", "f30", "--range", "f10..f20", "--draft", "--check",
    ])
    .expect("cli");
    assert!(cli.draft && cli.check);
    let fps = Fps::new(60).expect("fps");
    assert_eq!(parse_range("f10..f20", fps).expect("range"), 10..20);
    let backwards = RenderOptions {
        frames: Some(parse_range("f20..f10", fps).expect("range")),
        ..RenderOptions::default()
    };
    assert!(backwards.range(30).is_err());
    assert!(parse_range("f20", fps).is_err());
}
