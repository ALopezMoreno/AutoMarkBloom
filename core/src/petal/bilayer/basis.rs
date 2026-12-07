//! A1: the spectral basis of the bilayer branch.
//!
//! Every field on a petal (each face's log-growth tensor components, the
//! log-thickness, their rates) is a coefficient vector in one basis: the
//! Laplacian eigenmodes of the reference half-disc with free (Neumann)
//! edges. In the half-disc's polar coordinates, with phi = psi + pi/2 the
//! angle from one end of the attachment edge (0 to pi), they are exact:
//!
//! ```text
//! phi_mk(r, phi) = N_mk J_m(lambda_mk r) cos(m phi),   J_m'(lambda_mk) = 0
//! ```
//!
//! with eigenvalue lambda_mk^2 of -Laplacian, `N_mk` making each mode unit
//! in L2 over the half-disc (area pi/2). `cos(m phi)` has zero slope on the
//! attachment edge and `J_m'(lambda) = 0` gives zero slope at the margin,
//! so no edge is forced to any value. The modes are sorted by eigenvalue:
//! **complexity** is how many are kept, and a lower complexity is always a
//! prefix of a higher one, so coefficients carry across resolutions.
//!
//! **Matérn sampling.** A Gaussian field with patch size `patch` (a length
//! in primordium radii) and smoothness `nu` puts variance
//! `(kappa^2 + lambda^2)^-(nu + 1)` on each mode, with `kappa = sqrt(2 nu)
//! / patch`: the Matérn spectral density. The scale comes from the
//! two-term Weyl law for the half-disc's modes rather than from the modes
//! kept, so the mean pointwise variance tends to `sigma^2` as complexity
//! grows and adding modes only adds detail below the patch size. Draws are in mode order, so a sample at a lower
//! complexity is the prefix of the same seed's sample at a higher one.
//!
//! **Tables.** Evaluating Bessel functions is the only costly part, so a
//! basis is tabulated once per (mesh rings, complexity) on every point the
//! mechanics reads (`MeshTable`) and on a polar quadrature grid for
//! projecting functions (`Quadrature`), and the tables are shared by every
//! petal through a process-wide cache.

use crate::math;
use crate::primordium::{half_disc, HalfDisc};
use crate::rng::Pcg32;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, Mutex, OnceLock};

/// Area of the reference half-disc.
pub const AREA: f64 = FRAC_PI_2;

/// One eigenmode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    /// Angular order.
    pub m: usize,
    /// Square root of the eigenvalue of -Laplacian.
    pub lambda: f64,
    /// L2 normalisation over the half-disc.
    pub norm: f64,
}

impl Mode {
    /// Value at polar (r, psi) of the half-disc (psi = 0 up the petal).
    pub fn at(&self, r: f64, psi: f64) -> f64 {
        let phi = psi + FRAC_PI_2;
        self.norm * bessel(self.m, self.lambda * r) * math::cos(self.m as f64 * phi)
    }
}

fn bessel(m: usize, x: f64) -> f64 {
    libm::jn(m as i32, x)
}

/// d/dx J_m(x).
fn bessel_d(m: usize, x: f64) -> f64 {
    if m == 0 {
        -libm::j1(x)
    } else {
        0.5 * (bessel(m - 1, x) - bessel(m + 1, x))
    }
}

/// Zeros of J_m' in (0, upto], in order (m = 0 starts with the constant mode,
/// lambda = 0, which is listed separately).
fn neumann_zeros(m: usize, upto: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let step = 0.05;
    // J_m' keeps its sign on (0, m) for m >= 1 (first zero is above m).
    let mut a = if m == 0 { 0.5 } else { m as f64 * 0.9 + 0.05 };
    let mut fa = bessel_d(m, a);
    while a < upto {
        let b = a + step;
        let fb = bessel_d(m, b);
        if fa == 0.0 || fa.signum() != fb.signum() {
            let (mut lo, mut hi, mut flo) = (a, b, fa);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let fm = bessel_d(m, mid);
                if flo.signum() == fm.signum() && fm != 0.0 {
                    lo = mid;
                    flo = fm;
                } else {
                    hi = mid;
                }
            }
            let z = 0.5 * (lo + hi);
            if z <= upto {
                out.push(z);
            }
        }
        a = b;
        fa = fb;
    }
    out
}

