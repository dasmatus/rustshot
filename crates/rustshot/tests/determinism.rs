use rustshot::{fill_circle, Color, Face, FilmSpec, FnScene, Fps, Frame, Scene, Typefaces, Vec2};

fn spec() -> FilmSpec {
    FilmSpec {
        title: "det".into(),
        width: 160,
        height: 90,
        fps: Fps::new(24).expect("fps"),
        duration_ns: 500_000_000,
        sample_rate: 48_000,
    }
}

#[test]
fn identical_timestamps_produce_identical_frames() {
    let mut scene = FnScene::new(spec(), |t_ns| {
        let mut frame = Frame::filled(160, 90, Color::rgb(8, 8, 10))?;
        let x = 20.0 + (t_ns as f32 / 1_000_000_000.0) * 80.0;
        fill_circle(
            &mut frame,
            Vec2::new(x, 45.0),
            12.0,
            Color::rgb(255, 151, 76),
        );
        Ok(frame)
    });

    let a = scene.frame(125_000_000).expect("frame a");
    let b = scene.frame(125_000_000).expect("frame b");
    assert_eq!(a.pixels(), b.pixels());

    let later = scene.frame(250_000_000).expect("later");
    assert_ne!(a.pixels(), later.pixels());
}

#[test]
fn typography_raster_is_deterministic() {
    let mut faces_a = Typefaces::bundled().expect("font");
    let mut faces_b = Typefaces::bundled().expect("font");
    let mut a = Frame::filled(200, 60, Color::rgb(16, 18, 21)).expect("frame");
    let mut b = Frame::filled(200, 60, Color::rgb(16, 18, 21)).expect("frame");
    let spec = rustshot::TextDraw {
        x: 12.0,
        y: 40.0,
        px: 28.0,
        face: Face::Bold,
        color: Color::rgb(246, 240, 218),
    };
    faces_a.draw(&mut a, "RUSTSHOT", spec);
    faces_b.draw(&mut b, "RUSTSHOT", spec);
    assert_eq!(a.pixels(), b.pixels());
    assert!(a.pixels().iter().any(|channel| *channel > 40));
}
