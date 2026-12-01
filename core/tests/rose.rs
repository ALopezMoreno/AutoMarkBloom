//! The rose preset grows a tall, pointed bud of about five petals a whorl
//! and opens to reflexed guard petals round an upright centre.

use automark_core::bloom::{open_flower, BloomSettings};
use automark_core::sheet::{idx, NU, NV};
use automark_core::{grow_bud, PackSettings, PlantSeed, Species};

fn chord_angle(pos: &[[f64; 3]]) -> f64 {
    let (b, t) = (pos[idx(NU / 2, 0)], pos[idx(NU / 2, NV - 1)]);
    let (dx, dy, dz) = (t[0] - b[0], t[1] - b[1], t[2] - b[2]);
    (dx * dx + dy * dy).sqrt().atan2(dz)
}

#[test]
fn builtin_names() {
    assert_eq!(Species::builtin("rose"), Some(Species::rose()));
    assert_eq!(Species::builtin("peony"), Some(Species::peony()));
    assert_eq!(Species::builtin("tulip"), None);
}

#[test]
fn rose_bud_is_tall_and_has_rose_petal_counts() {
    let s = Species::rose();
    for seed in [2, 11] {
        let bud = grow_bud(PlantSeed(seed), 0, &s, &PackSettings::quick());
        assert!(bud.shells.aspect > 1.3 && bud.shells.point > 0.2, "seed {seed}: not a pointed rose bud");
        let n = bud.sheets.len();
        assert!((18..=50).contains(&n), "seed {seed}: {n} petals");
        let cap = bud.traits.max_thickness;
        assert!(bud.sheets.iter().flat_map(|p| p.thick.iter()).all(|&t| t > 0.0 && t <= cap));
    }
}

#[test]
fn rose_opens_outer_petals_past_horizontal() {
    let s = Species::rose();
    let bud = grow_bud(PlantSeed(2), 0, &s, &PackSettings::quick());
    let o = open_flower(&bud, &BloomSettings { frames: 6, ..BloomSettings::default() });
    let last = o.frames.last().unwrap();
    let outer = bud.traits.layers - 1;
    let mut inner_max: f64 = 0.0;
    let mut outer_min = f64::INFINITY;
    for (sheet, pos) in bud.sheets.iter().zip(&last.pos) {
        let a = chord_angle(pos);
        if sheet.layer == 0 {
            inner_max = inner_max.max(a);
        }
        if sheet.layer == outer {
            outer_min = outer_min.min(a);
        }
    }
    assert!(outer_min > 1.5, "guard petals at {outer_min} rad");
    assert!(inner_max < 0.7, "centre petals at {inner_max} rad");
}
