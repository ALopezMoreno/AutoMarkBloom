//! A5: the outline as an output of growth.
//!
//! Today `blade` grows an outline by a cellular automaton whose front speed
//! at angle psi from the base point is the growth field G(psi), and the
//! outline is stored and handed on. Here G becomes the **angular spectrum of
//! radial growth**: tissue at (r, psi) is carried to radius
//!
//! ```text
//! R(r, psi) = r + extension * g(psi) r^2,   g = G / max G (floored as in blade)
//! ```
//!
//! along its own ray, so the margin (r = 1) ends at `1 + extension g(psi)`
//! and the base point stays put with no growth there. The faces grow the
//! metric of that planar map, `C = F^T F` with F its deformation gradient,
//! as a log-growth tensor: radial stretch `R_r`, tangential `R / r`, and a
//! shear `R_psi / r` where g changes with angle. That field is compatible
//! (it is a planar map), so on its own it grows a flat petal whose outline
//! is wherever the margin got to. Nothing stores the outline: with noise,
//! a finite basis and the never-shrink cone it comes out of the mechanics.

use crate::blade;
use crate::math;
use crate::petal::Sym2;

/// Floor of the normalised growth field, as `blade` uses.
const FLOOR: f64 = 0.02;

fn g_and_slope(h: &[[f64; 2]], gmax: f64, psi: f64) -> (f64, f64) {
    let theta = 2.0 * psi;
    let g = blade::field(h, theta) / gmax;
    if g <= FLOOR {
        return (FLOOR, 0.0);
    }
    let mut d = 0.0;
    for (k, ab) in h.iter().enumerate() {
        let n = (k + 1) as f64;
        d += n * (-ab[0] * math::sin(n * theta) + ab[1] * math::cos(n * theta));
    }
    (g, 2.0 * d / gmax)
}

/// Log of the map's metric, `log(F^T F)`, in plane coordinates at polar
/// (r, psi).
pub fn blade_log_metric(h: &[[f64; 2]], extension: f64, gmax: f64, r: f64, psi: f64) -> Sym2 {
    let (g, dg) = g_and_slope(h, gmax, psi);
    let c = extension;
    // In the (e_r, e_psi) frame: F = [[R_r, R_psi / r], [0, R / r]].
    let (rr, rp, rt) = (1.0 + 2.0 * c * g * r, c * dg * r, 1.0 + c * g * r);
    let cp = [rr * rr, rr * rp, rp * rp + rt * rt];
    let l = super::mechanics::log_sym(cp);
    // Rotate to plane coordinates: e_r = (sin, cos), e_psi = (cos, -sin).
    let (s, co) = (math::sin(psi), math::cos(psi));
    let (er, ep) = ([s, co], [co, -s]);
    let at = |i: usize, j: usize| l[0] * er[i] * er[j] + l[1] * (er[i] * ep[j] + ep[i] * er[j]) + l[2] * ep[i] * ep[j];
    [at(0, 0), at(0, 1), at(1, 1)]
}

/// The outline that `extension` and harmonics `h` aim for, as points
/// (base point at the origin, axis +y), `n` along the margin from psi =
/// -pi/2 to pi/2, closed through the base point.
pub fn target_outline(h: &[[f64; 2]], extension: f64, n: usize) -> Vec<[f64; 2]> {
    let gmax = (0..=2000)
        .map(|i| blade::field(h, 2.0 * (-std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / 2000.0)))
        .fold(1e-9, f64::max);
    let mut out = vec![[0.0, 0.0]];
    for i in 0..=n {
        let psi = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / n as f64;
        let (g, _) = g_and_slope(h, gmax, psi);
        let rad = 1.0 + extension * g;
        out.push([rad * math::sin(psi), rad * math::cos(psi)]);
    }
    out
}
