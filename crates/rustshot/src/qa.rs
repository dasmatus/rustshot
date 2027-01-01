//! Watching a render for faults that a contact sheet hides.
//!
//! A small port of cinetic's `forensics.py` (MIT; see `NOTICE.md`): it measures
//! how much each frame differs from the last at 480x270 and looks for frames
//! that stall, pop, or freeze.

use crate::color::Color;
use crate::error::Result;
use crate::frame::Frame;
use crate::plan::{Finding, Plan};

const SMALL: (u32, u32) = (480, 270);

/// Collects frame differences while a film renders.
#[derive(Debug, Default)]
pub struct Watch {
    first: u64,
    last: Vec<u8>,
    /// Mean absolute RGB change into each frame after the first.
    change: Vec<f32>,
    blank: Vec<u64>,
}

impl Watch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed consecutive frames in order.
    pub fn see(&mut self, index: u64, frame: &Frame) -> Result<()> {
        let small = shrink(
            frame,
            SMALL.0.min(frame.width()),
            SMALL.1.min(frame.height()),
        )?;
        if self.last.is_empty() {
            self.first = index;
        } else {
            let sum: u64 = self
                .last
                .iter()
                .zip(small.pixels())
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            // Alpha never changes, so three channels in four carry the sum.
            self.change
                .push(sum as f32 / (self.last.len() as f32 * 0.75));
        }
        let pixels = small.pixels().as_chunks::<4>().0;
        let flat = pixels
            .iter()
            .all(|p| p.iter().zip(&pixels[0]).all(|(a, b)| a.abs_diff(*b) <= 2));
        if flat {
            self.blank.push(index);
        }
        self.last = small.pixels().to_vec();
        Ok(())
    }

    /// Mean absolute change into each frame, starting at the second.
    pub fn changes(&self) -> &[f32] {
        &self.change
    }

    /// Everything that looks wrong. The plan excuses its own cues and hold.
    pub fn report(&self, fps: u32, plan: Option<&Plan>) -> Vec<Finding> {
        let mut out = Vec::new();
        let d = &self.change;
        let at = |i: usize| self.first + i as u64 + 1;
        if let Some(index) = self.blank.first() {
            out.push(Finding::warning(
                "blank",
                format!(
                    "{} frames are one flat colour, first f{index}",
                    self.blank.len()
                ),
            ));
        }
        for i in 1..d.len().saturating_sub(1) {
            if d[i] < 0.05 && d[i - 1] > 0.8 && d[i + 1] > 0.8 {
                out.push(Finding::error(
                    "stall",
                    format!("f{} repeats the frame before it mid-move", at(i)),
                ));
            }
            let mut near: Vec<f32> = (i.saturating_sub(4)..(i + 5).min(d.len()))
                .filter(|j| *j != i)
                .map(|j| d[j])
                .collect();
            near.sort_by(f32::total_cmp);
            let median = near[near.len() / 2];
            let alone = d[i - 1].max(d[i + 1]) < d[i] * 0.5;
            if d[i] > 1.0 && d[i] > 2.5 * median + 0.3 && alone && !planned(plan, at(i)) {
                out.push(Finding::error(
                    "pop",
                    format!(
                        "f{} jumps ({:.1} against {median:.1} around it)",
                        at(i),
                        d[i]
                    ),
                ));
            }
        }
        self.holds(fps, plan, &mut out);
        out
    }

    fn holds(&self, fps: u32, plan: Option<&Plan>, out: &mut Vec<Finding>) {
        let limit = (48 * fps as usize).div_ceil(60);
        let end_limit = fps as usize * 2 + 1;
        let mut from = 0;
        for i in 0..=self.change.len() {
            if i < self.change.len() && self.change[i] < 0.02 {
                continue;
            }
            let run = i - from;
            let allowed = if i == self.change.len() {
                end_limit
            } else {
                limit
            };
            let (a, b) = (self.first + from as u64, self.first + i as u64);
            let designed = plan
                .and_then(|p| p.hold)
                .is_some_and(|(x, y)| a + 3 >= u64::from(x) && b <= u64::from(y) + 3);
            if run > allowed && !designed {
                out.push(Finding::error(
                    "freeze",
                    format!("nothing moves for {run} f, f{a} to f{b}"),
                ));
            }
            from = i + 1;
        }
    }
}

