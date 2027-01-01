//! What the film looks like at a given frame.

use crate::timeline::*;
use rustshot::draw::Rect;
use rustshot::motion::{hit_pulse, hit_pulse_with, lmix, mix, prog, rand, Ease};
use rustshot::{
    Affine, Canvas, Color, Frame, Lettering, Picture, Raster, Result, Shot, Type, Vec2,
};

/// Fonts and photographs.
#[derive(Clone)]
pub struct Art {
    sans: Lettering,
    mono: Lettering,
    swimmer: Picture,
    mark: Picture,
}

impl Art {
    pub fn load() -> Result<Self> {
        Ok(Self {
            sans: Lettering::from_bytes(include_bytes!("../assets/Inter-SemiBold.ttf"))?,
            mono: Lettering::from_bytes(include_bytes!("../assets/JetBrainsMono-Medium.ttf"))?,
            swimmer: Picture::from_png(include_bytes!("../assets/coho.png"))?,
            mark: Picture::from_png(include_bytes!("../assets/salmon.png"))?,
        })
    }
}

/// LosOS's own colours. Teal is what stays, coral is what broke or should not
/// be there.
struct Theme {
    stage: Color,
    water: Color,
    ink: Color,
    tile: Color,
    edge: Color,
    label: Color,
    keep: Color,
    on_keep: Color,
    bad: Color,
}

const DARK: Theme = Theme {
    stage: Color::rgb(6, 11, 16),
    water: Color::rgb(74, 102, 118),
    ink: Color::rgb(245, 249, 252),
    tile: Color::rgb(20, 30, 40),
    edge: Color::rgb(44, 62, 76),
    label: Color::rgb(138, 161, 175),
    keep: Color::rgb(69, 176, 191),
    on_keep: Color::rgb(4, 20, 25),
    bad: Color::rgb(217, 96, 110),
};

const LIGHT: Theme = Theme {
    stage: Color::rgb(245, 249, 252),
    water: Color::rgb(150, 178, 194),
    ink: Color::rgb(12, 22, 30),
    tile: Color::rgb(255, 255, 255),
    edge: Color::rgb(203, 217, 227),
    label: Color::rgb(98, 118, 131),
    keep: Color::rgb(15, 116, 131),
    on_keep: Color::rgb(245, 249, 252),
    bad: Color::rgb(190, 62, 80),
};

/// Tracking for large heads, in em.
const TIGHT: f32 = -0.035;
const HEAD: f32 = 136.0;
const MARGIN: f32 = 100.0;
const LINES: [f32; 2] = [200.0, 338.0];

pub fn draw(art: &Art, frame: &mut Frame, raster: &mut Raster, f: f32) -> Result<()> {
    if f < DAWN as f32 {
        scene(art, &DARK, &mut Canvas::new(frame, raster), f);
        return Ok(());
    }
    if f >= DAWN_DONE as f32 {
        scene(art, &LIGHT, &mut Canvas::new(frame, raster), f);
        return Ok(());
    }
    // Daylight rises through the frame like water.
    let mut day = Frame::new(frame.width(), frame.height())?;
    scene(art, &DARK, &mut Canvas::new(frame, raster), f);
    scene(art, &LIGHT, &mut Canvas::new(&mut day, raster), f);
    let level = mix(
        1150.0,
        -90.0,
        prog(f, DAWN as f32, DAWN_DONE as f32, Ease::SMOOTH),
    );
    let width = frame.width() as usize;
    let surface: Vec<f32> = (0..width)
        .map(|x| level + swell(x as f32, f, 3.0) * 1.4)
        .collect();
    let rows = frame.pixels_mut().chunks_mut(width * 4);
    for ((y, night), day) in rows.enumerate().zip(day.pixels().chunks(width * 4)) {
        let pairs = night.chunks_mut(4).zip(day.chunks(4));
        for ((dark, light), top) in pairs.zip(&surface) {
            let wet = (y as f32 + 1.0 - top).clamp(0.0, 1.0);
            for (d, l) in dark.iter_mut().zip(light) {
                *d = mix(f32::from(*d), f32::from(*l), wet).round() as u8;
            }
        }
    }
    Ok(())
}

fn scene(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    c.clear(theme.stage);
    water(theme, c, f);
    if f < 650.0 {
        chain(art, theme, c, f);
    }
    if f >= NAME_UP as f32 && f < 730.0 {
        typed_name(art, theme, c, f);
    }
    if f >= 680.0 && f < SEAL as f32 {
        wall(art, theme, c, f);
    }
    swimmer(art, c, f);
    clock(art, theme, c, f);
    heads(art, theme, c, f);
    if f >= SEAL as f32 {
        lockup(art, theme, c, f);
    }
}

// ---------------------------------------------------------------- the stage

fn swell(x: f32, f: f32, k: f32) -> f32 {
    22.0 * (x * 0.0021 + k * 0.7 + f * 0.013).sin() + 11.0 * (x * 0.0053 - f * 0.02 + k * 1.9).sin()
}

