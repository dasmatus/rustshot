//! Rustshot is a code-first film studio library.
//!
//! A film is a [`Scene`]: a pure function from a `u64` nanosecond timestamp to a
//! [`Frame`], paired with procedural audio on the same [`BeatGrid`] clock.

pub mod audio;
pub mod color;
pub mod draw;
pub mod ease;
pub mod encode;
pub mod error;
pub mod film;
pub mod frame;
pub mod math;
pub mod params;
pub mod process;
pub mod runtime;
pub mod scene3d;
pub mod text;
pub mod time;
pub mod timeline;

pub use audio::{anticipation_riser, click, harmonic_tick, master, mix_on_beat, AudioBuffer};
pub use color::{Color, LinearRgb};
pub use draw::{composite, fill_circle, fill_rect, line, stroke_circle, Rect};
pub use ease::{
    cubic_in, cubic_in_out, cubic_out, linear, quad_in, quad_out, smootherstep, smoothstep, spring,
    spring_crit, tween,
};
pub use encode::render_mp4;
pub use error::{Error, Result};
pub use film::{FilmSpec, FnScene, Scene};
pub use frame::Frame;
pub use math::{Mat4, Transform, Vec2, Vec3};
pub use params::{ParamValue, Params};
pub use runtime::{params_from_set_env, parse_at, parse_set_lines, render_still, run_film, Cli};
pub use scene3d::{Camera, Instance, Light, Material, Mesh, Vertex, World};
pub use text::{Face, TextDraw, Typefaces};
pub use time::{flash, ms, ramp, sample_to_t_ns, secs, t_ns_to_sample, BeatGrid, Fps, Span};
pub use timeline::{Cue, Event, Timeline};
