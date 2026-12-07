//! A2: from the two faces' growth to the shell's rest state.
//!
//! Same conversion as the common currency (`petal::rest_from_fields`), with
//! L+ and L- the faces' log-growth tensors and h the thickness:
//!
//! - rest metric `a = exp(L+ + L-)`, the faces' mean log-growth;
//! - rest curvature `b = (exp(2 L-) - exp(2 L+)) / (2 h)`, the faces' metric
//!   difference over thickness: the face that grew more ends up convex.
//!
//! What the bilayer adds is where the fields are read. They are smooth
//! functions on the half-disc, not per-vertex numbers, so:
//!
//! - a **rest length** is the edge's length in the rest metric integrated
//!   along the edge (three-point Gauss quadrature), not the metric at its
//!   ends averaged;
//! - a **rest dihedral** places the hinge's four vertices on the osculating
//!   quadric of the forms read at the edge's midpoint;
//! - a vertex's **thickness** is read at the vertex.
//!
//! `rest_from_samples` does the conversion from field values at those
//! points, whatever produced them: a coefficient vector through a
//! `MeshTable`, or an analytic function in tests (`rest_from_fn`).

use super::basis::{gauss_legendre, EDGE_GAUSS};
use crate::math;
use crate::petal::Sym2;
use crate::primordium::HalfDisc;
use crate::shell::{self, Rest};

/// The faces' state at one point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub upper: Sym2,
    pub lower: Sym2,
    pub thick: f64,
}

pub fn add(a: Sym2, b: Sym2) -> Sym2 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale(t: Sym2, s: f64) -> Sym2 {
    [t[0] * s, t[1] * s, t[2] * s]
}

fn quad(t: Sym2, v: [f64; 2]) -> f64 {
    t[0] * v[0] * v[0] + 2.0 * t[1] * v[0] * v[1] + t[2] * v[1] * v[1]
}

/// Eigenvalues (larger first) and the unit eigenvector of the larger.
pub fn eig(t: Sym2) -> (f64, f64, [f64; 2]) {
    let (a, b, d) = (t[0], t[1], t[2]);
    let m = 0.5 * (a + d);
    let r = math::sqrt(0.25 * (a - d) * (a - d) + b * b);
    let ang = 0.5 * math::atan2(2.0 * b, a - d);
    (m + r, m - r, [math::cos(ang), math::sin(ang)])
}

/// Apply `f` to the eigenvalues of a symmetric 2x2 tensor.
pub fn map_sym(t: Sym2, f: impl Fn(f64) -> f64) -> Sym2 {
    let (l1, l2, e) = eig(t);
    let (f1, f2) = (f(l1), f(l2));
    // f2 I + (f1 - f2) e e^T
    [f2 + (f1 - f2) * e[0] * e[0], (f1 - f2) * e[0] * e[1], f2 + (f1 - f2) * e[1] * e[1]]
}

pub fn exp_sym(t: Sym2) -> Sym2 {
    map_sym(t, math::exp)
}

pub fn log_sym(t: Sym2) -> Sym2 {
    map_sym(t, |x| math::ln(x.max(1e-300)))
}

/// Rest metric and rest curvature from the faces at one point.
pub fn forms(s: &Sample) -> (Sym2, Sym2) {
    let a = exp_sym(add(s.upper, s.lower));
    let (ap, am) = (exp_sym(scale(s.upper, 2.0)), exp_sym(scale(s.lower, 2.0)));
    let h = s.thick.max(1e-12);
    (a, scale(add(am, scale(ap, -1.0)), 0.5 / h))
}

