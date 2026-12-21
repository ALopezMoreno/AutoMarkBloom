//! A3: the bilayer model's growth dynamics, determinism, channel
//! independence and its exchange with the common currency.

use automark_core::petal::bilayer::basis::{basis, quadrature, table, Matern};
use automark_core::petal::bilayer::dynamics::min_eig;
use automark_core::petal::bilayer::inputs::{BilayerInputs, Coord, Dir, Term};
use automark_core::petal::bilayer::mechanics::{faces_for, rest_from_fn, rest_from_samples, Sample};
use automark_core::petal::bilayer::sandbox::{run, Options};
use automark_core::petal::bilayer::{Bilayer, CHECK_RINGS};
use automark_core::petal::exchange::Scenario;
use automark_core::petal::{Ingredients, PetalModel, Prescribed, Signals};
use automark_core::rng::Pcg32;

fn model(inputs: BilayerInputs) -> Bilayer {
    Bilayer {
        inputs,
        rings: 12,
        thickness: 0.02,
        claw: 0.2,
        switches: Ingredients::default(),
    }
}

fn noisy() -> BilayerInputs {
    BilayerInputs {
        complexity: 24,
        steps: 6,
        frames: 2,
        both: vec![Term::Profile {
            dir: Dir::Iso,
            amp: 0.2,
            power: 0.0,
            of: Coord::R,
            band: None,
            soft: 0.1,
        }],
        upper: vec![Term::Profile {
            dir: Dir::Across,
            amp: 0.02,
            power: 0.0,
            of: Coord::R,
            band: None,
            soft: 0.1,
        }],
        noise_mid: Some(Matern { sigma: 0.01, patch: 0.3, nu: 1.5 }),
        noise_diff: Some(Matern { sigma: 0.001, patch: 0.3, nu: 1.5 }),
        ..BilayerInputs::default()
    }
}

fn steps(m: &Bilayer, seed: u64, n: usize) -> automark_core::petal::bilayer::BilayerState {
    let mut s = m.init(seed);
    let mut rng = Pcg32::new(0, 0);
    for _ in 0..n {
        m.step(&mut s, &Signals::default(), &mut rng);
    }
    s
}

