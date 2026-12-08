//! Measurement kit (Phase 0.5): numbers that compare petals from either
//! model, from main, and from the reference measurements.
//!
//! Everything works on any triangle mesh (a colony's cells or a field
//! model's grid alike) given positions and, where needed, which boundary
//! vertices are margin rather than attachment.

use crate::efd;
use crate::math;
use crate::shell::Mesh;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f64; 3]) -> f64 {
    math::sqrt(dot(a, a))
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = norm(a).max(1e-300);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Summary of one relaxed petal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Measures {
    pub area: f64,
    /// Integrated Gaussian curvature over interior vertices (angle deficits).
    pub total_gaussian: f64,
    /// Mean and spread of Gaussian curvature per unit area.
    pub gaussian_mean: f64,
    pub gaussian_sd: f64,
    /// Mean of |mean curvature| over interior edges.
    pub mean_curvature_abs: f64,
    /// Margin height off the petal's best-fit plane: RMS and wave count
    /// (half the number of sign changes of the detrended height).
    pub margin_rms: f64,
    pub margin_waves: f64,
    /// Elliptic Fourier descriptor of the outline in the best-fit plane
    /// (`efd::petal_descriptor`, 8 harmonics), comparable with the rose
    /// outlines and `fourier-petals`.
    pub outline_efd: Vec<f64>,
    /// The curvature numbers again, over the part of the petal away from
    /// the pinned claw only (`away_from_pins`), filled in by the runner
    /// that knows which vertices are pinned. The claw holds the base
    /// straight, so near it curvature says more about the pin than the
    /// model; compare petals on this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<Region>,
}

/// Curvature over a region of a petal (a vertex mask).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Region {
    /// Area of the triangles whose three vertices are in the region.
    pub area: f64,
    /// Integrated Gaussian curvature over the region's interior vertices.
    pub total_gaussian: f64,
    pub gaussian_mean: f64,
    pub gaussian_sd: f64,
    /// Mean of |mean curvature| over interior edges with both ends in it.
    pub mean_curvature_abs: f64,
}

/// Vertices farther than `dist` from every pinned vertex, measured in the
/// reference configuration `start` (any mesh: a field grid or a colony).
/// With `dist` the claw radius this drops the band around the claw where
/// the pin skews curvature: in the Phase 0 cross-study (FINDINGS.md) the
/// skew falls from about 60% at the claw to within 3 to 5% beyond one
/// claw radius of it, for claws of 0.1 to 0.3 and meshes of 12 to 24 rings.
pub fn away_from_pins(start: &[[f64; 3]], pinned: &[bool], dist: f64) -> Vec<bool> {
    let pins: Vec<[f64; 3]> = start.iter().zip(pinned).filter(|(_, &p)| p).map(|(x, _)| *x).collect();
    start.iter().map(|p| pins.iter().all(|q| norm(sub(*p, *q)) > dist)).collect()
}
/// Boundary loop: boundary edges chained in the mesh's orientation,
/// starting from the lowest vertex index on the boundary.
pub fn boundary_loop(mesh: &Mesh) -> Vec<usize> {
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for t in &mesh.tris {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            *count.entry((p.min(q), p.max(q))).or_default() += 1;
        }
    }
    let mut next: BTreeMap<usize, usize> = BTreeMap::new();
    for t in &mesh.tris {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if count[&(p.min(q), p.max(q))] == 1 {
                next.insert(p, q);
            }
        }
    }
    let Some((&start, _)) = next.iter().next() else { return Vec::new() };
    let mut out = vec![start];
    let mut v = next[&start];
    while v != start && out.len() <= next.len() {
        out.push(v);
        v = next[&v];
    }
    out
}

/// Best-fit plane: centroid and unit normal (smallest principal axis).
pub fn best_plane(x: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let n = x.len().max(1) as f64;
    let c = x.iter().fold([0.0; 3], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n, s[2] + p[2] / n]);
    let mut m = [[0.0; 3]; 3];
    for p in x {
        let d = sub(*p, c);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += d[i] * d[j];
            }
        }
    }
    // Inverse iteration on (M + eps I) finds the smallest eigenvector.
    let tr = m[0][0] + m[1][1] + m[2][2];
    let eps = 1e-9 * tr.max(1e-300);
    for (i, row) in m.iter_mut().enumerate() {
        row[i] += eps;
    }
    let det = |a: [[f64; 3]; 3]| a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    let solve = |a: [[f64; 3]; 3], b: [f64; 3]| -> [f64; 3] {
        let d = det(a);
        let mut out = [0.0; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let mut ak = a;
            for r in 0..3 {
                ak[r][k] = b[r];
            }
            *o = det(ak) / d;
        }
        out
    };
    let mut v = unit([0.31, 0.47, 0.83]);
    for _ in 0..50 {
        v = unit(solve(m, v));
    }
    (c, v)
}

