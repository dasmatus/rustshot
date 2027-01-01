use crate::error::{Error, Result};
use crate::film::Scene;
use crate::plan::Finding;
use crate::process::run_checked;
use crate::qa::Watch;
use crate::render::{each_frame, RenderOptions};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tracing::info;

/// Render every frame and mux picture with the soundtrack into `out_path`.
pub fn render_mp4(scene: &mut dyn Scene, out_path: impl AsRef<Path>) -> Result<()> {
    render_mp4_with(scene, out_path, &RenderOptions::default()).map(|_| ())
}

/// [`render_mp4`] for a range or a draft. Returns what the pixel checks found.
pub fn render_mp4_with(
    scene: &mut dyn Scene,
    out_path: impl AsRef<Path>,
    options: &RenderOptions,
) -> Result<Vec<Finding>> {
    let spec = scene.spec().clone();
    spec.validate()?;
    let range = options.range(spec.frame_count())?;
    let seconds = |frame: u64| format!("{:.6}", spec.fps.t_ns(frame) as f64 / 1e9);
    let out_path = out_path.as_ref();
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let soundtrack = scene.soundtrack()?;
    if soundtrack.sample_rate() != spec.sample_rate {
        return Err(Error::audio(
            "soundtrack sample rate must match the film spec",
        ));
    }

    let tmp_dir = tempfile_dir()?;
    let wav_path = tmp_dir.join("soundtrack.wav");
    soundtrack.write_wav(&wav_path)?;

    info!(
        title = %spec.title,
        frames = range.end - range.start,
        width = spec.width,
        height = spec.height,
        "encoding mp4"
    );

    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{}x{}", spec.width, spec.height),
        "-r",
        &format!("{}/{}", spec.fps.numer(), spec.fps.denom()),
        "-i",
        "-",
        "-ss",
        &seconds(range.start),
        "-i",
    ]);
    ffmpeg.arg(&wav_path);
    // Say which matrix the picture uses. Left alone, ffmpeg converts with BT.601
    // and tags nothing, and players shift the colours.
    ffmpeg.args([
        "-vf",
        "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int",
        "-c:v",
        "libx264",
        "-preset",
        if options.draft { "ultrafast" } else { "slow" },
        "-crf",
        if options.draft { "24" } else { "14" },
        "-pix_fmt",
        "yuv420p",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-colorspace",
        "bt709",
        "-color_range",
        "tv",
        "-c:a",
        "aac",
        "-b:a",
        "256k",
        "-t",
        &seconds(range.end - range.start),
        "-movflags",
        "+faststart",
    ]);
    ffmpeg.arg(out_path);
    ffmpeg.stdin(Stdio::piped());
    ffmpeg.stdout(Stdio::piped());
    ffmpeg.stderr(Stdio::piped());

    let mut child = ffmpeg
        .spawn()
        .map_err(|err| Error::io(format!("failed to spawn ffmpeg: {err}")))?;
    let mut watch = Watch::new();
    let rendered = {
        // Dropping stdin at the end of this block tells ffmpeg the film is over.
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::io("ffmpeg stdin was not piped"))?;
        each_frame(scene, range, options.draft, |index, frame| {
            if frame.width() != spec.width || frame.height() != spec.height {
                return Err(Error::render(format!(
                    "frame {index} is {}x{}, expected {}x{}",
                    frame.width(),
                    frame.height(),
                    spec.width,
                    spec.height
                )));
            }
            watch.see(index, &frame)?;
            stdin.write_all(frame.pixels())?;
            Ok(())
        })
    };

    let output = child
        .wait_with_output()
        .map_err(|err| Error::io(format!("failed to wait for ffmpeg: {err}")))?;
    let _ = fs::remove_dir_all(&tmp_dir);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(Error::process("ffmpeg", output.status, stderr));
    }
    rendered?;
    if !out_path.is_file() {
        return Err(Error::io(format!(
            "ffmpeg reported success but {} is missing",
            out_path.display()
        )));
    }
    let fps = spec.fps.numer().div_ceil(spec.fps.denom());
    Ok(watch.report(fps, scene.plan().as_ref()))
}

pub fn probe_ffmpeg() -> Result<()> {
    run_checked(Command::new("ffmpeg").arg("-version")).map(|_| ())
}

fn tempfile_dir() -> Result<PathBuf> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0); // unique temp dir only; never feeds pixels or audio

    let dir = base.join(format!("rustshot-{pid}-{nanos}"));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
