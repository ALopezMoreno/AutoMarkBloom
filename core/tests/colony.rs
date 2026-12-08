//! Branch B, the cell colony: founders, deterministic growth to about a
//! thousand cells, cells to mechanics (flat sheet and cylinder), and the
//! bridge to the common currency.

use automark_core::petal::colony::{self, Colony, Rules, State};
use automark_core::petal::{Ingredients, PetalModel, CANONICAL_RINGS};
use automark_core::primordium::half_disc;
use automark_core::rng::Pcg32;
use automark_core::shell;

fn model(ing: Ingredients) -> Colony {
    Colony::new(Rules::default(), ing, 0.02, 0.2)
}

fn grown(seed: u64, ing: Ingredients) -> (Colony, State) {
    let m = model(ing);
    let mut st = m.init(seed);
    m.develop(&mut st, &mut Pcg32::new(seed, 0xB5));
    (m, st)
}

#[test]
fn twenty_founders_on_the_half_disc_and_their_state_round_trips() {
    let m = model(Ingredients::default());
    let st = m.init(4);
    assert_eq!(st.cells.len(), 20);
    for c in &st.cells {
        let r = (c.pos[0] * c.pos[0] + c.pos[1] * c.pos[1]).sqrt();
        assert!(c.pos[1] >= 0.0 && r <= 1.0 + 1e-12, "founder outside the half-disc: {:?}", c.pos);
    }
    assert_eq!(st.cells.iter().filter(|c| c.on_base).count(), 5);
    assert_eq!(st.cells.iter().filter(|c| c.on_arc).count(), 8);
    // Every founder is in the triangulation.
    let tris = st.tri.triangles();
    for i in 0..20 {
        assert!(tris.iter().any(|t| t.contains(&i)), "founder {i} not triangulated");
    }
    let json = serde_json::to_string(&st).unwrap();
    let back: State = serde_json::from_str(&json).unwrap();
    assert_eq!(back.cells.len(), 20);
    for (a, b) in back.cells.iter().zip(&st.cells) {
        assert!((a.pos[0] - b.pos[0]).abs() < 1e-15 && (a.pos[1] - b.pos[1]).abs() < 1e-15 && a.fate == b.fate && a.clone == b.clone);
    }
    assert_eq!(back.tri.triangles(), st.tri.triangles());
    let ex = serde_json::to_string(&colony::export(&st)).unwrap();
    assert!(ex.contains("\"clone\"") && ex.contains("\"fate\""));
}

