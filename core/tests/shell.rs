//! Discrete shell energy (Phase 0.1): exact gradient, and a flat sheet with
//! a cylinder's rest curvature rolls into that cylinder at any resolution.

use automark_core::rng::Pcg32;
use automark_core::shell::{self, Mesh, Rest};

fn flat_grid(nu: usize, nv: usize, w: f64, l: f64) -> Vec<[f64; 3]> {
    let mut x = Vec::with_capacity(nu * nv);
    for v in 0..nv {
        for u in 0..nu {
            x.push([w * (u as f64 / (nu - 1) as f64 - 0.5), l * v as f64 / (nv - 1) as f64, 0.0]);
        }
    }
    x
}

#[test]
fn gradient_matches_finite_differences() {
    let (nu, nv) = (5, 6);
    let mesh = Mesh::grid(nu, nv);
    let mut rng = Pcg32::new(7, 1);
    let mut x = flat_grid(nu, nv, 1.0, 1.2);
    for p in x.iter_mut() {
        for c in p.iter_mut() {
            *c += 0.08 * (rng.f64() - 0.5);
        }
    }
    let length: Vec<f64> = mesh.edge_lengths(&x).iter().map(|l| l * (0.8 + 0.4 * rng.f64())).collect();
    let thick = vec![0.1; mesh.n];
    let (k_stretch, k_bend) = shell::weights(&mesh, &length, &thick);
    let angle = (0..mesh.hinges.len()).map(|_| 0.6 * (rng.f64() - 0.5)).collect();
    let rest = Rest { length, k_stretch, angle, k_bend };
    let mut g = vec![[0.0; 3]; mesh.n];
    shell::energy(&mesh, &rest, &x, &mut g);
    let h = 1e-6;
    let mut worst: f64 = 0.0;
    for i in 0..mesh.n {
        for c in 0..3 {
            let mut xp = x.clone();
            let mut xm = x.clone();
            xp[i][c] += h;
            xm[i][c] -= h;
            let mut scratch = vec![[0.0; 3]; mesh.n];
            let ep = shell::energy(&mesh, &rest, &xp, &mut scratch);
            let em = shell::energy(&mesh, &rest, &xm, &mut scratch);
            let fd = (ep - em) / (2.0 * h);
            worst = worst.max((fd - g[i][c]).abs() / (1e-6 + fd.abs().max(g[i][c].abs())));
        }
    }
    assert!(worst < 1e-5, "worst relative gradient error {worst}");
}

/// Rest lengths and angles of a strip rolled into a cylinder of radius r
/// (across u), then relaxed from flat. Returns the radius it settles to,
/// from the circumradius of the middle row's first, middle and last points.
fn roll(nu: usize, nv: usize, r: f64) -> f64 {
    let (w, l) = (1.0, 1.5);
    let mesh = Mesh::grid(nu, nv);
    let flat = flat_grid(nu, nv, w, l);
    let target: Vec<[f64; 3]> = flat.iter().map(|p| [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]).collect();
    let length = mesh.edge_lengths(&target);
    let angle = mesh.dihedrals(&target);
    let thick = vec![0.05; mesh.n];
    let (k_stretch, k_bend) = shell::weights(&mesh, &length, &thick);
    let rest = Rest { length, k_stretch, angle, k_bend };
    let mut x = flat;
    let mut rng = Pcg32::new(3, 2);
    for p in x.iter_mut() {
        p[2] += 1e-3 * (rng.f64() - 0.5);
    }
    let pinned = vec![false; mesh.n];
    shell::relax(&mesh, &rest, &mut x, &pinned, 60_000, 0.05);
    let row = nv / 2;
    let (a, b, c) = (x[row * nu], x[row * nu + nu / 2], x[row * nu + nu - 1]);
    let d = |p: [f64; 3], q: [f64; 3]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
    let (ab, bc, ca) = (d(a, b), d(b, c), d(c, a));
    ab * bc * ca / (4.0 * shell::heron(ab, bc, ca))
}

#[test]
fn rest_curvature_rolls_a_cylinder_at_two_resolutions() {
    let r = 0.4;
    for (nu, nv) in [(9, 13), (17, 25)] {
        let got = roll(nu, nv, r);
        assert!((got - r).abs() / r < 0.02, "{nu}x{nv}: radius {got}, want {r}");
    }
}
