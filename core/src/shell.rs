//! Discrete elastic shell on any triangle mesh (Phase 0.1 of the petal plan).
//!
//! A thin sheet is described by what its tissue wants: a rest length per
//! edge (stretching) and a rest dihedral angle per interior edge (bending).
//! Both petal models being explored feed this: the bilayer branch samples
//! its growth fields on a mesh, the cell colony takes rest values from its
//! cells' tensors. Unlike the opening's grid bending (second differences on
//! a regular grid), nothing here assumes the mesh is a grid.
//!
//! ```text
//! E = sum_edges  1/2 k_e (|e| - L_e)^2
//!   + sum_hinges 1/2 k_h (theta_h - theta0_h)^2
//! ```
//!
//! `theta` is the signed dihedral angle across an interior edge (0 = flat),
//! positive when the sheet folds toward the side its normals point to. The
//! gradient is exact (checked by a finite-difference test). `weights` gives
//! the standard discrete-shell stiffnesses from thickness, so stretching
//! scales with h and bending with h^3, and both converge as the mesh is
//! refined.

use crate::math;
use std::collections::BTreeMap;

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

fn add_scaled(g: &mut [f64; 3], v: [f64; 3], s: f64) {
    g[0] += s * v[0];
    g[1] += s * v[1];
    g[2] += s * v[2];
}

/// An interior edge `v` (v[0] -> v[1] as it runs in the first triangle)
/// with the vertex opposite it in each of its two triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hinge {
    pub v: [usize; 2],
    /// Opposite vertex in the triangle that runs v[0] -> v[1].
    pub a: usize,
    /// Opposite vertex in the triangle that runs v[1] -> v[0].
    pub b: usize,
    /// The two triangles (a's, then b's).
    pub tris: [usize; 2],
}

/// Connectivity of a consistently oriented triangle mesh.
#[derive(Clone, Debug)]
pub struct Mesh {
    pub n: usize,
    pub tris: Vec<[usize; 3]>,
    /// Every edge once, (low, high) vertex index, sorted.
    pub edges: Vec<[usize; 2]>,
    /// Interior edges, in the order of `edges`.
    pub hinges: Vec<Hinge>,
}

impl Mesh {
    /// Builds edges and hinges. Triangles must be consistently oriented;
    /// an edge shared by more than two triangles is an error.
    pub fn new(n: usize, tris: Vec<[usize; 3]>) -> Result<Mesh, String> {
        // (low, high) -> [(tri, opposite, runs low -> high)]
        let mut map: BTreeMap<(usize, usize), Vec<(usize, usize, bool)>> = BTreeMap::new();
        for (t, tri) in tris.iter().enumerate() {
            for k in 0..3 {
                let (p, q, o) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                if p >= n || q >= n || o >= n {
                    return Err(format!("triangle {t} uses a vertex out of range"));
                }
                map.entry((p.min(q), p.max(q))).or_default().push((t, o, p < q));
            }
        }
        let mut edges = Vec::with_capacity(map.len());
        let mut hinges = Vec::new();
        for (&(lo, hi), uses) in &map {
            edges.push([lo, hi]);
            match uses.as_slice() {
                [_] => {}
                [x, y] => {
                    if x.2 == y.2 {
                        return Err(format!("edge ({lo}, {hi}): triangles {} and {} are oriented inconsistently", x.0, y.0));
                    }
                    let (f, s) = if x.2 { (x, y) } else { (y, x) };
                    hinges.push(Hinge { v: [lo, hi], a: f.1, b: s.1, tris: [f.0, s.0] });
                }
                _ => return Err(format!("edge ({lo}, {hi}) is shared by {} triangles", uses.len())),
            }
        }
        Ok(Mesh { n, tris, edges, hinges })
    }

    /// A regular grid of `nu` x `nv` vertices (index v * nu + u), each quad
    /// split along alternating diagonals so the mesh has no preferred
    /// direction.
    pub fn grid(nu: usize, nv: usize) -> Mesh {
        let mut tris = Vec::with_capacity(2 * (nu - 1) * (nv - 1));
        for v in 0..nv - 1 {
            for u in 0..nu - 1 {
                let (a, b, c, d) = (v * nu + u, v * nu + u + 1, (v + 1) * nu + u, (v + 1) * nu + u + 1);
                if (u + v) % 2 == 0 {
                    tris.push([a, b, d]);
                    tris.push([a, d, c]);
                } else {
                    tris.push([a, b, c]);
                    tris.push([b, d, c]);
                }
            }
        }
        Mesh::new(nu * nv, tris).expect("grid mesh is valid")
    }

