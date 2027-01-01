//! House motion system: named easing curves, physical springs, envelopes, and
//! the sync points that fall out of them.
//!
//! Ported from cinetic (Leonxlnx, MIT; see `NOTICE.md`). Every function is pure.
//! Positions are `f32` in whatever unit the film counts in, usually fractional
//! frames from [`crate::Fps::frame_at`]; springs take seconds.

/// A CSS-style cubic bezier from `(0, 0)` to `(1, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ease {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

impl Ease {
    /// Arrivals and reveals. Never fade out on it: half the change lands at once.
    pub const OUT: Self = Self::bezier(0.16, 1.0, 0.3, 1.0);
    /// Gentle settles and secondary arrivals.
    pub const OUT_SOFT: Self = Self::bezier(0.22, 1.0, 0.36, 1.0);
    /// Implosions and hard snaps out.
    pub const IN: Self = Self::bezier(0.7, 0.0, 0.84, 0.0);
    /// Exits into a cut: fastest on the last frame.
    pub const EXIT: Self = Self::bezier(0.55, 0.055, 0.675, 0.19);
    /// Whips, lockup slides, and morphs.
    pub const IN_OUT: Self = Self::bezier(0.87, 0.0, 0.13, 1.0);
    /// Fades and drifts.
    pub const SMOOTH: Self = Self::bezier(0.65, 0.0, 0.35, 1.0);
    /// Small interface state changes.
    pub const UI: Self = Self::bezier(0.4, 0.0, 0.2, 1.0);
    /// Camera: slow start, early peak, long settle.
    pub const CAM: Self = Self::bezier(0.48, 0.1, 0.0, 0.9);
    /// Element moves of 150 to 350 px with a soft landing.
    pub const GLIDE: Self = Self::bezier(0.47, 0.2, 0.15, 1.0);
    /// Zero-slope start, ends at rest. Chains after another move.
    pub const REST: Self = Self::bezier(0.45, 0.0, 0.1, 1.0);
    /// Accelerates into an impact and arrives with velocity.
    pub const CONTACT: Self = Self::bezier(0.55, 0.0, 0.9, 0.55);
    /// Feature-to-feature whips.
    pub const WHIP: Self = Self::bezier(0.6, 0.0, 0.15, 1.0);
    /// Slow push through a hold.
    pub const DOLLY: Self = Self::bezier(0.35, 0.0, 0.65, 1.0);
    /// Constant drift only.
    pub const LINEAR: Self = Self::bezier(0.0, 0.0, 1.0, 1.0);

    pub const fn bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// Eased progress at `t`, clamped to `0..=1` on input.
    pub fn at(self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        // x(s) is monotonic for handles inside 0..=1, so bisection always lands.
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            if cubic(self.x1, self.x2, mid) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        cubic(self.y1, self.y2, (lo + hi) * 0.5)
    }
}

fn cubic(a: f32, b: f32, s: f32) -> f32 {
    let u = 1.0 - s;
    3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
}

/// A damped spring that runs from 0 to 1, in closed form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub damping: f32,
    pub stiffness: f32,
    pub mass: f32,
}

impl Spring {
    /// Locks into place with a small overshoot.
    pub const SNAP: Self = Self::new(18.0, 260.0, 0.7);
    /// 14% overshoot. True landings only, at most two in a film.
    pub const POP: Self = Self::new(11.0, 180.0, 0.6);
    /// A real bounce. True landings only, at most two in a film.
    pub const LAND: Self = Self::new(14.5, 200.0, 1.0);
    /// Panels, cards, and large type.
    pub const SOFT: Self = Self::new(26.0, 120.0, 1.0);
    /// Full-frame surfaces.
    pub const HEAVY: Self = Self::new(30.0, 90.0, 1.4);
    /// Interface arrivals, no overshoot.
    pub const FIRM: Self = Self::new(24.0, 140.0, 1.0);
    /// Chips, badges, and small snaps.
    pub const MICRO: Self = Self::new(30.0, 500.0, 0.6);

    pub const fn new(damping: f32, stiffness: f32, mass: f32) -> Self {
        Self {
            damping,
            stiffness,
            mass,
        }
    }

    /// Damping ratio. Below 1 the spring overshoots.
    pub fn zeta(self) -> f32 {
        self.damping / (2.0 * (self.stiffness * self.mass).sqrt())
    }

    /// Position `t` seconds after release. Zero before it.
    pub fn at(self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        let omega = (self.stiffness / self.mass).sqrt();
        let zeta = self.zeta();
        let left = if (zeta - 1.0).abs() < 1.0e-3 {
            (-omega * t).exp() * (1.0 + omega * t)
        } else if zeta < 1.0 {
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            (-zeta * omega * t).exp() * ((wd * t).cos() + zeta * omega / wd * (wd * t).sin())
        } else {
            let root = (zeta * zeta - 1.0).sqrt();
            let (a, b) = (omega * (zeta - root), omega * (zeta + root));
            (b * (-a * t).exp() - a * (-b * t).exp()) / (b - a)
        };
        1.0 - left
    }

