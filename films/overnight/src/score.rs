//! The music and every sound, placed by the same numbers as the picture.
//!
//! Five notes, D F G A C, belong to the five tools. They arrive with the tools,
//! fall apart with them, and come back when LosOS is typed, when the four kept
//! folders light up, on the nights that follow, and under the name.

use crate::picture::CLOSE;
use crate::timeline::*;
use rustshot::mastering::{finish, Target};
use rustshot::motion::{peak, Ease};
use rustshot::synth::*;
use rustshot::{AudioBuffer, Result};

const MOTIF: [f32; 5] = [62.0, 65.0, 67.0, 69.0, 72.0];
const D1: f32 = 26.0;
const F1: f32 = 29.0;
const BB0: f32 = 22.0;
const C1: f32 = 24.0;

fn at(frame: u32) -> f64 {
    f64::from(frame) / f64::from(FPS)
}

fn beats(from: u32, to: u32) -> impl Iterator<Item = (usize, f64)> {
    (from..to).step_by(BEAT as usize).map(at).enumerate()
}

pub fn compose() -> Result<AudioBuffer> {
    let seconds = at(TOTAL);
    // Dry sounds, sounds that want a room, and music that ducks under the kick.
    let mut dry = Bus::new(seconds);
    let mut room = Bus::new(seconds);
    let mut music = Bus::new(seconds);
    let mut kicks: Vec<f64> = Vec::new();

    built(&mut dry, &mut room, &mut music);
    broke(&mut dry, &mut room, &mut music);
    deleted(&mut dry, &mut room);
    losos(&mut dry, &mut room, &mut music, &mut kicks);
    night(&mut dry, &mut room, &mut music);
    morning(&mut dry, &mut room, &mut music, &mut kicks);
    name(&mut dry, &mut room, &mut music);

    for t in &kicks {
        dry.place(&kick(midi(D1), 0.45), *t, 0.62, 0.0);
    }
    music.duck(&kicks, 0.5, 0.11);
    room.add(&music, 0.45);
    let hall = room.reverb(2.1);
    let mut mix = dry;
    mix.add(&room, 1.0);
    mix.add(&music, 0.55);
    mix.add(&hall, 1.3);
    // One true gap: the caret alone on an empty stage.
    let (quiet, back) = (at(SILENCE.0), at(SILENCE.1));
    mix.shape(|t| {
        if t < quiet || t >= back - 0.01 {
            1.0
        } else {
            (1.0 - (t - quiet) / 0.35).max(0.0).powi(2) as f32
        }
    });
    let mut audio = mix.into_audio()?;
    finish(
        &mut audio,
        Target {
            end_fade: 0.9,
            ..Target::default()
        },
    )?;
    Ok(audio)
}

fn built(dry: &mut Bus, room: &mut Bus, music: &mut Bus) {
    for (i, land) in LAND.iter().enumerate() {
        let pan = (i as f32 - 2.0) * 0.3;
        dry.place(&knock(midi(MOTIF[i])), at(*land), 0.34, pan);
        room.place(&mallet(midi(MOTIF[i]), 1.4), at(*land), 0.42, pan);
    }
    music.place(
        &pad(&[50.0, 57.0, 62.0, 65.0], 2.3, 0.15, 0.7, 260.0, 1500.0),
        0.0,
        0.34,
        0.0,
    );
    for (i, t) in beats(0, BROKE) {
        dry.place(&hat(0.012, 40 + i as u32), t + 0.25, 0.1, 0.3);
        let root = if i < 2 { D1 } else { F1 };
        music.place(&bass(midi(root + 12.0), 0.42), t, 0.34, 0.0);
    }
    room.place(&tick(midi(86.0)), at(FRAME_UP), 0.3, 0.0);
    for (i, run) in RUN.iter().enumerate() {
        let pan = (i as f32 - 2.0) * 0.3;
        room.place(&mallet(midi(MOTIF[i] + 12.0), 0.7), at(*run), 0.26, pan);
    }
}