fn water(theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let nose = nose(f);
    for k in 0..15 {
        let k = k as f32;
        let rest = (k + 0.5) * 72.0;
        c.graph(
            1.6,
            theme.water,
            |x| {
                let y = rest + swell(x, f, k);
                // The water parts around the salmon.
                let (dx, dy) = ((x - (nose - 430.0)) / 400.0, y - SWIM_Y);
                let push = 95.0 * (-dx * dx).exp() * (-dy.abs() / 190.0).exp();
                y + push * (dy / 30.0).tanh()
            },
            |x| {
                let a = 0.5 + 0.5 * (x * 0.0042 + k * 2.1 - f * 0.007).sin();
                0.1 + 0.5 * a * a
            },
        );
    }
}

// ---------------------------------------------------------------- headlines

/// What a word wears as it arrives, before it settles into ink.
#[derive(Clone, Copy)]
enum Tint {
    None,
    Keep,
    Bad,
}

/// When each word of each headline lands.
const WORDS: [&[(f32, Tint)]; 7] = [
    &[
        (-14.0, Tint::None),
        (-8.0, Tint::None),
        (-2.0, Tint::None),
        (4.0, Tint::Keep),
        (10.0, Tint::Keep),
    ],
    &[
        (126.0, Tint::None),
        (144.0, Tint::Bad),
        (258.0, Tint::None),
        (266.0, Tint::Bad),
    ],
    &[
        (364.0, Tint::None),
        (368.0, Tint::None),
        (374.0, Tint::Bad),
        (380.0, Tint::None),
    ],
    &[
        (645.0, Tint::None),
        (728.0, Tint::None),
        (735.0, Tint::None),
        (765.0, Tint::Keep),
        (770.0, Tint::Keep),
    ],
    &[
        (964.0, Tint::None),
        (968.0, Tint::None),
        (974.0, Tint::None),
        (979.0, Tint::None),
        (984.0, Tint::Bad),
    ],
    &[
        (1455.0, Tint::None),
        (1460.0, Tint::None),
        (1470.0, Tint::Keep),
    ],
    &[
        (1725.0, Tint::None),
        (1731.0, Tint::None),
        (1770.0, Tint::Keep),
        (1776.0, Tint::Keep),
    ],
];

fn heads(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    for (i, (copy, words)) in HEADS.iter().zip(WORDS).enumerate() {
        let out = copy.exit as f32;
        if f < copy.enter as f32 - 1.0 && i > 0 || f > out {
            continue;
        }
        let gone = prog(f, out - 12.0, out, Ease::SMOOTH);
        let mut words = words.iter();
        for (line, y) in copy.text.lines().zip(LINES) {
            let mut x = MARGIN;
            for word in line.split(' ') {
                let Some((at, tint)) = words.next() else {
                    return;
                };
                let p = prog(f, *at, at + 26.0, Ease::OUT_SOFT);
                let tinted = match tint {
                    Tint::None => theme.ink,
                    Tint::Keep => theme.keep,
                    Tint::Bad => theme.bad,
                };
                let relax = prog(f, at + 50.0, at + 80.0, Ease::SMOOTH);
                let style = Type {
                    face: &art.sans,
                    px: HEAD,
                    tracking: TIGHT,
                    color: tinted.mix(theme.ink, relax),
                };
                // The typed name flies in by itself and becomes this word.
                if !(i == 3 && word == "LosOS") || f >= 725.0 {
                    let p = if i == 3 && word == "LosOS" { 1.0 } else { p };
                    let rise = 46.0 * (1.0 - p) - 26.0 * gone;
                    let fade = prog(f, *at, at + 9.0, Ease::LINEAR) * (1.0 - gone);
                    c.group(Affine::translate(0.0, rise), fade)
                        .text(word, x, y, style);
                }
                x += art.sans.width(&format!("{word} "), HEAD, TIGHT) + TIGHT * HEAD;
            }
        }
    }
}

// ---------------------------------------------------------------- MatuushOS

const TOOLS: [(&str, &str); 5] = [
    ("mtinit", "init"),
    ("pm", "packages"),
    ("Imager", "images"),
    ("Recenv", "recovery"),
    ("Mii", "installer"),
];

const TOOL_W: f32 = 320.0;
const TOOL_Y: f32 = 540.0;
const TOOL_H: f32 = 270.0;

fn tool_x(i: usize) -> f32 {
    MARGIN + i as f32 * 350.0
}

/// A slow push through the first three acts.
fn chain_shot(f: f32) -> Shot {
    let margin = Vec2::new(MARGIN, 675.0);
    Shot::new(margin, margin, 1.0).breath(prog(f, 0.0, 480.0, Ease::LINEAR), 0.015)
}

