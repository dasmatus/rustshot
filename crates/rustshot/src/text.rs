use crate::color::Color;
use crate::error::{Error, Result};
use crate::frame::Frame;
use fontdue::{Font, FontSettings};
use std::collections::HashMap;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/Inter-Bold.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Regular,
    Bold,
}

/// Placement and appearance for a text draw.
#[derive(Clone, Copy, Debug)]
pub struct TextDraw {
    pub x: f32,
    pub y: f32,
    pub px: f32,
    pub face: Face,
    pub color: Color,
}

/// Loaded faces used for kinetic typography.
pub struct Typefaces {
    regular: Font,
    bold: Font,
    cache: HashMap<(FaceKey, u32, char), Glyph>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FaceKey {
    Regular,
    Bold,
}

#[derive(Clone)]
struct Glyph {
    metrics: fontdue::Metrics,
    bitmap: Vec<u8>,
}

impl Typefaces {
    pub fn bundled() -> Result<Self> {
        let settings = FontSettings::default();
        let regular = Font::from_bytes(INTER_REGULAR, settings)
            .map_err(|err| Error::font(format!("Inter Regular: {err}")))?;
        let bold = Font::from_bytes(INTER_BOLD, settings)
            .map_err(|err| Error::font(format!("Inter Bold: {err}")))?;
        Ok(Self {
            regular,
            bold,
            cache: HashMap::new(),
        })
    }

    fn font(&self, face: Face) -> &Font {
        match face {
            Face::Regular => &self.regular,
            Face::Bold => &self.bold,
        }
    }

    fn key(face: Face) -> FaceKey {
        match face {
            Face::Regular => FaceKey::Regular,
            Face::Bold => FaceKey::Bold,
        }
    }

    fn glyph(&mut self, face: Face, ch: char, px: f32) -> Glyph {
        let size_key = (px * 64.0).round() as u32;
        let cache_key = (Self::key(face), size_key, ch);
        if let Some(glyph) = self.cache.get(&cache_key) {
            return glyph.clone();
        }
        let (metrics, bitmap) = self.font(face).rasterize(ch, px);
        let glyph = Glyph { metrics, bitmap };
        self.cache.insert(cache_key, glyph.clone());
        glyph
    }

    pub fn measure(&mut self, text: &str, px: f32, face: Face) -> f32 {
        text.chars()
            .map(|ch| self.glyph(face, ch, px).metrics.advance_width)
            .sum()
    }

    /// Draw `text` with the baseline origin at `(x, y)`.
    pub fn draw(&mut self, frame: &mut Frame, text: &str, spec: TextDraw) {
        let mut cursor = spec.x;
        text.chars().for_each(|ch| {
            let glyph = self.glyph(spec.face, ch, spec.px);
            let gx = cursor + glyph.metrics.xmin as f32;
            let gy = spec.y - glyph.metrics.ymin as f32 - glyph.metrics.height as f32;
            blit_coverage(
                frame,
                &glyph.bitmap,
                glyph.metrics.width,
                glyph.metrics.height,
                gx,
                gy,
                spec.color,
            );
            cursor += glyph.metrics.advance_width;
        });
    }
}

fn blit_coverage(
    frame: &mut Frame,
    bitmap: &[u8],
    width: usize,
    height: usize,
    x: f32,
    y: f32,
    color: Color,
) {
    (0..height).for_each(|row| {
        (0..width).for_each(|col| {
            let coverage = bitmap[row * width + col];
            if coverage == 0 {
                return;
            }
            let alpha = (f32::from(color.a) / 255.0) * (f32::from(coverage) / 255.0);
            frame.blend(
                (x + col as f32).round() as i32,
                (y + row as f32).round() as i32,
                color.with_alpha_f(alpha),
            );
        });
    });
}
