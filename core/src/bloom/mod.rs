//! Stage 2 (flowering): opening a packed bud into a flower.
//!
//! Opening is a Markov chain over the whole flower. Its state is every
//! petal's geometry plus a set of named `channels`. Each step:
//!
//! 1. `channels`: every channel moves by its declared rule (fixed,
//!    mean-reverting drift, or windowed growth toward a target). The
//!    stepper never knows what a channel means.
//! 2. `consume`: the geometry channels become rest lengths, rest curvature
//!    and thickness for each petal.
//! 3. `relax`: the petals relax toward that rest shape against each other.
//!
//! Which channels exist and how they are wired is data (`program`), so new
//! latents such as colour gradients are added without changing 1-3. The
//! chain draws only from the flower's stream, so siblings on a plant open
//! differently from the same bud.

pub mod channels;
pub mod consume;
pub mod contact;
pub mod detail;
pub mod export;
pub mod program;
pub mod relax;

pub use channels::{ChannelSpec, Channels, Input, Param, Rule, Scope};
pub use relax::RelaxSettings;

use crate::math;
use crate::sheet::Sheet;
use crate::Bud;

#[derive(Clone, Debug)]
pub struct BloomSettings {
    /// Opening frames after the bud (t = 1/frames .. 1).
    pub frames: usize,
    /// Chain steps per frame.
    pub substeps: usize,
    /// The flower's complexity: how finely its petals are resolved while it
    /// opens, as the number of grid nodes per petal relative to the bud's
    /// 11 x 19 control grid (1 = the bud's grid). The grid spacing is the
    /// bud's divided by sqrt(complexity), so the cost of an opening grows
    /// about linearly with it, and the shortest wave a petal can hold
    /// (`RelaxSettings::bend_cells`) shrinks with the spacing: higher
    /// complexity gives finer frills and crumples from the same growth.
    pub complexity: f64,
    pub relax: RelaxSettings,
}

impl Default for BloomSettings {
    fn default() -> Self {
        BloomSettings { frames: 24, substeps: 1, complexity: 1.0, relax: RelaxSettings::default() }
    }
}

/// Opening control grid (across, along) for a complexity: the bud's 11 x 19
/// with each spacing divided by sqrt(complexity).
pub fn opening_grid(complexity: f64) -> (usize, usize) {
    let (bu, bv) = (crate::sheet::NU - 1, crate::sheet::NV - 1);
    let r = math::sqrt(complexity.max(1.0));
    // Across, an even number of spans keeps a centre column.
    let su = 2 * (math::round(0.5 * bu as f64 * r) as usize).max(bu / 2);
    (su + 1, (math::round(bv as f64 * r) as usize).max(bv) + 1)
}

/// Samples per bud grid span in the exported flower: the canonical 2, or
/// more so the exported grid is at least as fine as the opening's.
pub fn export_samples(complexity: f64) -> usize {
    let (nu, nv) = opening_grid(complexity);
    let (bu, bv) = (crate::sheet::NU - 1, crate::sheet::NV - 1);
    crate::export::SAMPLES_ALONG.max((nu - 1).div_ceil(bu)).max((nv - 1).div_ceil(bv))
}

/// One opening frame: geometry and channels at time t.
#[derive(Clone)]
pub struct Frame {
    pub t: f64,
    /// Per petal, v-major control grid positions and thickness.
    pub pos: Vec<Vec<[f64; 3]>>,
    pub thick: Vec<Vec<f64>>,
    pub channels: Channels,
    pub energy: f64,
    pub max_overlap: f64,
}

pub struct Opening {
    pub flower_index: u64,
    /// Control grid of every frame's petals (across, along).
    pub grid: (usize, usize),
    /// Samples per bud grid span of the exported flower (`export_samples`).
    pub export_samples: usize,
    pub frames: Vec<Frame>,
}

