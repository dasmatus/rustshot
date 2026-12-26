# Rustshot

A code-first film studio library in Rust, inspired by [BLOODSHOT](https://github.com/anomalyco/bloodshot). A film is a `Scene`: a pure function from a `u64` nanosecond timestamp to a `Frame`, with procedural audio on the same `BeatGrid` clock.

Every frame renders independently on the CPU, so stills, `--set` overrides, and full encodes work headlessly.

## Build the example film to `.mp4`

The workspace defines a custom Cargo target, `x86_64-unknown-rustshot-mp4`. Its linker compiles the film as a host binary, runs it, and writes a playable MP4 as the Cargo artifact.

Nightly Rust with `rust-src` is required (`rust-toolchain.toml` pins it). `ffmpeg` must be on `PATH`.

```sh
cargo build -p relay --release --target x86_64-unknown-rustshot-mp4
ffprobe target/x86_64-unknown-rustshot-mp4/release/relay.mp4
```

The artifact is `target/x86_64-unknown-rustshot-mp4/release/relay.mp4`.

JSON target specs and `build-std` are unstable, which is why this target is nightly-only. Host `cargo test` and `cargo run` stay on the native triple.

## Use the library

```rust
use rustshot::{run_film, Scene};

fn main() {
    let mut film = MyFilm::new().unwrap();
    run_film(&mut film).unwrap();
}
```

Implement `Scene::frame(&mut self, t_ns: u64) -> Result<Frame>` and `Scene::soundtrack`. Time helpers include `Fps`, `Span`, `BeatGrid`, `ramp`, easing, springs, and a cue/event `Timeline`.

Host CLI (native binary, not the MP4 target):

```sh
cargo run -p relay -- --still target/relay-f30.png --at f30
cargo run -p relay -- --still target/relay-hit.png --at f36 --set cube_scale=0.9
cargo run -p relay -- --render target/relay.mp4
```

`--set key=value` applies typed parameter overrides without changing the film source.

## Develop

```sh
cargo test
nix develop
```

`nix develop` opens a shell with the pinned nightly toolchain, `ffmpeg`, and `rust-src`.
