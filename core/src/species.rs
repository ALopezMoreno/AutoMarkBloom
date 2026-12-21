//! Species = the ranges a plant's traits are drawn from.
//!
//! Nothing species-specific is hard-coded elsewhere: a plant seed draws one
//! value from each range here. `peony()` and `rose()` are the built-in
//! presets; other species (dahlia, ...) are JSON files with the same fields.

use crate::blade::{apex_notch, BladeParams, BladeSpecies};
use crate::outline::PetalOutline;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Species {
    pub name: String,

    // Layout: shells and the placement automaton.
    /// Number of petal layers (shells), inclusive range.
    pub layers: [u32; 2],
    /// Bud height / width.
    pub aspect: [f64; 2],
    /// Hard cap on petal thickness, in core radii.
    pub max_thickness: [f64; 2],
    /// Thickness at the petal edge as a fraction of the maximum.
    pub edge_thickness: [f64; 2],
    /// Initial room per layer beyond its thickness, in multiples of max thickness.
    pub crumple_room: [f64; 2],
    /// Reach of a primordium's inhibition, as arc length on its shell.
    pub inhibit_sigma: [f64; 2],
    pub inhibit_threshold: [f64; 2],
    /// Chance a free site opens per pass (batch initiation only).
    pub init_prob: [f64; 2],
    /// How primordia are placed (`Initiation`). Missing in older species
    /// JSON, which keeps the original batch rule.
    #[serde(default)]
    pub initiation: Initiation,
    /// Noise on the inhibition field when the next primordium's site is
    /// picked, in units of one primordium's peak inhibition (sequential
    /// initiation only; 0 gives a deterministic, evenly spaced whorl).
    #[serde(default)]
    pub init_jitter: [f64; 2],
    /// Weight of the neighbouring layer's primordia, which staggers layers
    /// (batch: the layer inside, counted toward the threshold; sequential:
    /// the layer outside, steering placement only).
    pub stagger: [f64; 2],
    pub up_prob: [f64; 2],
    pub lateral_prob: [f64; 2],
    /// Fraction of the shell's height the innermost petals reach.
    pub inner_height: [f64; 2],
    /// Polar angle (rad from the bottom pole) where petals attach.
    pub phi_base: [f64; 2],
    /// How far short of the top pole petals stop (rad).
    pub phi_top_gap: [f64; 2],

    // Development: the growth automaton on each petal, and the sepals.
    /// Number of growth stages, inclusive range.
    pub growth_stages: [u32; 2],
    /// Linear growth per stage of an active cell.
    pub growth_rate: [f64; 2],
    /// Growth of a quiet cell, as a fraction of an active one.
    pub quiet_growth: [f64; 2],
    /// Extra growth at the petal margin (ruffling), as a multiple.
    pub edge_boost: [f64; 2],
    /// Base chance a cell is active in a stage.
    pub activity_base: [f64; 2],
    /// Added chance per fraction of active neighbours (patches spread).
    pub activity_neighbor: [f64; 2],
    /// Chance removed by contact pressure (crowded cells slow down).
    pub pressure_inhibition: [f64; 2],
    /// Bending stiffness of a petal at full thickness (scales with t^3).
    /// Stiffer petals fold in broader waves and push the sepals out more.
    pub petal_stiffness: [f64; 2],
    /// How far a petal may stray from its layer, in layer slots.
    pub layer_freedom: [f64; 2],
    /// Sepal resistance to swelling.
    pub sepal_stiffness: [f64; 2],
    /// Sepal rest-size growth over the whole bud stage, as a fraction.
    pub sepal_growth: [f64; 2],
    /// Correlation length of the growth automaton's noise, in petal grid
    /// nodes: neighbouring cells tend to switch on and off together, so
    /// growth comes in coherent patches. 0 gives independent coin flips.
    pub growth_correlation: [f64; 2],
    /// How much a cell's noise carries over from one stage to the next
    /// (0 = fresh each stage, near 1 = patches keep growing for many stages).
    pub growth_persistence: [f64; 2],
    /// Split of growth between length (base to tip) and width. Positive
    /// grows length more, giving waves across the petal; negative grows
    /// width more, giving pleats fanning from base to tip.
    pub growth_anisotropy: [f64; 2],
    /// Resistance to sharp single-cell kinks, as a multiple of
    /// `petal_stiffness`. High values give smooth, broad folds (peony);
    /// 0 lets petals crinkle at the finest scale (papery petals, poppy).
    pub zigzag_bending: [f64; 2],

    // Bud shape (species-wide, drawn per plant).
    /// Egg-shape term of the bud outline: positive broadens the lower body
    /// and narrows the top, negative the reverse, 0 an ellipsoid. Every
    /// shell takes this shape, the core included, so beyond about +-0.12
    /// the core turns visibly triangular.
    pub bud_egg: [f64; 2],
    /// Pointed tip: draws the top pole out (0 rounded, about 0.3 a clearly
    /// pointed bud such as a rose).
    pub bud_point: [f64; 2],
    /// Radius of the central bulb (stamens and carpels), in nominal core radii.
    pub core_size: [f64; 2],

    // Petal latents handed to the opening stage (plant-level means).
    /// Overall size potential of the plant's petals.
    pub size_potential: [f64; 2],
    /// Cupping target of the innermost and outermost layers (0 flat, 1 deep cup).
    pub cup_inner: [f64; 2],
    pub cup_outer: [f64; 2],
    /// Base fold (reflex) target of the innermost and outermost layers.
    pub fold_inner: [f64; 2],
    pub fold_outer: [f64; 2],
    /// Spread of opening onset from outer to inner layers (0 all at once).
    pub onset_spread: [f64; 2],
    /// Relative per-petal noise on latents around the plant targets.
    pub latent_noise: [f64; 2],

    // Rules applied per flower (fixed for the species, not drawn per plant).
    /// Range of a flower's vigour (main vs. side bud, conditions).
    pub vigour: [f64; 2],
    /// Chance a flower has one layer fewer or one more than the plant mean.
    pub layer_jitter: f64,
    /// Relative weights of petal types: flat, cupped, rolled.
    pub petal_type_weights: [f64; 3],
    /// Chance a petal twists clockwise (else anticlockwise).
    pub twist_clockwise: f64,

    // Opening (stage 2).
    /// Shape of the open flower, per layer (see `OpeningShape`).
    /// Not written into the bud's JSON, so bud output is unchanged.
    #[serde(default, skip_serializing)]
    pub opening: OpeningShape,
    /// Petal outlines grown from a Fourier growth field (`outline`), used by
    /// the opening; None keeps the outline the bud's tiling gave.
    /// Not written into the bud's JSON, so bud output is unchanged.
    #[serde(default, skip_serializing)]
    pub outline: Option<PetalOutline>,
}