    pub fn edge_lengths(&self, x: &[[f64; 3]]) -> Vec<f64> {
        self.edges.iter().map(|e| norm(sub(x[e[1]], x[e[0]]))).collect()
    }

    pub fn dihedrals(&self, x: &[[f64; 3]]) -> Vec<f64> {
        self.hinges.iter().map(|h| dihedral(x, h)).collect()
    }
}

/// Signed dihedral angle across a hinge (0 when flat).
pub fn dihedral(x: &[[f64; 3]], h: &Hinge) -> f64 {
    let (x0, x1, x2, x3) = (x[h.v[0]], x[h.v[1]], x[h.a], x[h.b]);
    let e = sub(x1, x0);
    let n1 = cross(e, sub(x2, x0));
    let n2 = cross(sub(x3, x0), e);
    let le = norm(e).max(1e-300);
    let s = dot(cross(n1, n2), e) / le;
    math::atan2(s, dot(n1, n2))
}

/// Gradient of `dihedral` with respect to (x0, x1, a, b).
fn dihedral_grad(x: &[[f64; 3]], h: &Hinge) -> [[f64; 3]; 4] {
    let (x0, x1, x2, x3) = (x[h.v[0]], x[h.v[1]], x[h.a], x[h.b]);
    let e = sub(x1, x0);
    let le2 = dot(e, e).max(1e-300);
    let le = math::sqrt(le2);
    let n1 = cross(e, sub(x2, x0));
    let n2 = cross(sub(x3, x0), e);
    let (m1, m2) = (dot(n1, n1).max(1e-300), dot(n2, n2).max(1e-300));
    // Moving an opposite vertex along its triangle's normal opens the hinge
    // at a rate of 1 / (its height over the edge).
    let mut g2 = [0.0; 3];
    let mut g3 = [0.0; 3];
    add_scaled(&mut g2, n1, -le / m1);
    add_scaled(&mut g3, n2, -le / m2);
    // The edge's vertices share the opposite vertices' terms by where those
    // project onto the edge (translation and rotation invariance).
    let l2 = dot(sub(x2, x0), e) / le2;
    let l3 = dot(sub(x3, x0), e) / le2;
    let mut g0 = [0.0; 3];
    let mut g1 = [0.0; 3];
    add_scaled(&mut g0, g2, -(1.0 - l2));
    add_scaled(&mut g0, g3, -(1.0 - l3));
    add_scaled(&mut g1, g2, -l2);
    add_scaled(&mut g1, g3, -l3);
    [g0, g1, g2, g3]
}

/// Rest state and stiffness of one sheet.
#[derive(Clone, Debug)]
pub struct Rest {
    /// Per edge, in the order of `Mesh::edges`.
    pub length: Vec<f64>,
    pub k_stretch: Vec<f64>,
    /// Per hinge, in the order of `Mesh::hinges`.
    pub angle: Vec<f64>,
    pub k_bend: Vec<f64>,
}

/// Triangle area from its three side lengths (Heron, stable form).
pub fn heron(a: f64, b: f64, c: f64) -> f64 {
    let mut s = [a, b, c];
    s.sort_by(|p, q| q.partial_cmp(p).unwrap());
    let (a, b, c) = (s[0], s[1], s[2]);
    let p = (a + (b + c)) * (c - (a - b)) * (c + (a - b)) * (a + (b - c));
    0.25 * math::sqrt(p.max(0.0))
}