fn chain(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let mut c = c.group(chain_shot(f).to_affine(), 1.0);

    // The frame around the five, and its name.
    let up = prog(
        f,
        FRAME_UP as f32 - 2.0,
        FRAME_UP as f32 + 22.0,
        Ease::OUT_SOFT,
    );
    let down = prog(f, DROP[0] as f32 - 2.0, DROP[0] as f32 + 12.0, Ease::SMOOTH);
    let hurt = prog(f, STOP[4] as f32, STOP[4] as f32 + 14.0, Ease::SMOOTH);
    if up > 0.0 && down < 1.0 {
        let grow = 14.0 * (1.0 - up);
        let rect = Rect::new(
            64.0 - grow,
            500.0 - grow,
            1792.0 + 2.0 * grow,
            350.0 + 2.0 * grow,
        );
        let color = theme.edge.mix(theme.bad, hurt * 0.7);
        c.group(Affine::IDENTITY, up * (1.0 - down))
            .round_rect_ring(rect, 30.0, 3.0, color);
    }
    if up > 0.0 && f < NAME_UP as f32 {
        c.group(Affine::translate(0.0, 12.0 * (1.0 - up)), up).text(
            "MatuushOS",
            NAME_FROM.0,
            NAME_FROM.1,
            name_style(art, theme, NAME_FROM.2),
        );
    }

    for i in 1..5 {
        link(theme, &mut c, f, i);
    }
    for i in 0..5 {
        tool(art, theme, &mut c, f, i);
    }
}

/// The join between tool `i - 1` and tool `i`. It snaps when either one stops.
fn link(theme: &Theme, c: &mut Canvas<'_>, f: f32, i: usize) {
    let on = prog(f, LAND[i] as f32, LAND[i] as f32 + 8.0, Ease::OUT_SOFT);
    let snap = STOP[i].min(STOP[i - 1]) as f32;
    let off = prog(f, snap, snap + 10.0, Ease::OUT_SOFT);
    let signal = hit_pulse_with((f - RUN[i] as f32 + 4.0) / 60.0, 2.0, 8.0);
    if on <= 0.0 || off >= 1.0 {
        return;
    }
    let (a, y) = (tool_x(i) - 30.0, TOOL_Y + TOOL_H * 0.5);
    let color = theme.label.mix(theme.keep, signal).mix(theme.bad, off);
    let mut c = c.group(Affine::IDENTITY, 1.0 - off);
    if on >= 1.0 && off <= 0.0 {
        c.segment(Vec2::new(a, y), Vec2::new(a + 30.0, y), 8.0, color);
        return;
    }
    let half = 15.0 * on * (1.0 - off);
    c.segment(Vec2::new(a, y), Vec2::new(a + half, y), 8.0, color);
    c.segment(
        Vec2::new(a + 30.0 - half, y),
        Vec2::new(a + 30.0, y),
        8.0,
        color,
    );
}

fn tool(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32, i: usize) {
    let land = LAND[i] as f32;
    let p = prog(f, land - 13.0, land + 15.0, Ease::OUT_SOFT);
    let drop = prog(f, DROP[i] as f32 - 1.0, DROP[i] as f32 + 9.0, Ease::EXIT);
    if p <= 0.0 || drop >= 1.0 {
        return;
    }
    let stop = STOP[i] as f32;
    let broke = prog(f, stop - 1.0, stop + 3.0, Ease::OUT_SOFT);
    let sag = prog(f, stop, stop + 20.0, Ease::OUT_SOFT);
    let jolt = RETRY
        .iter()
        .map(|r| hit_pulse_with((f - *r as f32 - i as f32 * 1.5) / 60.0, 2.0, 3.0))
        .fold(0.0, f32::max);
    let lean = [-1.6, 3.4, -2.2, 1.8, -2.8][i] * (sag - 0.55 * jolt);
    let center = Vec2::new(tool_x(i) + TOOL_W * 0.5, TOOL_Y + TOOL_H * 0.5);
    let xf = Affine::translate(300.0 * (1.0 - p), 16.0 * sag - 12.0 * jolt).then(Affine::about(
        center,
        1.0 - 0.25 * drop,
        1.0 - drop,
        lean.to_radians(),
    ));
    let fade = prog(f, land - 13.0, land - 4.0, Ease::LINEAR).max(if i == 0 { 1.0 } else { 0.0 });
    let mut c = c.group(xf, fade * (1.0 - drop));

    let signal = hit_pulse_with((f - RUN[i] as f32) / 60.0, 2.0, 9.0);
    let first = i == 1;
    let rect = Rect::new(tool_x(i), TOOL_Y, TOOL_W, TOOL_H);
    let fill = if first {
        theme.tile.mix(theme.bad, broke)
    } else {
        theme.tile.mix(theme.bad, broke * 0.16)
    };
    let text = theme
        .ink
        .mix(if first { theme.on_keep } else { theme.bad }, broke);
    c.round_rect(rect, 22.0, fill);
    c.round_rect_ring(
        rect,
        22.0,
        3.0,
        theme.edge.mix(theme.keep, signal).mix(theme.bad, broke),
    );
    let style = |px, color| Type {
        face: &art.mono,
        px,
        tracking: 0.0,
        color,
    };
    c.text(TOOLS[i].0, rect.x + 30.0, rect.y + 128.0, style(64.0, text));
    let role = theme
        .label
        .mix(if first { theme.on_keep } else { theme.bad }, broke);
    c.text(
        if f >= stop { "stopped" } else { TOOLS[i].1 },
        rect.x + 32.0,
        rect.y + 196.0,
        style(32.0, role),
    );
}

