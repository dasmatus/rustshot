//! Easing curves and closed-form springs. Every function is pure in `t`.

fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn linear(t: f32) -> f32 {
    clamp01(t)
}

pub fn quad_in(t: f32) -> f32 {
    let t = clamp01(t);
    t * t
}

pub fn quad_out(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t) * (1.0 - t)
}

pub fn cubic_in(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * t
}

pub fn cubic_out(t: f32) -> f32 {
    let t = clamp01(t);
    let u = 1.0 - t;
    1.0 - u * u * u
}

pub fn cubic_in_out(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn smoothstep(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

pub fn smootherstep(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Critically damped spring from 0 to 1. `omega` is the natural frequency.
pub fn spring_crit(t: f32, omega: f32) -> f32 {
    let t = t.max(0.0);
    let omega = omega.max(0.0001);
    1.0 - (-omega * t).exp() * (1.0 + omega * t)
}

/// Underdamped spring from 0 toward 1. `zeta` is the damping ratio in `(0, 1)`.
pub fn spring(t: f32, omega: f32, zeta: f32) -> f32 {
    let t = t.max(0.0);
    let omega = omega.max(0.0001);
    let zeta = zeta.clamp(0.0, 0.999);
    let omega_d = omega * (1.0 - zeta * zeta).sqrt();
    let decay = (-zeta * omega * t).exp();
    1.0 - decay * ((omega_d * t).cos() + (zeta * omega / omega_d) * (omega_d * t).sin())
}

/// Map a 0–1 progress through an easing function, then lerp `from`→`to`.
pub fn tween(from: f32, to: f32, t: f32, ease: fn(f32) -> f32) -> f32 {
    from + (to - from) * ease(t)
}
