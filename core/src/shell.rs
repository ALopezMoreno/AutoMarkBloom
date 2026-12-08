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
//!   + sum_hinges 1/2 k_e L_e^2 max(0, |theta_h| - FOLD_LIMIT)^2
//!   + sum_tris   1/2 k_t max(0, 1 - A_t / (COLLAPSE_LIMIT A0_t))^2
//! ```
//!
//! The last two terms are guards that are zero in any reasonable shape:
//! they stop neighbouring triangles folding through each other and a
//! triangle squashing flat, the two ways the plain energy has to stall a
//! solver on a tightly creased sheet.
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
    /// Per triangle, its edges' indices (edge k runs from corner k to k+1).
    pub tri_edges: Vec<[usize; 3]>,
    /// Per hinge, the index of its edge.
    pub hinge_edge: Vec<usize>,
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
        let index: BTreeMap<[usize; 2], usize> = edges.iter().enumerate().map(|(i, e)| (*e, i)).collect();
        let tri_edges = tris
            .iter()
            .map(|t| {
                [0, 1, 2].map(|k| {
                    let (p, q) = (t[k], t[(k + 1) % 3]);
                    index[&[p.min(q), p.max(q)]]
                })
            })
            .collect();
        let hinge_edge = hinges.iter().map(|h| index[&h.v]).collect();
        Ok(Mesh { n, tris, edges, hinges, tri_edges, hinge_edge })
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
        let th = dihedral(x, h);
        let r = th - rest.angle[i];
        let k = rest.k_bend[i];
        e_total += 0.5 * k * r * r;
        // Fold-through guard: past FOLD_LIMIT the hinge is held by a stiff
        // quadratic wall, as stiff as stretching its edge by its own length
        // per radian, so two neighbouring triangles never fold flat onto or
        // through each other (self-contact skips them).
        let over = th.abs() - FOLD_LIMIT;
        let mut s = k * r;
        if over > 0.0 {
            let ei = mesh.hinge_edge[i];
            let kg = rest.k_stretch[ei] * rest.length[ei] * rest.length[ei];
            e_total += 0.5 * kg * over * over;
            s += kg * over * th.signum();
        }
        let g = dihedral_grad(x, h);
        for (j, &vtx) in [h.v[0], h.v[1], h.a, h.b].iter().enumerate() {
            add_scaled(&mut grad[vtx], g[j], s);
        }
    }
    e_total + collapse_guard(mesh, rest, x, grad)
}

/// Collapse guard: edge springs alone let a triangle squash flat (its
/// three vertices in a line) at little cost, and at zero area its normal,
/// and so every hinge's angle, is undefined. Below COLLAPSE_LIMIT of its
/// rest area a triangle is pushed back open by 1/2 k (1 - A / (c A0))^2
/// with k its edges' stretching stiffness times their squared rest length.
fn collapse_guard(mesh: &Mesh, rest: &Rest, x: &[[f64; 3]], grad: &mut [[f64; 3]]) -> f64 {
    let mut e_total = 0.0;
    for (t, &ids) in mesh.tris.iter().zip(&mesh.tri_edges) {
        let a0 = heron(rest.length[ids[0]], rest.length[ids[1]], rest.length[ids[2]]);
        if a0 <= 0.0 {
            continue;
        }
        let (p0, p1, p2) = (x[t[0]], x[t[1]], x[t[2]]);
        let n = cross(sub(p1, p0), sub(p2, p0));
        let a = 0.5 * norm(n);
        let floor = COLLAPSE_LIMIT * a0;
        if a >= floor {
            continue;
        }
        let k: f64 = ids.iter().map(|&i| rest.k_stretch[i] * rest.length[i] * rest.length[i]).sum::<f64>() / 3.0;
        let r = 1.0 - a / floor;
        e_total += 0.5 * k * r * r;
        // dA/dx_i = 1/2 nhat x (x_{i+2} - x_{i+1}); dE/dA = -k r / floor.
        let ln = norm(n).max(1e-300);
        let nh = [n[0] / ln, n[1] / ln, n[2] / ln];
        let ps = [p0, p1, p2];
        for i in 0..3 {
            let da = cross(nh, sub(ps[(i + 2) % 3], ps[(i + 1) % 3]));
            add_scaled(&mut grad[t[i]], da, -0.5 * k * r / floor);
        }
    }
    e_total
}

/// Fraction of its rest area below which `energy` holds a triangle open.
pub const COLLAPSE_LIMIT: f64 = 0.2;

