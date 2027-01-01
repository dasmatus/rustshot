//! A drawing surface with a transform, opacity, and clip that nest.

use crate::color::Color;
use crate::draw::Rect;
use crate::frame::Frame;
use crate::lettering::Lettering;
use crate::math::Vec2;
use crate::path::{blend, Affine, Clip, Path, Raster};
use crate::picture::{Crop, Picture};

pub struct Canvas<'a> {
    frame: &'a mut Frame,
    raster: &'a mut Raster,
    xf: Affine,
    alpha: f32,
    clip: Clip,
}

/// Size, tracking, and colour of a line of type.
#[derive(Clone, Copy, Debug)]
pub struct Type<'a> {
    pub face: &'a Lettering,
    pub px: f32,
    /// Extra space between letters, in em.
    pub tracking: f32,
    pub color: Color,
}

impl<'a> Canvas<'a> {
    pub fn new(frame: &'a mut Frame, raster: &'a mut Raster) -> Self {
        let clip = Clip::of(frame);
        Self {
            frame,
            raster,
            xf: Affine::IDENTITY,
            alpha: 1.0,
            clip,
        }
    }

    /// A canvas inside this one, moved by `xf` and dimmed by `alpha`. Opacity
    /// applies to each shape, so overlapping shapes in a dimmed group show through.
    pub fn group(&mut self, xf: Affine, alpha: f32) -> Canvas<'_> {
        Canvas {
            frame: self.frame,
            raster: self.raster,
            xf: self.xf.then(xf),
            alpha: self.alpha * alpha.clamp(0.0, 1.0),
            clip: self.clip,
        }
    }

    /// A canvas limited to a screen-space rectangle on whole pixels.
    pub fn clipped(&mut self, rect: Rect) -> Canvas<'_> {
        Canvas {
            clip: self.clip.intersect(Clip {
                x0: rect.x.round() as i32,
                y0: rect.y.round() as i32,
                x1: (rect.x + rect.w).round() as i32,
                y1: (rect.y + rect.h).round() as i32,
            }),
            frame: self.frame,
            raster: self.raster,
            xf: self.xf,
            alpha: self.alpha,
        }
    }

    pub fn clear(&mut self, color: Color) {
        self.frame.clear(color);
    }

    pub fn fill(&mut self, path: &Path, color: Color) {
        let color = color.with_alpha_f(f32::from(color.a) / 255.0 * self.alpha);
        self.raster
            .fill(self.frame, path, self.xf, self.clip, color);
    }

    pub fn round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        let mut path = Path::new();
        path.round_rect(rect.x, rect.y, rect.w, rect.h, radius);
        self.fill(&path, color);
    }

    /// Outline of `width`, inside `rect`.
    pub fn round_rect_ring(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        let mut path = Path::new();
        path.round_rect_ring(rect.x, rect.y, rect.w, rect.h, radius, width);
        self.fill(&path, color);
    }

    pub fn disc(&mut self, center: Vec2, radius: f32, color: Color) {
        self.round_rect(
            Rect::new(
                center.x - radius,
                center.y - radius,
                radius * 2.0,
                radius * 2.0,
            ),
            radius,
            color,
        );
    }

    pub fn segment(&mut self, a: Vec2, b: Vec2, width: f32, color: Color) {
        let mut path = Path::new();
        path.segment(a, b, width);
        self.fill(&path, color);
    }

    /// One line of type with its baseline starting at `(x, y)`.
    pub fn text(&mut self, text: &str, x: f32, y: f32, style: Type<'_>) {
        for glyph in style.face.line(text, style.px, style.tracking) {
            let at = Affine::translate(x + glyph.x, y).then_scale(style.px, style.px);
            self.group(at, 1.0).fill(glyph.path, style.color);
        }
    }

    /// Draw part of a picture into `dst`.
    pub fn picture(&mut self, picture: &Picture, crop: Crop, dst: Rect) {
        let xf = self
            .xf
            .then_translate(dst.x, dst.y)
            .then_scale(dst.w / crop.w, dst.h / crop.h)
            .then_translate(-crop.x, -crop.y);
        picture.draw(self.frame, crop, xf, self.clip, self.alpha);
    }

    /// A horizontal curve `y = height(x)` across the clip, in screen pixels. Much
    /// cheaper than a path, and it never blends a pixel twice. `ink` gives the
    /// opacity at each x.
    pub fn graph(
        &mut self,
        width: f32,
        color: Color,
        height: impl Fn(f32) -> f32,
        ink: impl Fn(f32) -> f32,
    ) {
        let stride = self.frame.width() as usize;
        let base = f32::from(color.a) / 255.0 * self.alpha;
        let mut here = height(self.clip.x0 as f32);
        for x in self.clip.x0..self.clip.x1 {
            let next = height(x as f32 + 1.0);
            let a = ink(x as f32 + 0.5) * base;
            let slope = next - here;
            let y = (here + next) * 0.5;
            here = next;
            if a <= 0.002 {
                continue;
            }
            let half = width * 0.5 * (1.0 + slope * slope).sqrt();
            let y0 = ((y - half).floor() as i32).max(self.clip.y0);
            let y1 = ((y + half).ceil() as i32).min(self.clip.y1);
            for row in y0..y1 {
                let top = (row as f32).max(y - half);
                let low = (row as f32 + 1.0).min(y + half);
                let i = (row as usize * stride + x as usize) * 4;
                if let Some(px) = self.frame.pixels_mut()[i..].first_chunk_mut::<4>() {
                    blend(px, color, (low - top).clamp(0.0, 1.0) * a);
                }
            }
        }
    }
}
