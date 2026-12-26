use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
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

#[test]
fn cargo_build_custom_target_emits_playable_mp4() {
    let root = workspace_root();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let target_dir = std::env::temp_dir().join(format!("rustshot-mp4-target-{stamp}"));

    run(Command::new("cargo").current_dir(&root).args([
        "build",
        "-p",
        "relay",
        "--release",
        "--target",
        "x86_64-unknown-rustshot-mp4",
        "--target-dir",
        target_dir.to_str().expect("utf8 target dir"),
    ]));

    let artifact = target_dir
        .join("x86_64-unknown-rustshot-mp4")
        .join("release")
        .join("relay.mp4");
    assert!(
        artifact.is_file(),
        "expected mp4 artifact at {}",
        artifact.display()
    );

    let probe = run(Command::new("ffprobe").args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,codec_name,width,height,sample_rate,duration",
        "-show_entries",
        "format=duration",
        "-of",
        "json",
        artifact.to_str().expect("utf8 artifact"),
    ]));
    let json = String::from_utf8_lossy(&probe.stdout);
    assert!(json.contains("\"codec_type\": \"video\""), "{json}");
    assert!(json.contains("\"codec_name\": \"h264\""), "{json}");
    assert!(json.contains("\"codec_type\": \"audio\""), "{json}");
    assert!(json.contains("\"codec_name\": \"aac\""), "{json}");
    assert!(json.contains("\"width\": 640"), "{json}");
    assert!(json.contains("\"height\": 360"), "{json}");

    let duration: f64 = json
        .split("\"duration\": \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|value| value.parse().ok())
        .expect("duration");
    assert!(
        (duration - 2.5).abs() < 0.15,
        "expected ~2.5s film, got {duration} from {json}"
    );

    let _ = std::fs::remove_dir_all(&target_dir);
}
