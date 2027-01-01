//! Turning a scene into frames: shutter blur, worker threads, and order.

use crate::error::{Error, Result};
use crate::film::Scene;
use crate::frame::Frame;
use std::ops::Range;
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::OnceLock;

/// What part of a film to render and how carefully.
#[derive(Clone, Debug, Default)]
pub struct RenderOptions {
    /// Skip motion blur and encode fast.
    pub draft: bool,
    /// Frames to render. The whole film when `None`.
    pub frames: Option<Range<u64>>,
}

impl RenderOptions {
    pub fn range(&self, count: u64) -> Result<Range<u64>> {
        let range = self.frames.clone().unwrap_or(0..count);
        if range.start >= range.end || range.end > count {
            return Err(Error::cli(format!(
                "frames {}..{} are outside the film's 0..{count}",
                range.start, range.end
            )));
        }
        Ok(range)
    }
}

/// One finished frame: the average, in linear light, of as many instants as
/// [`Scene::shutter_samples`] asks for over a 180 degree shutter.
pub fn expose(scene: &mut dyn Scene, index: u64, draft: bool) -> Result<Frame> {
    let fps = scene.spec().fps;
    let t_ns = fps.t_ns(index);
    let samples = if draft {
        1
    } else {
        u64::from(scene.shutter_samples(t_ns).clamp(1, 64))
    };
    if samples == 1 {
        return scene.frame(t_ns);
    }
    // Centred on the frame, so blur never shifts a hit away from its sound.
    let open = fps.t_ns(1) / 2;
    let start = t_ns.saturating_sub(open / 2);
    let to_linear = linear_table();
    // Colour is weighted by its alpha, so empty samples do not darken an edge.
    let mut sum: Vec<[u64; 4]> = Vec::new();
    let mut frame = None;
    for i in 0..samples {
        let sub = scene.frame(start + open * (2 * i + 1) / (2 * samples))?;
        let pixels = sub.pixels().as_chunks::<4>().0;
        sum.resize(pixels.len(), [0; 4]);
        for (total, [r, g, b, a]) in sum.iter_mut().zip(pixels) {
            let alpha = u64::from(*a);
            for (t, c) in total.iter_mut().zip([r, g, b]) {
                *t += u64::from(to_linear[usize::from(*c)]) * alpha;
            }
            total[3] += alpha;
        }
        frame = Some(sub);
    }
    let mut frame = frame.ok_or_else(|| Error::render("no shutter samples"))?;
    let to_srgb = srgb_table();
    let pixels = frame.pixels_mut().as_chunks_mut::<4>().0;
    for (out, [r, g, b, alpha]) in pixels.iter_mut().zip(&sum) {
        let light = |c: &u64| to_srgb[(c / alpha.max(&1)) as usize];
        *out = [
            light(r),
            light(g),
            light(b),
            ((alpha + samples / 2) / samples) as u8,
        ];
    }
    Ok(frame)
}

/// sRGB byte to 16-bit linear light.
fn linear_table() -> &'static [u16; 256] {
    static TABLE: OnceLock<[u16; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f64 / 255.0;
            let l = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            (l * 65535.0).round() as u16
        })
    })
}

/// 16-bit linear light to the nearest sRGB byte.
fn srgb_table() -> &'static [u8] {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|i| {
                let l = f64::from(i) / 65535.0;
                let c = if l <= 0.003_130_8 {
                    l * 12.92
                } else {
                    1.055 * l.powf(1.0 / 2.4) - 0.055
                };
                (c * 255.0).round() as u8
            })
            .collect()
    })
}

/// Render `frames` and hand them to `sink` in order. Runs on every core when
/// the scene can [`Scene::fork`], and gives the same pixels either way.
pub fn each_frame(
    scene: &mut dyn Scene,
    frames: impl Iterator<Item = u64>,
    draft: bool,
    mut sink: impl FnMut(u64, Frame) -> Result<()>,
) -> Result<()> {
    let frames: Vec<u64> = frames.collect();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = cores.min(frames.len());
    let forks: Option<Vec<_>> = (0..workers).map(|_| scene.fork()).collect();
    let Some(forks) = forks.filter(|f| f.len() > 1) else {
        return frames
            .into_iter()
            .try_for_each(|i| sink(i, expose(scene, i, draft)?));
    };
    let frames = &frames;
    std::thread::scope(|scope| {
        // Worker `w` renders every `workers`-th frame, so reading the channels in
        // turn restores the order. The short queues bound memory.
        let queues: Vec<Receiver<Result<Frame>>> = forks
            .into_iter()
            .enumerate()
            .map(|(w, mut fork)| {
                let (send, receive) = sync_channel(2);
                scope.spawn(move || {
                    for index in frames.iter().skip(w).step_by(workers) {
                        let frame = expose(fork.as_mut(), *index, draft);
                        let failed = frame.is_err();
                        if send.send(frame).is_err() || failed {
                            break;
                        }
                    }
                });
                receive
            })
            .collect();
        for (i, index) in frames.iter().enumerate() {
            let frame = queues[i % workers]
                .recv()
                .map_err(|_| Error::render(format!("the worker for frame {index} stopped")))??;
            sink(*index, frame)?;
        }
        Ok(())
    })
}
