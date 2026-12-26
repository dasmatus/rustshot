use rustshot::{parse_at, parse_set_lines, Cli, Fps, ParamValue, Params};

#[test]
fn parse_set_overrides_and_cli_flags() {
    let cli = Cli::parse([
        "relay",
        "--still",
        "out.png",
        "--at",
        "f12",
        "--set",
        "bpm=96",
        "--set=cube_scale=1.1",
    ])
    .expect("cli");
    assert_eq!(cli.still.as_deref(), Some(std::path::Path::new("out.png")));
    assert_eq!(cli.at.as_deref(), Some("f12"));
    let params = cli.params().expect("params");
    assert_eq!(params.f64_or("bpm", 120.0).expect("bpm"), 96.0);
    assert!((params.f32_or("cube_scale", 1.0).expect("scale") - 1.1).abs() < 1.0e-6);
}

#[test]
fn parse_at_accepts_frames_and_millis() {
    let fps = Fps::new(24).expect("fps");
    assert_eq!(parse_at("f24", fps).expect("frame"), 1_000_000_000);
    assert_eq!(parse_at("250ms", fps).expect("ms"), 250_000_000);
}

#[test]
fn param_value_parses_typed_literals() {
    assert_eq!(ParamValue::parse("true"), ParamValue::Bool(true));
    assert_eq!(ParamValue::parse("12"), ParamValue::I64(12));
    match ParamValue::parse("1.5") {
        ParamValue::F64(v) => assert!((v - 1.5).abs() < 1.0e-12),
        other => panic!("expected float, got {other:?}"),
    }
    let mut params = Params::new();
    params.apply_set_flag("title=Relay").expect("set");
    assert_eq!(params.text_or("title", "x").expect("text"), "Relay");
}

#[test]
fn rustshot_set_env_parses_newline_assignments() {
    let params = parse_set_lines("bpm=96\ncube_scale=1.1\n").expect("env params");
    assert_eq!(params.f64_or("bpm", 120.0).expect("bpm"), 96.0);
    assert!((params.f32_or("cube_scale", 1.0).expect("scale") - 1.1).abs() < 1.0e-6);
}