fn broke(dry: &mut Bus, room: &mut Bus, music: &mut Bus) {
    music.place(
        &pad(&[46.0, 53.0, 62.0, 64.0], 4.9, 0.4, 1.2, 420.0, 200.0),
        at(BROKE),
        0.34,
        0.0,
    );
    dry.place(&boom(midi(BB0 + 12.0), 1.6), at(STOP[1]), 0.5, 0.0);
    for (i, stop) in STOP.iter().enumerate() {
        let pan = (i as f32 - 2.0) * 0.3;
        dry.place(&dead(midi(MOTIF[i] - 12.0)), at(*stop), 0.8, pan);
        room.place(&dead(midi(MOTIF[i])), at(*stop), 0.28, pan);
    }
    for (_, t) in beats(BROKE, DROP[4]) {
        music.place(&bass(midi(BB0 + 12.0), 0.5), t, 0.3, 0.0);
    }
    for retry in RETRY {
        dry.place(&dead(midi(45.0)), at(retry), 0.42, 0.0);
    }
}

fn deleted(dry: &mut Bus, room: &mut Bus) {
    for (i, drop) in DROP.iter().enumerate() {
        let pan = (i as f32 - 2.0) * 0.3;
        dry.place(&key(i as u32), at(*drop), 0.7, pan);
        room.place(&mallet(midi(MOTIF[i]), 0.5), at(*drop), 0.42, pan);
    }
    let rise = peak(NAME_UP as f32, NAME_UP as f32 + 34.0, Ease::GLIDE);
    room.place_apex(
        &whoosh(0.6, 0.45, 250.0, 1300.0, 3),
        0.45,
        f64::from(rise) / 60.0,
        0.2,
        0.0,
    );
    for k in 0..9 {
        dry.place(&key(50 + k), at(sixteenth(BACKSPACE + k)), 0.8, 0.0);
    }
}

fn losos(dry: &mut Bus, room: &mut Bus, music: &mut Bus, kicks: &mut Vec<f64>) {
    for k in 0..5 {
        let t = at(sixteenth(TYPE + k));
        dry.place(&key(70 + k), t, 0.7, 0.0);
        room.place(&mallet(midi(MOTIF[k as usize]), 0.7), t, 0.38, 0.0);
    }
    let fly = peak(683.0, 725.0, Ease::GLIDE);
    room.place_apex(
        &whoosh(0.9, 0.5, 220.0, 1700.0, 4),
        0.5,
        f64::from(fly) / 60.0,
        0.24,
        -0.3,
    );

    kicks.extend(beats(WALL, NIGHT).map(|(_, t)| t));
    dry.place(&boom(midi(D1), 1.4), at(WALL), 0.32, 0.0);
    // The wall fills in: small ticks spread outwards.
    for i in 0..14 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let note = MOTIF[i % 5] + 24.0;
        let t = at(WALL) + f64::from(i as u32) * 0.0625;
        room.place(&tick(midi(note)), t, 0.16, side * i as f32 / 18.0);
    }
    for (slot, keep) in KEEP.iter().enumerate() {
        room.place(
            &mallet(midi(MOTIF[slot + 1] + 12.0), 1.2),
            at(*keep),
            0.34,
            slot as f32 * 0.3 - 0.45,
        );
    }
    for (slot, note) in MOTIF[1..].iter().enumerate() {
        let pan = slot as f32 * 0.3 - 0.45;
        room.place(&mallet(midi(note + 12.0), 1.2), at(KEEP_ALL), 0.15, pan);
    }
    let chords: [(u32, f32, [f32; 4]); 4] = [
        (WALL, D1, [50.0, 57.0, 60.0, 65.0]),
        (WALL + 120, BB0, [46.0, 53.0, 57.0, 62.0]),
        (WALL + 240, D1, [50.0, 57.0, 62.0, 65.0]),
        (WALL + 360, C1, [48.0, 55.0, 62.0, 64.0]),
    ];
    for (from, root, notes) in chords {
        music.place(
            &pad(&notes, 2.25, 0.05, 0.25, 500.0, 1300.0),
            at(from),
            0.32,
            0.0,
        );
        for k in 0..8 {
            let t = at(from + k * 15);
            let note = root + if k % 4 == 3 { 24.0 } else { 12.0 };
            music.place(&bass(midi(note), 0.22), t, 0.38, 0.0);
            dry.place(&hat(0.011, 200 + k), t + 0.125, 0.09, 0.35);
        }
    }
    for (i, n) in STRAYS.iter().enumerate() {
        let pan = if i % 2 == 0 { -0.45 } else { 0.45 };
        let level = 0.4 + i as f32 * 0.022;
        dry.place(
            &dead(midi(75.0 + (i % 4) as f32)),
            at(sixteenth(*n)),
            level,
            pan,
        );
    }
    // The last bar of the day crowds up.
    for k in 0..16 {
        let t = at(NIGHT - BAR) + f64::from(k) * 0.125;
        dry.place(&hat(0.012, 240 + k), t, 0.2, -0.3);
    }
    let rush = whoosh(1.9, 0.97, 180.0, 2600.0, 8);
    room.place_apex(&rush, 0.97, at(NIGHT), 0.3, 0.0);
}

