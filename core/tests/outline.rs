//! Grown petal outlines handed to the opening.

use automark_core::blade;
use automark_core::bloom::bud_inputs;
use automark_core::outline::{measure, petal_outlines, plant_params};
use automark_core::rng::{derive, Pcg32};
use automark_core::species::{peony_outline, rose_outline};
use automark_core::{grow_bud, PackSettings, PlantSeed, Species};

#[test]
fn rose_outline_is_obovate_and_smooth() {
    let o = rose_outline();
    let plant = plant_params(&o, &mut Pcg32::new(1, 1));
    let depth = [0.0, 0.5, 1.0];
    for (profile, frill) in petal_outlines(&plant, &o, 7, &depth, 19) {
        let widest = profile.iter().cloned().enumerate().fold((0, 0.0), |a, (i, w)| if w > a.1 { (i, w) } else { a }).0;
        assert!(widest >= 8, "widest row {widest}: {profile:?}");
        assert!(profile[17] > 0.5, "tip too narrow: {profile:?}");
        assert_eq!(frill, 0.0, "rose margins have no instability");
    }
}

#[test]
fn peony_margins_are_more_frilled_than_rose() {
    let mean_frill = |o: &automark_core::outline::PetalOutline| {
        let plant = plant_params(o, &mut Pcg32::new(3, 1));
        let v = petal_outlines(&plant, o, 11, &[0.0, 0.3, 0.6, 1.0], 19);
        v.iter().map(|x| x.1).sum::<f64>() / v.len() as f64
    };
    let (r, p) = (mean_frill(&rose_outline()), mean_frill(&peony_outline()));
    assert!(p > 0.05 && r == 0.0, "peony {p} vs rose {r}");
}

#[test]
fn outlines_do_not_depend_on_threads() {
    let o = peony_outline();
    let plant = plant_params(&o, &mut Pcg32::new(5, 1));
    let depth: Vec<f64> = (0..6).map(|i| i as f64 / 5.0).collect();
    let par = petal_outlines(&plant, &o, 99, &depth, 19);
    for (i, got) in par.iter().enumerate() {
        let mut p = plant.clone();
        p.harmonics[0][0] += o.depth_a1 * depth[i];
        let one = measure(&blade::grow(&p, &mut Pcg32::new(derive(99, i as u64), i as u64)), 19);
        assert_eq!(got.0, one, "petal {i}");
    }
}

#[test]
fn bud_hands_outlines_to_the_opening_only_when_the_species_has_them() {
    let mut s = Species::rose();
    let bud = grow_bud(PlantSeed(2), 0, &s, &PackSettings::quick());
    let inputs = bud_inputs(&bud);
    let o = inputs.iter().find(|i| i.name == "outline").expect("outline input");
    assert_eq!(o.values.len(), bud.sheets.len());
    s.outline = None;
    let bud = grow_bud(PlantSeed(2), 0, &s, &PackSettings::quick());
    assert!(!bud_inputs(&bud).iter().any(|i| i.name == "outline" || i.name == "frill"));
}