/// Dihedral angle beyond which `energy` adds the fold-through guard: 0.8 pi
/// (144 degrees). The plain hinge energy wraps at +-pi, so a hinge that
/// folds flat jumps to the other side and the solver stalls; real tissue
/// of finite thickness can't fold that far between neighbouring cells.
pub const FOLD_LIMIT: f64 = 0.8 * std::f64::consts::PI;

/// FIRE minimisation of `energy` with the vertices in `pinned` held fixed.
/// Returns the final energy.
pub fn relax(mesh: &Mesh, rest: &Rest, x: &mut [[f64; 3]], pinned: &[bool], iterations: usize, dt_max: f64) -> f64 {
    fire(x, pinned, iterations, dt_max, |x, g| energy(mesh, rest, x, g))
}

/// A petal touching itself: vertex-triangle repulsion within one sheet.
///
/// A vertex closer than `gap` (the sheet's thickness) to a triangle of the
/// same sheet is pushed off with `1/2 k (gap - d)^2`. Triangles near the
/// vertex along the sheet (any of their vertices within `rings` edges of it)
/// are skipped: they touch it by construction. The gradient is exact: the
/// vertex moves along the separation, and the triangle's vertices take the
/// opposite force by the closest point's barycentric weights.
#[derive(Clone, Debug)]
pub struct SelfContact {
    pub gap: f64,
    pub k: f64,
    /// Per vertex, the sorted triangles it must ignore.
    skip: Vec<Vec<usize>>,
    cands: Vec<(usize, usize)>,
    /// Positions at the last rebuild.
    anchor: Vec<[f64; 3]>,
    /// How many times the candidate list has been rebuilt.
    pub rebuilds: usize,
}

impl SelfContact {
    pub fn new(mesh: &Mesh, gap: f64, k: f64, rings: usize) -> SelfContact {
        let mut nbr = vec![Vec::new(); mesh.n];
        for e in &mesh.edges {
            nbr[e[0]].push(e[1]);
            nbr[e[1]].push(e[0]);
        }
        let mut tris_of = vec![Vec::new(); mesh.n];
        for (t, tri) in mesh.tris.iter().enumerate() {
            for &v in tri {
                tris_of[v].push(t);
            }
        }
        let mut skip = Vec::with_capacity(mesh.n);
        for v in 0..mesh.n {
            let mut near = vec![v];
            let mut frontier = vec![v];
            for _ in 0..rings {
                let mut next = Vec::new();
                for &f in &frontier {
                    for &g in &nbr[f] {
                        if !near.contains(&g) {
                            near.push(g);
                            next.push(g);
                        }
                    }
                }
                frontier = next;
            }
            let mut ts: Vec<usize> = near.iter().flat_map(|&u| tris_of[u].iter().copied()).collect();
            ts.sort_unstable();
            ts.dedup();
            skip.push(ts);
        }
        SelfContact { gap, k, skip, cands: Vec::new(), anchor: Vec::new(), rebuilds: 0 }
    }

    /// Vertex-triangle pairs within `reach` (by bounding boxes), from a
    /// uniform grid keyed in a BTreeMap so the order never depends on hashing.
    pub fn rebuild(&mut self, mesh: &Mesh, x: &[[f64; 3]], reach: f64) {
        let cell = reach.max(1e-9);
        let key = |p: [f64; 3]| -> [i64; 3] { [0, 1, 2].map(|c| math::floor(p[c] / cell) as i64) };
        let mut grid: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
        for (t, tri) in mesh.tris.iter().enumerate() {
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for &v in tri {
                for c in 0..3 {
                    lo[c] = lo[c].min(x[v][c]);
                    hi[c] = hi[c].max(x[v][c]);
                }
            }
            let (a, b) = (key(lo), key(hi));
            for i in a[0]..=b[0] {
                for j in a[1]..=b[1] {
                    for k in a[2]..=b[2] {
                        grid.entry([i, j, k]).or_default().push(t);
                    }
                }
            }
        }
        self.cands.clear();
        self.anchor = x.to_vec();
        self.rebuilds += 1;
        for (v, p) in x.iter().enumerate() {
            let c = key(*p);
            let mut found = Vec::new();
            for i in -1..=1 {
                for j in -1..=1 {
                    for k in -1..=1 {
                        if let Some(ts) = grid.get(&[c[0] + i, c[1] + j, c[2] + k]) {
                            found.extend(ts.iter().copied().filter(|t| self.skip[v].binary_search(t).is_err()));
                        }
                    }
                }
            }
            found.sort_unstable();
            found.dedup();
            self.cands.extend(found.into_iter().map(|t| (v, t)));
        }
    }