/// Rest state from samples at the half-disc's vertices, at `EDGE_GAUSS`
/// Gauss points along each edge (edge-major) and at each edge's midpoint.
pub fn rest_from_samples(hd: &HalfDisc, vertex: &[Sample], gauss: &[Sample], mid: &[Sample]) -> Rest {
    let mesh = &hd.mesh;
    let nodes = gauss_legendre(EDGE_GAUSS);
    let p2 = |v: usize| [hd.pos[v][0], hd.pos[v][1]];
    let length: Vec<f64> = mesh
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let d = [p2(e[1])[0] - p2(e[0])[0], p2(e[1])[1] - p2(e[0])[1]];
            nodes
                .iter()
                .enumerate()
                .map(|(g, &(_, w))| {
                    let s = &gauss[i * EDGE_GAUSS + g];
                    w * math::sqrt(quad(exp_sym(add(s.upper, s.lower)), d))
                })
                .sum()
        })
        .collect();
    // Rest dihedral: the hinge's four vertices on the osculating quadric at
    // the edge's midpoint m, in a chart isometric there:
    // (S (p - m), 1/2 (p - m)^T b (p - m)), S = exp((L+ + L-) / 2).
    let mut local = vec![[0.0; 3]; mesh.n];
    let angle: Vec<f64> = mesh
        .hinges
        .iter()
        .map(|h| {
            let e = mesh.edges.binary_search(&h.v).expect("hinge is an edge");
            let s = &mid[e];
            let (_, b) = forms(s);
            let sq = exp_sym(scale(add(s.upper, s.lower), 0.5));
            let m = [0.5 * (p2(h.v[0])[0] + p2(h.v[1])[0]), 0.5 * (p2(h.v[0])[1] + p2(h.v[1])[1])];
            for v in [h.v[0], h.v[1], h.a, h.b] {
                let d = [p2(v)[0] - m[0], p2(v)[1] - m[1]];
                local[v] = [sq[0] * d[0] + sq[1] * d[1], sq[1] * d[0] + sq[2] * d[1], 0.5 * quad(b, d)];
            }
            shell::dihedral(&local, h)
        })
        .collect();
    let thick: Vec<f64> = vertex.iter().map(|s| s.thick).collect();
    let (k_stretch, k_bend) = shell::weights(mesh, &length, &thick);
    Rest { length, k_stretch, angle, k_bend }
}

/// The points `rest_from_samples` reads, in plane coordinates: vertices,
/// edge Gauss points, edge midpoints.
pub fn sample_points(hd: &HalfDisc) -> (Vec<[f64; 2]>, Vec<[f64; 2]>, Vec<[f64; 2]>) {
    let p2 = |v: usize| [hd.pos[v][0], hd.pos[v][1]];
    let nodes = gauss_legendre(EDGE_GAUSS);
    let vertex: Vec<[f64; 2]> = (0..hd.mesh.n).map(p2).collect();
    let mut gauss = Vec::with_capacity(hd.mesh.edges.len() * EDGE_GAUSS);
    let mut mid = Vec::with_capacity(hd.mesh.edges.len());
    for e in &hd.mesh.edges {
        let (a, b) = (p2(e[0]), p2(e[1]));
        for &(s, _) in &nodes {
            gauss.push([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]);
        }
        mid.push([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]);
    }
    (vertex, gauss, mid)
}

/// Rest state of faces given as a function of plane position.
pub fn rest_from_fn(hd: &HalfDisc, f: impl Fn([f64; 2]) -> Sample) -> Rest {
    let (v, g, m) = sample_points(hd);
    let s = |p: &Vec<[f64; 2]>| p.iter().map(|&q| f(q)).collect::<Vec<_>>();
    rest_from_samples(hd, &s(&v), &s(&g), &s(&m))
}

/// Faces that grow a given surface exactly (up to O(h^2)): for a rest
/// metric `a` and curvature `b` at a point, `L+ = log(a - h b) / 2` and
/// `L- = log(a + h b) / 2`, so `exp(2L-) - exp(2L+) = 2 h b` exactly and
/// `exp(L+ + L-) = a + O(h^2 b^2)`.
pub fn faces_for(a: Sym2, b: Sym2, h: f64) -> Sample {
    Sample {
        upper: scale(log_sym(add(a, scale(b, -h))), 0.5),
        lower: scale(log_sym(add(a, scale(b, h))), 0.5),
        thick: h,
    }
}

/// First and second fundamental forms of the graph z = f(x, y) at a point,
/// from its gradient (fx, fy) and Hessian (fxx, fxy, fyy), with the normal
/// that points to +z.
pub fn graph_forms(g: [f64; 2], hess: Sym2) -> (Sym2, Sym2) {
    let a = [1.0 + g[0] * g[0], g[0] * g[1], 1.0 + g[1] * g[1]];
    let w = math::sqrt(1.0 + g[0] * g[0] + g[1] * g[1]);
    (a, scale(hess, 1.0 / w))
}