/// |Mean curvature| per interior edge (|theta| times edge length over the
/// area the edge stands for, the discrete-shell estimate), averaged.
fn mean_curvature_abs(mesh: &Mesh, x: &[[f64; 3]], area_v: &[f64], mask: &[bool]) -> f64 {
    let th = mesh.dihedrals(x);
    let (mut s, mut count) = (0.0, 0usize);
    for (h, t) in mesh.hinges.iter().zip(th) {
        if !(mask[h.v[0]] && mask[h.v[1]]) {
            continue;
        }
        count += 1;
        let l = norm(sub(x[h.v[1]], x[h.v[0]]));
        let a = (area_v[h.v[0]] + area_v[h.v[1]]).max(1e-300);
        s += 0.5 * t.abs() * l * l / a;
    }
    s / count.max(1) as f64
}

/// All measures of a relaxed petal. `margin` marks boundary vertices that
/// are margin (true) rather than attachment (false); `base` is the boundary
/// vertex the outline descriptor starts from (where the petal attaches).
pub fn measure(mesh: &Mesh, x: &[[f64; 3]], margin: &[bool], base: usize) -> Measures {
    let n = mesh.n;
    let (angle_sum, area_v) = vertex_angles(mesh, x);
    let mut area = 0.0;
    for t in &mesh.tris {
        area += 0.5 * norm(cross(sub(x[t[1]], x[t[0]]), sub(x[t[2]], x[t[0]])));
    }
    let lp = boundary_loop(mesh);
    let all = vec![true; n];
    let whole = region_from(mesh, x, &lp, &angle_sum, &area_v, &all);
    let (c, nrm) = best_plane(x);
    let heights: Vec<f64> = lp.iter().filter(|&&v| margin.get(v).copied().unwrap_or(true)).map(|&v| dot(sub(x[v], c), nrm)).collect();
    let (margin_rms, margin_waves) = if heights.len() > 4 {
        // Detrend with a wide moving average so a whole-petal cup or tilt
        // doesn't count as a wave.
        let m = heights.len();
        let win = (m / 6).max(2);
        let trend: Vec<f64> = (0..m)
            .map(|i| {
                let (a, b) = (i.saturating_sub(win), (i + win + 1).min(m));
                heights[a..b].iter().sum::<f64>() / (b - a) as f64
            })
            .collect();
        let d: Vec<f64> = heights.iter().zip(&trend).map(|(h, t)| h - t).collect();
        let rms = math::sqrt(d.iter().map(|v| v * v).sum::<f64>() / m as f64);
        let thresh = 0.2 * rms;
        let mut sign = 0i32;
        let mut changes = 0usize;
        for v in &d {
            let s = if *v > thresh { 1 } else if *v < -thresh { -1 } else { 0 };
            if s != 0 && sign != 0 && s != sign {
                changes += 1;
            }
            if s != 0 {
                sign = s;
            }
        }
        (rms, changes as f64 / 2.0)
    } else {
        (0.0, 0.0)
    };

    // Outline in the best-fit plane, from the attachment vertex.
    let e1 = unit(if nrm[0].abs() < 0.9 { cross(nrm, [1.0, 0.0, 0.0]) } else { cross(nrm, [0.0, 1.0, 0.0]) });
    let e2 = cross(nrm, e1);
    let outline: Vec<[f64; 2]> = lp.iter().map(|&v| [dot(sub(x[v], c), e1), dot(sub(x[v], c), e2)]).collect();
    let start = lp.iter().position(|&v| v == base).unwrap_or(0);
    let outline_efd = if outline.len() > 8 { efd::petal_descriptor(&outline, start, 8) } else { Vec::new() };

    Measures {
        area,
        total_gaussian: whole.total_gaussian,
        gaussian_mean: whole.gaussian_mean,
        gaussian_sd: whole.gaussian_sd,
        mean_curvature_abs: whole.mean_curvature_abs,
        margin_rms,
        margin_waves,
        outline_efd,
        away: None,
    }
}

