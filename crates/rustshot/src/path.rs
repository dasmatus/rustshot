//! Vector paths with exact-area antialiasing.
//!
//! Coverage is computed from the signed area each edge covers, so shapes land on
//! fractional pixels and slow drifts do not stair-step.

use crate::color::Color;
use crate::frame::Frame;
use crate::math::Vec2;

/// Column-major 2x3 transform: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub const fn translate(x: f32, y: f32) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::IDENTITY
        }
    }

    pub const fn scale(x: f32, y: f32) -> Self {
        Self {
            a: x,
            d: y,
            ..Self::IDENTITY
        }
    }

    pub fn rotate(radians: f32) -> Self {
        let (s, c) = radians.sin_cos();
        Self {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }

    /// Scale and rotate about `pivot`.
    pub fn about(pivot: Vec2, scale_x: f32, scale_y: f32, radians: f32) -> Self {
        Self::translate(pivot.x, pivot.y)
            .then(Self::rotate(radians))
            .then_scale(scale_x, scale_y)
            .then_translate(-pivot.x, -pivot.y)
    }

    /// Apply `inner` first, then `self`.
    pub fn then(self, inner: Self) -> Self {
        Self {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    pub fn then_translate(self, x: f32, y: f32) -> Self {
        self.then(Self::translate(x, y))
    }

    pub fn then_scale(self, x: f32, y: f32) -> Self {
        self.then(Self::scale(x, y))
    }

    pub fn apply(self, p: Vec2) -> Vec2 {
        Vec2::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    pub fn determinant(self) -> f32 {
        self.a * self.d - self.b * self.c
    }

    /// `None` when the transform flattens the plane.
    pub fn inverse(self) -> Option<Self> {
        let det = self.determinant();
        if det.abs() < 1.0e-9 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seg {
    Move(Vec2),
    Line(Vec2),
    Quad(Vec2, Vec2),
    Cubic(Vec2, Vec2, Vec2),
}

/// Closed contours. Opposite windings cut holes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    segs: Vec<Seg>,
}

/// Handle length that makes a cubic follow a quarter circle.
const KAPPA: f32 = 0.552_284_8;

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    pub fn move_to(&mut self, p: Vec2) -> &mut Self {
        self.segs.push(Seg::Move(p));
        self
    }

    pub fn line_to(&mut self, p: Vec2) -> &mut Self {
        self.segs.push(Seg::Line(p));
        self
    }

    pub fn quad_to(&mut self, c: Vec2, p: Vec2) -> &mut Self {
        self.segs.push(Seg::Quad(c, p));
        self
    }

    pub fn cubic_to(&mut self, c0: Vec2, c1: Vec2, p: Vec2) -> &mut Self {
        self.segs.push(Seg::Cubic(c0, c1, p));
        self
    }

    /// Clockwise rounded rectangle. The radius is limited to half a side.
    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) -> &mut Self {
        self.round_rect_wound(x, y, w, h, r, false)
    }

    fn round_rect_wound(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        reverse: bool,
    ) -> &mut Self {
        if w <= 0.0 || h <= 0.0 {
            return self;
        }
        let r = r.clamp(0.0, w.min(h) * 0.5);
        let k = r * (1.0 - KAPPA);
        let v = Vec2::new;
        let (x1, y1) = (x + w, y + h);
        if reverse {
            self.move_to(v(x + r, y))
                .cubic_to(v(x + k, y), v(x, y + k), v(x, y + r))
                .line_to(v(x, y1 - r))
                .cubic_to(v(x, y1 - k), v(x + k, y1), v(x + r, y1))
                .line_to(v(x1 - r, y1))
                .cubic_to(v(x1 - k, y1), v(x1, y1 - k), v(x1, y1 - r))
                .line_to(v(x1, y + r))
                .cubic_to(v(x1, y + k), v(x1 - k, y), v(x1 - r, y))
        } else {
            self.move_to(v(x + r, y))
                .line_to(v(x1 - r, y))
                .cubic_to(v(x1 - k, y), v(x1, y + k), v(x1, y + r))
                .line_to(v(x1, y1 - r))
                .cubic_to(v(x1, y1 - k), v(x1 - k, y1), v(x1 - r, y1))
                .line_to(v(x + r, y1))
                .cubic_to(v(x + k, y1), v(x, y1 - k), v(x, y1 - r))
                .line_to(v(x, y + r))
                .cubic_to(v(x, y + k), v(x + k, y), v(x + r, y))
        }
    }

    /// Rounded-rectangle outline of `width`, drawn inside the given box.
    pub fn round_rect_ring(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        width: f32,
    ) -> &mut Self {
        let i = width;
        self.round_rect(x, y, w, h, r).round_rect_wound(
            x + i,
            y + i,
            w - 2.0 * i,
            h - 2.0 * i,
            (r - i).max(0.0),
            true,
        )
    }

    /// A straight stroke with square ends.
    pub fn segment(&mut self, a: Vec2, b: Vec2, width: f32) -> &mut Self {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0e-5 {
            return self;
        }
        let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
        self.move_to(Vec2::new(a.x - nx, a.y - ny))
            .line_to(Vec2::new(b.x - nx, b.y - ny))
            .line_to(Vec2::new(b.x + nx, b.y + ny))
            .line_to(Vec2::new(a.x + nx, a.y + ny))
    }

    /// Walk the path as transformed line segments, closing every contour.
    fn flatten(&self, xf: Affine, out: &mut Vec<(Vec2, Vec2)>) {
        out.clear();
        let mut start = Vec2::new(0.0, 0.0);
        let mut at = start;
        for seg in &self.segs {
            match *seg {
                Seg::Move(p) => {
                    if at != start {
                        out.push((at, start));
                    }
                    start = xf.apply(p);
                    at = start;
                }
                Seg::Line(p) => {
                    let p = xf.apply(p);
                    out.push((at, p));
                    at = p;
                }
                Seg::Quad(c, p) => {
                    let (c, p) = (xf.apply(c), xf.apply(p));
                    let n = steps(at, c, c, p);
                    let from = at;
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        let q = from.lerp(c, t).lerp(c.lerp(p, t), t);
                        out.push((at, q));
                        at = q;
                    }
                }
                Seg::Cubic(c0, c1, p) => {
                    let (c0, c1, p) = (xf.apply(c0), xf.apply(c1), xf.apply(p));
                    let n = steps(at, c0, c1, p);
                    let from = at;
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        let (ab, bc, cd) = (from.lerp(c0, t), c0.lerp(c1, t), c1.lerp(p, t));
                        let q = ab.lerp(bc, t).lerp(bc.lerp(cd, t), t);
                        out.push((at, q));
                        at = q;
                    }
                }
            }
        }
        if at != start {
            out.push((at, start));
        }
    }
}