/// The first `complexity` modes, by eigenvalue (ties by angular order).
pub fn modes(complexity: usize) -> Vec<Mode> {
    let want = complexity.max(1);
    let mut upto = 8.0;
    loop {
        let mut all: Vec<(f64, usize)> = vec![(0.0, 0)];
        let mut m = 0;
        // Every m whose first Neumann zero (> m) can be below `upto`.
        while (m as f64) < upto + 1.0 {
            for z in neumann_zeros(m, upto) {
                all.push((z, m));
            }
            m += 1;
        }
        all.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
        if all.len() >= want + 4 {
            return all
                .into_iter()
                .take(want)
                .map(|(lambda, m)| {
                    // Radial integral of J_m(lambda r)^2 r over [0, 1].
                    let radial = if lambda == 0.0 {
                        0.5
                    } else {
                        0.5 * (1.0 - (m * m) as f64 / (lambda * lambda)) * bessel(m, lambda) * bessel(m, lambda)
                    };
                    let angular = if m == 0 { PI } else { FRAC_PI_2 };
                    Mode {
                        m,
                        lambda,
                        norm: 1.0 / math::sqrt(radial * angular),
                    }
                })
                .collect();
        }
        upto *= 1.5;
    }
}

/// The modes kept at one complexity.
#[derive(Clone, Debug)]
pub struct Basis {
    pub modes: Vec<Mode>,
}

impl Basis {
    pub fn len(&self) -> usize {
        self.modes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.modes.is_empty()
    }
    /// All modes at polar (r, psi).
    pub fn at(&self, r: f64, psi: f64) -> Vec<f64> {
        self.modes.iter().map(|m| m.at(r, psi)).collect()
    }
    /// The constant mode's value (mode 0): adding `c / constant()` to its
    /// coefficient adds `c` everywhere.
    pub fn constant(&self) -> f64 {
        self.modes[0].norm
    }
}

/// Matérn field statistics.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Matern {
    /// Pointwise standard deviation (as complexity grows).
    pub sigma: f64,
    /// Patch size, in primordium radii.
    pub patch: f64,
    /// Smoothness (1/2 exponential, larger smoother).
    #[serde(default = "default_nu")]
    pub nu: f64,
}

fn default_nu() -> f64 {
    1.5
}

impl Matern {
    /// Variance of each mode's coefficient.
    pub fn variances(&self, basis: &Basis) -> Vec<f64> {
        let nu = self.nu.max(1e-3);
        let kappa = math::sqrt(2.0 * nu) / self.patch.max(1e-9);
        // Sum of the spectral weights over all modes, from the two-term
        // Weyl law for Neumann modes, N(mu) = A mu / 4 pi + P sqrt(mu) / 4 pi
        // (P the perimeter): the area term and the edge term (the free edges
        // reflect the field, which raises its variance near them).
        let perimeter = PI + 2.0;
        let beta = libm::tgamma(0.5) * libm::tgamma(nu + 0.5) / libm::tgamma(nu + 1.0);
        let total = AREA / (4.0 * PI) * math::pow(kappa, -2.0 * nu) / nu + perimeter / (8.0 * PI) * math::pow(kappa, -2.0 * nu - 1.0) * beta;
        let scale = self.sigma * self.sigma * AREA / total;
        basis.modes.iter().map(|m| scale * math::pow(kappa * kappa + m.lambda * m.lambda, -(nu + 1.0))).collect()
    }

    /// One field's coefficients, drawn in mode order.
    pub fn sample(&self, basis: &Basis, rng: &mut Pcg32) -> Vec<f64> {
        self.variances(basis).iter().map(|v| math::sqrt(*v) * rng.normal()).collect()
    }
}

/// Gauss-Legendre nodes and weights on [0, 1].
pub fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // Newton from the Chebyshev guess.
        let mut x = math::cos(PI * (i as f64 + 0.75) / (n as f64 + 0.5));
        let mut dp = 1.0;
        for _ in 0..100 {
            let (mut p0, mut p1) = (1.0, x);
            for k in 2..=n {
                let p2 = ((2 * k - 1) as f64 * x * p1 - (k - 1) as f64 * p0) / k as f64;
                p0 = p1;
                p1 = p2;
            }
            let pn = if n == 0 {
                1.0
            } else if n == 1 {
                x
            } else {
                p1
            };
            let pm = if n == 1 { 1.0 } else { p0 };
            dp = n as f64 * (x * pn - pm) / (x * x - 1.0);
            let dx = pn / dp;
            x -= dx;
            if dx.abs() < 1e-15 {
                break;
            }
        }
        let w = 2.0 / ((1.0 - x * x) * dp * dp);
        out.push((0.5 * (1.0 - x), 0.5 * w));
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}

