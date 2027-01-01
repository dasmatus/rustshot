use crate::encode::{render_mp4, render_mp4_with};
use crate::error::{Error, Result};
use crate::film::Scene;
use crate::mastering::{measure, Target};
use crate::params::Params;
use crate::plan::Severity;
use crate::qa::{contact_sheet, shrink};
use crate::render::{each_frame, expose, RenderOptions};
use crate::time::{Fps, NS_PER_S};
use std::env;
use std::ops::Range;
use std::path::{Path, PathBuf};
use tracing::{info, warn};
use tracing_subscriber::fmt;

/// Parsed film CLI. Mirrors BLOODSHOT stills, `--set`, and full renders.
#[derive(Clone, Debug, Default)]
pub struct Cli {
    pub still: Option<PathBuf>,
    pub at: Option<String>,
    pub render: Option<PathBuf>,
    pub sheet: Option<PathBuf>,
    pub step: Option<String>,
    pub range: Option<String>,
    pub audio: Option<PathBuf>,
    pub check: bool,
    pub draft: bool,
    pub sets: Vec<String>,
    pub help: bool,
}

impl Cli {
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut cli = Self::default();
        let mut iter = args.into_iter();
        // Skip argv[0] when present.
        let first = iter.next();
        let mut pending = first.and_then(|arg| {
            let value = arg.as_ref();
            if value.starts_with('-') {
                Some(value.to_string())
            } else {
                None
            }
        });
        loop {
            let arg = if let Some(value) = pending.take() {
                value
            } else if let Some(value) = iter.next() {
                value.as_ref().to_string()
            } else {
                break;
            };
            match arg.as_str() {
                "-h" | "--help" => cli.help = true,
                "--still" => {
                    cli.still = Some(PathBuf::from(next_value(&mut iter, "--still")?));
                }
                "--at" => {
                    cli.at = Some(next_value(&mut iter, "--at")?);
                }
                "--render" => {
                    cli.render = Some(PathBuf::from(next_value(&mut iter, "--render")?));
                }
                "--sheet" => {
                    cli.sheet = Some(PathBuf::from(next_value(&mut iter, "--sheet")?));
                }
                "--step" => cli.step = Some(next_value(&mut iter, "--step")?),
                "--range" => cli.range = Some(next_value(&mut iter, "--range")?),
                "--audio" => {
                    cli.audio = Some(PathBuf::from(next_value(&mut iter, "--audio")?));
                }
                "--check" => cli.check = true,
                "--draft" => cli.draft = true,
                "--set" => {
                    cli.sets.push(next_value(&mut iter, "--set")?);
                }
                other if other.starts_with("--set=") => {
                    cli.sets
                        .push(other.trim_start_matches("--set=").to_string());
                }
                other => {
                    return Err(Error::cli(format!("unknown argument `{other}`")));
                }
            }
        }
        Ok(cli)
    }

    pub fn params(&self) -> Result<Params> {
        let mut params = Params::new();
        self.sets
            .iter()
            .try_for_each(|assignment| params.apply_set_flag(assignment))?;
        Ok(params)
    }
}

fn next_value<I, S>(iter: &mut I, flag: &str) -> Result<String>
where
    I: Iterator<Item = S>,
    S: AsRef<str>,
{
    iter.next()
        .map(|v| v.as_ref().to_string())
        .ok_or_else(|| Error::cli(format!("{flag} requires a value")))
}

pub fn init_tracing() {
    let _ = fmt()
        .without_time()
        .with_writer(std::io::stderr)
        .with_target(false)
        .try_init();
}

/// Entry point used by film crates. When `RUSTSHOT_MP4_OUT` is set, the
/// custom Cargo linker is asking this binary to emit the `.mp4` artifact.
pub fn run_film(scene: &mut dyn Scene) -> Result<()> {
    init_tracing();
    if let Ok(out) = env::var("RUSTSHOT_MP4_OUT") {
        info!(path = %out, "linker requested mp4 artifact");
        let params = params_from_set_env()?;
        scene.apply_params(&params)?;
        return render_mp4(scene, out);
    }

    let cli = Cli::parse(env::args())?;
    if cli.help {
        print_help();
        return Ok(());
    }
    let params = cli.params()?;
    scene.apply_params(&params)?;

    let fps = scene.spec().fps;
    let options = RenderOptions {
        draft: cli.draft,
        frames: cli
            .range
            .as_deref()
            .map(|r| parse_range(r, fps))
            .transpose()?,
    };

    if cli.check {
        return check(scene);
    }

    if let Some(path) = cli.audio.as_ref() {
        scene.soundtrack()?.write_wav(path)?;
        info!(path = %path.display(), "wrote soundtrack");
        return Ok(());
    }

    if let Some(path) = cli.sheet.as_ref() {
        let step = match cli.step.as_deref() {
            Some(step) => fps.frame_index(parse_at(step, fps)?).max(1),
            None => fps.frame_index(NS_PER_S / 2).max(1),
        };
        let range = options.range(scene.spec().frame_count())?;
        let mut frames = Vec::new();
        each_frame(
            scene,
            range.step_by(step as usize),
            cli.draft,
            |_, frame| {
                // Keep thumbnails only: a long film would not fit in memory.
                let height = (SHEET_CELL * frame.height()).div_ceil(frame.width());
                frames.push(shrink(&frame, SHEET_CELL, height)?);
                Ok(())
            },
        )?;
        contact_sheet(&frames, 4, SHEET_CELL)?.write_png(path)?;
        info!(path = %path.display(), frames = frames.len(), step, "wrote sheet");
        return Ok(());
    }

    if let Some(path) = cli.still.as_ref() {
        let t_ns = parse_at(cli.at.as_deref().unwrap_or("f0"), fps)?;
        let frame = expose(scene, fps.frame_index(t_ns), cli.draft)?;
        frame.write_png(path)?;
        info!(path = %path.display(), t_ns, "wrote still");
        return Ok(());
    }

    // Without `--render`, write beside the binary name.
    let out = cli
        .render
        .unwrap_or_else(|| PathBuf::from(format!("{}.mp4", scene.spec().title.replace(' ', "_"))));
    for finding in render_mp4_with(scene, out, &options)? {
        warn!("{finding}");
    }
    Ok(())
}