/// Segments needed to keep a curve within a few hundredths of a pixel.
fn steps(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> usize {
    let bend = |p: Vec2, q: Vec2, r: Vec2| {
        (p.x - 2.0 * q.x + r.x)
            .abs()
            .max((p.y - 2.0 * q.y + r.y).abs())
    };
    let m = bend(a, b, c).max(bend(b, c, d));
    ((m * 20.0).sqrt().ceil() as usize).clamp(1, 48)
}

/// Half-open pixel bounds that limit drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Clip {
    pub fn of(frame: &Frame) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: frame.width() as i32,
            y1: frame.height() as i32,
        }
    }

    pub fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    pub fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

/// Reusable scratch space for filling paths.
#[derive(Debug, Default)]
pub struct Raster {
    lines: Vec<(Vec2, Vec2)>,
    cover: Vec<f32>,
}

impl Raster {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fill `path` with `color`, limited to `clip`.
    pub fn fill(&mut self, frame: &mut Frame, path: &Path, xf: Affine, clip: Clip, color: Color) {
        if color.a == 0 {
            return;
        }
        let mut lines = std::mem::take(&mut self.lines);
        path.flatten(xf, &mut lines);
        self.fill_lines(frame, &lines, clip, color);
        self.lines = lines;
    }

    fn fill_lines(&mut self, frame: &mut Frame, lines: &[(Vec2, Vec2)], clip: Clip, color: Color) {
        let mut lo = Vec2::new(f32::MAX, f32::MAX);
        let mut hi = Vec2::new(f32::MIN, f32::MIN);
        for (a, b) in lines {
            lo = Vec2::new(lo.x.min(a.x).min(b.x), lo.y.min(a.y).min(b.y));
            hi = Vec2::new(hi.x.max(a.x).max(b.x), hi.y.max(a.y).max(b.y));
        }
        if !(lo.x <= hi.x && lo.y <= hi.y) {
            return;
        }
        let bounds = clip.intersect(Clip::of(frame)).intersect(Clip {
            x0: lo.x.floor() as i32,
            y0: lo.y.floor() as i32,
            x1: hi.x.ceil() as i32,
            y1: hi.y.ceil() as i32,
        });
        if bounds.is_empty() {
            return;
        }
        let w = (bounds.x1 - bounds.x0) as usize;
        let h = (bounds.y1 - bounds.y0) as usize;
        let stride = w + 2;
        self.cover.clear();
        self.cover.resize(stride * h, 0.0);
        let origin = Vec2::new(bounds.x0 as f32, bounds.y0 as f32);
        for (a, b) in lines {
            add_edge(
                &mut self.cover,
                stride,
                w,
                h,
                Vec2::new(a.x - origin.x, a.y - origin.y),
                Vec2::new(b.x - origin.x, b.y - origin.y),
            );
        }
        let width = frame.width() as usize;
        let pixels = frame.pixels_mut();
        let alpha = f32::from(color.a) / 255.0;
        for row in 0..h {
            let mut acc = 0.0_f32;
            let base = (bounds.y0 as usize + row) * width + bounds.x0 as usize;
            let out = &mut pixels[base * 4..(base + w) * 4];
            let cover = &self.cover[row * stride..row * stride + w];
            for (px, c) in out.as_chunks_mut::<4>().0.iter_mut().zip(cover) {
                acc += c;
                let a = acc.abs().min(1.0) * alpha;
                if a > 0.002 {
                    blend(px, color, a);
                }
            }
        }
    }
}