/// How petal primordia are placed on the shells (see `ca`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Initiation {
    /// Per shell, inner to outer, random order with an inhibition threshold.
    #[default]
    Batch,
    /// One primordium at a time, outermost shell first, each at the site of
    /// lowest inhibition (inhibition model of phyllotaxis).
    Sequential,
}

/// How each layer of petals ends up when open. Pairs are [innermost,
/// outermost] layer; layers between follow `depth^profile` (depth 0
/// innermost, 1 outermost), so a large profile keeps most layers near the
/// inner value and opens only the outer few, like a peony's guard petals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpeningShape {
    /// Angle of a fully open petal's base-to-tip chord from straight up
    /// (radians; pi/2 is horizontal, out to the sepals).
    pub angle: [f64; 2],
    /// How much of the bud's inward curl an open petal keeps, before its
    /// own `cup` latent adds to it (about 1 = still curled like the bud).
    pub curl: [f64; 2],
    pub profile: f64,
}

impl Default for OpeningShape {
    /// Peony: incurved inner petals around a cupped centre, guard petals
    /// opened out to the sepals.
    fn default() -> Self {
        OpeningShape { angle: [0.35, 1.65], curl: [0.8, 0.15], profile: 3.0 }
    }
}

/// Rose petals: broad, obovate, with a shallow notch at the apex (the
/// hand-set rose field of `blade::BladeSpecies::presets`), outer whorls
/// broader than inner ones, as in the CT rose.
pub fn rose_outline() -> PetalOutline {
    let nh = 12;
    let harmonics = crate::blade::add_harmonics(&[[0.8, 0.0], [-0.25, 0.0]], &apex_notch(0.35, 0.18, nh), nh);
    PetalOutline {
        blade: BladeSpecies { name: "rose".into(), params: BladeParams { harmonics, ..BladeParams::default() }, jitter_rel: 0.08, jitter_abs: 0.01 },
        point: [0.0, 0.0],
        depth_a1: -0.3,
    }
}

/// Peony petals: broad and slightly lopsided, with a chaotic (laciniate)
/// margin from the logistic map, and cultivars that range from rounded to
/// pointed tips.
pub fn peony_outline() -> PetalOutline {
    let params = BladeParams {
        harmonics: crate::blade::add_harmonics(&[[0.7, 0.05], [-0.35, 0.0]], &[], 12),
        instab_r: 3.9,
        instab_amp: 0.4,
        instab_sectors: 18,
        ..BladeParams::default()
    };
    PetalOutline {
        blade: BladeSpecies { name: "peony".into(), params, jitter_rel: 0.08, jitter_abs: 0.01 },
        point: [0.0, 0.9],
        depth_a1: 0.0,
    }
}

