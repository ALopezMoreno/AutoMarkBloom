use automark_core::blade::{self, BladeParams, BladeSpecies};
use automark_core::efd;
use automark_core::rng::Pcg32;
use std::f64::consts::TAU;

fn small(h: Vec<[f64; 2]>) -> BladeParams {
    BladeParams { harmonics: h, area: 3_000, ..BladeParams::default() }
}

#[test]
fn same_seed_same_blade() {
    let p = small(vec![[0.8, 0.0], [-0.25, 0.0]]);
    let a = blade::grow(&p, &mut Pcg32::new(5, 7));
    let b = blade::grow(&p, &mut Pcg32::new(5, 7));
    assert_eq!(a.outline, b.outline);
    let c = blade::grow(&p, &mut Pcg32::new(6, 7));
    assert_ne!(a.outline, c.outline);
}

#[test]
fn outline_encloses_the_tissue() {
    let p = small(vec![[0.8, 0.0], [-0.25, 0.0]]);
    let b = blade::grow(&p, &mut Pcg32::new(1, 7));
    assert!(!b.clipped);
    assert!(b.cells >= 3_000);
    // A trace through cell centres encloses about cells - perimeter / 2.
    let area = blade::signed_area(&b.outline);
    assert!(area > 0.0, "counter-clockwise");
    let n = b.outline.len() as f64;
    assert!((area - (b.cells as f64 - n / 2.0)).abs() < 0.05 * b.cells as f64, "area {area} cells {} n {n}", b.cells);
    // Starts at the base.
    let s = b.outline[0];
    assert!((s[0] - blade::BX).abs() < 4.0 && (s[1] - blade::BY).abs() < 4.0);
}

fn extent(b: &blade::Blade) -> (f64, f64) {
    let xs = b.outline.iter().map(|p| p[0]);
    let ys = b.outline.iter().map(|p| p[1]);
    let w = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
    let h = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
    (w, h)
}

#[test]
fn polarity_keeps_the_growth_field_shape() {
    // An elongating field: long with polarity, spilled sideways without.
    let mut p = small(vec![[1.0, 0.0], [0.1, 0.0]]);
    p.noise_sigma = 0.0;
    let (w1, h1) = extent(&blade::grow(&p, &mut Pcg32::new(2, 7)));
    p.polarity = 0.0;
    let (w0, h0) = extent(&blade::grow(&p, &mut Pcg32::new(2, 7)));
    assert!(h1 / w1 > 1.4, "polarised aspect {}", h1 / w1);
    assert!(h0 / w0 < h1 / w1 - 0.3, "isotropic aspect {} vs {}", h0 / w0, h1 / w1);
}

#[test]
fn logistic_instability_regimes() {
    let mut p = BladeParams { instab_amp: 0.5, instab_sectors: 20, ..BladeParams::default() };
    p.instab_r = 2.8;
    assert!(blade::instability(&p, &mut Pcg32::new(1, 1)).iter().all(|&v| v == 1.0));
    // Period 2: neighbouring apex sectors alternate.
    p.instab_r = 3.2;
    let v = blade::instability(&p, &mut Pcg32::new(1, 1));
    let mid = v.len() / 2;
    assert!((v[mid] - 1.0) * (v[mid + 1] - 1.0) < 0.0, "{:?}", &v[mid - 2..mid + 3]);
    assert!((v[mid] - v[mid + 2]).abs() < 0.05);
    // Chaos: siblings (other x0) differ.
    p.instab_r = 3.9;
    let a = blade::instability(&p, &mut Pcg32::new(1, 1));
    let b = blade::instability(&p, &mut Pcg32::new(2, 1));
    assert!(a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f64>() > 1.0);
}

fn ellipse(a: f64, b: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|i| {
        let t = TAU * i as f64 / n as f64;
        [a * t.cos(), b * t.sin()]
    }).collect()
}

#[test]
fn efd_of_a_circle_is_its_first_harmonic() {
    let c = efd::efd(&ellipse(2.0, 2.0, 2000), 5);
    assert!((c[0][0] - 2.0).abs() < 1e-3 && (c[0][3] - 2.0).abs() < 1e-3, "{:?}", c[0]);
    for h in &c[1..] {
        assert!(h.iter().all(|x| x.abs() < 1e-3), "{h:?}");
    }
}

#[test]
fn efd_rebuilds_an_ellipse() {
    // Arc-length parametrisation spreads an eccentric ellipse over odd
    // harmonics; together they rebuild it.
    let e = ellipse(3.0, 1.0, 2000);
    let back = efd::reconstruct(&efd::efd(&e, 15), 400);
    for q in back {
        let r = (q[0] / 3.0).powi(2) + q[1].powi(2);
        assert!((r - 1.0).abs() < 0.02, "{q:?} {r}");
    }
}

#[test]
fn petal_descriptor_ignores_position_rotation_scale() {
    let p = BladeSpecies::presets()[0].params.clone();
    let b = blade::grow(&BladeParams { area: 3_000, ..p }, &mut Pcg32::new(3, 7));
    let d0 = efd::petal_descriptor(&b.outline, 0, 8);
    let (s, c) = (0.7f64.sin(), 0.7f64.cos());
    let moved: Vec<[f64; 2]> = b.outline.iter().map(|q| [2.5 * (c * q[0] - s * q[1]) + 40.0, 2.5 * (s * q[0] + c * q[1]) - 7.0]).collect();
    let d1 = efd::petal_descriptor(&moved, 0, 8);
    let err = d0.iter().zip(&d1).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(err < 1e-9, "{err}");
}

#[test]
fn rasterised_outline_measures_like_the_original() {
    let p = BladeSpecies::presets()[2].params.clone();
    let b = blade::grow(&p, &mut Pcg32::new(4, 7));
    let frame = efd::petal_frame(&b.outline, 0);
    let mask = blade::rasterize(&frame, b.cells as f64);
    let again = blade::trace(&mask);
    let d0 = efd::petal_descriptor(&b.outline, 0, 6);
    let d1 = efd::petal_descriptor(&again, blade::nearest(&again, [blade::BX, blade::BY]), 6);
    let dist = d0.iter().zip(&d1).map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt();
    assert!(dist < 0.05, "{dist}");
}
