//! Petal blade outline grown by a cellular automaton whose growth rate is a
//! Fourier series (prototype; not yet wired into the bud).
//!
//! The blade grows in its own flat plane, on a square lattice, from a small
//! claw at the base point B. Each sweep, an empty cell next to the tissue
//! becomes tissue with probability
//!
//! ```text
//! p = rate * G(psi) * pol * M(psi, t) * I(psi) * (2 s)^(1 + cohesion)
//! ```
//!
//! - `psi` is the cell's angle seen from B (0 = up the petal axis, +-pi/2 =
//!   along the base line), and `theta = 2 psi` maps that half-plane onto a
//!   full circle so every harmonic is used.
//! - `G` is the **growth field**, `1 + sum_n a_n cos(n theta) + b_n sin(n
//!   theta)`, floored at a small positive rate and scaled so its maximum is 1.
//!   Low harmonics set the overall shape (cuneate, obovate, elliptic), high
//!   ones add notches and lobes; `b_n` terms make the petal asymmetric.
//! - `M` is Markov noise: an AR(1) process per angular sector, smoothed over
//!   neighbouring sectors, so a sector that grows fast keeps growing fast for
//!   a while (`noise_sigma`, `noise_persistence`, `noise_corr`).
//! - `I` is logistic-map instability: the map `x -> r x (1 - x)` iterated
//!   along the margin, one value per sector, after a burn-in. Below r = 3 it
//!   settles to a constant (no effect); between 3 and about 3.57 it
//!   alternates with period 2, 4, ... (regular teeth); above that it is
//!   chaotic (irregular, laciniate margins that differ between siblings).
//!   Its amplitude fades from the apex to the base.
//! - `s` is the tissue fraction in the cell's radius-sqrt(5) disc (1/2 on a
//!   flat front). With `cohesion` 0 the rule is plain first-passage growth;
//!   higher values slow protrusions and fill pockets, like surface tension,
//!   which damps the high harmonics.
//! - `pol` is growth polarity: cells divide mostly along the proximodistal
//!   axis, radial from the base. The local growth direction (away from the
//!   tissue in the disc) is compared with that axis, and sideways growth is
//!   slowed by up to `polarity`. Without it, fast sectors spill sideways
//!   into slow ones and every blade comes out round.
//!
//! The outline is never drawn: it is wherever the tissue got to when the
//! blade reached its target area. So its own Fourier descriptors differ from
//! the growth field's coefficients; `examples/blade_study.rs` measures how.

use crate::math;
use crate::rng::Pcg32;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

/// Lattice size and base point. Cells are unit squares, centres at integers.
pub const W: usize = 257;
pub const H: usize = 321;
pub const BX: f64 = 128.0;
pub const BY: f64 = 6.0;
/// Radius of the initial claw (a half disc around B).
const CLAW: f64 = 3.0;
/// Smallest growth field value, as a fraction of its maximum.
const FLOOR: f64 = 0.02;
/// Disc offsets with dx^2 + dy^2 <= 5, centre excluded (20 cells).
const DISC_R2: i64 = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BladeParams {
    /// Growth field harmonics n = 1, 2, ...: (a_n, b_n) on cos and sin of n theta.
    pub harmonics: Vec<[f64; 2]>,
    /// Probability scale of the fastest flat-front cell per sweep.
    pub rate: f64,
    pub cohesion: f64,
    /// How strongly growth follows the proximodistal polarity (radial from
    /// the base): 0 = isotropic, 1 = only along it.
    pub polarity: f64,
    pub noise_sigma: f64,
    pub noise_persistence: f64,
    /// Smoothing of the noise across sectors, in sectors.
    pub noise_corr: f64,
    /// Logistic map parameter r (<= 3 disables the instability).
    pub instab_r: f64,
    pub instab_amp: f64,
    /// Sectors the logistic sequence spans across the half plane; sets the
    /// tooth spacing (a period-2 regime gives sectors / 2 teeth).
    pub instab_sectors: usize,
    /// Target blade area in cells.
    pub area: usize,
}

impl Default for BladeParams {
    fn default() -> Self {
        BladeParams {
            harmonics: Vec::new(),
            rate: 0.3,
            cohesion: 2.0,
            polarity: 0.95,
            noise_sigma: 0.25,
            noise_persistence: 0.9,
            noise_corr: 2.0,
            instab_r: 0.0,
            instab_amp: 0.0,
            instab_sectors: 24,
            area: 12_000,
        }
    }
}