/// A polar quadrature grid on the half-disc with the basis tabulated on
/// it: projects any function onto the basis.
pub struct Quadrature {
    /// (r, psi, weight) per node; weights sum to the half-disc's area.
    pub nodes: Vec<(f64, f64, f64)>,
    /// Node-major basis values (node * K + k).
    pub values: Vec<f64>,
    pub k: usize,
}

impl Quadrature {
    fn new(basis: &Basis) -> Quadrature {
        // Exact for the angular orders and radial degrees a basis of a few
        // hundred modes reaches.
        let mmax = basis.modes.iter().map(|m| m.m).max().unwrap_or(0);
        let lmax = basis.modes.iter().map(|m| m.lambda).fold(0.0, f64::max);
        let nr = ((lmax * 1.2) as usize + 24).max(32);
        let nphi = (4 * mmax + 32).max(64);
        let mut nodes = Vec::with_capacity(nr * nphi);
        for &(r, w) in &gauss_legendre(nr) {
            for j in 0..nphi {
                let psi = -FRAC_PI_2 + PI * (j as f64 + 0.5) / nphi as f64;
                nodes.push((r, psi, w * r * PI / nphi as f64));
            }
        }
        let k = basis.len();
        let mut values = Vec::with_capacity(nodes.len() * k);
        for &(r, psi, _) in &nodes {
            values.extend(basis.at(r, psi));
        }
        Quadrature { nodes, values, k }
    }

    /// L2 projection of `f(r, psi)` onto the basis.
    pub fn project(&self, f: impl Fn(f64, f64) -> f64) -> Vec<f64> {
        let mut c = vec![0.0; self.k];
        for (i, &(r, psi, w)) in self.nodes.iter().enumerate() {
            let fw = f(r, psi) * w;
            let row = &self.values[i * self.k..(i + 1) * self.k];
            for (ck, v) in c.iter_mut().zip(row) {
                *ck += fw * v;
            }
        }
        c
    }

    /// As `project`, for several functions that share their evaluation.
    pub fn project_many<const N: usize>(&self, f: impl Fn(f64, f64) -> [f64; N]) -> [Vec<f64>; N] {
        let mut c: [Vec<f64>; N] = std::array::from_fn(|_| vec![0.0; self.k]);
        for (i, &(r, psi, w)) in self.nodes.iter().enumerate() {
            let fv = f(r, psi);
            let row = &self.values[i * self.k..(i + 1) * self.k];
            for n in 0..N {
                let fw = fv[n] * w;
                for (ck, v) in c[n].iter_mut().zip(row) {
                    *ck += fw * v;
                }
            }
        }
        c
    }
}

/// Points of a half-disc mesh the mechanics reads, with the basis on each.
///
/// - vertices (thickness, the common-currency samples),
/// - three Gauss points per edge (rest lengths by quadrature),
/// - edge midpoints (rest dihedrals).
pub struct MeshTable {
    pub rings: usize,
    pub hd: HalfDisc,
    pub k: usize,
    /// Point-major basis values for vertices, then edge Gauss points, then
    /// edge midpoints.
    pub values: Vec<f64>,
    pub vertex0: usize,
    pub gauss0: usize,
    pub mid0: usize,
    /// Gauss nodes along an edge (fraction, weight).
    pub gauss: Vec<(f64, f64)>,
    /// Lumped mass of each vertex (area share in the reference plane).
    pub mass: Vec<f64>,
    /// Cholesky factor of the mass-weighted Gram matrix, made on first fit.
    factor: OnceLock<Vec<f64>>,
}

/// Edge Gauss points per edge.
pub const EDGE_GAUSS: usize = 3;

fn polar_of(p: [f64; 2]) -> (f64, f64) {
    (math::sqrt(p[0] * p[0] + p[1] * p[1]), math::atan2(p[0], p[1]))
}

impl MeshTable {
    fn new(rings: usize, basis: &Basis) -> MeshTable {
        let hd = half_disc(rings);
        let k = basis.len();
        let gauss = gauss_legendre(EDGE_GAUSS);
        let p2 = |v: usize| [hd.pos[v][0], hd.pos[v][1]];
        let mut pts: Vec<(f64, f64)> = hd.polar.iter().map(|p| (p[0], p[1])).collect();
        let gauss0 = pts.len();
        for e in &hd.mesh.edges {
            let (a, b) = (p2(e[0]), p2(e[1]));
            for &(s, _) in &gauss {
                pts.push(polar_of([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]));
            }
        }
        let mid0 = pts.len();
        for e in &hd.mesh.edges {
            let (a, b) = (p2(e[0]), p2(e[1]));
            pts.push(polar_of([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]));
        }
        let mut values = Vec::with_capacity(pts.len() * k);
        for &(r, psi) in &pts {
            values.extend(basis.at(r, psi));
        }
        let mut mass = vec![0.0; hd.mesh.n];
        for t in &hd.mesh.tris {
            let (a, b, c) = (p2(t[0]), p2(t[1]), p2(t[2]));
            let area = 0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
            for &v in t {
                mass[v] += area / 3.0;
            }
        }
        MeshTable {
            rings,
            k,
            values,
            vertex0: 0,
            gauss0,
            mid0,
            gauss,
            mass,
            hd,
            factor: OnceLock::new(),
        }
    }

