use crate::color::Color;
use crate::frame::Frame;
use crate::math::Vec2;

/// Axis-aligned rectangle in pixel space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

pub fn fill_rect(frame: &mut Frame, rect: Rect, color: Color) {
    let x0 = rect.x.floor() as i32;
    let y0 = rect.y.floor() as i32;
    let x1 = (rect.x + rect.w).ceil() as i32;
    let y1 = (rect.y + rect.h).ceil() as i32;
    (y0..y1).for_each(|y| {
        (x0..x1).for_each(|x| frame.blend(x, y, color));
    });
}

pub fn fill_circle(frame: &mut Frame, center: Vec2, radius: f32, color: Color) {
    if radius <= 0.0 {
        return;
    }
    let r = radius;
    let x0 = (center.x - r).floor() as i32;
    let y0 = (center.y - r).floor() as i32;
    let x1 = (center.x + r).ceil() as i32;
    let y1 = (center.y + r).ceil() as i32;
    (y0..=y1).for_each(|y| {
        (x0..=x1).for_each(|x| {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let d = (dx * dx + dy * dy).sqrt();
            let coverage = (r + 0.5 - d).clamp(0.0, 1.0);
            if coverage > 0.0 {
                frame.blend(
                    x,
                    y,
                    color.with_alpha_f(f32::from(color.a) / 255.0 * coverage),
                );
            }
        });
    });
}

pub fn stroke_circle(frame: &mut Frame, center: Vec2, radius: f32, width: f32, color: Color) {
    if radius <= 0.0 || width <= 0.0 {
        return;
    }
    let outer = radius + width * 0.5;
    let inner = (radius - width * 0.5).max(0.0);
    let x0 = (center.x - outer).floor() as i32;
    let y0 = (center.y - outer).floor() as i32;
    let x1 = (center.x + outer).ceil() as i32;
    let y1 = (center.y + outer).ceil() as i32;
    (y0..=y1).for_each(|y| {
        (x0..=x1).for_each(|x| {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let d = (dx * dx + dy * dy).sqrt();
            let outer_c = (outer + 0.5 - d).clamp(0.0, 1.0);
            let inner_c = (d - inner + 0.5).clamp(0.0, 1.0);
            let coverage = outer_c * inner_c;
            if coverage > 0.0 {
                frame.blend(
                    x,
                    y,
                    color.with_alpha_f(f32::from(color.a) / 255.0 * coverage),
                );
            }
        });
    });
}

pub fn line(frame: &mut Frame, a: Vec2, b: Vec2, width: f32, color: Color) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1.0e-4 {
        fill_circle(frame, a, width * 0.5, color);
        return;
    }
    let steps = (len.ceil() as i32).max(1);
    (0..=steps).for_each(|i| {
        let t = i as f32 / steps as f32;
        fill_circle(frame, a.lerp(b, t), width * 0.5, color);
    });
}

/// Source-over composite of `src` onto `dst` with optional offset and opacity.
pub fn composite(dst: &mut Frame, src: &Frame, offset_x: i32, offset_y: i32, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    (0..src.height()).for_each(|sy| {
        (0..src.width()).for_each(|sx| {
            if let Some(color) = src.get(sx, sy) {
                dst.blend(
                    sx as i32 + offset_x,
                    sy as i32 + offset_y,
                    color.with_alpha_f(f32::from(color.a) / 255.0 * opacity),
                );
            }
        });
    });
}