#[test]
fn founders_grow_to_about_a_thousand_cells_byte_identically() {
    let (_, a) = grown(1, Ingredients::default());
    let (_, b) = grown(1, Ingredients::default());
    let (_, c) = grown(2, Ingredients::default());
    let n = a.cells.len();
    assert!((600..=1400).contains(&n), "{n} cells");
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap(), "same seed, different colony");
    assert_ne!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&c).unwrap());
    // The triangulation stays a valid mesh covering the half-disc's hull.
    let (hd, _) = Colony::as_fields(&a);
    let area: f64 = hd
        .mesh
        .tris
        .iter()
        .map(|t| {
            let (p, q, r) = (hd.pos[t[0]], hd.pos[t[1]], hd.pos[t[2]]);
            let s = 0.5 * ((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
            assert!(s > 1e-9, "degenerate or flipped triangle {t:?}");
            s
        })
        .sum();
    assert!(area > 0.97 * std::f64::consts::FRAC_PI_2 && area <= std::f64::consts::FRAC_PI_2, "area {area}");
}

#[test]
fn ingredients_switch_off_cleanly() {
    let none = Ingredients { cellular_automaton: false, markov: false, logistic_map: false };
    let (_, a) = grown(1, none);
    let (_, b) = grown(1, none);
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
    // Without Markov noise every cell of a fate grows at the same rate.
    let rates: Vec<f64> = a.cells.iter().filter(|c| c.fate == colony::Fate::Expanding).map(|c| c.rate).collect();
    assert!(rates.windows(2).all(|w| w[0] == w[1]));
    // Without the automaton there are no lobes.
    assert!(a.cells.iter().all(|c| c.fate != colony::Fate::Lobe));
}

/// Overwrite every cell's tensors with the same pair.
fn uniform(st: &mut State, upper: [f64; 3], lower: [f64; 3]) {
    for c in st.cells.iter_mut() {
        c.upper = upper;
        c.lower = lower;
    }
}

fn relax_free(m: &Colony, st: &State, iters: usize) -> Vec<[f64; 3]> {
    let body = m.body(st);
    let mut x = body.start.clone();
    let kmax = body.rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    // A whisker off the plane, so the sheet can choose to bend.
    for (i, p) in x.iter_mut().enumerate() {
        p[2] += 1e-4 * ((i * 7919 % 13) as f64 - 6.0);
    }
    let free = vec![false; body.mesh.n];
    colony::relax::lbfgs(&mut x, &free, iters, 1e-10 * kmax * m.thickness, 10, 0.5, |x, g| shell::energy(&body.mesh, &body.rest, x, g));
    x
}

#[test]
fn uniform_cells_give_a_flat_sheet() {
    let (m, mut st) = grown(3, Ingredients::default());
    // No growth at all, then uniform isotropic growth: both stay flat.
    for g in [0.0, 0.7] {
        uniform(&mut st, [g, 0.0, g], [g, 0.0, g]);
        let body = m.body(&st);
        assert!(body.rest.angle.iter().all(|a| a.abs() < 1e-12));
        // The scaled reference plane is already at rest.
        let mut grad = vec![[0.0; 3]; body.mesh.n];
        let e = shell::energy(&body.mesh, &body.rest, &body.start, &mut grad);
        assert!(e < 1e-20, "growth {g}: energy {e}");
        let s = g.exp();
        for (i, e) in body.mesh.edges.iter().enumerate() {
            let (p, q) = (st.cells[e[0]].pos, st.cells[e[1]].pos);
            let l = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            assert!((body.rest.length[i] - s * l).abs() < 1e-9 * s);
        }
    }
}

/// Algebraic circle fit of the points projected on the x-z plane.
fn fit_xz_circle(x: &[[f64; 3]]) -> f64 {
    let mut m = [[0.0; 3]; 3];
    let mut r = [0.0; 3];
    for p in x {
        let row = [p[0], p[2], 1.0];
        let rhs = -(p[0] * p[0] + p[2] * p[2]);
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
fn uniform_face_difference_gives_a_cylinder() {
    // Upper face grows more across (x) than the lower: the rest state is a
    // roll about y of radius h / sinh(2 eps), on the colony's own
    // irregular mesh.
    let (eps, h) = (0.01f64, 0.05f64);
    let want = h / (2.0 * eps).sinh();
    for seed in [5, 6] {
        let (mut m, mut st) = grown(seed, Ingredients::default());
        m.thickness = h;
        uniform(&mut st, [eps, 0.0, 0.0], [-eps, 0.0, 0.0]);
        st.cells.iter_mut().for_each(|c| c.thick = h);
        let body = m.body(&st);
        let energy_at = |r: f64| {
            // Bent toward -z: the upper face, which grew more, outside.
            let x: Vec<[f64; 3]> = body.start.iter().map(|p| [r * (p[0] / r).sin(), p[1], -r * (1.0 - (p[0] / r).cos())]).collect();
            let mut g = vec![[0.0; 3]; x.len()];
            shell::energy(&body.mesh, &body.rest, &x, &mut g)
        };
        let mut g = vec![[0.0; 3]; body.mesh.n];
        let flat = shell::energy(&body.mesh, &body.rest, &body.start, &mut g);
        let e0 = energy_at(want);
        assert!(e0 < 1e-5 * flat, "seed {seed}: cylinder energy {e0}, flat {flat}");
        assert!(energy_at(0.9 * want) > 100.0 * e0 && energy_at(1.1 * want) > 100.0 * e0);
        // Relaxing from flat finds it.
        let x = relax_free(&m, &st, 20_000);
        let got = fit_xz_circle(&x);
        assert!((got - want).abs() / want < 0.05, "seed {seed}: radius {got}, want {want} ({} cells)", st.cells.len());
        let mid = (0..x.len()).min_by(|&a, &b| st.cells[a].pos[0].abs().partial_cmp(&st.cells[b].pos[0].abs()).unwrap()).unwrap();
        let edge = (0..x.len()).max_by(|&a, &b| st.cells[a].pos[0].partial_cmp(&st.cells[b].pos[0]).unwrap()).unwrap();
        assert!(x[edge][2] < x[mid][2], "seed {seed}: bent the wrong way");
    }
}

#[test]
fn coarse_graining_and_lifting_round_trip() {
    let (m, st) = grown(7, Ingredients::default());
    let f = m.to_fields(&st);
    assert_eq!(f.rings, CANONICAL_RINGS);
    assert_eq!(f.upper.len(), half_disc(CANONICAL_RINGS).mesh.n);
    let lifted = m.from_fields(&f, 7);
    let g = m.to_fields(&lifted);
    // Interpolating twice smooths: compare with the fields' own spread.
    let rms = |a: &[[f64; 3]], b: &[[f64; 3]]| (a.iter().zip(b).map(|(p, q)| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>()).sum::<f64>() / a.len() as f64).sqrt();
    let mean: [f64; 3] = f.upper.iter().fold([0.0; 3], |s, t| [s[0] + t[0], s[1] + t[1], s[2] + t[2]]).map(|v| v / f.upper.len() as f64);
    let spread = rms(&f.upper, &vec![mean; f.upper.len()]);
    let err = rms(&f.upper, &g.upper);
    assert!(err < 0.35 * spread, "round-trip error {err}, field spread {spread}");
    assert!(lifted.cells.len() > 900);
}

#[test]
fn interior_lateral_inhibition_makes_spaced_fast_patches_across_the_blade() {
    let rules = Rules { interior_lobe_rate: 1.0, rate_lobe: 2.8, inhibitor_decay: 0.85, aniso_expanding: 0.0, ..Rules::default() };
    let m = Colony::new(rules, Ingredients::default(), 0.01, 0.2);
    let mut st = m.init(1);
    m.develop(&mut st, &mut Pcg32::new(1, 0xB5));
    let interior: Vec<_> = st.cells.iter().filter(|c| !c.on_arc && !c.on_base).collect();
    let lobe = interior.iter().filter(|c| c.fate == colony::Fate::Lobe).count();
    // Patches, not the whole blade and not nothing.
    let frac = lobe as f64 / interior.len() as f64;
    assert!((0.2..0.8).contains(&frac), "interior lobe fraction {frac}");
    // Patches reach well inside, not just next to the margin.
    assert!(interior.iter().any(|c| c.fate == colony::Fate::Lobe && (c.pos[0] * c.pos[0] + c.pos[1] * c.pos[1]).sqrt() < 0.5));
    // Off by default: the same seed without the rule has no interior lobes.
    let (_, plain) = grown(1, Ingredients::default());
    assert!(plain.cells.iter().all(|c| c.on_arc || c.fate != colony::Fate::Lobe));
}