    pub fn row(&self, point: usize) -> &[f64] {
        &self.values[point * self.k..(point + 1) * self.k]
    }

    /// Value of a coefficient vector at a table point.
    pub fn eval(&self, point: usize, c: &[f64]) -> f64 {
        self.row(point).iter().zip(c).map(|(a, b)| a * b).sum()
    }

    pub fn points(&self) -> usize {
        self.values.len() / self.k.max(1)
    }

    /// Values of `c` at every vertex.
    pub fn at_vertices(&self, c: &[f64]) -> Vec<f64> {
        (0..self.hd.mesh.n).map(|v| self.eval(self.vertex0 + v, c)).collect()
    }

    /// Least-squares coefficients of per-vertex values `f`, weighted by the
    /// vertices' lumped mass: exact for any field in the basis's span.
    pub fn fit_vertices(&self, f: &[f64]) -> Vec<f64> {
        let k = self.k;
        let l = self.factor.get_or_init(|| {
            let mut g = vec![0.0; k * k];
            for v in 0..self.hd.mesh.n {
                let row = self.row(self.vertex0 + v);
                let w = self.mass[v];
                for i in 0..k {
                    for j in 0..=i {
                        g[i * k + j] += w * row[i] * row[j];
                    }
                }
            }
            for i in 0..k {
                for j in 0..i {
                    g[j * k + i] = g[i * k + j];
                }
            }
            cholesky(&mut g, k);
            g
        });
        let mut rhs = vec![0.0; k];
        for v in 0..self.hd.mesh.n {
            let w = self.mass[v] * f[v];
            for (r, b) in rhs.iter_mut().zip(self.row(self.vertex0 + v)) {
                *r += w * b;
            }
        }
        cholesky_solve(l, &mut rhs, k);
        rhs
    }
}

/// Cholesky factor (lower triangle, in place) of a symmetric positive
/// definite matrix. A tiny ridge keeps a mesh too coarse for its basis
/// solvable.
pub fn cholesky(a: &mut [f64], n: usize) {
    let tr: f64 = (0..n).map(|i| a[i * n + i]).sum::<f64>() / n.max(1) as f64;
    for i in 0..n {
        a[i * n + i] += 1e-10 * tr;
    }
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        let d = math::sqrt(d.max(1e-300));
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / d;
        }
    }
}

/// Solve with a factor from `cholesky` (`b` becomes the solution).
pub fn cholesky_solve(a: &[f64], b: &mut [f64], n: usize) {
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= a[i * n + k] * b[k];
        }
        b[i] = s / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[k * n + i] * b[k];
        }
        b[i] = s / a[i * n + i];
    }
}

type Cache<K, V> = Mutex<BTreeMap<K, Arc<V>>>;

fn cached<K: Ord + Copy, V>(cache: &'static OnceLock<Cache<K, V>>, key: K, make: impl FnOnce() -> V) -> Arc<V> {
    let lock = cache.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(v) = lock.lock().unwrap().get(&key) {
        return v.clone();
    }
    let v = Arc::new(make());
    lock.lock().unwrap().entry(key).or_insert(v).clone()
}

static BASES: OnceLock<Cache<usize, Basis>> = OnceLock::new();
static QUADS: OnceLock<Cache<usize, Quadrature>> = OnceLock::new();
static TABLES: OnceLock<Cache<(usize, usize), MeshTable>> = OnceLock::new();

/// The basis at one complexity, shared by every petal.
pub fn basis(complexity: usize) -> Arc<Basis> {
    cached(&BASES, complexity, || Basis { modes: modes(complexity) })
}

/// The projection grid for one complexity, shared by every petal.
pub fn quadrature(complexity: usize) -> Arc<Quadrature> {
    cached(&QUADS, complexity, || Quadrature::new(&basis(complexity)))
}

/// The basis tabulated on the half-disc mesh with `rings` rings.
pub fn table(rings: usize, complexity: usize) -> Arc<MeshTable> {
    cached(&TABLES, (rings, complexity), || MeshTable::new(rings, &basis(complexity)))
}
