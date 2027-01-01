//! The anchor camera, ported from cinetic (MIT; see `NOTICE.md`).

use crate::math::Vec2;
use crate::motion::{lmix, mix};
use crate::path::Affine;

/// A flat shot: world point `anchor` sits at `screen`, scaled by `zoom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub anchor: Vec2,
    pub screen: Vec2,
    pub zoom: f32,
}

impl Shot {
    pub const fn new(anchor: Vec2, screen: Vec2, zoom: f32) -> Self {
        Self {
            anchor,
            screen,
            zoom,
        }
    }

    /// Blend two shots, with zoom in log space. Chains without drift.
    pub fn blend(self, to: Self, t: f32) -> Self {
        Self {
            anchor: self.anchor.lerp(to.anchor, t),
            screen: self.screen.lerp(to.screen, t),
            zoom: lmix(self.zoom, to.zoom, t),
        }
    }

    /// Slow push that keeps a hold alive: 0.025 is a good `amount`.
    pub fn breath(self, t: f32, amount: f32) -> Self {
        Self {
            zoom: self.zoom * mix(1.0, 1.0 + amount, t),
            ..self
        }
    }

    pub fn to_affine(self) -> Affine {
        Affine::translate(self.screen.x, self.screen.y)
            .then_scale(self.zoom, self.zoom)
            .then_translate(-self.anchor.x, -self.anchor.y)
    }

    /// Screen position of a world point.
    pub fn project(self, world: Vec2) -> Vec2 {
        self.to_affine().apply(world)
    }
}