/// Source-over of a straight colour at coverage `a`.
pub(crate) fn blend(px: &mut [u8; 4], color: Color, a: f32) {
    if a >= 0.998 {
        *px = [color.r, color.g, color.b, 255];
        return;
    }
    if px[3] == 255 {
        let k = (a * 65536.0) as i32;
        let lerp = |d: u8, s: u8| {
            (i32::from(d) + (((i32::from(s) - i32::from(d)) * k + 32768) >> 16)) as u8
        };
        *px = [
            lerp(px[0], color.r),
            lerp(px[1], color.g),
            lerp(px[2], color.b),
            255,
        ];
        return;
    }
    let under = f32::from(px[3]) / 255.0 * (1.0 - a);
    let total = a + under;
    let over = |d: u8, s: u8| ((f32::from(s) * a + f32::from(d) * under) / total).round() as u8;
    *px = [
        over(px[0], color.r),
        over(px[1], color.g),
        over(px[2], color.b),
        (total * 255.0).round() as u8,
    ];
}

/// Accumulate the signed area under one edge. A running sum over a row turns the
/// buffer into coverage.
fn add_edge(buf: &mut [f32], stride: usize, w: usize, h: usize, a: Vec2, b: Vec2) {
    if a.y == b.y {
        return;
    }
    let (dir, a, b) = if a.y < b.y { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.x - a.x) / (b.y - a.y);
    let mut x = a.x;
    if a.y < 0.0 {
        x -= a.y * slope;
    }
    let first = a.y.max(0.0) as usize;
    let last = h.min(b.y.max(0.0).ceil() as usize);
    let wf = w as f32;
    for row in first..last {
        let line = &mut buf[row * stride..(row + 1) * stride];
        let dy = ((row + 1) as f32).min(b.y) - (row as f32).max(a.y);
        let next = x + slope * dy;
        let d = dy * dir;
        let (x0, x1) = if x < next { (x, next) } else { (next, x) };
        // Clamping per row keeps edges left of the clip filling what is inside it.
        let (x0, x1) = (x0.clamp(0.0, wf), x1.clamp(0.0, wf));
        let i0 = x0.floor();
        let i = i0 as usize;
        let i1 = x1.ceil();
        if i1 <= i0 + 1.0 {
            let mid = 0.5 * (x0 + x1) - i0;
            line[i] += d - d * mid;
            line[i + 1] += d * mid;
        } else {
            let s = 1.0 / (x1 - x0);
            let f0 = x0 - i0;
            let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0);
            let f1 = x1 - i1 + 1.0;
            let am = 0.5 * s * f1 * f1;
            line[i] += d * a0;
            let n = i1 as usize;
            if n == i + 2 {
                line[i + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - f0);
                line[i + 1] += d * (a1 - a0);
                for cell in &mut line[i + 2..n - 1] {
                    *cell += d * s;
                }
                let a2 = a1 + (n - i - 3) as f32 * s;
                line[n - 1] += d * (1.0 - a2 - am);
            }
            line[n] += d * am;
        }
        x = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(path: &Path, xf: Affine) -> f32 {
        let mut frame = Frame::filled(64, 64, Color::rgb(0, 0, 0)).expect("frame");
        let clip = Clip::of(&frame);
        Raster::new().fill(&mut frame, path, xf, clip, Color::rgb(255, 255, 255));
        let sum: u32 = frame.pixels().chunks(4).map(|p| u32::from(p[0])).sum();
        sum as f32 / 255.0
    }

    #[test]
    fn area_is_exact_at_any_offset() {
        let mut path = Path::new();
        path.round_rect(0.0, 0.0, 10.0, 7.0, 0.0);
        for (x, y) in [(5.0, 5.0), (5.25, 9.6), (20.5, 3.75)] {
            let got = coverage(&path, Affine::translate(x, y));
            assert!((got - 70.0).abs() < 0.3, "{got} at {x},{y}");
        }
    }

    #[test]
    fn rotation_and_rings_keep_their_area() {
        let mut path = Path::new();
        path.round_rect_ring(0.0, 0.0, 20.0, 20.0, 0.0, 2.0);
        let xf = Affine::translate(32.0, 32.0)
            .then(Affine::rotate(0.5))
            .then_translate(-10.0, -10.0);
        assert!((coverage(&path, xf) - 144.0).abs() < 1.5);
        let mut disc = Path::new();
        disc.round_rect(0.0, 0.0, 30.0, 30.0, 15.0);
        let want = std::f32::consts::PI * 225.0;
        let got = coverage(&disc, Affine::translate(9.3, 11.1));
        assert!((got - want).abs() < 2.5, "{got} {want}");
    }

    #[test]
    fn shapes_crossing_the_left_edge_still_fill() {
        let mut path = Path::new();
        path.round_rect(0.0, 0.0, 20.0, 10.0, 0.0);
        let got = coverage(&path, Affine::translate(-10.0, 5.0));
        assert!((got - 100.0).abs() < 0.5, "{got}");
    }

    #[test]
    fn inverse_undoes_a_transform() {
        let xf = Affine::about(Vec2::new(4.0, 9.0), 2.0, 0.5, 0.7);
        let p = Vec2::new(3.0, -8.0);
        let q = xf.inverse().expect("invertible").apply(xf.apply(p));
        assert!((q.x - p.x).abs() < 1e-4 && (q.y - p.y).abs() < 1e-4);
        assert!(Affine::scale(0.0, 1.0).inverse().is_none());
    }
}
