use rustshot::{harmonic_tick, mix_on_beat, t_ns_to_sample, AudioBuffer, BeatGrid};

#[test]
fn tick_lands_on_the_same_sample_as_the_beat_grid() {
    let grid = BeatGrid::new(120.0).expect("grid");
    let sample_rate = 48_000;
    let mut mix = AudioBuffer::silence(grid.duration_ns(5), sample_rate).expect("silence");
    let tick = harmonic_tick(sample_rate, 440.0, 0.2, 0.8).expect("tick");
    mix_on_beat(&mut mix, grid, 3, &tick).expect("mix");

    let hit = grid.beat_sample(3, sample_rate) as usize;
    let before = mix.samples()[(hit - 8) * 2].abs();
    let at = mix.samples()[hit * 2].abs();
    let after = mix.samples()[(hit + 4) * 2].abs();

    assert!(before < 1.0e-4, "silence before the hit, got {before}");
    assert!(at > 0.01 || after > 0.05, "tick energy missing at the beat");
}

#[test]
fn soundtrack_length_matches_picture_duration() {
    let grid = BeatGrid::new(120.0).expect("grid");
    let duration = grid.duration_ns(5);
    let sample_rate = 48_000;
    let buffer = AudioBuffer::silence(duration, sample_rate).expect("silence");
    assert_eq!(
        buffer.frames() as u64,
        t_ns_to_sample(duration, sample_rate)
    );
    assert_eq!(buffer.duration_ns(), duration);
}

#[test]
fn mixing_is_sample_accurate() {
    let sample_rate = 48_000;
    let mut dest = AudioBuffer::silence(1_000_000_000, sample_rate).expect("dest");
    let voice = harmonic_tick(sample_rate, 660.0, 0.05, 1.0).expect("voice");
    dest.mix_at(250_000_000, &voice).expect("mix");
    let start = t_ns_to_sample(250_000_000, sample_rate) as usize;
    assert!(dest.samples()[(start - 1) * 2].abs() < 1.0e-6);
    let energy: f32 = dest.samples()[start * 2..(start + 32) * 2]
        .iter()
        .map(|s| s.abs())
        .sum();
    assert!(energy > 0.1);
}