/// Sub-stream of the flower seed for the opening chain (far from the bud's
/// small stream numbers).
pub const STREAM_OPENING: u64 = 0x0B10_0000;

/// The flower's chain seed, from the plant's per-flower stream.
pub fn flower_seed(bud: &Bud, flower_index: u64) -> u64 {
    crate::rng::derive(bud.seed.flower_seed(flower_index), STREAM_OPENING)
}

/// The bud's channels (`Bud::channels`) as opening inputs. Every channel
/// the bud declares comes through by name, whatever it is, plus each
/// petal's `layer_depth` (0 innermost layer, 1 outermost).
pub fn bud_inputs(bud: &Bud) -> Vec<Input> {
    use crate::channels::Scope as S;
    let petals = bud.sheets.len();
    let top = bud.sheets.iter().map(|s| s.layer).max().unwrap_or(0).max(1) as f64;
    let depth = Input {
        name: "layer_depth".into(),
        scope: Scope::Petal,
        dims: 1,
        values: bud.sheets.iter().map(|s| vec![s.layer as f64 / top]).collect(),
        labels: None,
    };
    let mut inputs: Vec<Input> = bud.channels
        .decls
        .iter()
        .map(|d| {
            let v = bud.channels.get(&d.name).unwrap_or(&[]);
            let (scope, values) = match d.scope {
                S::Flower => (Scope::Flower, vec![v.to_vec()]),
                S::Petal => (Scope::Petal, v.chunks(d.dims).map(|c| c.to_vec()).collect()),
                S::Point => {
                    let per = v.len() / petals.max(1);
                    (Scope::Point, v.chunks(per.max(1)).map(|c| c.to_vec()).collect())
                }
            };
            Input { name: d.name.clone(), scope, dims: d.dims, values, labels: d.labels.clone() }
        })
        .collect();
    if let Some(o) = &bud.species.outline {
        // Grown petal outlines (see `outline`): the plant's field from its
        // own stream, each petal's blade from the flower's.
        use crate::traits::STREAM_OUTLINE;
        let plant = crate::outline::plant_params(o, &mut bud.seed.rng(STREAM_OUTLINE));
        let seed = crate::rng::derive(bud.seed.flower_seed(bud.flower.index), STREAM_OUTLINE);
        let d: Vec<f64> = depth.values.iter().map(|v| v[0]).collect();
        let rows = bud.sheets.first().map_or(2, |s| s.grid().1);
        let grown = crate::outline::petal_outlines(&plant, o, seed, &d, rows);
        let input = |name: &str, dims: usize, values: Vec<Vec<f64>>| Input { name: name.into(), scope: Scope::Petal, dims, values, labels: None };
        inputs.push(input("outline", rows, grown.iter().map(|g| g.outline.clone()).collect()));
        inputs.push(input("margin", 2 * rows, grown.iter().map(|g| g.margin.clone()).collect()));
    }
    if !inputs.iter().any(|i| i.name == depth.name) {
        inputs.push(depth);
    }
    inputs
}

/// The bud's petals with their laid-out (pre-packing) shapes, on the bud's
/// own control grid.
pub fn bud_grids(bud: &Bud) -> Vec<relax::Grid> {
    petal_grids(bud, 1.0)
}

