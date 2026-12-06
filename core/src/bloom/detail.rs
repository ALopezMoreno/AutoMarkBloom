//! Growth below the bud's grid.
//!
//! The bud records each petal's growth on its own 11 x 19 control grid
//! (`growth`): one value per node, the average of every cell in that node's
//! patch. Petal tissue is not uniform below that scale, but the bud never
//! resolved it, so an opening on a finer grid (`complexity` above 1) has to
//! supply it. It does so with the bud's own growth rule, run at the finer
//! grid's node scale: patches of fast and slow growth are spatially
//! correlated noise whose patch radius is `growth_correlation` nodes, here
//! nodes of the opening grid rather than of the bud grid. Each bud node's
//! record is the average over its patch of that field, so the field is
//! scaled until those averages spread as much as the bud's record does over
//! the petal interior; averaging hides variation, so the finer field spreads
//! more, the more fine patches one bud node holds.
//!
//! Only the part of that field the bud grid cannot hold is kept: the field
//! minus its patch averages, interpolated back. So on the bud's own grid (complexity 1) nothing is added, the
//! bud's recorded growth is kept exactly at its nodes on any grid, and a
//! finer grid shows more, smaller patches. Tissue that grew more than its
//! surroundings has no room in the smooth pose and must wave (`consume`), so
//! the finer patches are what makes a more complex flower's petals visibly
//! more finely wrinkled and frilled.

use crate::math;
use crate::rng::{derive, Pcg32};
use crate::sheet::resample_field;

/// Sub-stream of the flower's opening seed for sub-grid growth.
pub const STREAM_DETAIL: u64 = 0xDE7A_0000;

/// Spread (sd of the log of areal growth) of a bud growth record over the
/// petal interior: two nodes in from each side, one up from the base, two
/// down from the tip, where the margin boost has faded.
pub fn interior_spread(growth: &[[f64; 2]], nu: usize, nv: usize) -> f64 {
    let mut xs = Vec::new();
    for v in 1..nv.saturating_sub(2) {
        for u in 2..nu.saturating_sub(2) {
            let g = growth[v * nu + u];
            xs.push(0.5 * math::ln((g[0] * g[1]).max(1e-12)));
        }
    }
    if xs.len() < 2 {
        return 0.0;
    }
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    math::sqrt(xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n)
}

fn smooth(f: &mut [f64], nu: usize, nv: usize, passes: usize) {
    for _ in 0..passes {
        let prev = f.to_vec();
        for v in 0..nv {
            for u in 0..nu {
                let (mut sum, mut n) = (prev[v * nu + u], 1.0);
                for (du, dv) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (u as i64 + du, v as i64 + dv);
                    if a >= 0 && b >= 0 && (a as usize) < nu && (b as usize) < nv {
                        sum += prev[b as usize * nu + a as usize];
                        n += 1.0;
                    }
                }
                f[v * nu + u] = sum / n;
            }
        }
    }
}

/// Mean of a fine field over each coarse node's patch (the fine nodes
/// nearer to it than to any other coarse node).
fn patch_means(f: &[f64], nu: usize, nv: usize, cu: usize, cv: usize) -> Vec<f64> {
    let (mut sum, mut n) = (vec![0.0; cu * cv], vec![0.0; cu * cv]);
    for v in 0..nv {
        let b = math::round(v as f64 * (cv - 1) as f64 / (nv - 1) as f64) as usize;
        for u in 0..nu {
            let a = math::round(u as f64 * (cu - 1) as f64 / (nu - 1) as f64) as usize;
            sum[b * cu + a] += f[v * nu + u];
            n[b * cu + a] += 1.0;
        }
    }
    sum.iter().zip(&n).map(|(s, n)| s / f64::max(*n, 1.0)).collect()
}

fn sd(f: &[f64]) -> f64 {
    let n = f.len() as f64;
    let mean = f.iter().sum::<f64>() / n;
    math::sqrt(f.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n)
}

/// A bud grid and the opening grid it is refined to, (across, along) each.
#[derive(Clone, Copy, Debug)]
pub struct Grids {
    pub bud: (usize, usize),
    pub fine: (usize, usize),
}