fn night(dry: &mut Bus, room: &mut Bus, music: &mut Bus) {
    dry.place(&boom(midi(D1), 1.2), at(NIGHT), 0.4, 0.0);
    for (i, minute) in MINUTES[..7].iter().enumerate() {
        let hz = midi(if i % 2 == 0 { 81.0 } else { 74.0 });
        room.place(&tick(hz), at(*minute), 0.42, 0.0);
        dry.place(&knock(hz * 0.5), at(*minute), 0.2, 0.0);
    }

    // 00:07. One keystroke a column, from right to left.
    dry.place(&boom(midi(D1), 2.6), at(WIPE), 0.85, 0.0);
    dry.place(&kick(midi(D1), 0.6), at(WIPE), 0.6, 0.0);
    room.place(&mallet(midi(62.0), 2.2), at(WIPE), 0.7, 0.0);
    room.place(&mallet(midi(74.0), 1.8), at(WIPE), 0.45, 0.0);
    for k in 0..13 {
        let (t, pan) = (at(sixteenth(ERASE + k)), 0.8 - k as f32 * 0.13);
        dry.place(&key(90 + k), t, 1.0, pan);
        dry.place(&knock(midi(62.0 - k as f32)), t, 0.55, pan);
    }
    for (i, pan) in [0.5, -0.5].into_iter().enumerate() {
        let t = at(WIPE + 24 + i as u32 * 42);
        let pass = whoosh(1.2, 0.5, 200.0, 2600.0, 20 + i as u32);
        room.place_apex(&pass, 0.5, t, 0.8, pan);
    }
    music.place(
        &pad(&[50.0, 57.0, 62.0], 2.3, 0.9, 0.5, 220.0, 900.0),
        at(WIPE),
        0.3,
        0.0,
    );

    // What is left.
    for slot in 0..4_u32 {
        let pan = slot as f32 * 0.4 - 0.6;
        let t = at(ROW + 8 * slot);
        room.place(&mallet(midi(MOTIF[slot as usize + 1]), 1.8), t, 0.36, pan);
        for again in ANSWER {
            let note = MOTIF[slot as usize + 1] + 12.0;
            room.place(&mallet(midi(note), 1.0), at(again + slot * 8), 0.2, pan);
        }
    }
    let warm = pad(&[53.0, 60.0, 64.0, 69.0], 4.1, 0.3, 0.3, 350.0, 1500.0);
    music.place(&warm, at(ROW), 0.34, 0.0);
    for (_, t) in beats(ROW, DAWN).step_by(2) {
        music.place(&bass(midi(F1 + 12.0), 0.8), t, 0.36, 0.0);
    }
    let rush = whoosh(1.5, 0.97, 200.0, 3200.0, 9);
    room.place_apex(&rush, 0.97, at(DAWN), 0.34, 0.0);
}

