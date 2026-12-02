use automark_core::bloom::relax::RelaxSettings;
use automark_core::bloom::{self, BloomSettings};
use automark_core::{grow_bud, measure, PackSettings, PlantSeed, Species};

#[test]
fn statistics_are_finite_and_opening_widens() {
    let bud = grow_bud(PlantSeed(11), 0, &Species::peony(), &PackSettings::quick());
    let b = measure::bud_stats(&bud);
    assert_eq!(b.scalars["petal_count"] as usize, bud.sheets.len());
    for (k, v) in &b.scalars {
        assert!(v.is_finite(), "{k} = {v}");
    }
    let s = BloomSettings { frames: 6, relax: RelaxSettings { iterations: 25, ..RelaxSettings::default() }, ..BloomSettings::default() };
    let o = bloom::open_flower(&bud, &s);
    let st = measure::opening_stats(&bud, &o);
    let w = &st.series["side_width"];
    assert_eq!(w.len(), 7, "bud frame plus 6 opening frames");
    assert!(w.last().unwrap() > &w[0], "the flower gets wider as it opens");
    let a = &st.series["silhouette_angle"];
    assert!(a.last().unwrap() > &a[0], "the outline opens out");
}