/// The bud's petals on the opening grid for `complexity` (`opening_grid`):
/// packed and laid shapes resampled from the same spline surface the bud
/// draws, thickness and growth interpolated linearly.
pub fn petal_grids(bud: &Bud, complexity: f64) -> Vec<relax::Grid> {
    let (nu, nv) = opening_grid(complexity);
    let seed = flower_seed(bud, bud.flower.index);
    bud_grids_native(bud)
        .into_iter()
        .enumerate()
        .map(|(p, g)| {
            if (g.nu, g.nv) == (nu, nv) {
                return g;
            }
            // Growth below the bud grid (`detail`): the bud's growth rule at
            // the opening grid's node scale, on top of the recorded growth.
            let growth = if g.growth.is_empty() {
                vec![]
            } else {
                let flat: Vec<f64> = g.growth.iter().flat_map(|x| x.iter().cloned()).collect();
                let bud_grid = detail::Grids { bud: (g.nu, g.nv), fine: (nu, nv) };
                let spread = detail::interior_spread(&g.growth, g.nu, g.nv);
                let fine = detail::subgrid_log_growth(seed, p, spread, bud.traits.growth_correlation, bud_grid);
                crate::sheet::resample_field(&flat, 2, g.nu, g.nv, nu, nv)
                    .chunks(2)
                    .zip(&fine)
                    .map(|(c, &d)| {
                        let k = math::exp(d);
                        [c[0] * k, c[1] * k]
                    })
                    .collect()
            };
            relax::Grid {
                pos: crate::sheet::resample(&g.pos, g.nu, g.nv, nu, nv),
                laid: crate::sheet::resample(&g.laid, g.nu, g.nv, nu, nv),
                thick: crate::sheet::resample_field(&g.thick, 1, g.nu, g.nv, nu, nv),
                growth,
                nu,
                nv,
            }
        })
        .collect()
}

fn bud_grids_native(bud: &Bud) -> Vec<relax::Grid> {
    bud.sheets
        .iter()
        .enumerate()
        .map(|(i, sh)| {
            let laid = Sheet::from_patch(&bud.layout.petals[sh.petal], &bud.shells, &bud.traits).expect("packed petals came from patches");
            {
                let (nu, nv) = sh.grid();
                let growth = bud.growth.get(i).map_or(vec![], |g| g.along.iter().zip(&g.across).map(|(&a, &c)| [a, c]).collect());
                relax::Grid { pos: sh.pos.clone(), laid: laid.pos, thick: sh.thick.clone(), growth, nu, nv }
            }
        })
        .collect()
}

/// Open `bud` with the given channel program and inputs.
pub fn open_with(bud: &Bud, specs: &[ChannelSpec], inputs: &[Input], s: &BloomSettings) -> Result<Opening, channels::ChannelError> {
    let grids = petal_grids(bud, s.complexity);
    let grid = grids.first().map_or(opening_grid(s.complexity), |g| (g.nu, g.nv));
    let nodes: Vec<usize> = grids.iter().map(|g| g.pos.len()).collect();
    let mut ch = Channels::new(specs, inputs, &nodes, flower_seed(bud, bud.flower.index))?;
    let mut flower = relax::Flower::new(&grids, &bud.shells, &s.relax);
    let steps = s.frames * s.substeps.max(1);
    let mut frames = Vec::with_capacity(s.frames);
    for k in 0..steps {
        let (t0, t1) = (k as f64 / steps as f64, (k + 1) as f64 / steps as f64);
        ch.step(t0, t1);
        let targets: Vec<_> = flower.petals.iter().enumerate().map(|(p, pt)| pt.targets(&ch, p)).collect();
        let energy = flower.relax(&targets, &s.relax);
        if (k + 1) % s.substeps.max(1) == 0 {
            let split = |p: usize| flower.offset[p]..flower.offset[p] + nodes[p];
            frames.push(Frame {
                t: t1,
                pos: (0..nodes.len()).map(|p| flower.x[split(p)].to_vec()).collect(),
                thick: (0..nodes.len()).map(|p| flower.thick[split(p)].to_vec()).collect(),
                channels: ch.clone(),
                energy,
                max_overlap: flower.max_overlap(),
            });
        }
    }
    Ok(Opening { flower_index: bud.flower.index, grid, export_samples: export_samples(s.complexity), frames })
}

/// Open `bud` with the default program and the bud's latents.
pub fn open_flower(bud: &Bud, s: &BloomSettings) -> Opening {
    open_with(bud, &program::default_program(&bud.species), &bud_inputs(bud), s).expect("default program is well formed")
}