    /// Energy and gradient (added into `grad`). Candidates reach three gaps
    /// out and are rebuilt only once some vertex has moved half a gap since
    /// the last rebuild: until then no pair outside the list can have come
    /// within a gap (each side moved less than half a gap, and the list
    /// reaches a whole gap beyond the 2-gap bounding-box margin), so the
    /// energy is exact without rebuilding every step.
    pub fn energy(&mut self, mesh: &Mesh, x: &[[f64; 3]], grad: &mut [[f64; 3]]) -> f64 {
        let limit = 0.25 * self.gap * self.gap;
        let moved = self.anchor.len() != x.len()
            || x.iter().zip(&self.anchor).any(|(p, a)| {
                let d = sub(*p, *a);
                dot(d, d) > limit
            });
        if moved {
            self.rebuild(mesh, x, 3.0 * self.gap);
        }
        self.energy_fixed(mesh, x, grad)
    }

    /// Energy over the current candidates only (no rebuild).
    pub fn energy_fixed(&self, mesh: &Mesh, x: &[[f64; 3]], grad: &mut [[f64; 3]]) -> f64 {
        let mut e = 0.0;
        for &(v, t) in &self.cands {
            let tri = mesh.tris[t];
            let (a, b, c) = (x[tri[0]], x[tri[1]], x[tri[2]]);
            let w = crate::energy::closest_on_triangle(x[v], a, b, c);
            let q = [0, 1, 2].map(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i]);
            let d_vec = sub(x[v], q);
            let d = norm(d_vec);
            if d >= self.gap || d < 1e-300 {
                continue;
            }
            let r = self.gap - d;
            e += 0.5 * self.k * r * r;
            let s = -self.k * r / d;
            add_scaled(&mut grad[v], d_vec, s);
            for k in 0..3 {
                add_scaled(&mut grad[tri[k]], d_vec, -s * w[k]);
            }
        }
        e
    }
}

/// FIRE minimisation of any energy `f(x, grad) -> E` (grad arrives cleared),
/// with `pinned` vertices held fixed. Returns the final energy.
pub fn fire<F: FnMut(&[[f64; 3]], &mut [[f64; 3]]) -> f64>(x: &mut [[f64; 3]], pinned: &[bool], iterations: usize, dt_max: f64, f: F) -> f64 {
    fire_until(x, pinned, iterations, dt_max, 0.0, f).0
}

/// As `fire`, but stops early once the largest force on a free vertex is
/// below `ftol`. Returns the final energy and the iterations used.
pub fn fire_until<F: FnMut(&[[f64; 3]], &mut [[f64; 3]]) -> f64>(
    x: &mut [[f64; 3]],
    pinned: &[bool],
    iterations: usize,
    dt_max: f64,
    ftol: f64,
    mut f: F,
) -> (f64, usize) {
    let n = x.len();
    let mut vel = vec![[0.0; 3]; n];
    let mut grad = vec![[0.0; 3]; n];
    let (mut dt, mut alpha, mut since_neg) = (0.1 * dt_max, 0.1, 0usize);
    let mut e = 0.0;
    let free = |i: usize| !pinned.get(i).copied().unwrap_or(false);
    for it in 0..iterations {
        grad.iter_mut().for_each(|g| *g = [0.0; 3]);
        e = f(x, &mut grad);
        let (mut p, mut vn, mut fn_, mut fmax) = (0.0, 0.0, 0.0, 0.0f64);
        for i in (0..n).filter(|&i| free(i)) {
            let g = grad[i];
            p -= dot(g, vel[i]);
            vn += dot(vel[i], vel[i]);
            fn_ += dot(g, g);
            fmax = fmax.max(dot(g, g));
        }
        if math::sqrt(fmax) < ftol {
            return (e, it);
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
        for i in (0..n).filter(|&i| free(i)) {
            for c in 0..3 {
                vel[i][c] -= dt * grad[i][c];
                x[i][c] += dt * vel[i][c];
            }
        }
    }
    (e, iterations)
}

/// A FIRE time step that is stable for the stiffest vertex of `rest`:
/// 1 / sqrt(largest sum of stretching stiffness around one vertex). Time
/// steps for this energy depend strongly on thickness and resolution, so
/// callers should derive them from the rest state rather than fix them.
pub fn stable_dt(mesh: &Mesh, rest: &Rest) -> f64 {
    let mut s = vec![0.0; mesh.n];
    for (i, e) in mesh.edges.iter().enumerate() {
        s[e[0]] += rest.k_stretch[i];
        s[e[1]] += rest.k_stretch[i];
    }
    1.0 / math::sqrt(s.iter().cloned().fold(1e-300, f64::max))
}
