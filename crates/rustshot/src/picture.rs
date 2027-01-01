//! Photographs and other bitmaps, sampled under any transform.

use crate::color::Color;
use crate::error::{Error, Result};
use crate::frame::Frame;
use crate::math::Vec2;
use crate::path::{blend, Affine, Clip};
use std::io::Cursor;
use std::sync::Arc;

/// A PNG held as premultiplied colour with half-size copies for shrinking.
#[derive(Clone, Debug)]
pub struct Picture {
    levels: Arc<Vec<Level>>,
}

#[derive(Debug)]
struct Level {
    width: usize,
    height: usize,
    texels: Vec<[f32; 4]>,
}

/// Part of a picture in its own pixels.
pub type Crop = crate::draw::Rect;

impl Picture {
    pub fn from_png(bytes: &[u8]) -> Result<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder
            .read_info()
            .map_err(|err| Error::render(err.to_string()))?;
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut data)
            .map_err(|err| Error::render(err.to_string()))?;
        let data = &data[..info.buffer_size()];
        let channels = info.color_type.samples();
        let texels = data
            .chunks_exact(channels)
            .map(|p| {
                let (r, g, b, a) = match *p {
                    [v] => (v, v, v, 255),
                    [v, a] => (v, v, v, a),
                    [r, g, b] => (r, g, b, 255),
                    [r, g, b, a] => (r, g, b, a),
                    _ => (0, 0, 0, 0),
                };
                let a = f32::from(a) / 255.0;
                [f32::from(r) * a, f32::from(g) * a, f32::from(b) * a, a]
            })
            .collect();
        let mut levels = vec![Level {
            width: info.width as usize,
            height: info.height as usize,
            texels,
        }];
        while let Some(next) = levels.last().and_then(Level::half) {
            levels.push(next);
        }
        Ok(Self {
            levels: Arc::new(levels),
        })
    }

    pub fn width(&self) -> f32 {
        self.levels[0].width as f32
    }

    pub fn height(&self) -> f32 {
        self.levels[0].height as f32
    }

    /// Draw `crop`, whose pixels `xf` maps to the screen.
    pub fn draw(&self, frame: &mut Frame, crop: Crop, xf: Affine, clip: Clip, opacity: f32) {
        let Some(inverse) = xf.inverse() else {
            return;
        };
        if opacity <= 0.0 {
            return;
        }
        let corners = [
            Vec2::new(crop.x, crop.y),
            Vec2::new(crop.x + crop.w, crop.y),
            Vec2::new(crop.x, crop.y + crop.h),
            Vec2::new(crop.x + crop.w, crop.y + crop.h),
        ]
        .map(|p| xf.apply(p));
        let min = |f: fn(Vec2) -> f32| corners.iter().map(|p| f(*p)).fold(f32::MAX, f32::min);
        let max = |f: fn(Vec2) -> f32| corners.iter().map(|p| f(*p)).fold(f32::MIN, f32::max);
        let bounds = clip.intersect(Clip::of(frame)).intersect(Clip {
            x0: min(|p| p.x).floor() as i32,
            y0: min(|p| p.y).floor() as i32,
            x1: max(|p| p.x).ceil() as i32,
            y1: max(|p| p.y).ceil() as i32,
        });
        if bounds.is_empty() {
            return;
        }
        let shrink = inverse.determinant().abs().sqrt();
        let pick = (shrink.max(1.0).log2().round() as usize).min(self.levels.len() - 1);
        let level = &self.levels[pick];
        let k = 1.0 / (1 << pick) as f32;
        // Distance in screen pixels from the crop edge, for an antialiased border.
        let (edge_x, edge_y) = (
            (inverse.a * inverse.a + inverse.c * inverse.c)
                .sqrt()
                .max(1.0e-6),
            (inverse.b * inverse.b + inverse.d * inverse.d)
                .sqrt()
                .max(1.0e-6),
        );
        let width = frame.width() as usize;
        let pixels = frame.pixels_mut();
        for y in bounds.y0..bounds.y1 {
            let base = y as usize * width;
            let row = &mut pixels[(base + bounds.x0 as usize) * 4..(base + bounds.x1 as usize) * 4];
            for (i, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let p = inverse.apply(Vec2::new(bounds.x0 as f32 + i as f32 + 0.5, y as f32 + 0.5));
                let inside_x = (p.x - crop.x).min(crop.x + crop.w - p.x) / edge_x + 0.5;
                let inside_y = (p.y - crop.y).min(crop.y + crop.h - p.y) / edge_y + 0.5;
                let edge = inside_x.clamp(0.0, 1.0) * inside_y.clamp(0.0, 1.0);
                if edge <= 0.0 {
                    continue;
                }
                let [r, g, b, a] = level.sample(p.x * k - 0.5, p.y * k - 0.5);
                let cover = a * edge * opacity;
                if cover > 0.002 {
                    let un = 1.0 / a;
                    let color = Color::rgb((r * un) as u8, (g * un) as u8, (b * un) as u8);
                    blend(px, color, cover);
                }
            }
        }
    }
}

impl Level {
    fn at(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return [0.0; 4];
        }
        self.texels[y as usize * self.width + x as usize]
    }

    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let (a, b) = (self.at(x0, y0), self.at(x0 + 1, y0));
        let (c, d) = (self.at(x0, y0 + 1), self.at(x0 + 1, y0 + 1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let low = c[i] + (d[i] - c[i]) * fx;
            top + (low - top) * fy
        })
    }

    fn half(&self) -> Option<Self> {
        if self.width < 8 || self.height < 8 {
            return None;
        }
        let (width, height) = (self.width / 2, self.height / 2);
        let texels = (0..width * height)
            .map(|i| {
                let (x, y) = ((i % width) as isize * 2, (i / width) as isize * 2);
                let quad = [
                    self.at(x, y),
                    self.at(x + 1, y),
                    self.at(x, y + 1),
                    self.at(x + 1, y + 1),
                ];
                std::array::from_fn(|c| quad.iter().map(|t| t[c]).sum::<f32>() / 4.0)
            })
            .collect();
        Some(Self {
            width,
            height,
            texels,
        })
    }
}
