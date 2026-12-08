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
    let dt = shell::stable_dt(&mesh, &rest);
    shell::relax(&mesh, &rest, &mut x, &pinned, 20_000, dt);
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

use automark_core::shell::SelfContact;

/// A strip whose rest curvature asks for 1.6 turns: rolled with and without
/// self-contact. Returns the smallest distance from a vertex to a triangle
/// of the strip that contact considers (not near it along the sheet).
fn overroll(contact: bool) -> (f64, f64) {
    let (nu, nv, w, l, r, h) = (41, 5, 1.0, 0.12, 0.1, 0.01);
    let mesh = Mesh::grid(nu, nv);
    let flat = flat_grid(nu, nv, w, l);
    let target: Vec<[f64; 3]> = flat.iter().map(|p| [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]).collect();
    let length = mesh.edge_lengths(&target);
    let angle = mesh.dihedrals(&target);
    let thick = vec![h; mesh.n];
    let (k_stretch, k_bend) = shell::weights(&mesh, &length, &thick);
    let kc = 5.0 * k_stretch.iter().cloned().fold(0.0, f64::max);
    let rest = Rest { length, k_stretch, angle, k_bend };
    let mut sc = SelfContact::new(&mesh, h, kc, 2);
    let mut x = flat;
    let pinned = vec![false; mesh.n];
    let dt = shell::stable_dt(&mesh, &rest) / 3.0;
    shell::fire(&mut x, &pinned, 40_000, dt, |x, g| {
        let e = shell::energy(&mesh, &rest, x, g);
        if contact { e + sc.energy(&mesh, x, g) } else { e }
    });
    let mut g = vec![[0.0; 3]; mesh.n];
    let mut sc2 = SelfContact::new(&mesh, h, kc, 2);
    sc2.rebuild(&mesh, &x, 3.0 * h);
    let e_contact = sc2.energy_fixed(&mesh, &x, &mut g);
    (min_gap(&mesh, &x), e_contact)
}

fn min_gap(mesh: &Mesh, x: &[[f64; 3]]) -> f64 {
    // Brute force: vertex to triangle, skipping triangles within 2 rings.
    let mut best = f64::INFINITY;
    let mut nbr = vec![Vec::new(); mesh.n];
    for e in &mesh.edges {
        nbr[e[0]].push(e[1]);
        nbr[e[1]].push(e[0]);
    }
    for v in 0..mesh.n {
        let mut near = vec![v];
        for _ in 0..2 {
            let cur = near.clone();
            for &a in &cur {
                for &b in &nbr[a] {
                    if !near.contains(&b) {
                        near.push(b);
                    }
                }
            }
        }
        for t in &mesh.tris {
            if t.iter().any(|u| near.contains(u)) {
                continue;
            }
            let w = automark_core::energy::closest_on_triangle(x[v], x[t[0]], x[t[1]], x[t[2]]);
            let q: Vec<f64> = (0..3).map(|i| w[0] * x[t[0]][i] + w[1] * x[t[1]][i] + w[2] * x[t[2]][i]).collect();
            let d = ((x[v][0] - q[0]).powi(2) + (x[v][1] - q[1]).powi(2) + (x[v][2] - q[2]).powi(2)).sqrt();
            best = best.min(d);
        }
    }
    best
}

#[test]
fn self_contact_gradient_matches_finite_differences() {
    let (nu, nv) = (9, 4);
    let mesh = Mesh::grid(nu, nv);
    let flat = flat_grid(nu, nv, 1.0, 0.3);
    // Fold the strip so its two ends lie close over each other.
    let r = 1.0 / (2.0 * std::f64::consts::PI) * 1.05;
    let mut x: Vec<[f64; 3]> = flat.iter().map(|p| [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]).collect();
    let mut rng = Pcg32::new(5, 3);
    for p in x.iter_mut() {
        for c in p.iter_mut() {
            *c += 0.01 * (rng.f64() - 0.5);
        }
    }
    let mut sc = SelfContact::new(&mesh, 0.3, 2.0, 1);
    sc.rebuild(&mesh, &x, 1.0);
    let mut g = vec![[0.0; 3]; mesh.n];
    let e0 = sc.energy_fixed(&mesh, &x, &mut g);
    assert!(e0 > 0.0, "the test needs touching pairs");
    let h = 1e-6;
    let mut worst: f64 = 0.0;
    for i in 0..mesh.n {
        for c in 0..3 {
            let (mut xp, mut xm) = (x.clone(), x.clone());
            xp[i][c] += h;
            xm[i][c] -= h;
            let mut s = vec![[0.0; 3]; mesh.n];
            let fd = (sc.energy_fixed(&mesh, &xp, &mut s) - sc.energy_fixed(&mesh, &xm, &mut s)) / (2.0 * h);
            worst = worst.max((fd - g[i][c]).abs() / (1e-6 + fd.abs().max(g[i][c].abs())));
        }
    }
    assert!(worst < 1e-4, "worst relative gradient error {worst}");
}