// ---------------------------------------------------------------- one caret, two names

/// Where the name sits over the frame: x, baseline, size.
const NAME_FROM: (f32, f32, f32) = (100.0, 472.0, 52.0);
const NAME_BIG: (f32, f32, f32) = (440.0, 640.0, 200.0);

fn name_style<'a>(art: &'a Art, theme: &Theme, px: f32) -> Type<'a> {
    Type {
        face: &art.sans,
        px,
        tracking: TIGHT,
        color: theme.ink,
    }
}

/// "MatuushOS" grows, is rubbed out, and the same caret types "LosOS".
fn typed_name(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let whole = f.round();
    // Start exactly where the pushed-in camera left the tag.
    let shot = chain_shot(NAME_UP as f32);
    let tag = shot.project(Vec2::new(NAME_FROM.0, NAME_FROM.1));
    let small = NAME_FROM.2 * shot.zoom;
    let up = prog(f, NAME_UP as f32, NAME_UP as f32 + 34.0, Ease::GLIDE);
    let rubbed = (0..9)
        .filter(|k| whole >= sixteenth(BACKSPACE + k) as f32)
        .count();
    let typed = (0..5)
        .filter(|k| whole >= sixteenth(TYPE + k) as f32)
        .count();
    let text = if rubbed < 9 {
        &"MatuushOS"[..9 - rubbed]
    } else {
        &"LosOS"[..typed]
    };
    // The finished name leaves for its place in the headline.
    let go = prog(f, 683.0, 725.0, Ease::GLIDE);
    let px = lmix(lmix(small, NAME_BIG.2, up), HEAD, go);
    let x = mix(mix(tag.x, NAME_BIG.0, up), MARGIN, go);
    let y = mix(mix(tag.y, NAME_BIG.1, up), LINES[0], go);
    let style = name_style(art, theme, px);
    if f < 725.0 {
        c.text(text, x, y, style);
    }

    let shown = prog(
        f,
        NAME_UP as f32 + 24.0,
        NAME_UP as f32 + 32.0,
        Ease::LINEAR,
    );
    let idle = whole >= SILENCE.0 as f32 && whole < SILENCE.1 as f32;
    let blink = idle && ((whole - SILENCE.0 as f32) / 15.0) as u32 % 2 == 1;
    if f < 683.0 && !blink {
        c.group(Affine::IDENTITY, shown)
            .round_rect(caret(art, text, px, x, y), 10.0, theme.keep);
    }
}

fn caret(art: &Art, text: &str, px: f32, x: f32, y: f32) -> Rect {
    let gap = if text.is_empty() { 0.0 } else { px * 0.05 };
    let cap = art.sans.cap_height(px);
    Rect::new(
        x + art.sans.width(text, px, TIGHT) + gap,
        y - cap,
        cap * 0.62,
        cap,
    )
}

// ---------------------------------------------------------------- the system

const COLS: usize = 13;
const ROWS: usize = 5;
const PITCH: f32 = 132.0;
const TILE: f32 = 122.0;
const WALL_X: f32 = 107.0;
const WALL_Y: f32 = 400.0;

/// The paths LosOS keeps, where they sit in the wall, and what people call them.
const KEPT: [(usize, &str, &str); 4] = [
    (COLS + 2, "Files", "/home/notshared"),
    (3 * COLS + 5, "Shared", "/home/shared"),
    (COLS + 8, "Repos", "/var"),
    (3 * COLS + 10, "Keys", "/etc/keys"),
];

/// Tiles that pick up something over the day, and what.
const STRAY: [(usize, &str); 12] = [
    (COLS + 4, "core.dmp"),
    (2 * COLS + 9, "old.conf"),
    (4 * COLS + 1, "tmp.8841"),
    (6, "test.sh"),
    (2 * COLS + 2, "core.412"),
    (3 * COLS + 7, "a.out"),
    (COLS + 11, "unknown"),
    (4 * COLS + 9, "cron.bak"),
    (1, "lock.pid"),
    (2 * COLS + 6, "x.sh"),
    (3 * COLS + 3, "dump.sql"),
    (10, "log.1.gz"),
];

/// Three tiles that go bad before each of the later nights.
const LITTER: [[usize; 3]; 6] = [
    [COLS + 5, 3 * COLS + 9, 2 * COLS + 11],
    [7, 2 * COLS + 4, 4 * COLS + 10],
    [COLS + 10, 3 * COLS + 7, 4 * COLS + 3],
    [5, 2 * COLS + 9, 3 * COLS + 12],
    [COLS + 6, 4 * COLS + 8, 11],
    [2 * COLS + 7, 3 * COLS + 4, COLS + 12],
];

