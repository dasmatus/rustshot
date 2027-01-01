# Film craft in Rustshot

These rules come from [cinetic](https://github.com/Leonxlnx/cinetic), a skill for
making finished films from code. Rustshot holds them as types and checks, so a film can
use them without a browser. `films/overnight` is a worked example.

## One timeline

Keep every time in one file and let picture and sound both read it. Return it from
`Scene::plan` as a `Plan`, then run `--check`. It reports:

- cues off the sixteenth-note grid, unless the cue says why
- headlines too long to read in the time they are up
- stretches where nothing happens, except one declared hold
- acts that leave a gap or overlap

## Motion

`motion::Ease` and `motion::Spring` are named by job. Pick about three for a film.

| Job | Use |
|---|---|
| Something arrives | `Ease::OUT_SOFT` |
| Something leaves | `Ease::EXIT` |
| Something travels | `Ease::GLIDE` |
| The camera moves | `Ease::CAM`, with `Shot` |
| Something settles into place for good | `Ease::REST` |
| A beat makes something jump | `hit_pulse` |

- Interpolate sizes and zoom with `lmix`. Equal steps in log space look even.
- `peak(a, b, ease)` gives the fastest frame of a move. Put the whoosh there.
- `settle` and `Spring::delay_to` give the frame the eye reads as the landing. Put the
  hit there.
- Derive yes-or-no state from a rounded frame, so that every blur sample agrees.

## Motion blur

Return a sample count from `Scene::shutter_samples`. The renderer averages that many
moments across a 180 degree shutter, in linear light. Return 1 for still passages: they
cost nothing extra. Anything faster than about 12 pixels a frame needs it. Keep big
moves under 60 to 80 pixels a frame.

Implement `Scene::fork` to render on every core. The frames are the same either way.

## Drawing

`Canvas` draws antialiased shapes, kerned `Lettering` and `Picture`s at any scale or
angle. `Lettering` positions glyphs at fractions of a pixel, so slow moves do not
shimmer.

## Sound

`synth` makes the voices and `Bus` places them by time. `place_apex` puts the loudest
point of a whoosh on a frame instead of its start. `mastering::finish` brings the mix to
-14 LUFS with its true peak under the limit and a silent last sample.

- Every sound needs something on screen that causes it.
- Tune effects to the key of the music.
- Make room before the biggest hit.

## Look at it

```sh
cargo run --release -p overnight -- --check
cargo run --release -p overnight -- --sheet target/sheet.png --step f15
cargo run --release -p overnight -- --range f1440..f1560 --draft --render target/wipe.mp4
```

A full render also reports frames that freeze, pop or go blank. These are warnings. A
designed hit can trigger one.

## Left out

- The Remotion components and the browser scripts. They depend on React and Chromium.
- The technique library. It is reference text, and cinetic is the place to read it.
- The critics. They are instructions for a reviewer, not code.
- The deeper checks in `forensics.py` and `av-audit.py`, such as optical flow and onset
  detection. Both run on any MP4, including one from Rustshot.
