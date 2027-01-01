//! Outline type: subpixel placement, kerning, tracking, and any transform.
//!
//! [`crate::Typefaces`] draws cached bitmaps on whole pixels, which judders in a
//! slow move. A [`Lettering`] fills the glyph outlines instead.

use crate::error::{Error, Result};
use crate::math::Vec2;
use crate::path::Path;
use std::sync::Arc;
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

/// One font, unpacked to outlines. Cheap to clone across render threads.
#[derive(Clone, Debug)]
pub struct Lettering {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    glyphs: Vec<Option<Glyph>>,
    /// Kerning in em, indexed by `left * GLYPHS + right`.
    kerning: Vec<f32>,
    cap_height: f32,
}

#[derive(Clone, Debug)]
struct Glyph {
    path: Path,
    advance: f32,
}

/// A glyph placed on a line: its outline is in em units with y down.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    pub ch: char,
    /// Left edge in pixels from the start of the line.
    pub x: f32,
    pub advance: f32,
    pub path: &'a Path,
}

/// Printable ASCII plus Latin-1 and Latin Extended-A, which covers Slovak.
const FIRST: u32 = 0x20;
const GLYPHS: usize = 0x180 - FIRST as usize;

impl Lettering {
    /// Inter Bold, bundled with Rustshot.
    pub fn inter_bold() -> Result<Self> {
        Self::from_bytes(include_bytes!("../assets/Inter-Bold.ttf"))
    }

    /// Inter Regular, bundled with Rustshot.
    pub fn inter_regular() -> Result<Self> {
        Self::from_bytes(include_bytes!("../assets/Inter-Regular.ttf"))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let face = Face::parse(bytes, 0).map_err(|err| Error::font(err.to_string()))?;
        let em = f32::from(face.units_per_em());
        let ids: Vec<Option<GlyphId>> = (0..GLYPHS)
            .map(|i| char::from_u32(FIRST + i as u32).and_then(|ch| face.glyph_index(ch)))
            .collect();
        let glyphs = ids
            .iter()
            .map(|id| {
                id.map(|id| {
                    let mut pen = Pen {
                        path: Path::new(),
                        k: 1.0 / em,
                    };
                    face.outline_glyph(id, &mut pen);
                    Glyph {
                        path: pen.path,
                        advance: f32::from(face.glyph_hor_advance(id).unwrap_or(0)) / em,
                    }
                })
            })
            .collect();
        let mut kerning = vec![0.0; GLYPHS * GLYPHS];
        let tables = pair_tables(&face);
        for (l, left) in ids.iter().enumerate() {
            for (r, right) in ids.iter().enumerate() {
                if let (Some(left), Some(right)) = (left, right) {
                    kerning[l * GLYPHS + r] = kern(&tables, *left, *right) / em;
                }
            }
        }
        Ok(Self {
            inner: Arc::new(Inner {
                glyphs,
                kerning,
                cap_height: f32::from(face.capital_height().unwrap_or(0)) / em,
            }),
        })
    }

    /// Height of a capital letter at `px`, for optical vertical centring.
    pub fn cap_height(&self, px: f32) -> f32 {
        self.inner.cap_height * px
    }

    /// Lay out one line. `tracking` is in em: -0.03 suits large bold heads.
    pub fn line(&self, text: &str, px: f32, tracking: f32) -> Vec<Placed<'_>> {
        let mut x = 0.0;
        let mut last: Option<usize> = None;
        text.chars()
            .filter_map(|ch| {
                let slot = (ch as u32).checked_sub(FIRST)? as usize;
                let glyph = self.inner.glyphs.get(slot)?.as_ref()?;
                if let Some(left) = last {
                    x += (self.inner.kerning[left * GLYPHS + slot] + tracking) * px;
                }
                last = Some(slot);
                let placed = Placed {
                    ch,
                    x,
                    advance: glyph.advance * px,
                    path: &glyph.path,
                };
                x += placed.advance;
                Some(placed)
            })
            .collect()
    }

    pub fn width(&self, text: &str, px: f32, tracking: f32) -> f32 {
        self.line(text, px, tracking)
            .last()
            .map_or(0.0, |g| g.x + g.advance)
    }
}

struct Pen {
    path: Path,
    k: f32,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(x * self.k, -y * self.k)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.path.move_to(p);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.path.line_to(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, p) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(c, p);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, p) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(a, b, p);
    }

    fn close(&mut self) {}
}

fn pair_tables<'a>(face: &Face<'a>) -> Vec<PairAdjustment<'a>> {
    let Some(gpos) = face.tables().gpos else {
        return Vec::new();
    };
    let mut lookups: Vec<u16> = gpos
        .features
        .into_iter()
        .filter(|f| f.tag == Tag::from_bytes(b"kern"))
        .flat_map(|f| f.lookup_indices.into_iter())
        .collect();
    lookups.sort_unstable();
    lookups.dedup();
    lookups
        .into_iter()
        .filter_map(|i| gpos.lookups.get(i))
        .flat_map(|lookup| lookup.subtables.into_iter::<PositioningSubtable>())
        .filter_map(|table| match table {
            PositioningSubtable::Pair(pair) => Some(pair),
            _ => None,
        })
        .collect()
}

fn kern(tables: &[PairAdjustment<'_>], left: GlyphId, right: GlyphId) -> f32 {
    tables
        .iter()
        .find_map(|table| match table {
            PairAdjustment::Format1 { coverage, sets } => {
                let (first, _) = sets.get(coverage.get(left)?)?.get(right)?;
                Some(f32::from(first.x_advance))
            }
            PairAdjustment::Format2 {
                coverage,
                classes,
                matrix,
            } => {
                coverage.get(left)?;
                let (first, _) = matrix.get((classes.0.get(left), classes.1.get(right)))?;
                Some(f32::from(first.x_advance))
            }
        })
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kerning_and_tracking_change_the_width() {
        let face = Lettering::inter_bold().expect("font");
        let pair = face.width("AV", 100.0, 0.0);
        let apart = face.width("A", 100.0, 0.0) + face.width("V", 100.0, 0.0);
        assert!(pair < apart - 1.0, "{pair} {apart}");
        let tight = face.width("AV", 100.0, -0.03);
        assert!((pair - tight - 3.0).abs() < 0.01);
    }

    #[test]
    fn slovak_letters_have_outlines() {
        let face = Lettering::inter_regular().expect("font");
        let line = face.line("ľščťžýáíéúäôňŕĺď", 20.0, 0.0);
        assert_eq!(line.len(), 16);
        assert!(line.iter().all(|g| !g.path.is_empty()));
    }
}