/// Parts of the system that come back clean each boot.
const PARTS: [&str; COLS * ROWS] = [
    "bin", "boot", "dev", "etc", "lib", "proc", "root", "run", "sbin", "srv", "sys", "tmp", "usr",
    "init", "udev", "dbus", "cron", "net", "dns", "time", "login", "logs", "fonts", "disk",
    "users", "units", "kernel", "mount", "swap", "shell", "proxy", "tls", "certs", "cache",
    "queue", "locale", "hosts", "groups", "sudo", "pam", "zram", "fsck", "modules", "initrd",
    "tpm", "power", "fans", "sensors", "wifi", "dhcp", "ntp", "nat", "firewall", "routes",
    "podman", "images", "timers", "sockets", "paths", "slices", "audit", "crash", "trim", "smart",
    "locks",
];

/// The caret lands here and the wall grows out of it.
const SEED: usize = 2 * COLS + 6;

fn tile_rect(i: usize) -> Rect {
    let (row, col) = (i / COLS, i % COLS);
    Rect::new(
        WALL_X + col as f32 * PITCH,
        WALL_Y + row as f32 * PITCH,
        TILE,
        TILE,
    )
}

fn between(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::new(
        mix(a.x, b.x, t),
        mix(a.y, b.y, t),
        mix(a.w, b.w, t),
        mix(a.h, b.h, t),
    )
}

/// Where piece `i` of the salmon ends up in the lockup.
fn piece(i: usize) -> Rect {
    let (w, h) = (MARK.w / COLS as f32, MARK.h / ROWS as f32);
    Rect::new(
        MARK.x + (i % COLS) as f32 * w,
        MARK.y + (i / COLS) as f32 * h,
        w,
        h,
    )
}

const MARK: Rect = Rect::new(640.0, 190.0, 640.0, 397.4);

fn wall(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let day = prog(f, WALL as f32, NIGHT as f32, Ease::LINEAR);
    let mid = Vec2::new(960.0, 725.0);
    let calm = 1.0 - prog(f, ROW as f32, ROW as f32 + 30.0, Ease::SMOOTH);
    let zoom = Shot::new(mid, mid, 1.0).breath(day * calm, 0.03);
    let mut c = c.group(zoom.to_affine(), 1.0);
    for i in 0..COLS * ROWS {
        if let Some(slot) = KEPT.iter().position(|k| k.0 == i) {
            kept(art, theme, &mut c, f, slot);
        } else {
            part(art, theme, &mut c, f, i);
        }
    }
}

/// How far tile `i` is from the seed, in tiles.
fn reach(i: usize, from: usize) -> f32 {
    let (a, b) = (tile_rect(i), tile_rect(from));
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt() / PITCH
}

