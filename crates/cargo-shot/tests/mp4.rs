use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn cargo_shot() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cargo-shot"))
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos()
}

fn run(command: &mut Command) -> std::process::Output {
    let output = command.output().expect("spawn");
    if !output.status.success() {
        panic!(
            "{} failed with {:?}\nstdout:\n{}\nstderr:\n{}",
            command.get_program().to_string_lossy(),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    output
}

fn assert_playable_mp4(path: &Path, width: u32, height: u32) {
    assert!(path.is_file(), "missing mp4 at {}", path.display());
    let probe = run(Command::new("ffprobe").args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,codec_name,width,height",
        "-show_entries",
        "format=duration",
        "-of",
        "json",
        path.to_str().expect("utf8 mp4"),
    ]));
    let json = String::from_utf8_lossy(&probe.stdout);
    assert!(json.contains("\"codec_name\": \"h264\""), "{json}");
    assert!(json.contains("\"codec_name\": \"aac\""), "{json}");
    assert!(json.contains(&format!("\"width\": {width}")), "{json}");
    assert!(json.contains(&format!("\"height\": {height}")), "{json}");
    let duration: f64 = json
        .split("\"duration\": \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|value| value.parse().ok())
        .expect("duration");
    assert!(duration > 0.1, "expected a non-empty film, got {duration}");
}

fn assert_stdout_path(output: &std::process::Output, expected: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.lines().any(|line| line.trim() == expected
            || line.trim().ends_with(expected)
            || line
                .trim()
                .ends_with(&expected.replace('/', std::path::MAIN_SEPARATOR_STR))),
        "expected stdout to name {expected}, got {stdout:?}"
    );
}

#[test]
fn cargo_shot_with_no_args_writes_workspace_target_mp4() {
    let root = workspace_root();
    let out = root.join("target").join("relay.mp4");
    let _ = fs::remove_file(&out);

    let output = run(Command::new(cargo_shot()).current_dir(&root).arg("shot"));

    assert_stdout_path(&output, "target/relay.mp4");
    assert_playable_mp4(&out, 640, 360);
    assert!(
        root.join("target/x86_64-unknown-rustshot-mp4/release/relay.mp4")
            .is_file(),
        "bare cargo shot should build the release profile"
    );
}

#[test]
fn cargo_shot_builds_workspace_film_to_mp4() {
    let root = workspace_root();
    let target_dir = std::env::temp_dir().join(format!("cargo-shot-workspace-{}", stamp()));
    let out = target_dir.join("relay-from-shot.mp4");

    run(Command::new(cargo_shot()).current_dir(&root).args([
        "shot",
        "-p",
        "relay",
        "--target-dir",
        target_dir.to_str().expect("utf8 target dir"),
        "--out",
        out.to_str().expect("utf8 out"),
        "--offline",
    ]));

    assert_playable_mp4(&out, 640, 360);
    let _ = fs::remove_dir_all(&target_dir);
}

#[test]
fn cargo_shot_with_no_args_builds_external_crate() {
    let dir = write_tiny_film();
    assert!(
        !dir.join(".cargo").exists() && !dir.join("targets").exists(),
        "external crate must not ship target setup"
    );

    let output = run(Command::new(cargo_shot()).current_dir(&dir).arg("shot"));
    let out = dir.join("target").join("tiny-film.mp4");
    assert_stdout_path(&output, "target/tiny-film.mp4");
    assert_playable_mp4(&out, 320, 240);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cargo_shot_builds_external_crate_without_target_setup() {
    let dir = write_tiny_film();
    assert!(
        !dir.join(".cargo").exists() && !dir.join("targets").exists(),
        "external crate must not ship target setup"
    );

    let target_dir = dir.join("target");
    let out = dir.join("tiny.mp4");
    run(Command::new(cargo_shot()).current_dir(&dir).args([
        "shot",
        "--manifest-path",
        dir.join("Cargo.toml").to_str().expect("utf8 manifest"),
        "--target-dir",
        target_dir.to_str().expect("utf8 target dir"),
        "--out",
        out.to_str().expect("utf8 out"),
    ]));

    assert_playable_mp4(&out, 320, 240);
    let _ = fs::remove_dir_all(&dir);
}

fn write_tiny_film() -> PathBuf {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("cargo-shot-external-{}", stamp()));
    fs::create_dir_all(dir.join("src")).expect("temp crate");

    let rustshot = root.join("crates/rustshot");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "\
[package]
name = \"tiny-film\"
version = \"0.1.0\"
edition = \"2021\"

[dependencies]
rustshot = {{ path = \"{}\" }}
miette = \"7\"
",
            rustshot.display()
        ),
    )
    .expect("manifest");
    fs::write(
        dir.join("src/main.rs"),
        r#"
use rustshot::{
    run_film, AudioBuffer, Color, FilmSpec, Fps, Frame, Result, Scene,
};

struct Tiny {
    spec: FilmSpec,
}

impl Scene for Tiny {
    fn spec(&self) -> &FilmSpec {
        &self.spec
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame> {
        let shade = if t_ns == 0 { 40 } else { 180 };
        Frame::filled(self.spec.width, self.spec.height, Color::rgb(shade, 80, 40))
    }

    fn soundtrack(&mut self) -> Result<AudioBuffer> {
        AudioBuffer::silence(self.spec.duration_ns, self.spec.sample_rate)
    }
}

fn main() {
    let fps = match Fps::new(12) {
        Ok(fps) => fps,
        Err(err) => rustshot::runtime::report(err),
    };
    let spec = FilmSpec {
        title: "Tiny".into(),
        width: 320,
        height: 240,
        fps,
        duration_ns: 250_000_000,
        sample_rate: 48_000,
    };
    let mut film = Tiny { spec };
    if let Err(err) = run_film(&mut film) {
        rustshot::runtime::report(err);
    }
}
"#,
    )
    .expect("main");
    dir
}