#[test]
fn an_overrolled_strip_does_not_pass_through_itself() {
    let (free, _) = overroll(false);
    let (touching, e) = overroll(true);
    eprintln!("min gap without contact {free:.5}, with contact {touching:.5}, contact energy {e:.3e}");
    assert!(free < 0.005, "without contact the layers should overlap: {free}");
    assert!(touching > 0.7 * 0.01, "with contact the layers keep apart: {touching}");
}

/// Two triangles sharing an edge, folded by `theta` about it (0 = flat).
fn hinge_pair(theta: f64) -> (Mesh, Vec<[f64; 3]>) {
    let mesh = Mesh::new(4, vec![[0, 1, 2], [1, 0, 3]]).unwrap();
    let x = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 0.8, 0.0], [0.5, -0.8 * theta.cos(), 0.8 * theta.sin()]];
    (mesh, x)
}

#[test]
fn fold_guard_stops_neighbours_folding_through_each_other() {
    // A hinge that wants to fold all the way over (rest angle near pi) is
    // held at the guard; past it the energy rises steeply, and its gradient
    // stays exact in the guarded range.
    let (mesh, x0) = hinge_pair(0.0);
    let length = mesh.edge_lengths(&x0);
    let (k_stretch, k_bend) = shell::weights(&mesh, &length, &[0.02; 4]);
    let theta_of = |x: &[[f64; 3]]| mesh.dihedrals(x)[0];
    let sign = theta_of(&hinge_pair(0.3).1).signum();
    let rest = Rest { length, k_stretch, angle: vec![sign * 3.1], k_bend };
    let e_at = |t: f64| {
        let mut g = vec![[0.0; 3]; 4];
        shell::energy(&mesh, &rest, &hinge_pair(t).1, &mut g)
    };
    // Below the limit only the hinge term acts: lower toward its rest angle.
    assert!(e_at(2.0) < e_at(1.5));
    // Past it the wall dominates: energy climbs again before pi.
    let lim = shell::FOLD_LIMIT;
    assert!(e_at(lim + 0.3) > 10.0 * e_at(lim));
    let x = hinge_pair(lim + 0.2).1;
    let mut g = vec![[0.0; 3]; 4];
    shell::energy(&mesh, &rest, &x, &mut g);
    let h = 1e-7;
    for i in 0..4 {
        for c in 0..3 {
            let (mut xp, mut xm) = (x.clone(), x.clone());
            xp[i][c] += h;
            xm[i][c] -= h;
            let mut s = vec![[0.0; 3]; 4];
            let fd = (shell::energy(&mesh, &rest, &xp, &mut s) - shell::energy(&mesh, &rest, &xm, &mut s)) / (2.0 * h);
            assert!((fd - g[i][c]).abs() < 1e-5 * (1.0 + fd.abs()), "vertex {i} axis {c}: fd {fd}, grad {}", g[i][c]);
        }
    }
    // Relaxed, it rests at the guard, short of folding flat.
    let mut y = hinge_pair(lim - 0.1).1;
    shell::fire_until(&mut y, &[true, true, true, false], 200_000, shell::stable_dt(&mesh, &rest), 1e-12, |x, g| shell::energy(&mesh, &rest, x, g));
    let t = theta_of(&y).abs();
    assert!(t > lim - 0.05 && t < lim + 0.2, "settled at {t}, limit {lim}");
}

#[test]
fn collapse_guard_holds_a_squashed_triangle_open_with_an_exact_gradient() {
    let mesh = Mesh::new(3, vec![[0, 1, 2]]).unwrap();
    let x0 = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 0.8, 0.0]];
    let length = mesh.edge_lengths(&x0);
    let (k_stretch, k_bend) = shell::weights(&mesh, &length, &[0.02; 3]);
    let rest = Rest { length, k_stretch, angle: vec![], k_bend };
    // Squashed to 5% of its area, slightly out of plane.
    let x = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.01], [0.5, 0.04, 0.0]];
    let mut g = vec![[0.0; 3]; 3];
    let e = shell::energy(&mesh, &rest, &x, &mut g);
    let mut plain = Rest { length: rest.length.clone(), k_stretch: rest.k_stretch.clone(), angle: vec![], k_bend: vec![] };
    plain.length = mesh.edge_lengths(&x);
    let mut s = vec![[0.0; 3]; 3];
    // With the squashed shape as rest, only the guard is gone: the guard
    // carries most of the energy here.
    assert!(e > 2.0 * shell::energy(&mesh, &plain, &x, &mut s));
    let h = 1e-7;
    for i in 0..3 {
        for c in 0..3 {
            let (mut xp, mut xm) = (x.clone(), x.clone());
            xp[i][c] += h;
            xm[i][c] -= h;
            let mut s = vec![[0.0; 3]; 3];
            let fd = (shell::energy(&mesh, &rest, &xp, &mut s) - shell::energy(&mesh, &rest, &xm, &mut s)) / (2.0 * h);
            assert!((fd - g[i][c]).abs() < 1e-5 * (1.0 + fd.abs()), "vertex {i} axis {c}: fd {fd}, grad {}", g[i][c]);
        }
    }
}