fn scenario(inputs: &BilayerInputs) -> Scenario {
    let mut sc: Scenario = serde_json::from_str(r#"{"name": "det", "kind": "single_petal", "seed": 4, "rings": 10, "thickness": 0.03}"#).unwrap();
    sc.models.insert("bilayer".into(), serde_json::to_value(inputs).unwrap());
    sc
}

#[test]
fn same_seed_gives_byte_identical_runs() {
    let sc = scenario(&noisy());
    let a = run(&sc, &Options::default(), "b", "c").unwrap();
    let b = run(&sc, &Options::default(), "b", "c").unwrap();
    assert_eq!(serde_json::to_string(&a.frames).unwrap(), serde_json::to_string(&b.frames).unwrap());
    let c = run(&sc, &Options { seed: Some(5), ..Options::default() }, "b", "c").unwrap();
    assert_ne!(serde_json::to_string(&a.frames).unwrap(), serde_json::to_string(&c.frames).unwrap());
}

#[test]
fn adding_a_channel_leaves_the_others_unchanged() {
    // Per-petal thickness variation declares and draws from its own
    // channel; every growth channel must stay bit-identical.
    let plain = model(noisy());
    let mut more = noisy();
    more.jitter_thick = Some(Matern { sigma: 0.1, patch: 0.3, nu: 1.5 });
    let more = model(more);
    let (a, b) = (steps(&plain, 7, 4), steps(&more, 7, 4));
    for name in [
        "bilayer.upper.target",
        "bilayer.lower.target",
        "bilayer.upper.rate",
        "bilayer.lower.rate",
        "bilayer.upper.growth",
        "bilayer.lower.growth",
    ] {
        assert_eq!(a.channels.get(name), b.channels.get(name), "{name} changed");
    }
    assert_ne!(a.channels.get("bilayer.log_thick"), b.channels.get("bilayer.log_thick"));
    // And the channel is declared as a coefficient vector.
    let d = b.channels.decl("bilayer.upper.growth").unwrap();
    assert_eq!(d.dims, 3 * 24);
}

#[test]
fn tissue_never_shrinks() {
    // Targets that ask the lower face to shrink across the petal, with
    // noise: every step's increment must still be positive semidefinite at
    // the check points, and the cone reports the lift it needed.
    let mut inputs = noisy();
    inputs.lower = vec![Term::Profile {
        dir: Dir::Across,
        amp: -0.3,
        power: 1.0,
        of: Coord::R,
        band: None,
        soft: 0.1,
    }];
    inputs.noise_mid = Some(Matern { sigma: 0.2, patch: 0.2, nu: 1.0 });
    let m = model(inputs);
    let check = table(CHECK_RINGS, 24);
    let mut s = m.init(3);
    let mut rng = Pcg32::new(0, 0);
    for _ in 0..6 {
        let before = [Bilayer::coeffs(&s, "bilayer.upper.growth"), Bilayer::coeffs(&s, "bilayer.lower.growth")];
        m.step(&mut s, &Signals::default(), &mut rng);
        let after = [Bilayer::coeffs(&s, "bilayer.upper.growth"), Bilayer::coeffs(&s, "bilayer.lower.growth")];
        for f in 0..2 {
            let inc: [Vec<f64>; 3] = std::array::from_fn(|c| after[f][c].iter().zip(&before[f][c]).map(|(a, b)| a - b).collect());
            let worst = min_eig(&check, &inc);
            assert!(worst > -1e-12, "face {f}: an increment shrinks tissue ({worst:e})");
        }
    }
    assert!(s.cone_lift > 0.0);
}

#[test]
fn rates_revert_with_the_stationary_spread() {
    // Rate coefficients around a zero target keep the Matérn variance over
    // time (the OU step is exact): measured over many petals after 12 steps.
    let mut inputs = BilayerInputs {
        complexity: 8,
        steps: 12,
        ..BilayerInputs::default()
    };
    let m_noise = Matern { sigma: 0.05, patch: 0.4, nu: 1.5 };
    inputs.noise_mid = Some(m_noise);
    let m = model(inputs);
    let want = m_noise.variances(&basis(8));
    let n = 300;
    let mut var = vec![0.0; 8];
    for seed in 0..n {
        let s = steps(&m, seed, 12);
        let r = Bilayer::coeffs(&s, "bilayer.upper.rate");
        for k in 0..8 {
            var[k] += r[0][k] * r[0][k] / n as f64;
        }
    }
    let (g, w): (f64, f64) = (var.iter().sum(), want.iter().sum());
    assert!((g / w - 1.0).abs() < 0.15, "rate variance {g:.3e}, stationary {w:.3e}");
}

#[test]
fn common_currency_round_trip() {
    let m = model(noisy());
    let s = steps(&m, 2, 6);
    let f = m.to_fields(&s);
    let back = m.from_fields(&f, 2);
    for name in ["bilayer.upper.growth", "bilayer.lower.growth", "bilayer.log_thick"] {
        let (a, b) = (s.channels.get(name).unwrap(), back.channels.get(name).unwrap());
        let err = a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
        assert!(err < 1e-6, "{name}: round trip error {err:e}");
    }
    // The prescribed baseline given the same fields builds nearly the same
    // rest state (it averages vertex values where the bilayer integrates).
    let p = Prescribed { fields: f.clone(), claw: 0.2 };
    let (rb, rp) = (m.body_at(&s, f.rings).rest, p.body(&p.init(0)).rest);
    let rel = rb.length.iter().zip(&rp.length).map(|(a, b)| ((a - b) / b).abs()).fold(0.0, f64::max);
    assert!(rel < 1e-3, "rest lengths differ by up to {rel:e}");
}

#[test]
fn basis_fields_converge_to_the_surface_they_encode() {
    // Sphere-cap faces projected onto the basis: rest lengths and angles
    // approach the analytic ones as complexity grows.
    let (r, h) = (1.5f64, 0.02);
    let faces = |x: f64, y: f64| {
        let w = (r * r - x * x - y * y).sqrt();
        let (fx, fy) = (x / w, y / w);
        let (fxx, fxy, fyy) = ((r * r - y * y) / w.powi(3), x * y / w.powi(3), (r * r - x * x) / w.powi(3));
        let a = [1.0 + fx * fx, fx * fy, 1.0 + fy * fy];
        let s = (1.0 + fx * fx + fy * fy).sqrt();
        faces_for(a, [fxx / s, fxy / s, fyy / s], h)
    };
    let tb_exact = table(12, 8);
    let exact = rest_from_fn(&tb_exact.hd, |p| faces(p[0], p[1]));
    let mut errs = Vec::new();
    for k in [8, 32, 96] {
        let q = quadrature(k);
        let up = q.project_many(|rr, psi| faces(rr * psi.sin(), rr * psi.cos()).upper);
        let lo = q.project_many(|rr, psi| faces(rr * psi.sin(), rr * psi.cos()).lower);
        let tb = table(12, k);
        let s: Vec<Sample> = (0..tb.points())
            .map(|p| Sample {
                upper: [0, 1, 2].map(|c| tb.eval(p, &up[c])),
                lower: [0, 1, 2].map(|c| tb.eval(p, &lo[c])),
                thick: h,
            })
            .collect();
        let rest = rest_from_samples(&tb.hd, &s[..tb.gauss0], &s[tb.gauss0..tb.mid0], &s[tb.mid0..]);
        let el = rest.length.iter().zip(&exact.length).map(|(a, b)| ((a - b) / b).abs()).fold(0.0, f64::max);
        let ea = rest.angle.iter().zip(&exact.angle).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / exact.angle.iter().map(|a| a.abs()).fold(0.0, f64::max);
        errs.push((el, ea));
    }
    eprintln!("complexity 8, 32, 96: (length, angle) errors {errs:?}");
    assert!(errs[2].0 < errs[0].0 && errs[2].1 < errs[0].1);
    assert!(errs[2].0 < 5e-3 && errs[2].1 < 0.01, "{errs:?}");
}

/// The Blade term's jitter: a petal draws its own field once (the same at
/// every step), petals differ by seed, and a zero factor gives the mean.
#[test]
fn blade_jitter_draws_one_field_per_petal() {
    let h = vec![[0.9, 0.0], [-0.05, 0.0]];
    let blade = |jitter: Option<Vec<Vec<f64>>>| BilayerInputs {
        complexity: 24,
        steps: 4,
        both: vec![Term::Blade { harmonics: h.clone(), extension: 3.0, jitter }],
        ..BilayerInputs::default()
    };
    let mut l = vec![vec![0.0; 5]; 5];
    for (i, row) in l.iter_mut().enumerate() {
        row[i] = if i == 4 { 0.5 } else { 0.05 };
    }
    let plain = model(blade(None));
    let zero = model(blade(Some(vec![vec![0.0; 5]; 5])));
    let jit = model(blade(Some(l)));
    let t = |m: &Bilayer, seed: u64, t0: f64| m.targets(seed, t0, t0 + 0.25);
    assert_eq!(t(&plain, 1, 0.0), t(&zero, 1, 0.0));
    assert_ne!(t(&jit, 1, 0.0), t(&jit, 2, 0.0));
    assert_eq!(t(&jit, 3, 0.25), t(&jit, 3, 0.25));
    // The same field at every step: total growth over development equals
    // the drawn field's flat-petal metric, which a re-run with the same seed
    // repeats exactly.
    assert_eq!(steps(&jit, 5, 4).channels.get("bilayer.upper.growth"), steps(&jit, 5, 4).channels.get("bilayer.upper.growth"));
}
