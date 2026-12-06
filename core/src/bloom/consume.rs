//! The geometry consumer: the only code that knows what channels mean.
//!
//! Each step it builds a pose for every petal, the shape that petal's
//! growth asks for, and the relaxation then pulls the petals toward their
//! poses while contact keeps them apart. A pose is made like this:
//!
//! 1. The petal as first laid on its shell is a stack of rows, each row an
//!    arc at one height. Its centre column is a curve in the meridian
//!    plane (distance from the axis, height): segment lengths and turning
//!    angles. The opened centre curve keeps the bud's turning scaled by
//!    `memory`, bends back by `reflex` at the base hinge, and stretches by
//!    `length`. Starting from the same base point and base direction, the
//!    curve is integrated again, so with no growth the bud comes back exactly.
//!    If `splay_angle` is present, the base hinge then folds further until the
//!    base-to-tip chord has turned the fraction `splay` [0] of the way to
//!    that angle from straight up (pi/2 = horizontal): how far the flower
//!    opens is a species setting, independent of the bud's own curl.
//! 2. Each row keeps its arc length times `width` and moves to the new
//!    distance from the axis; its centre keeps the sideways arc to the row
//!    below rather than its angle round the axis (near the bud's pole tip
//!    rows turn quickly at a small radius, and the same angles at an open
//!    petal's radius throw the tip sideways in kinks). `wrap` blends the row
//!    between that arc (1) and a flat line (0); `cupping` bends it toward
//!    the axis.
//! 3. What packing added on top of the laid sheet (crumples, folds, swelling)
//!    is carried in the petal's local frame and re-applied, scaled by
//!    1 - `splay`: it fades as the petal leaves the bud, so an open petal's
//!    pose is smooth.
//!
//! Rest lengths are the tissue: each spring's smooth pose length times the
//! excess the petal grew there in the bud (its growth over the bud stage
//! relative to its interior; margins grow faster, see `growth`) and, with a
//! grown outline, times the blade's own margin growth (`margin`). That
//! tissue has no room in the smooth pose, so margins wave and crowded
//! petals crumple; no channel sets how much. `asymmetry` makes one margin
//! longer than the other, and thickness drops as area grows (`thinning`).
//! Missing channels take the neutral value in brackets: `length` [1],
//! `width` [1], `memory` [1], `reflex` [0 rad], `wrap` [1], `cupping`
//! [0 rad], `splay` [0], `asymmetry` [0], `thinning` [0.6], `shape` [0],
//! `outline` [none], `margin` [none]. With `outline` (one width per row,
//! relative to the widest), each row's width moves from the bud's profile
//! toward it as `shape` grows, and the margin factor moves toward `margin`
//! likewise. Every other channel passes through untouched.

use super::channels::Channels;
use crate::math;

/// Rest shape for one petal at one step.
pub struct Targets {
    /// Node positions the growth asks for.
    pub pose: Vec<[f64; 3]>,
    /// Rest length per spring, in the order of `Petal::springs`.
    pub rest: Vec<f64>,
    /// Thickness per node.
    pub thick: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Along,
    Across,
    Diagonal,
}

