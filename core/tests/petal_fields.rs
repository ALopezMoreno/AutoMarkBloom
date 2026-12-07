//! Common-currency fields to shell rest state (Phase 0): growth differences
//! between the faces bend the petal by the expected curvature, toward the
//! face that grew less.

use automark_core::petal::{FieldTerm, PetalModel, Prescribed, PrescribedInputs};
use automark_core::primordium::half_disc;
use automark_core::shell;

fn settle(eps: f64, h: f64, rings: usize) -> (Vec<[f64; 3]>, Vec<usize>) {
    let inputs = PrescribedInputs {
        upper: vec![FieldTerm::Uniform { t: [eps, 0.0, 0.0] }],
        lower: vec![FieldTerm::Uniform { t: [-eps, 0.0, 0.0] }],
    };
    let model = Prescribed { fields: inputs.fields(rings, h), claw: 0.2 };
    let body = model.body(&model.init(0));
    let mut x = body.start.clone();
    let kmax = body.rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let dt = shell::stable_dt(&body.mesh, &body.rest);
    // Free (nothing pinned): this checks fields to rest state; a pinned
    // claw holds the base straight and would bias the fit.
    let free = vec![false; body.mesh.n];
    shell::fire_until(&mut x, &free, 400_000, dt, 1e-10 * kmax * h, |x, g| shell::energy(&body.mesh, &body.rest, x, g));
    // Vertices of the ring at r = 0.5 (ordered by angle).
    let hd = half_disc(rings);
    let ring: Vec<usize> = (0..hd.mesh.n).filter(|&v| (hd.polar[v][0] - 0.5).abs() < 1e-9).collect();
    (x, ring)
}

/// Radius of the circle best fitting every vertex projected on the x-z
/// plane (a roll about an axis along y), by the algebraic (Kasa) fit.
fn fit_xz_circle(x: &[[f64; 3]]) -> f64 {
    // Minimise sum (u^2 + w^2 + D u + E w + F)^2 over D, E, F.
    let mut m = [[0.0; 3]; 3];
    let mut r = [0.0; 3];
    for p in x {
        let (u, w) = (p[0], p[2]);
        let row = [u, w, 1.0];
        let rhs = -(u * u + w * w);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            r[i] += row[i] * rhs;
        }
    }
    let det = |a: [[f64; 3]; 3]| a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    let d0 = det(m);
    let sol: Vec<f64> = (0..3)
        .map(|k| {
            let mut a = m;
            for i in 0..3 {
                a[i][k] = r[i];
            }
            det(a) / d0
        })
        .collect();
    (0.25 * (sol[0] * sol[0] + sol[1] * sol[1]) - sol[2]).sqrt()
}

#[test]
fn face_growth_difference_rolls_to_the_expected_radius() {
    let (eps, h): (f64, f64) = (0.004, 0.01);
    // b = (exp(-2 eps) - exp(2 eps)) / (2h) = -sinh(2 eps) / h; metric 1.
    let want = h / (2.0 * eps).sinh();
    for rings in [12, 20] {
        let (x, ring) = settle(eps, h, rings);
        let got = fit_xz_circle(&x);
        let (a, b, c) = (x[ring[0]], x[ring[ring.len() / 2]], x[ring[ring.len() - 1]]);
        assert!((got - want).abs() / want < 0.03, "rings {rings}: radius {got}, want {want}");
        // The upper face grew more, so it is convex: the ring's ends lie
        // below (-z of) its middle.
        assert!(a[2] < b[2] && c[2] < b[2], "rings {rings}: bent the wrong way: ends {} {} middle {}", a[2], c[2], b[2]);
    }
}

/// The claw skews curvature near the base only: away from it (one claw
/// radius from every pinned vertex), a pinned petal's curvature matches a
/// free one's.
#[test]
fn claw_skews_curvature_near_the_base_only() {
    use automark_core::petal::measure::{away_from_pins, measure_region};
    let (eps, h, rings) = (0.004, 0.01, 20);
    let inputs = PrescribedInputs { upper: vec![FieldTerm::Uniform { t: [eps, 0.0, 0.0] }], lower: vec![FieldTerm::Uniform { t: [-eps, 0.0, 0.0] }] };
    let model = Prescribed { fields: inputs.fields(rings, h), claw: 0.2 };
    let body = model.body(&model.init(0));
    let kmax = body.rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let dt = shell::stable_dt(&body.mesh, &body.rest);
    let run = |pinned: &[bool]| {
        let mut x = body.start.clone();
        shell::fire_until(&mut x, pinned, 400_000, dt, 1e-10 * kmax * h, |x, g| shell::energy(&body.mesh, &body.rest, x, g));
        x
    };
    let free = run(&vec![false; body.mesh.n]);
    let held = run(&body.pinned);
    let near: Vec<bool> = away_from_pins(&body.start, &body.pinned, 0.2).iter().map(|a| !a).collect();
    let away = away_from_pins(&body.start, &body.pinned, 0.2);
    let (fa, ha) = (measure_region(&body.mesh, &free, &away), measure_region(&body.mesh, &held, &away));
    let (fn_, hn) = (measure_region(&body.mesh, &free, &near), measure_region(&body.mesh, &held, &near));
    let away_err = (ha.mean_curvature_abs - fa.mean_curvature_abs).abs() / fa.mean_curvature_abs;
    let near_err = (hn.mean_curvature_abs - fn_.mean_curvature_abs).abs() / fn_.mean_curvature_abs;
    assert!(away_err < 0.05, "away from the claw: pinned |H| {} vs free {}", ha.mean_curvature_abs, fa.mean_curvature_abs);
    assert!(near_err > 2.0 * away_err, "near the claw the pin should show: near {near_err}, away {away_err}");
}
