//! Every time in the film, in frames. Picture and sound both read it.

use rustshot::plan::{Act, Copy, Plan, PlanCue};

pub const FPS: u32 = 60;
pub const BPM: u32 = 120;
pub const BEAT: u32 = 30;
pub const BAR: u32 = 120;
/// The end card, which holds still while the sound decays.
pub const TAIL: u32 = 90;
pub const TOTAL: u32 = 2250;

/// The nearest whole frame to sixteenth `n` (7.5 frames each).
pub const fn sixteenth(n: u32) -> u32 {
    (n * 15).div_ceil(2)
}

// Act 1. I built my own OS.
/// The five tools land on these. The first is already landing on frame 0.
pub const LAND: [u32; 5] = [0, 15, 30, 45, 60];
pub const FRAME_UP: u32 = 75;
/// A signal runs down the finished chain.
pub const RUN: [u32; 5] = [90, 98, 105, 113, 120];

// Act 2. One broke, and every tool after it stopped.
pub const BROKE: u32 = 120;
/// When each tool stops, in chain order. The package manager goes first.
pub const STOP: [u32; 5] = [210, 150, 180, 240, 270];
/// Two attempts to start again, which go nowhere.
pub const RETRY: [u32; 2] = [315, 330];

// Act 3. So I deleted it.
pub const DELETED: u32 = 360;
pub const DROP: [u32; 5] = [450, 443, 435, 428, 420];
pub const NAME_UP: u32 = 465;
/// The first of nine backspaces, one a sixteenth.
pub const BACKSPACE: u32 = 68;
pub const SILENCE: (u32, u32) = (570, 645);

// Act 4. LosOS deletes itself every night.
/// The first of five typed letters, as a sixteenth.
pub const TYPE: u32 = 86;
pub const WALL: u32 = 720;
/// The four kept paths light up.
pub const KEEP: [u32; 4] = [840, 855, 870, 885];
pub const KEEP_ALL: u32 = 915;

// Act 5. A day leaves a mess.
pub const DAY: u32 = 960;
/// Sixteenths at which a stray tile turns up: closer together as the day goes on.
pub const STRAYS: [u32; 12] = [132, 136, 140, 144, 146, 148, 150, 152, 154, 155, 156, 157];

// Act 6. Seven past midnight.
pub const NIGHT: u32 = 1200;
/// Midnight, then each minute up to 00:07.
pub const MINUTES: [u32; 8] = [1230, 1245, 1253, 1260, 1268, 1275, 1290, 1320];
pub const WIPE: u32 = 1320;
pub const WIPED: u32 = 1425;
/// The caret comes back, as tall as the system.
pub const CARET_UP: u32 = 1290;
/// The first of thirteen columns it deletes, one a sixteenth.
pub const ERASE: u32 = 176;
pub const ROW: u32 = 1440;
/// The four cards answer, left to right.
pub const ANSWER: [u32; 3] = [1530, 1575, 1620];

// Act 7. Every morning, brand new.
pub const DAWN: u32 = 1680;
pub const DAWN_DONE: u32 = 1750;
pub const REBUILD: u32 = 1725;
/// Six more nights, one a beat.
pub const AGAIN: [u32; 6] = [1830, 1860, 1890, 1920, 1950, 1980];
/// The second half of the line.
pub const NEW: u32 = 1770;

// Act 8. The name.
pub const GATHER: u32 = 2010;
pub const SEAL: u32 = 2070;
pub const NAME: u32 = 2085;
/// The first typed letter of the name, as a sixteenth.
pub const SIGN: u32 = 278;
pub const ADDRESS: u32 = 2115;
/// The caret starts to blink, half a second off and half a second on.
pub const BLINK: u32 = 2145;