fn part(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32, i: usize) {
    let home = tile_rect(i);
    let center = Vec2::new(home.x + TILE * 0.5, home.y + TILE * 0.5);

    // First boot: the caret flies to its place and the rest spread from it.
    if i == SEED && f < 730.0 {
        let p = prog(f, 683.0, 722.0, Ease::GLIDE);
        let from = caret(art, "LosOS", NAME_BIG.2, NAME_BIG.0, NAME_BIG.1);
        c.round_rect(between(from, home, p), mix(10.0, 14.0, p), theme.keep);
        return;
    }
    let born = if f < DAWN as f32 {
        WALL as f32 + reach(i, SEED) * 7.0
    } else {
        REBUILD as f32 + reach(i, 0) * 4.0
    };
    let p = if i == SEED && f < DAWN as f32 {
        1.0
    } else {
        prog(f, born, born + 24.0, Ease::OUT_SOFT)
    };

    // The salmon takes it.
    let wash = if f < DAWN as f32 {
        let wake = nose(f) - 90.0 - center.x;
        (wake / 330.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p <= 0.0 || wash >= 1.0 {
        return;
    }

    // Each later night the system turns over, one column behind the next.
    let turned = |n: u32| (f - n as f32 - (i % COLS) as f32 * 0.9 + 4.0) / 14.0;
    let turn = AGAIN
        .iter()
        .map(|n| turned(*n))
        .find(|u| (0.0..1.0).contains(u))
        .map_or(1.0, |u| {
            let u = Ease::SMOOTH.at(u);
            (u * 2.0 - 1.0).abs().max(0.02)
        });
    let litter = AGAIN.iter().enumerate().find_map(|(night, n)| {
        let k = LITTER[night].iter().position(|t| *t == i)?;
        let at = *n as f32 - 18.0 + k as f32 * 3.0;
        let on = prog(f, at, at + 9.0, Ease::SMOOTH);
        (on > 0.0 && turned(*n) < 0.5).then_some((on, STRAY[(night * 3 + k) % 12].1))
    });

    let stray = STRAY.iter().position(|s| s.0 == i);
    let (found, label) = match stray {
        Some(k) if f < DAWN as f32 => {
            let at = sixteenth(STRAYS[k]) as f32;
            let on = prog(f, at - 1.0, at + 5.0, Ease::OUT_SOFT);
            (on, if f >= at { STRAY[k].1 } else { PARTS[i] })
        }
        _ => litter.unwrap_or((0.0, PARTS[i])),
    };
    let hit = stray.map_or(0.0, |k| hit_pulse((f - sixteenth(STRAYS[k]) as f32) / 60.0));

    let away = wash * wash;
    let size = (0.5 + 0.5 * p) * (1.0 - 0.75 * away) * (1.0 + 0.07 * hit);
    let spin = (rand(i as u32 + 7) - 0.5) * 2.6 * away;
    let drift = Vec2::new(230.0 * away, (rand(i as u32 + 99) - 0.5) * 190.0 * away);
    let gather = gathered(f, i);
    let xf =
        Affine::translate(drift.x, drift.y).then(Affine::about(center, size * turn, size, spin));
    let quiet = mix(
        1.0,
        0.5,
        prog(f, NIGHT as f32, NIGHT as f32 + 30.0, Ease::SMOOTH),
    );
    let quiet = if f < DAWN as f32 {
        mix(quiet, 1.0, found * 0.6)
    } else {
        1.0
    };
    let fade = prog(f, born, born + 10.0, Ease::LINEAR).max(if p >= 1.0 { 1.0 } else { 0.0 });
    let mut c = c.group(xf, fade * quiet * (1.0 - away));

    let rect = gather.map_or(home, |g| between(home, g.0, g.1));
    let mut fill = theme.tile.mix(theme.bad, found);
    if i == SEED && f < DAWN as f32 {
        fill = theme.keep.mix(fill, prog(f, 730.0, 765.0, Ease::SMOOTH));
    }
    let solid = gather.map_or(1.0, |g| 1.0 - prog(g.1, 0.25, 0.7, Ease::LINEAR));
    block(&mut c, rect, fill, theme.edge.mix(theme.bad, found), solid);
    reveal(art, &mut c, gather, rect, i);
    if solid > 0.0 {
        let color = theme.label.mix(theme.on_keep, found);
        small_label(
            art,
            &mut c.group(Affine::IDENTITY, solid),
            rect,
            label,
            21.0,
            color,
        );
    }
}

/// Gathers speed and arrives on the hit.
pub const CLOSE: Ease = Ease::bezier(0.6, 0.0, 0.7, 1.0);

/// Progress of tile `i` into the mark: its place there and how far it has come.
fn gathered(f: f32, i: usize) -> Option<(Rect, f32)> {
    let from = GATHER as f32;
    (f >= from).then(|| {
        let late = reach(i, SEED) * 1.3;
        (piece(i), prog(f, from + late, SEAL as f32, CLOSE))
    })
}

fn block(c: &mut Canvas<'_>, rect: Rect, fill: Color, edge: Color, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let mut c = c.group(Affine::IDENTITY, alpha);
    let radius = 14.0_f32.min(rect.w * 0.12);
    c.round_rect(rect, radius, fill);
    c.round_rect_ring(rect, radius, 2.0, edge);
}

/// The part of the salmon behind tile `i`.
fn reveal(art: &Art, c: &mut Canvas<'_>, gather: Option<(Rect, f32)>, rect: Rect, i: usize) {
    let Some((_, p)) = gather else {
        return;
    };
    let show = prog(p, 0.2, 0.6, Ease::LINEAR);
    let (w, h) = (
        art.mark.width() / COLS as f32,
        art.mark.height() / ROWS as f32,
    );
    let (x, y) = ((i % COLS) as f32 * w, (i / COLS) as f32 * h);
    // Once they meet, each piece runs a little under the next, so no seam shows.
    let lap = prog(p, 0.9, 0.97, Ease::LINEAR) * 1.5;
    let wide = (w + lap).min(art.mark.width() - x);
    let tall = (h + lap).min(art.mark.height() - y);
    let dst = Rect::new(rect.x, rect.y, rect.w * wide / w, rect.h * tall / h);
    c.group(Affine::IDENTITY, show)
        .picture(&art.mark, Rect::new(x, y, wide, tall), dst);
}

fn small_label(art: &Art, c: &mut Canvas<'_>, rect: Rect, text: &str, px: f32, color: Color) {
    let px = px * (rect.w / TILE).min(1.0);
    let width = art.mono.width(text, px, 0.0);
    c.text(
        text,
        rect.x + (rect.w - width) * 0.5,
        rect.y + rect.h * 0.5 + art.mono.cap_height(px) * 0.5,
        Type {
            face: &art.mono,
            px,
            tracking: 0.0,
            color,
        },
    );
}

/// One of the four paths that survive every night.
fn kept(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32, slot: usize) {
    let (i, name, path) = KEPT[slot];
    let home = tile_rect(i);
    let born = WALL as f32 + reach(i, SEED) * 7.0;
    let p = prog(f, born, born + 24.0, Ease::OUT_SOFT);
    if p <= 0.0 {
        return;
    }
    let lit_at = KEEP[slot] as f32;
    let lit = prog(f, lit_at - 1.0, lit_at + 5.0, Ease::OUT_SOFT);

    // After the salmon has passed, the four step forward. They go back at dawn.
    let card = Rect::new(MARGIN + slot as f32 * 438.0, 540.0, 406.0, 290.0);
    let late = slot as f32 * 5.0;
    let out = prog(f, ROW as f32 + late, ROW as f32 + 38.0 + late, Ease::GLIDE);
    let back = prog(f, REBUILD as f32 - 8.0, REBUILD as f32 + 32.0, Ease::GLIDE);
    let open = out * (1.0 - back);
    let gather = gathered(f, i);
    let mut rect = between(home, card, open);
    if let Some((place, t)) = gather {
        rect = between(rect, place, t);
    }

    let beat = ANSWER
        .iter()
        .map(|n| n + slot as u32 * 8)
        .chain([KEEP[slot], KEEP_ALL])
        .chain(AGAIN)
        .map(|n| hit_pulse((f - n as f32) / 60.0))
        .fold(0.0, f32::max);
    let size = (0.5 + 0.5 * p) * (1.0 + 0.05 * beat * (1.0 - 0.6 * open));
    let center = Vec2::new(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    let fade = prog(f, born, born + 10.0, Ease::LINEAR);
    let mut c = c.group(Affine::about(center, size, size, 0.0), fade);

    let solid = gather.map_or(1.0, |g| 1.0 - prog(g.1, 0.25, 0.7, Ease::LINEAR));
    let fill = theme.tile.mix(theme.keep, lit);
    block(&mut c, rect, fill, theme.edge.mix(theme.keep, lit), solid);
    reveal(art, &mut c, gather, rect, i);

    // The name grows out of the tile's small label into the card's title.
    let px = lmix(28.0, 68.0, open) * (rect.w / TILE).min(1.0);
    let width = art.mono.width(name, px, 0.0);
    let (x0, y0) = (
        rect.x + (rect.w - width) * 0.5,
        center.y + art.mono.cap_height(px) * 0.5,
    );
    let mut c = c.group(Affine::IDENTITY, solid);
    c.text(
        if lit > 0.0 { name } else { "" },
        mix(x0, rect.x + 34.0, open),
        mix(y0, rect.y + 128.0, open),
        Type {
            face: &art.mono,
            px,
            tracking: 0.0,
            color: theme.label.mix(theme.on_keep, lit),
        },
    );
    let show = prog(
        f,
        ROW as f32 + 42.0 + late,
        ROW as f32 + 56.0 + late,
        Ease::SMOOTH,
    ) * (1.0 - prog(f, REBUILD as f32 - 14.0, REBUILD as f32 - 4.0, Ease::SMOOTH));
    c.group(Affine::IDENTITY, show).text(
        path,
        rect.x + 36.0,
        rect.y + 200.0,
        Type {
            face: &art.mono,
            px: 34.0,
            tracking: 0.0,
            color: theme.on_keep,
        },
    );
}

// ---------------------------------------------------------------- the salmon

const SWIM_Y: f32 = 720.0;
const SWIM_W: f32 = 900.0;

/// Where the salmon's nose is. Far off to the left until the wipe.
fn nose(f: f32) -> f32 {
    let u = (f - WIPE as f32) / (WIPED - WIPE) as f32;
    if f < WIPE as f32 - 40.0 {
        -4000.0
    } else {
        // A steady swim with a slight surge in the middle.
        let surge = (std::f32::consts::TAU * u.clamp(0.0, 1.0)).sin() * -0.045;
        mix(0.0, 1920.0 + SWIM_W + 120.0, u + surge)
    }
}

/// The photo drawn in upright strips: the further back a strip, the more the
/// beat of the tail squeezes and shifts it. The method is the LosOS site's.
fn swimmer(art: &Art, c: &mut Canvas<'_>, f: f32) {
    let nose = nose(f);
    if nose <= 0.0 || nose - SWIM_W > 1920.0 {
        return;
    }
    const STRIP: f32 = 10.0;
    let (w, h) = (art.swimmer.width(), art.swimmer.height());
    let k = SWIM_W / w;
    let top = SWIM_Y - h * k * 0.5 + 16.0 * (f * 0.045).sin();
    let mut right = nose;
    let mut from = w - STRIP;
    while from > -STRIP {
        let start = from.max(0.0);
        let tail = (1.0 - start / (w * 0.72)).clamp(0.0, 1.0);
        let beat = (f * 0.3 - tail * 2.6).sin();
        let wide = STRIP * (1.0 - tail * 0.34 * beat.abs());
        right -= wide * k;
        // Each strip runs under the one before it, so no seam shows.
        let crop = Rect::new(start, 0.0, (STRIP + 2.0).min(w - start), h);
        let dst = Rect::new(
            right,
            top + tail * beat * 26.0 * k,
            crop.w * wide / STRIP * k,
            h * k,
        );
        c.picture(&art.swimmer, crop, dst);
        from -= STRIP;
    }
}

// ---------------------------------------------------------------- the clock

/// What the clock reads, as changes: the frame, then the new reading.
fn readings() -> [(u32, &'static str); 15] {
    const MINUTE: [&str; 8] = [
        "00:00", "00:01", "00:02", "00:03", "00:04", "00:05", "00:06", "00:07",
    ];
    const NIGHTS: [&str; 6] = [
        "Tue 07:00",
        "Wed 07:00",
        "Thu 07:00",
        "Fri 07:00",
        "Sat 07:00",
        "Sun 07:00",
    ];
    std::array::from_fn(|i| match i {
        0..8 => (MINUTES[i], MINUTE[i]),
        8 => (REBUILD + 15, "Mon 07:00"),
        _ => (AGAIN[i - 9], NIGHTS[i - 9]),
    })
}

fn clock(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let on = prog(f, 808.0, 826.0, Ease::SMOOTH) * (1.0 - prog(f, 1998.0, 2010.0, Ease::SMOOTH));
    if on <= 0.0 {
        return;
    }
    // The hours run through the day, then each change rolls.
    let run = prog(f.round(), DAY as f32, 1185.0, Ease::SMOOTH);
    let minute = (mix(8.0 * 60.0, 24.0 * 60.0 - 1.0, run)) as u32;
    let daytime = format!("{:02}:{:02}", minute / 60, minute % 60);
    let changes = readings();
    let now = changes.iter().rposition(|(at, _)| f >= *at as f32 - 1.0);
    let (old, new, p) = match now {
        None => (daytime.as_str(), daytime.as_str(), 1.0),
        Some(i) => (
            if i == 0 {
                daytime.as_str()
            } else {
                changes[i - 1].1
            },
            changes[i].1,
            prog(
                f,
                changes[i].0 as f32 - 1.0,
                changes[i].0 as f32 + 9.0,
                Ease::OUT_SOFT,
            ),
        ),
    };

    let big = prog(f, NIGHT as f32, NIGHT as f32 + 38.0, Ease::GLIDE)
        * (1.0 - prog(f, WIPED as f32 - 10.0, WIPED as f32 + 24.0, Ease::GLIDE));
    let hit = hit_pulse((f - WIPE as f32) / 60.0);
    let px = lmix(76.0, 310.0, big) * (1.0 + 0.05 * hit);
    let cell = art.mono.width("0", px, 0.0);
    let right = mix(1820.0, 960.0 + cell * 2.5, big);
    let base = mix(188.0, 322.0, big);
    let cap = art.mono.cap_height(px);
    let struck = prog(f, WIPE as f32 - 1.0, WIPE as f32 + 3.0, Ease::OUT_SOFT)
        * (1.0 - prog(f, REBUILD as f32, REBUILD as f32 + 20.0, Ease::SMOOTH));
    let color = theme.ink.mix(theme.keep, struck);

    let window = Rect::new(0.0, base - cap * 1.16, 1920.0, cap * 1.32);
    let mut c = c.clipped(window);
    let mut c = c.group(Affine::IDENTITY, on);
    let style = Type {
        face: &art.mono,
        px,
        tracking: 0.0,
        color,
    };
    for slot in 0..old.len().max(new.len()) {
        let x = right - cell * (slot + 1) as f32;
        let letter = |s: &str| {
            s.chars()
                .rev()
                .nth(slot)
                .map(String::from)
                .unwrap_or_default()
        };
        let (a, b) = (letter(old), letter(new));
        if a == b || p >= 1.0 {
            c.text(&b, x, base, style);
        } else {
            let travel = cap * 1.4;
            c.text(&a, x, base - travel * p, style);
            c.text(&b, x, base + travel * (1.0 - p), style);
        }
    }
}

// ---------------------------------------------------------------- the name

fn lockup(art: &Art, theme: &Theme, c: &mut Canvas<'_>, f: f32) {
    let middle = Vec2::new(960.0, 540.0);
    let push = Shot::new(middle, middle, 1.0);
    let drift = prog(f, SEAL as f32, TOTAL as f32, Ease::LINEAR);
    let mut c = c.group(push.breath(drift, 0.045).to_affine(), 1.0);

    let hit = 1.0 + 0.035 * hit_pulse((f - SEAL as f32) / 60.0);
    let heart = Vec2::new(MARK.x + MARK.w * 0.5, MARK.y + MARK.h * 0.5);
    let all = Rect::new(0.0, 0.0, art.mark.width(), art.mark.height());
    c.group(Affine::about(heart, hit, hit, 0.0), 1.0)
        .picture(&art.mark, all, MARK);

    let mut centered = |face: &Lettering, text: &str, px: f32, y: f32, at: u32, color: Color| {
        let tracking = if px > 100.0 { TIGHT } else { -0.01 };
        let x = 960.0 - face.width(text, px, tracking) * 0.5;
        let p = prog(f, at as f32, at as f32 + 28.0, Ease::OUT_SOFT);
        let fade = prog(f, at as f32, at as f32 + 10.0, Ease::LINEAR);
        let style = Type {
            face,
            px,
            tracking,
            color,
        };
        c.group(Affine::translate(0.0, 40.0 * (1.0 - p)), fade)
            .text(text, x, y, style);
    };
    centered(&art.sans, "LosOS", 190.0, 800.0, NAME, theme.ink);
    centered(
        &art.sans,
        "losos.dasmat.us",
        56.0,
        910.0,
        ADDRESS,
        theme.keep,
    );
}
