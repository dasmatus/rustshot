use rustshot::{ms, ramp, BeatGrid, Fps, Span};

#[test]
fn fps_timestamps_are_exact_for_24fps() {
    let fps = Fps::new(24).expect("fps");
    assert_eq!(fps.t_ns(0), 0);
    assert_eq!(fps.t_ns(24), 1_000_000_000);
    assert_eq!(fps.frame_count(2_500_000_000), 60);
}

#[test]
fn beat_grid_120_bpm_places_beats_on_half_seconds() {
    let grid = BeatGrid::new(120.0).expect("grid");
    assert_eq!(grid.beat_ns(0), 0);
    assert_eq!(grid.beat_ns(1), 500_000_000);
    assert_eq!(grid.beat_ns(3), 1_500_000_000);
    assert_eq!(grid.duration_ns(5), 2_500_000_000);
}

#[test]
fn ramp_and_span_are_pure_functions_of_time() {
    let start = ms(100);
    assert_eq!(ramp(0, start, ms(50)), 0.0);
    assert!((ramp(start + ms(25), start, ms(50)) - 0.5).abs() < 1.0e-6);
    assert_eq!(ramp(start + ms(50), start, ms(50)), 1.0);

    let span = Span::new(ms(10), ms(30)).expect("span");
    assert!(span.contains(ms(10)));
    assert!(!span.contains(ms(30)));
    assert!((span.progress(ms(20)) - 0.5).abs() < 1.0e-6);
}

#[test]
fn beat_sample_matches_sample_rate() {
    let grid = BeatGrid::new(120.0).expect("grid");
    assert_eq!(grid.beat_sample(1, 48_000), 24_000);
    assert_eq!(grid.beat_sample(3, 48_000), 72_000);
}

#[test]
fn a_frame_starts_at_its_own_timestamp() {
    for fps in [
        Fps::new(24).expect("fps"),
        Fps::new(60).expect("fps"),
        Fps::rational(30_000, 1001).expect("fps"),
    ] {
        for index in 0..5_000 {
            let start = fps.t_ns(index);
            assert_eq!(fps.frame_index(start), index);
            if index > 0 {
                assert_eq!(fps.frame_index(start - 1), index - 1);
            }
        }
    }
}
