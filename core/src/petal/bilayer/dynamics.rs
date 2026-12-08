//! A3: growth dynamics on the coefficients.
//!
//! Each face carries its accumulated log-growth L (three coefficient vectors,
//! the xx, xy and yy components) and a growth rate. A step of length dt:
//!
//! 1. **Rates revert to their targets**: the deviation of a rate from its
//!    target is an Ornstein-Uhlenbeck process stepped exactly, `dev <- dev
//!    e^(-theta dt) + sqrt(1 - e^(-2 theta dt)) xi`, with xi Matérn noise in
//!    the basis (stationary standard deviation = the noise's sigma), so the
//!    mean growth follows the (possibly time-varying) target exactly. Noise is drawn for the faces'
//!    mean and half their difference, so in-plane and bending noise are set
//!    separately: `upper = mid + diff`, `lower = mid - diff`.
//! 2. **Increments stay in the never-shrink cone**: tissue grows or holds,
//!    in every direction, everywhere. `rho dt` is made positive semidefinite
//!    at the check points by alternating projections (clamp eigenvalues at
//!    the points, refit in the basis), then lifted by the smallest uniform
//!    isotropic growth that closes what is left; the constant mode makes
//!    that lift exact.
//! 3. `L += increment`; log-thickness grows by its own uniform rate.
//!
//! The noise for a field at a step comes from its own named stream, keyed
//! by step and name (`channels::channel_rng`), so adding a field or a
//! channel never changes another's draws, and a seed means the same petal
//! in every build.

use super::basis::{Basis, Matern, MeshTable};
use super::mechanics::{eig, map_sym};
use crate::channels::channel_rng;
use crate::math;
use crate::petal::Sym2;
use crate::rng::derive;

/// Coefficients of one tensor field: xx, xy, yy components.
pub type TensorCoeffs = [Vec<f64>; 3];

pub fn zeros(k: usize) -> TensorCoeffs {
    [vec![0.0; k], vec![0.0; k], vec![0.0; k]]
}

pub fn axpy(y: &mut TensorCoeffs, a: f64, x: &TensorCoeffs) {
    for c in 0..3 {
        for (yi, xi) in y[c].iter_mut().zip(&x[c]) {
            *yi += a * xi;
        }
    }
}

/// Tensor field noise: independent Matérn components, the off-diagonal at
/// 1/sqrt(2) so the tensor's spread has no preferred direction.
pub fn tensor_noise(m: &Matern, basis: &Basis, seed: u64, name: &str) -> TensorCoeffs {
    let mut rng = channel_rng(seed, name);
    let a = m.sample(basis, &mut rng);
    let mut b = m.sample(basis, &mut rng);
    b.iter_mut().for_each(|v| *v *= std::f64::consts::FRAC_1_SQRT_2);
    let c = m.sample(basis, &mut rng);
    [a, b, c]
}

/// Seed of the stream for step `step` (step 0 is the initial draw).
pub fn step_seed(seed: u64, step: u64) -> u64 {
    derive(seed, 0xB11A_0000 + step)
}

/// Tensor at a table vertex.
fn at(table: &MeshTable, v: usize, f: &TensorCoeffs) -> Sym2 {
    let p = table.vertex0 + v;
    [table.eval(p, &f[0]), table.eval(p, &f[1]), table.eval(p, &f[2])]
}

/// Smallest eigenvalue of `f` over the table's vertices.
pub fn min_eig(table: &MeshTable, f: &TensorCoeffs) -> f64 {
    (0..table.hd.mesh.n).map(|v| eig(at(table, v, f)).1).fold(f64::INFINITY, f64::min)
}

/// Project an increment into the never-shrink cone at the table's
/// vertices. Returns the uniform lift that was needed after the
/// alternating projections (0 when they closed it).
pub fn into_cone(table: &MeshTable, basis: &Basis, f: &mut TensorCoeffs, passes: usize) -> f64 {
    let n = table.hd.mesh.n;
    for _ in 0..passes {
        if min_eig(table, f) >= 0.0 {
            return 0.0;
        }
        let clamped: Vec<Sym2> = (0..n).map(|v| map_sym(at(table, v, f), |x| x.max(0.0))).collect();
        for c in 0..3 {
            let vals: Vec<f64> = clamped.iter().map(|t| t[c]).collect();
            f[c] = table.fit_vertices(&vals);
        }
    }
    let lift = (-min_eig(table, f)).max(0.0);
    if lift > 0.0 {
        let k0 = lift / basis.constant();
        f[0][0] += k0;
        f[2][0] += k0;
    }
    lift
}

/// The exact OU update factors for a step dt: (decay, noise scale).
pub fn ou(theta: f64, dt: f64) -> (f64, f64) {
    let d = math::exp(-theta.max(0.0) * dt);
    (d, math::sqrt((1.0 - d * d).max(0.0)))
}