/// Thumbnail width on a contact sheet.
const SHEET_CELL: u32 = 480;

/// Check the plan and the soundtrack. Any error fails the command.
fn check(scene: &mut dyn Scene) -> Result<()> {
    let mut findings = Vec::new();
    let plan = scene.plan();
    let planned = plan.is_some();
    match plan {
        Some(plan) => {
            info!(words = plan.words(), budget = plan.max_words, "plan");
            findings.extend(plan.check());
        }
        None => info!("this film has no plan, so its sound is measured but not judged"),
    }
    for finding in &findings {
        warn!("{finding}");
    }
    let sound = measure(&scene.soundtrack()?)?;
    info!(
        lufs = sound.integrated,
        true_peak = sound.true_peak,
        range = sound.range,
        loudest_at_s = sound.momentary_at,
        "sound"
    );
    if planned {
        let heard = sound.check(Target::default());
        for finding in &heard {
            warn!("{finding}");
        }
        findings.extend(heard);
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    if errors > 0 {
        return Err(Error::cli(format!("{errors} checks failed")));
    }
    Ok(())
}

/// Parse `f120..f240` or `2s..4s` into frames.
pub fn parse_range(raw: &str, fps: Fps) -> Result<Range<u64>> {
    let (from, to) = raw
        .split_once("..")
        .ok_or_else(|| Error::cli(format!("invalid --range `{raw}` (use f120..f240)")))?;
    Ok(fps.frame_index(parse_at(from, fps)?)..fps.frame_index(parse_at(to, fps)?))
}

pub fn render_still(scene: &mut dyn Scene, t_ns: u64, path: impl AsRef<Path>) -> Result<()> {
    scene.frame(t_ns)?.write_png(path)
}

/// Parse newline-separated `key=value` assignments from `RUSTSHOT_SET`.
pub fn params_from_set_env() -> Result<Params> {
    match env::var("RUSTSHOT_SET") {
        Ok(raw) => parse_set_lines(&raw),
        Err(env::VarError::NotPresent) => Ok(Params::new()),
        Err(err) => Err(Error::params(format!(
            "RUSTSHOT_SET is not valid UTF-8: {err}"
        ))),
    }
}

pub fn parse_set_lines(raw: &str) -> Result<Params> {
    let mut params = Params::new();
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .try_for_each(|line| params.apply_set_flag(line))?;
    Ok(params)
}

pub fn parse_at(spec: &str, fps: Fps) -> Result<u64> {
    if let Some(frame) = spec.strip_prefix('f') {
        let index: u64 = frame
            .parse()
            .map_err(|_| Error::cli(format!("invalid frame `{spec}`")))?;
        return Ok(fps.t_ns(index));
    }
    if let Some(ms) = spec.strip_suffix("ms") {
        let millis: u64 = ms
            .parse()
            .map_err(|_| Error::cli(format!("invalid timestamp `{spec}`")))?;
        return Ok(crate::time::ms(millis));
    }
    if let Some(seconds) = spec.strip_suffix('s') {
        let value: f64 = seconds
            .parse()
            .map_err(|_| Error::cli(format!("invalid timestamp `{spec}`")))?;
        return Ok((value * 1_000_000_000.0).round() as u64);
    }
    spec.parse::<u64>().map_err(|_| {
        Error::cli(format!(
            "invalid --at `{spec}` (use fN, Nms, Ns, or nanoseconds)"
        ))
    })
}

fn print_help() {
    eprintln!(
        "\
Rustshot film
  --still PATH --at fN|Nms|Ns   write one PNG
  --render PATH                 write an MP4
  --range fN..fN                render only these frames
  --draft                       no motion blur, fast encode
  --sheet PATH [--step fN]      contact sheet, every half second by default
  --audio PATH                  write the soundtrack as WAV
  --check                       check the plan, the copy, and the loudness
  --set key=value               typed parameter override
  --help                        show this message
"
    );
}

pub fn report(err: Error) -> ! {
    eprintln!("{:?}", miette::Report::new(err));
    std::process::exit(1);
}