impl Species {
    pub fn peony() -> Self {
        Species {
            name: "peony".into(),
            opening: OpeningShape::default(),
            outline: Some(peony_outline()),
            layers: [6, 10],
            aspect: [1.0, 1.2],
            max_thickness: [0.035, 0.06],
            edge_thickness: [0.3, 0.5],
            crumple_room: [0.3, 0.7],
            inhibit_sigma: [0.45, 0.75],
            inhibit_threshold: [0.35, 0.6],
            init_prob: [0.2, 0.45],
            initiation: Initiation::Sequential,
            init_jitter: [0.1, 0.3],
            stagger: [0.5, 1.0],
            up_prob: [0.6, 0.9],
            lateral_prob: [0.25, 0.55],
            inner_height: [0.75, 0.9],
            phi_base: [0.45, 0.45],
            phi_top_gap: [0.10, 0.10],
            growth_stages: [10, 14],
            growth_rate: [0.1, 0.16],
            quiet_growth: [0.15, 0.4],
            edge_boost: [0.6, 1.4],
            activity_base: [0.15, 0.3],
            activity_neighbor: [0.4, 0.7],
            pressure_inhibition: [0.3, 0.8],
            petal_stiffness: [60.0, 120.0],
            layer_freedom: [1.5, 3.0],
            sepal_stiffness: [5.0, 25.0],
            sepal_growth: [0.04, 0.12],
            growth_correlation: [1.0, 2.0],
            growth_persistence: [0.5, 0.8],
            growth_anisotropy: [-0.25, 0.15],
            zigzag_bending: [3.0, 5.0],
            bud_egg: [0.0, 0.08],
            bud_point: [0.0, 0.1],
            core_size: [0.85, 1.15],
            size_potential: [0.85, 1.15],
            cup_inner: [0.6, 0.9],
            cup_outer: [0.1, 0.35],
            fold_inner: [0.0, 0.15],
            fold_outer: [0.2, 0.5],
            onset_spread: [0.4, 0.8],
            latent_noise: [0.05, 0.15],
            vigour: [0.85, 1.1],
            layer_jitter: 0.4,
            petal_type_weights: [0.3, 0.6, 0.1],
            twist_clockwise: 0.5,
        }
    }

    /// Hybrid-tea rose: a tall, pointed bud of thin, smooth petals wrapped
    /// tightly round a small centre, about five to a whorl in staggered
    /// layers, opening outside-in to reflexed guard petals and a high,
    /// still-furled centre.
    ///
    /// Tuned on seeds 1-16 against the RIKEN CT rose and rose time-lapses:
    /// open petal chord angles, compared by rank from outer to inner, are
    /// within about 6 degrees RMS of the CT rose's 47 petals; open height /
    /// width is 0.41 (CT 0.44); the open flower is about 2.8 bud widths
    /// across (time-lapses about 2.8). Those figures predate sequential
    /// initiation. With it, and `inhibit_sigma` raised from 0.42-0.55 so the
    /// outer whorl keeps about five petals, petal count runs 22-49 over seeds
    /// 1-40 (mean 35; CT 47), about 5.4 on the outer shell falling to 3.5.
    /// Grown outlines (`rose_outline`) open the guard petals broad, widest
    /// at about two thirds of their length.
    pub fn rose() -> Self {
        Species {
            name: "rose".into(),
            opening: OpeningShape { angle: [0.3, 1.8], curl: [0.9, 0.1], profile: 2.6 },
            outline: Some(rose_outline()),
            layers: [7, 10],
            aspect: [1.35, 1.6],
            max_thickness: [0.03, 0.045],
            edge_thickness: [0.3, 0.45],
            crumple_room: [0.15, 0.35],
            inhibit_sigma: [0.46, 0.6],
            inhibit_threshold: [0.45, 0.6],
            init_prob: [0.35, 0.55],
            initiation: Initiation::Sequential,
            init_jitter: [0.05, 0.15],
            stagger: [0.4, 0.7],
            up_prob: [0.55, 0.75],
            lateral_prob: [0.6, 0.8],
            inner_height: [0.85, 0.95],
            phi_base: [0.45, 0.45],
            phi_top_gap: [0.06, 0.06],
            growth_stages: [10, 13],
            growth_rate: [0.08, 0.12],
            quiet_growth: [0.4, 0.6],
            edge_boost: [0.2, 0.5],
            activity_base: [0.25, 0.4],
            activity_neighbor: [0.3, 0.5],
            pressure_inhibition: [0.5, 0.9],
            petal_stiffness: [90.0, 150.0],
            layer_freedom: [1.0, 2.0],
            sepal_stiffness: [10.0, 25.0],
            sepal_growth: [0.04, 0.1],
            growth_correlation: [2.0, 3.0],
            growth_persistence: [0.6, 0.85],
            growth_anisotropy: [0.0, 0.25],
            zigzag_bending: [5.0, 8.0],
            bud_egg: [0.05, 0.1],
            bud_point: [0.25, 0.4],
            core_size: [0.55, 0.75],
            size_potential: [0.7, 0.9],
            cup_inner: [0.75, 0.95],
            cup_outer: [0.0, 0.2],
            fold_inner: [0.0, 0.1],
            fold_outer: [0.3, 0.6],
            onset_spread: [0.5, 0.8],
            latent_noise: [0.05, 0.12],
            vigour: [0.85, 1.1],
            layer_jitter: 0.3,
            petal_type_weights: [0.2, 0.75, 0.05],
            twist_clockwise: 0.5,
        }
    }

    /// A built-in preset by name ("peony", "rose").
    pub fn builtin(name: &str) -> Option<Self> {
        match name {
            "peony" => Some(Self::peony()),
            "rose" => Some(Self::rose()),
            _ => None,
        }
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}