fn morning(dry: &mut Bus, room: &mut Bus, music: &mut Bus, kicks: &mut Vec<f64>) {
    dry.place(&boom(midi(F1), 2.4), at(DAWN), 0.8, 0.0);
    let flood = at(DAWN + 35);
    room.place_apex(&whoosh(1.6, 0.45, 240.0, 3000.0, 33), 0.45, flood, 0.6, 0.0);
    kicks.extend(beats(DAWN, GATHER).map(|(_, t)| t));
    let chords: [(f32, [f32; 5]); 3] = [
        (F1, [53.0, 60.0, 65.0, 69.0, 72.0]),
        (BB0, [46.0, 58.0, 62.0, 65.0, 69.0]),
        (C1, [48.0, 55.0, 64.0, 67.0, 72.0]),
    ];
    for (bar, (root, notes)) in chords.into_iter().enumerate() {
        let from = DAWN + bar as u32 * BAR;
        music.place(
            &pad(&notes, 2.25, 0.03, 0.25, 1400.0, 5000.0),
            at(from),
            0.5,
            0.0,
        );
        for k in (0..8).filter(|k| from + k * 15 < GATHER) {
            let t = at(from + k * 15);
            let note = root + if k % 4 == 3 { 24.0 } else { 12.0 };
            music.place(&bass(midi(note), 0.22), t, 0.44, 0.0);
            dry.place(&hat(0.028, 300 + k), t + 0.125, 0.34, 0.35);
            dry.place(&hat(0.012, 320 + k), t, 0.16, -0.35);
        }
        for k in (0..16).filter(|k| f64::from(*k) * 7.5 + f64::from(from) < f64::from(GATHER)) {
            let note = notes[1 + (k as usize * 3) % 4] + 12.0;
            let pan = if k % 2 == 0 { -0.5 } else { 0.5 };
            let t = at(from) + f64::from(k) * 0.125;
            room.place(&mallet(midi(note), 0.5), t, 0.13, pan);
        }
    }
    // The five notes climb, and the last night goes one higher.
    let climb = [74.0, 77.0, 79.0, 81.0, 84.0, 88.0];
    for (i, (again, note)) in AGAIN.iter().zip(climb).enumerate() {
        let level = 0.42 - i as f32 * 0.025;
        room.place(&mallet(midi(note), 1.3), at(*again), level, 0.0);
        dry.place(&dead(midi(75.0)), at(*again - 15), 0.34, 0.0);
        let pass = whoosh(0.4, 0.4, 500.0, 2800.0, 60 + i as u32);
        room.place_apex(&pass, 0.4, at(*again + 5), 0.22, 0.0);
    }
}

fn name(dry: &mut Bus, room: &mut Bus, music: &mut Bus) {
    let pull = peak(GATHER as f32, SEAL as f32, CLOSE);
    room.place_apex(
        &whoosh(1.0, 0.5, 200.0, 2000.0, 77),
        0.5,
        f64::from(pull) / 60.0,
        0.34,
        0.0,
    );
    dry.place(&boom(midi(F1), 2.2), at(SEAL), 0.36, 0.0);
    dry.place(&knock(midi(65.0)), at(SEAL), 0.5, 0.0);
    for (i, note) in MOTIF.iter().enumerate() {
        let t = at(sixteenth(SIGN + i as u32));
        dry.place(&key(110 + i as u32), t, 0.5, 0.0);
        room.place(
            &mallet(midi(*note), if i == 4 { 2.0 } else { 0.7 }),
            t,
            0.3,
            i as f32 * 0.2 - 0.4,
        );
    }
    let last = pad(
        &[41.0, 53.0, 60.0, 65.0, 69.0],
        3.0,
        0.08,
        2.3,
        1500.0,
        350.0,
    );
    music.place(&last, at(SEAL), 0.5, 0.0);
}