    /// Seconds until the spring first reaches `threshold` of its travel: 0.5 for
    /// a pop, 1.0 for a contact. `None` if it is not there within four seconds.
    pub fn delay_to(self, threshold: f32) -> Option<f32> {
        // An overdamped spring approaches 1 without reaching it, hence the slack.
        (0..4000)
            .map(|i| i as f32 / 1000.0)
            .find(|t| self.at(*t) >= threshold - 5.0e-4)
    }
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Log-space mix for scale and zoom, so equal time gives equal ratio.
pub fn lmix(a: f32, b: f32, t: f32) -> f32 {
    mix(a.max(1.0e-6).ln(), b.max(1.0e-6).ln(), t).exp()
}

/// Eased 0 to 1 progress between two positions, clamped outside them.
pub fn prog(f: f32, from: f32, to: f32, ease: Ease) -> f32 {
    if to <= from {
        return if f >= to { 1.0 } else { 0.0 };
    }
    ease.at((f - from) / (to - from))
}

/// Attack and decay envelope for every punch and tick. `t` is seconds after the
/// cue. It peaks two 60 fps frames after the sound, which reads as caused by it.
pub fn hit_pulse(t: f32) -> f32 {
    hit_pulse_with(t, 2.0, 5.0)
}

/// [`hit_pulse`] with its attack and decay constant given in 60 fps frames.
pub fn hit_pulse_with(t: f32, attack: f32, tau: f32) -> f32 {
    let u = t * 60.0;
    if u <= 0.0 || u > attack + 6.0 * tau {
        0.0
    } else if u < attack {
        (u / attack * std::f32::consts::FRAC_PI_2).sin()
    } else {
        (-(u - attack) / tau).exp()
    }
}

/// Deterministic value in `0..1` from a seed.
pub fn rand(seed: u32) -> f32 {
    let mut h = seed ^ 0x811c_9dc5;
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// Start offset of item `i` of `n` spread over `span`. Keep a group within half
/// a second or it reads as a queue.
pub fn stagger(i: usize, n: usize, span: f32, ease: Ease) -> f32 {
    if n < 2 {
        0.0
    } else {
        span * ease.at(i as f32 / (n - 1) as f32)
    }
}

/// Seconds a move of `px` pixels should last. Camera moves stay in 0.6 to 2.4.
pub fn duration_for(px: f32, camera: bool) -> f32 {
    let s = 0.35 + 0.00135 * px.abs();
    if camera {
        s.clamp(0.6, 2.4)
    } else {
        s
    }
}

/// Where a tween from `a` to `b` moves fastest: put the apex of a whoosh here.
pub fn peak(a: f32, b: f32, ease: Ease) -> f32 {
    const STEPS: usize = 400;
    let at = |i: usize| ease.at(i as f32 / STEPS as f32);
    let best = (0..STEPS)
        .map(|i| (i, (at(i + 1) - at(i)).abs()))
        .fold((0, f32::MIN), |m, x| if x.1 > m.1 { x } else { m });
    a + (best.0 as f32 + 0.5) / STEPS as f32 * (b - a)
}

/// Where a tween from `a` to `b` first reaches `threshold` of its travel. Use
/// 0.97 to place a settle sound.
pub fn settle(a: f32, b: f32, ease: Ease, threshold: f32) -> f32 {
    const STEPS: usize = 1000;
    (0..=STEPS)
        .map(|i| i as f32 / STEPS as f32)
        .find(|t| ease.at(*t) >= threshold)
        .map_or(b, |t| a + t * (b - a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_match_the_published_table() {
        // (ease, value at 25%, value at 50%) from cinetic's motion-tokens.md.
        for (ease, q, h) in [
            (Ease::OUT, 0.83, 0.97),
            (Ease::IN, 0.00, 0.03),
            (Ease::SMOOTH, 0.07, 0.50),
            (Ease::CAM, 0.28, 0.83),
            (Ease::WHIP, 0.10, 0.75),
            (Ease::CONTACT, 0.04, 0.17),
        ] {
            assert!((ease.at(0.25) - q).abs() < 0.012, "{ease:?}");
            assert!((ease.at(0.5) - h).abs() < 0.012, "{ease:?}");
            assert_eq!(ease.at(-1.0), 0.0);
            assert_eq!(ease.at(2.0), 1.0);
        }
    }

    #[test]
    fn springs_match_the_published_table() {
        // (spring, overshoot, frames to 100%) at 60 fps.
        for (spring, over, frames) in [
            (Spring::SNAP, 0.06, 10.0),
            (Spring::POP, 0.14, 9.0),
            (Spring::LAND, 0.15, 11.0),
        ] {
            let top = (0..2000).map(|i| spring.at(i as f32 / 1000.0));
            let top = top.fold(0.0_f32, f32::max) - 1.0;
            assert!((top - over).abs() < 0.012, "{spring:?} {top}");
            let hit = spring.delay_to(1.0).expect("lands") * 60.0;
            assert!((hit - frames).abs() < 1.1, "{spring:?} {hit}");
        }
        for spring in [Spring::SOFT, Spring::HEAVY, Spring::FIRM] {
            assert!((0..4000).all(|i| spring.at(i as f32 / 1000.0) <= 1.0 + 1e-5));
        }
    }

    #[test]
    fn log_mix_keeps_equal_ratios() {
        assert!((lmix(1.0, 4.0, 0.5) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn sync_points_come_from_the_curve() {
        assert!((peak(0.0, 100.0, Ease::SMOOTH) - 50.0).abs() < 1.0);
        assert!(peak(0.0, 100.0, Ease::OUT) < 5.0);
        assert!(settle(0.0, 100.0, Ease::OUT, 0.97) < 55.0);
        assert!((hit_pulse(2.0 / 60.0) - 1.0).abs() < 1e-4);
    }
}