/// Rest data of one petal, taken from the bud.
#[derive(Clone, Debug)]
pub struct Petal {
    pub nu: usize,
    pub nv: usize,
    /// (a, b, direction), node indices within the petal.
    pub springs: Vec<(usize, usize, Dir)>,
    pub thick0: Vec<f64>,
    /// Laid sheet, per row: distance from the axis and height of the centre.
    rho: Vec<f64>,
    z: Vec<f64>,
    /// Laid sheet, per node: angle around the axis, relative to the row's centre.
    dtheta: Vec<f64>,
    /// Angle of each row's centre.
    theta_c: Vec<f64>,
    /// Packed minus laid, per node, in the laid local frame (normal, across, along).
    crumple: Vec<[f64; 3]>,
    /// Tissue the petal grew in the bud beyond its pose, per node (along,
    /// across): its growth over the bud stage relative to the mean growth
    /// of its interior, at least 1 (see `excess_of`).
    excess: Vec<[f64; 2]>,
    /// Normal orientation of the laid sheet (see `sign_of`). The pose keeps
    /// the grid's handedness, so the same sign holds for every pose; working
    /// it out again per pose flips it when a petal lies near horizontal and
    /// throws the crumples to the other side.
    sign: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = math::sqrt(dot(a, a)).max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn wrap_pi(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    (a + std::f64::consts::PI).rem_euclid(t) - std::f64::consts::PI
}

/// Orthonormal frame per node (normal, across, along) of a petal grid,
/// normal times `sign`.
fn frames(x: &[[f64; 3]], nu: usize, nv: usize, sign: f64) -> Vec<[[f64; 3]; 3]> {
    let mut out = Vec::with_capacity(nu * nv);
    for v in 0..nv {
        for u in 0..nu {
            let (u0, u1) = (u.saturating_sub(1), (u + 1).min(nu - 1));
            let (v0, v1) = (v.saturating_sub(1), (v + 1).min(nv - 1));
            let du = sub(x[v * nu + u1], x[v * nu + u0]);
            let dv = unit(sub(x[v1 * nu + u], x[v0 * nu + u]));
            let n = unit(cross(du, dv));
            let n = [n[0] * sign, n[1] * sign, n[2] * sign];
            let across = unit(cross(dv, n));
            out.push([n, across, dv]);
        }
    }
    out
}

/// +1 or -1 so that frame normals point away from the axis on average.
fn sign_of(x: &[[f64; 3]], nu: usize, nv: usize) -> f64 {
    let f = frames(x, nu, nv, 1.0);
    let s: f64 = (0..nu * nv).map(|i| dot(f[i][0], [x[i][0], x[i][1], 0.0])).sum();
    if s < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// Largest angle half a row may span round the axis by widening.
const MAX_HALF_WRAP: f64 = std::f64::consts::FRAC_PI_2;

fn ramp(x: f64, w: f64) -> f64 {
    (x / w).clamp(0.0, 1.0)
}

/// Where the base fold sits along the petal.
fn hinge(fv: f64) -> f64 {
    let x = (fv - 0.12) / 0.1;
    math::exp(-x * x)
}

/// Excess tissue per node from the bud's growth record: growth along and
/// across the petal over the bud stage, relative to the mean over the
/// petal's interior (away from the margins, tip and base), floored at 1.
/// The pose already carries the petal's mean size; tissue that grew more
/// than that (margins, which grow faster, and fast patches) cannot lie in
/// the pose and must wave or crumple, and tissue that grew less is pulled
/// taut to it.
/// Nodes per bud grid cell (across, along): 1 on the bud's own 11 x 19 grid.
fn cells(nu: usize, nv: usize) -> (f64, f64) {
    ((nu - 1) as f64 / (crate::sheet::NU - 1) as f64, (nv - 1) as f64 / (crate::sheet::NV - 1) as f64)
}

/// A per-row value given at the bud's rows, read at fraction `f` of the way
/// from base to tip (linear between rows).
fn at_row(rows: &[f64], f: f64) -> f64 {
    let x = f * (rows.len() - 1) as f64;
    let i = (math::floor(x) as usize).min(rows.len().saturating_sub(2));
    let t = x - i as f64;
    if t == 0.0 {
        rows[i]
    } else {
        rows[i] + t * (rows[i + 1] - rows[i])
    }
}

fn excess_of(growth: &[[f64; 2]], nu: usize, nv: usize) -> Vec<[f64; 2]> {
    if growth.len() != nu * nv {
        return vec![[1.0; 2]; nu * nv];
    }
    // The interior in bud grid cells: two cells in from each side, one up
    // from the base, two down from the tip, whatever the grid.
    let (ru, rv) = cells(nu, nv);
    let (u0, u1) = (math::round(2.0 * ru) as usize, (nu - 1).saturating_sub(math::round(2.0 * ru) as usize));
    let (v0, v1) = (math::round(rv) as usize, (nv - 1).saturating_sub(math::round(2.0 * rv) as usize));
    let mut mean = [0.0; 2];
    let mut n = 0.0;
    for v in v0..=v1.max(v0) {
        for u in u0..=u1.max(u0) {
            for c in 0..2 {
                mean[c] += growth[v * nu + u][c];
            }
            n += 1.0;
        }
    }
    let mean = [mean[0] / f64::max(n, 1.0), mean[1] / f64::max(n, 1.0)];
    let e: Vec<[f64; 2]> = growth.iter().map(|g| [(g[0] / mean[0]).max(1.0), (g[1] / mean[1]).max(1.0)]).collect();
    // Margin growth in the outermost tissue, as finely as this grid draws it.
    super::detail::concentrate_margins(&e, nu, nv, ru, rv)
}

impl Petal {
    /// Rest data from a packed petal `x` and the same petal as first laid on
    /// its shell, `laid` (both v-major: index v * nu + u, v = 0 at the base;
    /// every laid row sits at one height).
    pub fn from_bud(x: &[[f64; 3]], laid: &[[f64; 3]], thick: &[f64], growth: &[[f64; 2]], nu: usize, nv: usize) -> Petal {
        let id = |u: usize, v: usize| v * nu + u;
        let mut springs = Vec::new();
        for v in 0..nv {
            for u in 0..nu {
                if u + 1 < nu {
                    springs.push((id(u, v), id(u + 1, v), Dir::Across));
                }
                if v + 1 < nv {
                    springs.push((id(u, v), id(u, v + 1), Dir::Along));
                }
                if u + 1 < nu && v + 1 < nv {
                    springs.push((id(u, v), id(u + 1, v + 1), Dir::Diagonal));
                    springs.push((id(u + 1, v), id(u, v + 1), Dir::Diagonal));
                }
            }
        }
        let c = nu / 2;
        let at = |v: usize| laid[id(c, v)];
        let rho = (0..nv).map(|v| math::sqrt(at(v)[0] * at(v)[0] + at(v)[1] * at(v)[1])).collect();
        let z = (0..nv).map(|v| at(v)[2]).collect();
        let theta_c: Vec<f64> = (0..nv).map(|v| math::atan2(at(v)[1], at(v)[0])).collect();
        let dtheta = (0..nu * nv).map(|i| wrap_pi(math::atan2(laid[i][1], laid[i][0]) - theta_c[i / nu])).collect();
        let sign = sign_of(laid, nu, nv);
        let fr = frames(laid, nu, nv, sign);
        let crumple = (0..nu * nv)
            .map(|i| {
                let d = sub(x[i], laid[i]);
                [dot(d, fr[i][0]), dot(d, fr[i][1]), dot(d, fr[i][2])]
            })
            .collect();
        let excess = excess_of(growth, nu, nv);
        Petal { nu, nv, springs, thick0: thick.to_vec(), rho, z, dtheta, theta_c, crumple, excess, sign }
    }

    pub fn coords(&self, i: usize) -> (f64, f64) {
        let (u, v) = (i % self.nu, i / self.nu);
        (u as f64 / (self.nu - 1) as f64, v as f64 / (self.nv - 1) as f64)
    }

    /// The pose and rest shape the channels ask for.
    pub fn targets(&self, ch: &Channels, p: usize) -> Targets {
        let g = |n: &str, d: f64| ch.scalar(n, p, d);
        let (l, w, mem, refl) = (g("length", 1.0), g("width", 1.0), g("memory", 1.0), g("reflex", 0.0));
        let (wrap, cup) = (g("wrap", 1.0), g("cupping", 0.0));
        let (asym, beta) = (g("asymmetry", 0.0), g("thinning", 0.6));
        let splay = g("splay", 0.0);
        let (nu, nv) = (self.nu, self.nv);
        let fv = |v: usize| v as f64 / (nv - 1) as f64;
        let len_at = |f: f64| 1.0 + (l - 1.0) * ramp(f, 0.15);
        // Grown outline: each row's width relative to the widest moves from
        // the bud's toward the blade's as `shape` grows; the widest row of
        // each keeps its width.
        let half0_at = |v: usize| (0..nu).map(|u| (self.dtheta[v * nu + u] * self.rho[v]).abs()).fold(0.0, f64::max).max(1e-9);
        let row_shape: Vec<f64> = match ch.get("outline", p).filter(|o| o.len() >= 2) {
            Some(o) => {
                let shape = g("shape", 0.0);
                let bud: Vec<f64> = (0..nv).map(half0_at).collect();
                let bmax = bud.iter().cloned().fold(1e-9, f64::max);
                (0..nv).map(|v| 1.0 + shape * ((at_row(o, fv(v)) * bmax / bud[v]).clamp(0.25, 8.0) - 1.0)).collect()
            }
            None => vec![1.0; nv],
        };
        // Grown margin: the blade's margin growth at each row and side,
        // reached as `shape` grows, in the outermost tissue (`detail::margin_band`).
        let margin = ch.get("margin", p).filter(|m| m.len() >= 4 && m.len() % 2 == 0);
        let shape = g("shape", 0.0);
        let (ru, _) = cells(nu, nv);
        let excess: Vec<[f64; 2]> = (0..nu * nv)
            .map(|i| {
                let (u, v) = (i % nu, i / nu);
                let m = margin.map_or(1.0, |m| {
                    let half = m.len() / 2;
                    let side = if 2 * u < nu - 1 { &m[..half] } else { &m[half..] };
                    let w = super::detail::margin_band(u.min(nu - 1 - u) as f64, ru);
                    1.0 + shape * (at_row(side, fv(v)) - 1.0) * w
                });
                let e = self.excess[i];
                [(e[0] * m).max(1.0), (e[1] * m).max(1.0)]
            })
            .collect();
        let wid_at = |f: f64| 1.0 + (w - 1.0) * ramp(f, 0.25);
        let row_of = |f: f64| math::round(f * (nv - 1) as f64) as usize;

        // 1. Centre curve in the meridian plane.
        let seg: Vec<f64> = (0..nv - 1)
            .map(|v| {
                let (dr, dz) = (self.rho[v + 1] - self.rho[v], self.z[v + 1] - self.z[v]);
                math::sqrt(dr * dr + dz * dz)
            })
            .collect();
        let psi: Vec<f64> = (0..nv - 1).map(|v| math::atan2(self.z[v + 1] - self.z[v], self.rho[v + 1] - self.rho[v])).collect();
        let hsum: f64 = (1..nv - 1).map(|v| hinge(fv(v))).sum::<f64>().max(1e-9);
        // `fold` is the total extra outward turning at the base hinge.
        let curve = |fold: f64| {
            let (mut rho, mut z) = (vec![self.rho[0]], vec![self.z[0]]);
            let mut ang = psi[0];
            for v in 0..nv - 1 {
                if v > 0 {
                    ang += mem * wrap_pi(psi[v] - psi[v - 1]) - fold * hinge(fv(v)) / hsum;
                }
                let s = seg[v] * len_at(0.5 * (fv(v) + fv(v + 1)));
                rho.push(rho[v] + s * math::cos(ang));
                z.push(z[v] + s * math::sin(ang));
            }
            (rho, z)
        };
        // Angle of the base-to-tip chord from straight up (pi/2 = horizontal).
        let chord = |rho: &[f64], z: &[f64]| math::atan2(rho[nv - 1] - rho[0], z[nv - 1] - z[0]);
        let (mut rho, mut z) = curve(refl);
        if let Some(goal) = ch.get("splay_angle", p).map(|v| v[0]) {
            // Splay: fold at the hinge until the chord has turned `splay` of
            // the way from where it is to `splay_angle`. The hinge is not at
            // the very base, so correct a few times.
            let target = chord(&rho, &z) + splay * (goal - chord(&rho, &z));
            let mut fold = refl;
            for _ in 0..4 {
                fold += target - chord(&rho, &z);
                (rho, z) = curve(fold);
            }
        }

        // 2. Rows: arc length times width, at the new distance; wrap and cup.
        // Row centres keep the sideways arc between neighbouring rows, not
        // the angle: near the bud's pole a petal's tip rows turn quickly
        // round the axis at a small radius, and the same angles at an open
        // petal's radius would throw its tip sideways in kinks.
        let mut theta = vec![self.theta_c[0]; nv];
        for v in 1..nv {
            let (r0, r1) = (0.5 * (self.rho[v - 1] + self.rho[v]), 0.5 * (rho[v - 1] + rho[v]).max(1e-6));
            theta[v] = theta[v - 1] + wrap_pi(self.theta_c[v] - self.theta_c[v - 1]) * r0 / r1;
        }
        let mut pose = Vec::with_capacity(nu * nv);
        for v in 0..nv {
            let (tc, r) = (theta[v], rho[v].max(1e-6));
            let half0 = half0_at(v);
            // A row widens until it spans a half turn round the axis (or
            // keeps its bud width if already wider): a petal that wraps far
            // round a small core would otherwise spiral through its
            // neighbours as it widens.
            let wv = (wid_at(fv(v)) * row_shape[v]).min((MAX_HALF_WRAP * r / half0).max(1.0));
            let half = half0 * wv;
            let (ct, st) = (math::cos(tc), math::sin(tc));
            // Cupping: total turning `cup` across the row, toward the axis.
            let k = cup * ramp(fv(v), 0.2) / (2.0 * half);
            for u in 0..nu {
                let arc = self.dtheta[v * nu + u] * self.rho[v] * wv;
                let a = arc / r;
                let on_arc = [r * math::cos(tc + a), r * math::sin(tc + a)];
                let flat = [r * ct - arc * st, r * st + arc * ct];
                let dip = 0.5 * k * arc * arc;
                pose.push([
                    wrap * on_arc[0] + (1.0 - wrap) * flat[0] - dip * ct,
                    wrap * on_arc[1] + (1.0 - wrap) * flat[1] - dip * st,
                    z[v],
                ]);
            }
        }

        // 3. The bud's packing (crumples, folds, swelling) in the new local
        // frame, fading as the petal leaves the bud (`splay`): the pose of
        // an open petal is smooth, and its crumples come back only from the
        // tissue it grew.
        let smooth = pose.clone();
        let fr = frames(&pose, nu, nv, self.sign);
        let held = 1.0 - splay.clamp(0.0, 1.0);
        for (i, q) in pose.iter_mut().enumerate() {
            let d = self.crumple[i];
            for c in 0..3 {
                q[c] += held * (d[0] * fr[i][0][c] + d[1] * fr[i][1][c] + d[2] * fr[i][2][c]);
            }
        }

        // Rest lengths: the tissue. Each spring is its smooth pose length
        // times the excess the petal grew there in the bud (`excess`),
        // lopsided by `asymmetry`, and never shorter than the pose with
        // its crumples (so the packed bud comes back with no growth).
        let lop = |fu: f64, f: f64| 1.0 + asym * (2.0 * fu - 1.0) * f;
        let rest = self
            .springs
            .iter()
            .map(|&(a, b, dir)| {
                let len = |x: &[[f64; 3]]| {
                    let d = sub(x[a], x[b]);
                    math::sqrt(dot(d, d))
                };
                let (ua, va) = self.coords(a);
                let (ub, vb) = self.coords(b);
                let (ea, eb) = (excess[a], excess[b]);
                let al = 0.5 * (ea[0] + eb[0]) * lop(0.5 * (ua + ub), 0.5 * (va + vb));
                let ac = 0.5 * (ea[1] + eb[1]);
                let e = match dir {
                    Dir::Along => al,
                    Dir::Across => ac,
                    Dir::Diagonal => math::sqrt(0.5 * (al * al + ac * ac)),
                };
                (len(&smooth) * e).max(len(&pose))
            })
            .collect();

        let thick = (0..nu * nv)
            .map(|i| {
                let (fu, f) = self.coords(i);
                let area = len_at(f) * wid_at(f) * row_shape[row_of(f)] * lop(fu, f);
                self.thick0[i] * math::pow(area.max(1.0), -beta)
            })
            .collect();
        Targets { pose, rest, thick }
    }
}