/// Discrete-shell stiffnesses from rest lengths and a thickness per vertex.
///
/// With Young's modulus scaled to 1: an edge's stretching stiffness is
/// h * (its share of rest area) / L^2, and a hinge's bending stiffness is
/// (h^3 / 12) * 3 L^2 / (rest area of its two triangles), the usual
/// discrete-shell weights. Both depend only on rest quantities, so the
/// energy's gradient needs no extra terms, and both are consistent as the
/// mesh is refined.
pub fn weights(mesh: &Mesh, length: &[f64], thick: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let index: BTreeMap<(usize, usize), usize> = mesh.edges.iter().enumerate().map(|(i, e)| ((e[0], e[1]), i)).collect();
    let el = |p: usize, q: usize| length[index[&(p.min(q), p.max(q))]];
    let area: Vec<f64> = mesh.tris.iter().map(|t| heron(el(t[0], t[1]), el(t[1], t[2]), el(t[2], t[0]))).collect();
    let mut share = vec![0.0; mesh.edges.len()];
    for (t, tri) in mesh.tris.iter().enumerate() {
        for k in 0..3 {
            let (p, q) = (tri[k], tri[(k + 1) % 3]);
            share[index[&(p.min(q), p.max(q))]] += area[t] / 3.0;
        }
    }
    let k_stretch = mesh
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let h = 0.5 * (thick[e[0]] + thick[e[1]]);
            h * share[i] / (length[i] * length[i]).max(1e-300)
        })
        .collect();
    let k_bend = mesh
        .hinges
        .iter()
        .map(|hg| {
            let h = 0.5 * (thick[hg.v[0]] + thick[hg.v[1]]);
            let l = el(hg.v[0], hg.v[1]);
            let a = (area[hg.tris[0]] + area[hg.tris[1]]).max(1e-300);
            h * h * h / 12.0 * 3.0 * l * l / a
        })
        .collect();
    (k_stretch, k_bend)
}

/// Energy and its gradient (added into `grad`, which is not cleared).
pub fn energy(mesh: &Mesh, rest: &Rest, x: &[[f64; 3]], grad: &mut [[f64; 3]]) -> f64 {
    let mut e_total = 0.0;
    for (i, e) in mesh.edges.iter().enumerate() {
        let d = sub(x[e[1]], x[e[0]]);
        let l = norm(d).max(1e-300);
        let r = l - rest.length[i];
        let k = rest.k_stretch[i];
        e_total += 0.5 * k * r * r;
        let s = k * r / l;
        add_scaled(&mut grad[e[1]], d, s);
        add_scaled(&mut grad[e[0]], d, -s);
    }
    for (i, h) in mesh.hinges.iter().enumerate() {
        let r = dihedral(x, h) - rest.angle[i];
        let k = rest.k_bend[i];
        e_total += 0.5 * k * r * r;
        let g = dihedral_grad(x, h);
        for (j, &vtx) in [h.v[0], h.v[1], h.a, h.b].iter().enumerate() {
            add_scaled(&mut grad[vtx], g[j], k * r);
        }
    }
    e_total
}

/// FIRE minimisation of `energy` with the vertices in `pinned` held fixed.
/// Returns the final energy.
pub fn relax(mesh: &Mesh, rest: &Rest, x: &mut [[f64; 3]], pinned: &[bool], iterations: usize, dt_max: f64) -> f64 {
    let n = x.len();
    let mut vel = vec![[0.0; 3]; n];
    let mut grad = vec![[0.0; 3]; n];
    let (mut dt, mut alpha, mut since_neg) = (0.1 * dt_max, 0.1, 0usize);
    let mut e = 0.0;
    for _ in 0..iterations {
        grad.iter_mut().for_each(|g| *g = [0.0; 3]);
        e = energy(mesh, rest, x, &mut grad);
        let mut p = 0.0;
        let (mut vn, mut fn_) = (0.0, 0.0);
        for i in 0..n {
            if pinned.get(i).copied().unwrap_or(false) {
                continue;
            }
            let f = [-grad[i][0], -grad[i][1], -grad[i][2]];
            p += dot(f, vel[i]);
            vn += dot(vel[i], vel[i]);
            fn_ += dot(f, f);
        }
        let (vn, fn_) = (math::sqrt(vn), math::sqrt(fn_).max(1e-300));
        if p > 0.0 {
            for i in 0..n {
                for c in 0..3 {
                    vel[i][c] = (1.0 - alpha) * vel[i][c] - alpha * grad[i][c] * vn / fn_;
                }
            }
            since_neg += 1;
            if since_neg > 5 {
                dt = (dt * 1.1).min(dt_max);
                alpha *= 0.99;
            }
        } else {
            vel.iter_mut().for_each(|v| *v = [0.0; 3]);
            dt *= 0.5;
            alpha = 0.1;
            since_neg = 0;
        }
        for i in 0..n {
            if pinned.get(i).copied().unwrap_or(false) {
                continue;
            }
            for c in 0..3 {
                vel[i][c] -= dt * grad[i][c];
                x[i][c] += dt * vel[i][c];
            }
        }
    }
    e
}
