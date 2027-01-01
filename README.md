# Rustshot

A code-first film studio library in Rust, inspired by [BLOODSHOT](https://github.com/anomalyco/bloodshot). A film is a `Scene`: a pure function from a `u64` nanosecond timestamp to a `Frame`, with procedural audio on the same `BeatGrid` clock.

Two films ship with it: `relay`, and `overnight`, a launch film about LosOS.

Every frame renders independently on the CPU, so stills, `--set` overrides, and full encodes work headlessly.

## Build a film with `cargo shot`

`cargo shot` is the zero-config workflow. It materializes the custom MP4 target, uses `cargo-shot` itself as the linker, and writes a playable `.mp4`. A film crate can depend on `rustshot` alone.

Nightly Rust with `rust-src` is required. This workspace pins `nightly-2026-12-26` in `rust-toolchain.toml`. When the active compiler is stable, `cargo-shot` selects that pinned nightly through rustup. `ffmpeg` must be on `PATH`. Put `cargo-shot` on `PATH` (`cargo install --path crates/cargo-shot` or `cargo build -p cargo-shot`).

```sh
cargo shot
ffprobe target/relay.mp4

cargo shot -p overnight
cargo shot --dev
cargo shot --out path/to/film.mp4
cargo shot --still f36 --out target/relay-f36.png
cargo shot --set cube_scale=0.9
```

With several films in a workspace, `cargo shot` renders the one you name with `-p`, the one whose directory you are in, or the default from the workspace manifest:

```toml
[workspace.metadata.rustshot]
default-film = "relay"
```

From a standalone crate that only depends on `rustshot`:

```sh
cargo shot
```

That writes `target/<crate>.mp4`. Pass `--out`, `--dev`, `--still`, or `--set` to override the defaults.

## Raw custom Cargo target

The workspace still exposes the underlying target for people who want to drive Cargo directly:

```sh
cargo build -p relay --release --target x86_64-unknown-rustshot-mp4
ffprobe target/x86_64-unknown-rustshot-mp4/release/relay.mp4
```

That path uses `targets/x86_64-unknown-rustshot-mp4.json`, `.cargo/config.toml`, and `tools/mp4-linker`. JSON target specs and `build-std` are unstable, which is why the MP4 target is nightly-only. Host `cargo test` and `cargo run` stay on the native triple.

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

Previews work on any film. `--check` judges a film that returns a `Plan`:

```sh
cargo run --release -p overnight -- --check
cargo run --release -p overnight -- --sheet target/sheet.png --step f30
cargo run --release -p overnight -- --audio target/overnight.wav
cargo run --release -p overnight -- --range f1440..f1560 --draft --render target/wipe.mp4
```

`--set key=value` applies typed parameter overrides without changing the film source.

## Craft

The library includes easings and springs, an anchored camera, kerned text, motion blur, a synthesiser, loudness mastering, and checks for timing and rendered frames. [docs/craft.md](docs/craft.md) says when to use each. Much of it is ported from [cinetic](https://github.com/Leonxlnx/cinetic); see [NOTICE.md](NOTICE.md).

## Develop

```sh
cargo test
nix develop
```

`nix develop` opens a shell with the pinned nightly toolchain, `ffmpeg`, and `rust-src`.
