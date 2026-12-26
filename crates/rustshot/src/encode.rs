use crate::error::{Error, Result};
use crate::film::Scene;
use crate::process::run_checked;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tracing::info;

/// Render every frame and mux picture with the soundtrack into `out_path`.
pub fn render_mp4(scene: &mut dyn Scene, out_path: impl AsRef<Path>) -> Result<()> {
    let spec = scene.spec().clone();
    spec.validate()?;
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
        frames = spec.frame_count(),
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
        "-i",
    ]);
    ffmpeg.arg(&wav_path);
    ffmpeg.args([
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-shortest",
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
    {
        let stdin = child
            .stdin
            .as_mut()
            .ok_or_else(|| Error::io("ffmpeg stdin was not piped"))?;
        (0..spec.frame_count()).try_for_each(|index| {
            let t_ns = spec.fps.t_ns(index);
            let frame = scene.frame(t_ns)?;
            if frame.width() != spec.width || frame.height() != spec.height {
                return Err(Error::render(format!(
                    "frame {index} is {}x{}, expected {}x{}",
                    frame.width(),
                    frame.height(),
                    spec.width,
                    spec.height
                )));
            }
            stdin.write_all(frame.pixels())?;
            Ok(())
        })?;
    }

    let output = child
        .wait_with_output()
        .map_err(|err| Error::io(format!("failed to wait for ffmpeg: {err}")))?;
    let _ = fs::remove_dir_all(&tmp_dir);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(Error::process("ffmpeg", output.status, stderr));
    }
    if !out_path.is_file() {
        return Err(Error::io(format!(
            "ffmpeg reported success but {} is missing",
            out_path.display()
        )));
    }
    Ok(())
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
