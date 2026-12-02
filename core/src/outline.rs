//! Petal outlines grown from a Fourier growth field (`blade`), handed to the
//! opening stage.
//!
//! Each petal grows its own flat blade from the species' growth field: the
//! plant draws its field once (heritable), sharpened by `point` and
//! broadened from inner to outer whorls by `depth_a1`; every petal then
//! grows with its own noise and logistic-map instability. Two things go to
//! the opening as petal channels:
//!
//! - `outline` (one value per sheet row, base to tip): the blade's width at
//!   that fraction of its length, relative to its widest row. During
//!   opening each row's width moves from the bud's own profile toward this
//!   one, so a petal that was cut to a point by tiling a pointed bud can
//!   open broad and rounded, and a pointed field keeps it pointed.
//! - `frill`: how strongly the logistic-map instability modulates this
//!   petal's margin growth. It adds to the margin growth, so a chaotic
//!   (laciniate) field gives frilled 3D margins, different on every petal.
//!
//! Only the opening reads these, so the bud and its digests are unchanged.

use crate::blade::{self, BladeParams, BladeSpecies, BY, H, W};
use crate::math;
use crate::rng::{derive, Pcg32};
use serde::{Deserialize, Serialize};

/// Species settings for grown petal outlines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PetalOutline {
    /// Growth field, its per-plant jitter, noise and instability.
    pub blade: BladeSpecies,
    /// Per-plant range of extra apex growth (added to the first three
    /// harmonics, falling off), 0 for none: higher gives pointed petals.
    pub point: [f64; 2],
    /// Change of the first harmonic from innermost (0) to outermost (1)
    /// layer; negative makes outer petals broader than inner ones.
    pub depth_a1: f64,
    /// Margin growth added per unit of frill.
    pub frill_gain: f64,
}

/// Blade area in lattice cells: enough to resolve teeth, small enough to
/// grow a whole flower's petals quickly.
pub const AREA: usize = 2500;

/// One plant's growth field (heritable): the species field with the plant's
/// jitter and pointedness.
pub fn plant_params(o: &PetalOutline, rng: &mut Pcg32) -> BladeParams {
    let mut p = o.blade.plant(rng);
    let point = rng.range(o.point[0], o.point[1]);
    while p.harmonics.len() < 3 {
        p.harmonics.push([0.0, 0.0]);
    }
    for (n, k) in [(0, 1.0), (1, 0.6), (2, 0.3)] {
        p.harmonics[n][0] += point * k;
    }
    p.area = AREA;
    p
}

/// Width profile of one grown blade: `rows` samples, base to tip, relative
/// to the widest, floored at 0.1.
pub fn measure(b: &blade::Blade, rows: usize) -> Vec<f64> {
    let mut ext: Vec<Option<(usize, usize)>> = vec![None; H];
    for (y, e) in ext.iter_mut().enumerate() {
        for x in 0..W {
            if b.mask[y * W + x] {
                *e = Some(match *e {
                    None => (x, x),
                    Some((a, _)) => (a, x),
                });
            }
        }
    }
    let y0 = BY as usize;
    let ytop = (0..H).rev().find(|&y| ext[y].is_some()).unwrap_or(y0 + 1).max(y0 + 1);
    let width = |y: usize| ext[y].map_or(0.0, |(a, c)| (c - a + 1) as f64);
    let raw: Vec<f64> = (0..rows)
        .map(|v| {
            // Up to just short of the top row, which is often a lone bump.
            let f = 0.97 * v as f64 / (rows - 1).max(1) as f64;
            let y = y0 as f64 + f * (ytop - y0) as f64;
            let i = (math::floor(y) as usize).min(ytop - 1);
            let t = y - i as f64;
            width(i) * (1.0 - t) + width(i + 1) * t
        })
        .collect();
    let wmax = raw.iter().cloned().fold(1e-9, f64::max);
    raw.iter().map(|w| (w / wmax).max(0.1)).collect()
}

/// Margin frill of one petal: the spread of its logistic-map growth
/// multipliers along the margin (0 when the map is settled, as below r = 3).
/// Measured on the multipliers rather than the grown outline because at
/// this blade size the growth noise roughens every margin about as much.
pub fn frill(instability: &[f64]) -> f64 {
    let n = instability.len().max(1) as f64;
    let m = instability.iter().sum::<f64>() / n;
    math::sqrt(instability.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n)
}

/// Outline channels for every petal: (`outline` rows per petal, `frill`).
/// `depth` is each petal's layer depth (0 innermost, 1 outermost); petals
/// grow in parallel, each from its own stream, so the result does not
/// depend on the thread count.
pub fn petal_outlines(plant: &BladeParams, o: &PetalOutline, seed: u64, depth: &[f64], rows: usize) -> Vec<(Vec<f64>, f64)> {
    let one = |i: usize| {
        let mut p = plant.clone();
        if let Some(h) = p.harmonics.first_mut() {
            h[0] += o.depth_a1 * depth[i];
        }
        let mut r = Pcg32::new(derive(seed, i as u64), i as u64);
        // `grow` draws the instability first, so a clone sees the same one.
        let f = frill(&blade::instability(&p, &mut r.clone()));
        (measure(&blade::grow(&p, &mut r), rows), f)
    };
    let n = depth.len();
    let workers = crate::par::threads().min(n.max(1));
    if workers <= 1 {
        return (0..n).map(one).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, (Vec<f64>, f64))> = std::thread::scope(|s| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    return mine;
                }
                mine.push((i, one(i)));
            }
        };
        let helpers: Vec<_> = (1..workers).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for h in helpers {
            all.extend(h.join().expect("outline worker panicked"));
        }
        all
    });
    done.sort_unstable_by_key(|&(i, _)| i);
    done.into_iter().map(|(_, v)| v).collect()
}