/// A sudden change within two frames of a cue, act, or copy change is meant.
fn planned(plan: Option<&Plan>, frame: u64) -> bool {
    plan.is_some_and(|p| {
        let cues = p.cues.iter().map(|c| c.frame);
        let acts = p.acts.iter().map(|a| a.from);
        let copy = p.copy.iter().flat_map(|c| [c.enter, c.exit]);
        cues.chain(acts)
            .chain(copy)
            .any(|f| u64::from(f).abs_diff(frame) <= 2)
    })
}

/// Area-averaged copy at a smaller size.
pub fn shrink(frame: &Frame, width: u32, height: u32) -> Result<Frame> {
    let mut out = Frame::new(width, height)?;
    let (fw, fh) = (frame.width() as usize, frame.height() as usize);
    let (w, h) = (width as usize, height as usize);
    let source = frame.pixels();
    for (i, px) in out
        .pixels_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (i % w, i / w);
        let (x0, x1) = (x * fw / w, ((x + 1) * fw / w).max(x * fw / w + 1));
        let (y0, y1) = (y * fh / h, ((y + 1) * fh / h).max(y * fh / h + 1));
        let mut sum = [0_u32; 4];
        for row in y0..y1 {
            let line = &source[(row * fw + x0) * 4..(row * fw + x1) * 4];
            for p in line.as_chunks::<4>().0 {
                for (s, v) in sum.iter_mut().zip(p) {
                    *s += u32::from(*v);
                }
            }
        }
        let n = ((x1 - x0) * (y1 - y0)) as u32;
        *px = sum.map(|s| ((s + n / 2) / n) as u8);
    }
    Ok(out)
}

/// Lay frames out left to right, top to bottom, each `cell` pixels wide.
pub fn contact_sheet(frames: &[Frame], columns: u32, cell: u32) -> Result<Frame> {
    let Some(first) = frames.first() else {
        return Err(crate::error::Error::render("a sheet needs frames"));
    };
    let columns = columns.clamp(1, frames.len() as u32);
    let height = (cell * first.height()).div_ceil(first.width());
    let rows = (frames.len() as u32).div_ceil(columns);
    let gap = 4;
    let mut sheet = Frame::filled(
        columns * (cell + gap) + gap,
        rows * (height + gap) + gap,
        Color::rgb(128, 128, 128),
    )?;
    for (i, frame) in frames.iter().enumerate() {
        let small = shrink(frame, cell, height)?;
        let (col, row) = (i as u32 % columns, i as u32 / columns);
        crate::draw::composite(
            &mut sheet,
            &small,
            (gap + col * (cell + gap)) as i32,
            (gap + row * (height + gap)) as i32,
            1.0,
        );
    }
    Ok(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar sweeps across; `at` maps a frame number to where the bar is.
    fn watch(n: u64, at: impl Fn(u64) -> u64) -> Watch {
        let mut watch = Watch::new();
        for i in 0..n {
            let mut frame = Frame::filled(480, 270, Color::rgb(0, 0, 0)).expect("frame");
            let x = (at(i) * 6) as f32;
            let bar = crate::draw::Rect::new(x, 0.0, 60.0, 270.0);
            crate::draw::fill_rect(&mut frame, bar, Color::rgb(255, 255, 255));
            watch.see(i, &frame).expect("see");
        }
        watch
    }

    fn checks(watch: &Watch) -> Vec<&'static str> {
        watch.report(60, None).iter().map(|f| f.check).collect()
    }

    #[test]
    fn steady_motion_is_clean() {
        assert!(checks(&watch(50, |i| i)).is_empty());
    }

    #[test]
    fn faults_are_found() {
        assert_eq!(
            checks(&watch(50, |i| if i == 20 { 19 } else { i })),
            ["stall"]
        );
        assert_eq!(
            checks(&watch(50, |i| if i > 20 { i + 15 } else { i })),
            ["pop"]
        );
        assert_eq!(checks(&watch(90, |i| i.saturating_sub(60))), ["freeze"]);
    }
}
