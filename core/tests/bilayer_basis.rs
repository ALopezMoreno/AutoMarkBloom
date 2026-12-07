//! A1: the bilayer branch's basis and Matérn sampling.

use automark_core::petal::bilayer::basis::{basis, modes, quadrature, table, Matern, AREA};
use automark_core::rng::Pcg32;
use std::sync::Arc;

#[test]
fn modes_are_the_half_discs_neumann_modes() {
    // Known zeros of J_m': j'_{1,1}, j'_{2,1}, j'_{0,1} (= j_{1,1}), j'_{3,1}.
    let m = modes(5);
    let want = [(0, 0.0), (1, 1.841184), (2, 3.054237), (0, 3.831706), (3, 4.201189)];
    for (got, (wm, wl)) in m.iter().zip(want) {
        assert_eq!(got.m, wm);
        assert!((got.lambda - wl).abs() < 1e-5, "m {wm}: lambda {} want {wl}", got.lambda);
    }
}

#[test]
fn modes_are_orthonormal() {
    let k = 64;
    let q = quadrature(k);
    for i in 0..k {
        for j in 0..k {
            let g: f64 = q.nodes.iter().enumerate().map(|(n, nd)| nd.2 * q.values[n * k + i] * q.values[n * k + j]).sum();
            let want = if i == j { 1.0 } else { 0.0 };
            assert!((g - want).abs() < 1e-8, "<{i},{j}> = {g}");
        }
    }
}

#[test]
fn lower_complexity_is_a_prefix_and_tables_are_shared() {
    let (a, b) = (basis(24), basis(48));
    assert_eq!(a.modes[..], b.modes[..24]);
    let m = Matern { sigma: 0.1, patch: 0.3, nu: 1.5 };
    let sa = m.sample(&a, &mut Pcg32::new(5, 1));
    let sb = m.sample(&b, &mut Pcg32::new(5, 1));
    assert_eq!(sa[..], sb[..24]);
    assert!(Arc::ptr_eq(&table(12, 48), &table(12, 48)));
    assert!(Arc::ptr_eq(&basis(48), &basis(48)));
}

#[test]
fn fitting_on_a_mesh_recovers_coefficients() {
    let k = 48;
    let tb = table(24, k);
    let m = Matern { sigma: 0.2, patch: 0.3, nu: 1.5 };
    let c = m.sample(&basis(k), &mut Pcg32::new(9, 2));
    let back = tb.fit_vertices(&tb.at_vertices(&c));
    let err = c.iter().zip(&back).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(err < 1e-6, "max coefficient error {err}");
}

#[test]
fn matern_samples_have_the_expected_spectrum() {
    // Per-mode variance of sampled fields, measured from the fields (built
    // on the quadrature grid, projected back), against the Matérn law.
    let k = 64;
    let b = basis(k);
    let q = quadrature(k);
    let m = Matern { sigma: 0.1, patch: 0.4, nu: 1.5 };
    let want = m.variances(&b);
    let n = 400;
    let mut var = vec![0.0; k];
    let mut rng = Pcg32::new(1, 3);
    for _ in 0..n {
        let c = m.sample(&b, &mut rng);
        let field: Vec<f64> = (0..q.nodes.len()).map(|i| (0..k).map(|j| q.values[i * k + j] * c[j]).sum()).collect();
        let back = q.project(|r, psi| {
            // Nodes are visited in order; look the value up by position.
            let idx = q.nodes.iter().position(|nd| nd.0 == r && nd.1 == psi).unwrap();
            field[idx]
        });
        for j in 0..k {
            var[j] += back[j] * back[j] / n as f64;
        }
    }
    // Pool modes in bands of 8 so each band's estimate has ~3200 draws.
    for band in (0..k).step_by(8) {
        let (g, w): (f64, f64) = (band..band + 8).map(|j| (var[j], want[j])).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        assert!((g / w - 1.0).abs() < 0.1, "modes {band}..{}: measured {g:.3e}, law {w:.3e}", band + 8);
    }
    // The law falls off as (kappa^2 + lambda^2)^-(nu + 1): high modes carry
    // far less than low ones.
    assert!(want[k - 1] < 0.05 * want[1]);
}

#[test]
fn pointwise_variance_tends_to_sigma_squared() {
    // Mean pointwise variance = sum of mode variances / area.
    let m = Matern { sigma: 0.1, patch: 0.3, nu: 1.5 };
    let total = |k: usize| m.variances(&basis(k)).iter().sum::<f64>() / AREA;
    let (lo, hi) = (total(48), total(240));
    assert!(lo < hi);
    assert!((hi / (m.sigma * m.sigma) - 1.0).abs() < 0.15, "mean variance {hi:.4e} vs sigma^2 {:.4e}", m.sigma * m.sigma);
}
