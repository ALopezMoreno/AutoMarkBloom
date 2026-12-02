//! Elliptic Fourier descriptors (Kuhl and Giardina 1982) of closed outlines,
//! in a petal frame so outlines from the automaton and from real petals
//! compare directly.
//!
//! Petal frame: the outline starts at the base point and runs
//! counter-clockwise, is rotated so the base-to-centroid axis points up
//! (+y), and is scaled to unit area. That fixes start point, rotation and
//! scale from the petal's own anatomy instead of from the first harmonic's
//! ellipse, so there are no 180 degree flips between similar petals.

use crate::blade::signed_area;
use crate::math;
use std::f64::consts::PI;

/// Coefficients [a_n, b_n, c_n, d_n] for n = 1..=nh: x(t) = sum a_n cos + b_n
/// sin, y(t) = sum c_n cos + d_n sin, with t in [0, 2 pi) by arc length.
pub fn efd(p: &[[f64; 2]], nh: usize) -> Vec<[f64; 4]> {
    let k = p.len();
    let mut seg = Vec::with_capacity(k);
    let mut total = 0.0;
    for i in 0..k {
        let (q, r) = (p[i], p[(i + 1) % k]);
        let (dx, dy) = (r[0] - q[0], r[1] - q[1]);
        let dt = math::sqrt(dx * dx + dy * dy);
        if dt > 0.0 {
            seg.push((dx, dy, dt, total));
            total += dt;
        }
    }
    (1..=nh)
        .map(|n| {
            let w = 2.0 * PI * n as f64 / total;
            let mut c = [0.0; 4];
            for &(dx, dy, dt, t0) in &seg {
                let (t1, t0) = (t0 + dt, t0);
                let dc = math::cos(w * t1) - math::cos(w * t0);
                let ds = math::sin(w * t1) - math::sin(w * t0);
                c[0] += dx / dt * dc;
                c[1] += dx / dt * ds;
                c[2] += dy / dt * dc;
                c[3] += dy / dt * ds;
            }
            let f = total / (2.0 * (n * n) as f64 * PI * PI);
            [c[0] * f, c[1] * f, c[2] * f, c[3] * f]
        })
        .collect()
}

/// Area centroid of a simple polygon.
pub fn centroid(p: &[[f64; 2]]) -> [f64; 2] {
    let n = p.len();
    let (mut cx, mut cy, mut a2) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let c = q[0] * r[1] - r[0] * q[1];
        cx += (q[0] + r[0]) * c;
        cy += (q[1] + r[1]) * c;
        a2 += c;
    }
    [cx / (3.0 * a2), cy / (3.0 * a2)]
}

/// The outline in the petal frame: base at the origin and first, axis up,
/// unit area, counter-clockwise.
pub fn petal_frame(p: &[[f64; 2]], base: usize) -> Vec<[f64; 2]> {
    let mut q: Vec<[f64; 2]> = p.to_vec();
    q.rotate_left(base);
    if signed_area(&q) < 0.0 {
        q[1..].reverse();
    }
    let b = q[0];
    let c = centroid(&q);
    let ang = math::atan2(c[0] - b[0], c[1] - b[1]); // angle of axis from +y
    let (s, co) = (math::sin(ang), math::cos(ang));
    let k = 1.0 / math::sqrt(signed_area(&q).abs());
    q.iter()
        .map(|v| {
            let (x, y) = (v[0] - b[0], v[1] - b[1]);
            [k * (co * x - s * y), k * (s * x + co * y)]
        })
        .collect()
}

/// Flattened descriptor vector (4 per harmonic) of an outline in the petal frame.
pub fn petal_descriptor(p: &[[f64; 2]], base: usize, nh: usize) -> Vec<f64> {
    efd(&petal_frame(p, base), nh).into_iter().flatten().collect()
}

/// Points on the outline rebuilt from descriptors (without the offset).
pub fn reconstruct(c: &[[f64; 4]], n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let t = 2.0 * PI * i as f64 / n as f64;
            let mut v = [0.0; 2];
            for (k, h) in c.iter().enumerate() {
                let m = (k + 1) as f64 * t;
                let (cs, sn) = (math::cos(m), math::sin(m));
                v[0] += h[0] * cs + h[1] * sn;
                v[1] += h[2] * cs + h[3] * sn;
            }
            v
        })
        .collect()
}
