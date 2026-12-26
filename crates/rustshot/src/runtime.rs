use crate::encode::render_mp4;
use crate::error::{Error, Result};
use crate::film::Scene;
use crate::params::Params;
use crate::time::Fps;
use std::env;
use std::path::{Path, PathBuf};
use tracing::info;
use tracing_subscriber::fmt;

/// Parsed film CLI. Mirrors BLOODSHOT stills, `--set`, and full renders.
#[derive(Clone, Debug, Default)]
pub struct Cli {
    pub still: Option<PathBuf>,
    pub at: Option<String>,
    pub render: Option<PathBuf>,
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

    if let Some(path) = cli.still.as_ref() {
        let t_ns = parse_at(cli.at.as_deref().unwrap_or("f0"), scene.spec().fps)?;
        let frame = scene.frame(t_ns)?;
        frame.write_png(path)?;
        info!(path = %path.display(), t_ns, "wrote still");
        return Ok(());
    }

    if let Some(path) = cli.render.as_ref() {
        return render_mp4(scene, path);
    }

    // Default host action: render beside the binary name.
    let default_out = PathBuf::from(format!("{}.mp4", scene.spec().title.replace(' ', "_")));
    render_mp4(scene, default_out)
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
  --set key=value               typed parameter override
  --help                        show this message
"
    );
}

pub fn report(err: Error) -> ! {
    eprintln!("{:?}", miette::Report::new(err));
    std::process::exit(1);
}