/// Log growth multiplier per node of the opening grid `g.fine` for one
/// petal whose bud growth record is on `g.bud`.
///
/// Correlated noise at the opening grid's node scale (patch radius
/// `correlation` nodes), scaled so that its averages over the bud's node
/// patches spread by `spread`, as the bud's own record does: the bud's node
/// values are such averages, and averaging hides the finer variation, the
/// more so the more fine patches one bud node holds. The part the bud grid
/// holds (those averages, interpolated back) is removed, since the bud's
/// record already carries it. Zero when the two grids are the same.
pub fn subgrid_log_growth(seed: u64, petal: usize, spread: f64, correlation: f64, g: Grids) -> Vec<f64> {
    let ((bud_nu, bud_nv), (nu, nv)) = (g.bud, g.fine);
    if (nu, nv) == (bud_nu, bud_nv) || spread <= 0.0 {
        return vec![0.0; nu * nv];
    }
    let mut r = Pcg32::new(derive(seed, STREAM_DETAIL.wrapping_add(petal as u64)), petal as u64);
    let mut f: Vec<f64> = (0..nu * nv).map(|_| r.normal()).collect();
    smooth(&mut f, nu, nv, math::round(correlation * correlation) as usize);
    let coarse = patch_means(&f, nu, nv, bud_nu, bud_nv);
    let k = spread / sd(&coarse).max(1e-12);
    let back = resample_field(&coarse, 1, bud_nu, bud_nv, nu, nv);
    f.iter().zip(&back).map(|(a, b)| k * (a - b)).collect()
}

/// Margin band on a grid `r` times finer than the bud's (nodes per bud
/// cell): weight at `d` nodes in from the edge for a band the bud drew two
/// of its cells wide, falling linearly to 0. The bud's growth rule boosts
/// the outermost tissue, but on its grid that boost is smeared over two
/// nodes; a finer grid concentrates the same extra tissue (same integral
/// across the band) into its own outermost two nodes, `r` times stronger.
/// On the bud's grid or coarser the band keeps its two bud cells.
pub fn margin_band(d: f64, r: f64) -> f64 {
    let (width, amp) = (2.0 * r.min(1.0), r.max(1.0));
    amp * (1.0 - d / width).max(0.0)
}

/// Excess tissue (`consume::excess_of`, one (along, across) pair per node)
/// with its margin bands concentrated as `margin_band` describes: within
/// two bud cells of a side or the tip, the excess above the band's inner
/// edge is drawn into the outermost two nodes, `r` times stronger, and the
/// rest of the band is filled by stretching the profile further in. The
/// base row is attached and has no margin. Unchanged on the bud's grid.
pub fn concentrate_margins(e: &[[f64; 2]], nu: usize, nv: usize, ru: f64, rv: f64) -> Vec<[f64; 2]> {
    let mut out = e.to_vec();
    // One line of values from the edge inwards, remapped.
    let remap = |line: &[[f64; 2]], r: f64| -> Vec<[f64; 2]> {
        let n = line.len();
        let at = |s: f64| {
            let s = s.clamp(0.0, (n - 1) as f64);
            let i = (math::floor(s) as usize).min(n.saturating_sub(2));
            let t = s - i as f64;
            [line[i][0] + t * (line[i + 1][0] - line[i][0]), line[i][1] + t * (line[i + 1][1] - line[i][1])]
        };
        let band = 2.0 * r;
        let inner = at(band);
        (0..n)
            .map(|d| {
                let d = d as f64;
                if d < 2.0 {
                    let x = at(r * d);
                    [inner[0] + r * (x[0] - inner[0]), inner[1] + r * (x[1] - inner[1])]
                } else if d < 2.0 * band {
                    // [2, 2 band] in nodes onto [band, 2 band].
                    at(band + (d - 2.0) * band / (2.0 * band - 2.0))
                } else {
                    at(d)
                }
            })
            .collect()
    };
    if ru > 1.0 && nu >= 4 {
        let half = nu / 2;
        for v in 1..nv {
            let row: Vec<[f64; 2]> = (0..nu).map(|u| e[v * nu + u]).collect();
            let left = remap(&row[..=half], ru);
            let rev: Vec<[f64; 2]> = row[nu - 1 - half..].iter().rev().cloned().collect();
            let right = remap(&rev, ru);
            for u in 0..nu {
                let d = u.min(nu - 1 - u);
                if d < half {
                    out[v * nu + u] = if u <= half { left[u] } else { right[nu - 1 - u] };
                }
            }
        }
    }
    if rv > 1.0 && nv >= 4 {
        let e2 = out.clone();
        let depth = (nv - 1) / 2;
        for u in 0..nu {
            let col: Vec<[f64; 2]> = (0..=depth).map(|k| e2[(nv - 1 - k) * nu + u]).collect();
            let c = remap(&col, rv);
            for (k, x) in c.into_iter().enumerate().take(depth) {
                out[(nv - 1 - k) * nu + u] = x;
            }
        }
    }
    out
}