/// Sub-frames to average for blur. High only while something crosses the frame.
pub fn shutter(f: f32) -> u32 {
    let within = |a: u32, b: u32| f >= a as f32 - 1.0 && f <= b as f32 + 1.0;
    if within(WIPE, WIPED + 20) || within(DAWN, DAWN_DONE) || within(GATHER, SEAL + 4) {
        8
    } else if LAND.iter().any(|l| within(*l, l + 14))
        || DROP.iter().any(|d| within(*d, d + 10))
        || within(NAME_UP, NAME_UP + 36)
        || within(680, 730)
        || within(ROW, ROW + 40)
        || within(NIGHT, NIGHT + 40)
        || within(110, 144)
        || within(AGAIN[0], AGAIN[5] + 30)
        || MINUTES.iter().any(|m| within(*m, m + 14))
    {
        6
    } else {
        1
    }
}

/// Headlines, in the order the film shows them.
pub const HEADS: [Copy; 7] = [
    head("I built\nmy own OS.", 0, 34, 118),
    head("One broke.\nAll stopped.", 126, 290, 352),
    head("So I\ndeleted it.", 364, 395, 498),
    head("LosOS deletes itself\nevery night.", 645, 795, 942),
    head("A home server\ngets messy.", 964, 995, 1190),
    head("Your files\nstay.", 1455, 1490, 1665),
    head("Every morning,\nbrand new.", 1725, 1800, 2010),
];

const fn head(text: &'static str, enter: u32, resolved: u32, exit: u32) -> Copy {
    Copy {
        text,
        enter,
        resolved,
        exit,
        product: false,
    }
}

pub fn plan() -> Plan {
    let act = |name, from, to| Act { name, from, to };
    let cue = |name, frame| PlanCue {
        name,
        frame,
        off_grid: None,
    };
    let all = |name, frames: &[u32]| frames.iter().map(|f| cue(name, *f)).collect::<Vec<_>>();
    let mut cues = [
        all("land", &LAND),
        all("run", &RUN),
        all("stop", &STOP),
        all("drop", &DROP),
        all("keep", &KEEP),
        all("minute", &MINUTES),
        all("again", &AGAIN),
        all("litter", &AGAIN.map(|n| n - 15)),
        all("retry", &RETRY),
        all("answer", &ANSWER),
        all("spread", &[750, 780, 810]),
    ]
    .concat();
    cues.extend((0..9).map(|i| cue("backspace", sixteenth(BACKSPACE + i))));
    cues.extend((0..5).map(|i| cue("type", sixteenth(TYPE + i))));
    cues.extend((0..13).map(|i| cue("erase", sixteenth(ERASE + i))));
    cues.extend((0..5).map(|i| cue("sign", sixteenth(SIGN + i))));
    cues.extend((0..4).map(|i| cue("blink", BLINK + i * BEAT)));
    cues.extend(STRAYS.map(|n| cue("stray", sixteenth(n))));
    cues.extend([
        cue("frame up", FRAME_UP),
        cue("name up", NAME_UP),
        cue("wall", WALL),
        cue("wipe", WIPE),
        cue("row", ROW),
        cue("keep all", KEEP_ALL),
        cue("dawn", DAWN),
        cue("new", NEW),
        cue("gather", 2040),
        cue("seal", SEAL),
        cue("name", NAME),
        cue("address", ADDRESS),
    ]);
    let mut copy = HEADS.to_vec();
    copy.push(head("LosOS", NAME, ADDRESS, TOTAL));
    copy.push(Copy {
        product: true,
        ..head("losos.dasmat.us", ADDRESS, ADDRESS + 20, TOTAL)
    });
    Plan {
        fps: FPS,
        bpm: BPM,
        total: TOTAL,
        tail: TAIL,
        acts: vec![
            act("built", 0, BROKE),
            act("broke", BROKE, DELETED),
            act("deleted", DELETED, 720),
            act("losos", 720, DAY),
            act("day", DAY, NIGHT),
            act("night", NIGHT, DAWN),
            act("morning", DAWN, GATHER),
            act("name", GATHER, TOTAL),
        ],
        cues,
        copy,
        hold: Some(SILENCE),
        max_words: 35,
    }
}