/// Per-vertex angle sums and lumped areas (a third of each triangle).
fn vertex_angles(mesh: &Mesh, x: &[[f64; 3]]) -> (Vec<f64>, Vec<f64>) {
    let mut angle_sum = vec![0.0; mesh.n];
    let mut area_v = vec![0.0; mesh.n];
    for t in &mesh.tris {
        let p = [x[t[0]], x[t[1]], x[t[2]]];
        let a = 0.5 * norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        for k in 0..3 {
            let (u, v) = (unit(sub(p[(k + 1) % 3], p[k])), unit(sub(p[(k + 2) % 3], p[k])));
            angle_sum[t[k]] += math::atan2(norm(cross(u, v)), dot(u, v));
            area_v[t[k]] += a / 3.0;
        }
    }
    (angle_sum, area_v)
}

fn region_from(mesh: &Mesh, x: &[[f64; 3]], lp: &[usize], angle_sum: &[f64], area_v: &[f64], mask: &[bool]) -> Region {
    let mut on_boundary = vec![false; mesh.n];
    for &v in lp {
        on_boundary[v] = true;
    }
    let (mut tot, mut ks, mut aw) = (0.0, Vec::new(), Vec::new());
    for v in 0..mesh.n {
        if on_boundary[v] || !mask[v] {
            continue;
        }
        let deficit = TAU - angle_sum[v];
        tot += deficit;
        ks.push(deficit / area_v[v].max(1e-300));
        aw.push(area_v[v]);
    }
    let wsum: f64 = aw.iter().sum::<f64>().max(1e-300);
    let kmean = ks.iter().zip(&aw).map(|(k, a)| k * a).sum::<f64>() / wsum;
    let ksd = math::sqrt(ks.iter().zip(&aw).map(|(k, a)| (k - kmean) * (k - kmean) * a).sum::<f64>() / wsum);
    let area = mesh
        .tris
        .iter()
        .filter(|t| t.iter().all(|&v| mask[v]))
        .map(|t| 0.5 * norm(cross(sub(x[t[1]], x[t[0]]), sub(x[t[2]], x[t[0]]))))
        .sum();
    Region { area, total_gaussian: tot, gaussian_mean: kmean, gaussian_sd: ksd, mean_curvature_abs: mean_curvature_abs(mesh, x, area_v, mask) }
}

/// Curvature over the vertices in `mask` (see `away_from_pins`).
pub fn measure_region(mesh: &Mesh, x: &[[f64; 3]], mask: &[bool]) -> Region {
    let (angle_sum, area_v) = vertex_angles(mesh, x);
    region_from(mesh, x, &boundary_loop(mesh), &angle_sum, &area_v, mask)
}

/// Turns of a curve across the petal: the signed turning of the polyline
/// `path` (vertex indices, e.g. one ring of the half-disc) projected onto
/// the plane perpendicular to `axis`, over 2 pi. A flat petal is 0, a
/// closed tube 1.
pub fn roll_turns(x: &[[f64; 3]], path: &[usize], axis: [f64; 3]) -> f64 {
    let a = unit(axis);
    let proj = |p: [f64; 3]| {
        let d = dot(p, a);
        [p[0] - d * a[0], p[1] - d * a[1], p[2] - d * a[2]]
    };
    let pts: Vec<[f64; 3]> = path.iter().map(|&v| proj(x[v])).collect();
    let mut turn = 0.0;
    for w in pts.windows(3) {
        let (u, v) = (sub(w[1], w[0]), sub(w[2], w[1]));
        let s = dot(cross(u, v), a);
        turn += math::atan2(s, dot(u, v));
    }
    (turn / TAU).abs()
}

/// Symmetric mean nearest-vertex distance between two point sets (brute
/// force; for sandbox-sized meshes).
pub fn surface_distance(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    let one = |p: &[[f64; 3]], q: &[[f64; 3]]| {
        p.iter().map(|x| q.iter().map(|y| norm(sub(*x, *y))).fold(f64::INFINITY, f64::min)).sum::<f64>() / p.len().max(1) as f64
    };
    0.5 * (one(a, b) + one(b, a))
}