/// Markov noise sectors across the half plane.
const NOISE_SECTORS: usize = 48;

#[derive(Clone, Debug, Serialize)]
pub struct Blade {
    /// Tissue mask, row-major W x H (row 0 at the bottom).
    #[serde(skip)]
    pub mask: Vec<bool>,
    /// Outer boundary through cell centres, counter-clockwise, starting at
    /// the boundary cell nearest B.
    pub outline: Vec<[f64; 2]>,
    pub sweeps: usize,
    pub cells: usize,
    /// The tissue reached the lattice edge before its target area.
    pub clipped: bool,
}

/// Growth field at theta, before flooring and scaling.
pub fn field(h: &[[f64; 2]], theta: f64) -> f64 {
    let mut g = 1.0;
    for (k, ab) in h.iter().enumerate() {
        let n = (k + 1) as f64;
        g += ab[0] * math::cos(n * theta) + ab[1] * math::sin(n * theta);
    }
    g
}

fn psi_of(x: usize, y: usize) -> f64 {
    math::atan2(x as f64 - BX, y as f64 - BY)
}

/// Linear interpolation of per-sector values across psi in [-pi/2, pi/2].
pub fn sector_lerp(v: &[f64], psi: f64) -> f64 {
    let n = v.len();
    let f = ((psi + FRAC_PI_2) / PI * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
    let i = (math::floor(f) as usize).min(n - 2);
    let t = f - i as f64;
    v[i] * (1.0 - t) + v[i + 1] * t
}

fn smooth_line(v: &mut [f64], passes: usize) {
    for _ in 0..passes {
        let old = v.to_vec();
        let n = v.len();
        for i in 0..n {
            let l = old[i.saturating_sub(1)];
            let r = old[(i + 1).min(n - 1)];
            v[i] = 0.25 * l + 0.5 * old[i] + 0.25 * r;
        }
    }
}

/// Fresh noise across the sectors, smoothed and rescaled to unit variance.
fn sector_noise(corr: f64, rng: &mut Pcg32) -> Vec<f64> {
    let mut f: Vec<f64> = (0..NOISE_SECTORS).map(|_| rng.normal()).collect();
    smooth_line(&mut f, math::round(corr * corr) as usize);
    let n = f.len() as f64;
    let mean = f.iter().sum::<f64>() / n;
    let sd = math::sqrt(f.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n).max(1e-12);
    f.iter().map(|x| (x - mean) / sd).collect()
}

/// Logistic-map multipliers per instability sector, from the apex fading
/// to the base. All 1 when r <= 3 or the amplitude is 0.
pub fn instability(p: &BladeParams, rng: &mut Pcg32) -> Vec<f64> {
    let n = p.instab_sectors.max(2);
    let x0 = rng.range(0.05, 0.95);
    if p.instab_r <= 3.0 || p.instab_amp == 0.0 {
        return vec![1.0; n];
    }
    let mut x = x0;
    for _ in 0..200 {
        x = p.instab_r * x * (1.0 - x);
    }
    let mut seq = Vec::with_capacity(n);
    for _ in 0..n {
        x = p.instab_r * x * (1.0 - x);
        seq.push(x);
    }
    let mean = seq.iter().sum::<f64>() / n as f64;
    (0..n)
        .map(|i| {
            let psi = -FRAC_PI_2 + PI * i as f64 / (n - 1) as f64;
            let env = math::cos(psi).max(0.0);
            (1.0 + p.instab_amp * env * 2.0 * (seq[i] - mean)).max(0.0)
        })
        .collect()
}

pub fn grow(p: &BladeParams, rng: &mut Pcg32) -> Blade {
    // Static per-cell field, scaled to max 1.
    let mut g = vec![0.0; W * H];
    let mut gmax: f64 = 0.0;
    for y in BY as usize..H {
        for x in 0..W {
            let v = field(&p.harmonics, 2.0 * psi_of(x, y));
            g[y * W + x] = v;
            gmax = gmax.max(v);
        }
    }
    let gmax = gmax.max(1e-9);
    for v in g.iter_mut() {
        *v = (*v / gmax).max(FLOOR);
    }
    let inst_sectors = instability(p, rng);
    let psi: Vec<f64> = (0..W * H).map(|i| if i / W >= BY as usize { psi_of(i % W, i / W) } else { 0.0 }).collect();
    let inst: Vec<f64> = psi.iter().map(|&a| sector_lerp(&inst_sectors, a)).collect();
    let ur: Vec<[f64; 2]> = psi.iter().map(|&a| [math::sin(a), math::cos(a)]).collect();

    let mut disc = Vec::new();
    for dy in -2i64..=2 {
        for dx in -2i64..=2 {
            if (dx, dy) != (0, 0) && dx * dx + dy * dy <= DISC_R2 {
                disc.push((dy * W as i64 + dx, dx as f64, dy as f64));
            }
        }
    }
    let nd = disc.len() as f64;

    let mut mask = vec![false; W * H];
    let mut cells = 0;
    for y in BY as usize..H {
        for x in 0..W {
            let (dx, dy) = (x as f64 - BX, y as f64 - BY);
            if dx * dx + dy * dy <= CLAW * CLAW {
                mask[y * W + x] = true;
                cells += 1;
            }
        }
    }

    let rho = p.noise_persistence;
    let kf = math::sqrt(1.0 - rho * rho);
    let mut z = sector_noise(p.noise_corr, rng);
    let mut sweeps = 0;
    let mut clipped = false;
    let lo = (BY as usize).max(3);
    // Bounding box of the tissue. Only cells touching tissue can join, and
    // the scan order within it is unchanged, so scanning just the box (plus
    // one cell) gives the same blade as scanning the whole lattice.
    let (mut x0, mut x1, mut y0, mut y1) = (W, 0, H, 0);
    for y in 0..H {
        for x in 0..W {
            if mask[y * W + x] {
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    while cells < p.area && !clipped && sweeps < 20_000 {
        sweeps += 1;
        let fresh = sector_noise(p.noise_corr, rng);
        for (a, e) in z.iter_mut().zip(&fresh) {
            *a = rho * *a + kf * e;
        }
        let s2 = p.noise_sigma * p.noise_sigma;
        let m: Vec<f64> = z.iter().map(|v| math::exp(p.noise_sigma * v - 0.5 * s2)).collect();
        let old = mask.clone();
        let (ylo, yhi) = (lo.max(y0.saturating_sub(1)), (H - 3).min(y1 + 2));
        let (xlo, xhi) = (3usize.max(x0.saturating_sub(1)), (W - 3).min(x1 + 2));
        for y in ylo..yhi {
            for x in xlo..xhi {
                let i = y * W + x;
                if old[i] {
                    continue;
                }
                let mut on = 0usize;
                let (mut vx, mut vy) = (0.0, 0.0);
                for &(o, dx, dy) in &disc {
                    if old[(i as i64 + o) as usize] {
                        on += 1;
                        vx -= dx;
                        vy -= dy;
                    }
                }
                if on == 0 {
                    continue;
                }
                // Grow only from a touching neighbour (8-neighbourhood).
                let touch = [i - 1, i + 1, i - W, i + W, i - W - 1, i - W + 1, i + W - 1, i + W + 1].iter().any(|&j| old[j]);
                if !touch {
                    continue;
                }
                let s = on as f64 / nd;
                // Polarity: the local growth direction (away from the
                // tissue) against the radial direction from the base.
                let vn = math::sqrt(vx * vx + vy * vy);
                let cos_a = if vn > 0.0 { ((vx * ur[i][0] + vy * ur[i][1]) / vn).max(0.0) } else { 1.0 };
                let pol = 1.0 - p.polarity + p.polarity * cos_a * cos_a;
                let prob = p.rate * g[i] * pol * sector_lerp(&m, psi[i]) * inst[i] * math::pow(2.0 * s, 1.0 + p.cohesion);
                if rng.f64() < prob.min(1.0) {
                    mask[i] = true;
                    cells += 1;
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                    if x <= 4 || x >= W - 5 || y >= H - 5 {
                        clipped = true;
                    }
                }
            }
        }
    }
    let outline = trace(&mask);
    Blade { mask, outline, sweeps, cells, clipped }
}

/// Moore-neighbour trace of the outer boundary, counter-clockwise, rotated to
/// start at the boundary cell nearest B.
pub fn trace(mask: &[bool]) -> Vec<[f64; 2]> {
    // Lowest row, leftmost cell: its west neighbour is empty.
    let start = match (0..W * H).find(|&i| mask[i]) {
        Some(s) => s,
        None => return Vec::new(),
    };
    // Neighbours counter-clockwise starting east (x right, y up).
    const D: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let at = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H && mask[y as usize * W + x as usize];
    let (sx, sy) = ((start % W) as i64, (start / W) as i64);
    let (mut cx, mut cy) = (sx, sy);
    // We arrived "from" the west (direction index 4 points back there).
    let mut back = 4usize;
    let mut pts: Vec<[f64; 2]> = vec![[sx as f64, sy as f64]];
    let mut first_move: Option<usize> = None;
    for _ in 0..4 * W * H {
        // Scan clockwise from just past the backtrack direction, which keeps
        // tissue on the left: counter-clockwise around the region.
        let mut found = None;
        for k in 1..=8 {
            let d = (back + 8 - k) % 8;
            let (nx, ny) = (cx + D[d].0, cy + D[d].1);
            if at(nx, ny) {
                found = Some(d);
                break;
            }
        }
        let d = match found {
            Some(d) => d,
            None => break, // single cell
        };
        if (cx, cy) == (sx, sy) {
            match first_move {
                None => first_move = Some(d),
                Some(f) if f == d && pts.len() > 1 => break,
                _ => {}
            }
        }
        cx += D[d].0;
        cy += D[d].1;
        back = (d + 4) % 8;
        pts.push([cx as f64, cy as f64]);
    }
    // Last point repeats the start.
    if pts.len() > 1 && pts[pts.len() - 1] == pts[0] {
        pts.pop();
    }
    // Make it counter-clockwise (positive signed area).
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let ib = nearest(&pts, [BX, BY]);
    pts.rotate_left(ib);
    pts
}

pub fn signed_area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    let mut a = 0.0;
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        a += q[0] * r[1] - r[0] * q[1];
    }
    0.5 * a
}

pub fn nearest(p: &[[f64; 2]], c: [f64; 2]) -> usize {
    let mut best = (f64::INFINITY, 0);
    for (i, q) in p.iter().enumerate() {
        let d = (q[0] - c[0]) * (q[0] - c[0]) + (q[1] - c[1]) * (q[1] - c[1]);
        if d < best.0 {
            best = (d, i);
        }
    }
    best.1
}

/// Distance from B to the farthest tissue along each of `n` rays spread over
/// psi in (-pi/2, pi/2) (midpoints), marching in quarter-cell steps.
pub fn radial_profile(mask: &[bool], n: usize) -> Vec<f64> {
    (0..n)
        .map(|k| {
            let psi = -FRAC_PI_2 + PI * (k as f64 + 0.5) / n as f64;
            let (dx, dy) = (math::sin(psi), math::cos(psi));
            let mut last = 0.0;
            let mut r = 0.0;
            loop {
                r += 0.25;
                let x = math::round(BX + r * dx);
                let y = math::round(BY + r * dy);
                if x < 0.0 || y < 0.0 || x >= W as f64 || y >= H as f64 {
                    break;
                }
                if mask[y as usize * W + x as usize] {
                    last = r;
                }
            }
            last
        })
        .collect()
}

/// Fourier coefficients (a_n, b_n), n = 1..=nh, of samples over theta in
/// (-pi, pi) (midpoints), divided by their mean so they compare with the
/// growth field's harmonics.
pub fn radial_harmonics(r: &[f64], nh: usize) -> Vec<[f64; 2]> {
    let n = r.len();
    let mean = r.iter().sum::<f64>() / n as f64;
    (1..=nh)
        .map(|h| {
            let (mut a, mut b) = (0.0, 0.0);
            for (k, v) in r.iter().enumerate() {
                let th = -PI + 2.0 * PI * (k as f64 + 0.5) / n as f64;
                a += v * math::cos(h as f64 * th);
                b += v * math::sin(h as f64 * th);
            }
            [2.0 * a / n as f64 / mean, 2.0 * b / n as f64 / mean]
        })
        .collect()
}

/// Harmonics of a Gaussian dip (or bump, for negative depth) of `depth` and
/// width `w` radians in theta, centred on the apex (theta = 0): how a notch is
/// written as a Fourier series. Add these to a base shape.
pub fn apex_notch(depth: f64, w: f64, nh: usize) -> Vec<[f64; 2]> {
    let k = -depth * w * math::sqrt(2.0 * PI) / PI;
    (1..=nh).map(|n| [k * math::exp(-0.5 * (n as f64 * w) * (n as f64 * w)), 0.0]).collect()
}

/// Harmonics padded to `nh` and summed.
pub fn add_harmonics(a: &[[f64; 2]], b: &[[f64; 2]], nh: usize) -> Vec<[f64; 2]> {
    (0..nh)
        .map(|i| {
            let x = a.get(i).copied().unwrap_or([0.0; 2]);
            let y = b.get(i).copied().unwrap_or([0.0; 2]);
            [x[0] + y[0], x[1] + y[1]]
        })
        .collect()
}

/// A species' petal blade: mean parameters plus how much the harmonics vary
/// from plant to plant (heritable), on top of the growth noise every petal
/// gets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BladeSpecies {
    pub name: String,
    pub params: BladeParams,
    /// Per-plant sd of each harmonic coefficient: `rel * |c| + abs`.
    pub jitter_rel: f64,
    pub jitter_abs: f64,
}

impl BladeSpecies {
    /// One plant's blade parameters.
    pub fn plant(&self, rng: &mut Pcg32) -> BladeParams {
        let mut p = self.params.clone();
        for ab in p.harmonics.iter_mut() {
            for c in ab.iter_mut() {
                *c += (self.jitter_rel * c.abs() + self.jitter_abs) * rng.normal();
            }
        }
        p
    }

    /// Illustrative presets, hand-set (not fitted), 12 harmonics each.
    pub fn presets() -> Vec<BladeSpecies> {
        let nh = 12;
        let sp = |name: &str, h: Vec<[f64; 2]>, f: &dyn Fn(&mut BladeParams)| {
            let mut params = BladeParams { harmonics: add_harmonics(&h, &[], nh), ..BladeParams::default() };
            f(&mut params);
            BladeSpecies { name: name.into(), params, jitter_rel: 0.08, jitter_abs: 0.01 }
        };
        vec![
            // Broad obovate with a shallow notch at the apex.
            sp("rose", add_harmonics(&[[0.8, 0.0], [-0.25, 0.0]], &apex_notch(0.35, 0.18, nh), nh), &|_| {}),
            // Broad, slightly lopsided, with a chaotic (laciniate) apex.
            sp("peony", vec![[0.7, 0.05], [-0.35, 0.0]], &|p| {
                p.instab_r = 3.9;
                p.instab_amp = 0.4;
                p.instab_sectors = 18;
            }),
            // Elliptic, longer than wide.
            sp("tulip", vec![[1.0, 0.0], [0.1, 0.0]], &|_| {}),
            // Cuneate fan with regular teeth (period-2 logistic regime).
            sp("carnation", vec![[0.6, 0.0], [-0.45, 0.0]], &|p| {
                p.instab_r = 3.2;
                p.instab_amp = 1.5;
                p.instab_sectors = 26;
            }),
            // Asymmetric, pinwheel-like.
            sp("pinwheel", vec![[0.8, 0.25], [-0.2, 0.15]], &|_| {}),
        ]
    }
}

/// Rasterise an outline already in the petal frame (base at the origin, axis
/// up, unit area) onto the lattice at `area` cells, base at B.
pub fn rasterize(frame: &[[f64; 2]], area: f64) -> Vec<bool> {
    let k = math::sqrt(area);
    let q: Vec<[f64; 2]> = frame.iter().map(|v| [BX + k * v[0], BY + k * v[1]]).collect();
    let n = q.len();
    let mut mask = vec![false; W * H];
    for y in 0..H {
        let yf = y as f64;
        // Crossings of this row, even-odd fill.
        let mut xs: Vec<f64> = Vec::new();
        for i in 0..n {
            let (a, b) = (q[i], q[(i + 1) % n]);
            if (a[1] <= yf) != (b[1] <= yf) {
                xs.push(a[0] + (yf - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks(2) {
            if pair.len() < 2 {
                break;
            }
            for x in 0..W {
                let xf = x as f64;
                if xf >= pair[0] && xf < pair[1] {
                    mask[y * W + x] = true;
                }
            }
        }
    }
    mask
}
