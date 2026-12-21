//! The bilayer model's inputs, as a scenario gives them (`models.bilayer`).
//!
//! Each face's **target growth rate** is a sum of terms, each a tensor field
//! on the half-disc in log-growth per unit development time (development
//! runs from t = 0 to 1, so a constant rate is also the total log-growth).
//! Terms are projected onto the basis, so a model at low complexity sees a
//! smoothed version of them: what a term can express is limited by the
//! basis, never by a per-petal handle.

use super::basis::Matern;
use super::outline::blade_log_metric;
use crate::blade::{self, BladeParams};
use crate::math;
use crate::petal::Sym2;
use crate::rng::Pcg32;
use serde::{Deserialize, Serialize};

/// Direction of a term's growth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    /// The same in every direction.
    Iso,
    /// Along the line from the base point (proximodistal).
    Radial,
    /// Across that line, parallel to the margin.
    Tangential,
    /// Across the petal (x).
    Across,
    /// Along the petal's axis (y).
    Along,
}

impl Dir {
    /// Unit-trace-free-or-not tensor of this direction at angle psi.
    pub fn tensor(self, psi: f64) -> Sym2 {
        let (s, c) = (math::sin(psi), math::cos(psi));
        match self {
            Dir::Iso => [1.0, 0.0, 1.0],
            Dir::Radial => [s * s, s * c, c * c],
            Dir::Tangential => [c * c, -s * c, s * s],
            Dir::Across => [1.0, 0.0, 0.0],
            Dir::Along => [0.0, 0.0, 1.0],
        }
    }
}

/// Which distance a profile is a function of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coord {
    /// From the base point.
    #[default]
    R,
    /// From the attachment edge.
    Y,
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn default_soft() -> f64 {
    0.1
}

/// One additive term of a face's target growth rate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Term {
    /// The same tensor everywhere.
    Uniform { t: Sym2 },
    /// `amp * s^power` in direction `dir`, optionally only within a band
    /// `[lo, hi]` of s with soft edges `soft` wide. s is the distance from
    /// the base point (`of: "r"`, default) or from the attachment edge
    /// (`of: "y"`, the height up the petal).
    Profile {
        dir: Dir,
        amp: f64,
        #[serde(default)]
        power: f64,
        #[serde(default)]
        of: Coord,
        #[serde(default)]
        band: Option<[f64; 2]>,
        #[serde(default = "default_soft")]
        soft: f64,
    },
    /// The species' blade growth field (`blade::field`, its harmonics on
    /// theta = 2 psi) as the angular spectrum of radial growth: the margin
    /// at angle psi ends `1 + extension * G(psi) / max G` primordium radii
    /// from the base point, and the tissue between grows as the planar map
    /// that takes it there (see `outline`). Half of the map's log-metric per
    /// face, so a term listed under `both` grows exactly that flat petal.
    ///
    /// `jitter`, when given, is the lower-triangular (Cholesky) factor of
    /// the covariance of `[a1, b1, ..., aK, bK, extension]` across petals:
    /// each petal draws its own field from it once, so a species fitted to
    /// measured outlines carries their spread as well as their mean.
    Blade {
        harmonics: Vec<[f64; 2]>,
        extension: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jitter: Option<Vec<Vec<f64>>>,
    },
    /// Logistic-map instability along the margin (as in `blade`): the map
    /// `x -> r x (1 - x)` iterated across `sectors` sectors after a burn-in
    /// gives a growth multiplier per sector, fading from apex to base. The
    /// term is `(multiplier - 1) * r^power` in direction `dir`. Below r = 3
    /// it is zero; above about 3.57 it differs on every petal.
    Logistic {
        r: f64,
        amp: f64,
        sectors: usize,
        dir: Dir,
        #[serde(default)]
        power: f64,
    },
}

/// Smallest extension a jittered petal may draw (the margin must stay
/// outside the primordium).
const MIN_EXTENSION: f64 = 0.5;

/// One petal's blade field: the mean plus `jitter * z`, z standard normal
/// over `[a1, b1, ..., aK, bK, extension]`. A factor must cover all 2K + 1
/// entries; without one the mean is returned.
fn blade_draw(h: &[[f64; 2]], extension: f64, jitter: Option<&[Vec<f64>]>, rng: &mut Pcg32) -> (Vec<[f64; 2]>, f64) {
    let mut x: Vec<f64> = h.iter().flatten().copied().chain(std::iter::once(extension)).collect();
    if let Some(l) = jitter {
        assert_eq!(l.len(), x.len(), "blade jitter: factor is {} rows for {} entries", l.len(), x.len());
        let z: Vec<f64> = (0..x.len()).map(|_| rng.normal()).collect();
        for (xi, row) in x.iter_mut().zip(l) {
            *xi += row.iter().zip(&z).map(|(a, b)| a * b).sum::<f64>();
        }
    }
    let ext = x.pop().unwrap_or(extension).max(MIN_EXTENSION);
    (x.chunks(2).map(|c| [c[0], c[1]]).collect(), ext)
}

/// A term ready to evaluate (random parts drawn).
pub enum Ready {
    Uniform(Sym2),
    Profile {
        dir: Dir,
        amp: f64,
        power: f64,
        of: Coord,
        band: Option<[f64; 2]>,
        soft: f64,
    },
    Blade {
        harmonics: Vec<[f64; 2]>,
        extension: f64,
        gmax: f64,
    },
    Logistic {
        mult: Vec<f64>,
        dir: Dir,
        power: f64,
    },
}

impl Term {
    pub fn is_logistic(&self) -> bool {
        matches!(self, Term::Logistic { .. })
    }

    /// Draw the term's random parts (only `Logistic` has any) from `rng`.
    pub fn ready(&self, rng: &mut Pcg32) -> Ready {
        match self {
            Term::Uniform { t } => Ready::Uniform(*t),
            Term::Profile { dir, amp, power, of, band, soft } => Ready::Profile {
                dir: *dir,
                amp: *amp,
                power: *power,
                of: *of,
                band: *band,
                soft: *soft,
            },
            Term::Blade { harmonics, extension, jitter } => {
                let (harmonics, extension) = blade_draw(harmonics, *extension, jitter.as_deref(), rng);
                let harmonics = &harmonics;
                let gmax = (0..=2000)
                    .map(|i| blade::field(harmonics, 2.0 * (-std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / 2000.0)))
                    .fold(1e-9, f64::max);
                Ready::Blade {
                    harmonics: harmonics.clone(),
                    extension,
                    gmax,
                }
            }
            Term::Logistic { r, amp, sectors, dir, power } => {
                let p = BladeParams {
                    instab_r: *r,
                    instab_amp: *amp,
                    instab_sectors: *sectors,
                    ..BladeParams::default()
                };
                Ready::Logistic {
                    mult: blade::instability(&p, rng),
                    dir: *dir,
                    power: *power,
                }
            }
        }
    }
}

impl Ready {
    /// The term's mean growth rate at polar (r, psi) over development time
    /// [t0, t1]: constant for every term but `Blade`, whose map extends
    /// linearly in time, so its log-metric is compatible (grows a flat
    /// petal) at every moment, not only at the end.
    pub fn rate(&self, r: f64, psi: f64, t0: f64, t1: f64) -> Sym2 {
        match self {
            Ready::Blade { harmonics, extension, gmax } => {
                let (a, b) = (blade_log_metric(harmonics, extension * t0, *gmax, r, psi), blade_log_metric(harmonics, extension * t1, *gmax, r, psi));
                let k = 0.5 / (t1 - t0).max(1e-12);
                [(b[0] - a[0]) * k, (b[1] - a[1]) * k, (b[2] - a[2]) * k]
            }
            _ => self.at(r, psi),
        }
    }

    /// The term's total over development (t = 0 to 1) at polar (r, psi).
    pub fn at(&self, r: f64, psi: f64) -> Sym2 {
        let sc = |t: Sym2, s: f64| [t[0] * s, t[1] * s, t[2] * s];
        match self {
            Ready::Uniform(t) => *t,
            Ready::Profile { dir, amp, power, of, band, soft } => {
                let x = match of {
                    Coord::R => r,
                    Coord::Y => r * math::cos(psi),
                };
                let mut v = amp * if *power == 0.0 { 1.0 } else { math::pow(x, *power) };
                if let Some([lo, hi]) = band {
                    let s = soft.max(1e-6);
                    v *= smoothstep((x - lo) / s + 0.5) * (1.0 - smoothstep((x - hi) / s + 0.5));
                }
                sc(dir.tensor(psi), v)
            }
            Ready::Blade { harmonics, extension, gmax } => sc(blade_log_metric(harmonics, *extension, *gmax, r, psi), 0.5),
            Ready::Logistic { mult, dir, power } => {
                let m = blade::sector_lerp(mult, psi) - 1.0;
                sc(dir.tensor(psi), m * if *power == 0.0 { 1.0 } else { math::pow(r, *power) })
            }
        }
    }
}

fn default_complexity() -> usize {
    48
}
fn default_steps() -> usize {
    24
}
fn default_frames() -> usize {
    6
}
fn default_reversion() -> f64 {
    3.0
}

/// Inputs of the bilayer model (`models.bilayer` in a scenario).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BilayerInputs {
    /// Modes kept in the basis.
    #[serde(default = "default_complexity")]
    pub complexity: usize,
    /// Markov steps over development (t = 0 to 1).
    #[serde(default = "default_steps")]
    pub steps: usize,
    /// Frames the sandbox relaxes and records, evenly spread over the steps.
    #[serde(default = "default_frames")]
    pub frames: usize,
    /// Target rate terms of the upper (+normal) face, the lower face, and
    /// both faces alike.
    #[serde(default)]
    pub upper: Vec<Term>,
    #[serde(default)]
    pub lower: Vec<Term>,
    #[serde(default)]
    pub both: Vec<Term>,
    /// Log-growth of thickness over development (uniform).
    #[serde(default)]
    pub thick_growth: f64,
    /// Mean reversion of the rates toward their targets, per unit time.
    #[serde(default = "default_reversion")]
    pub reversion: f64,
    /// Stationary noise of the rates: the faces' mean (in-plane growth) and
    /// half their difference (curvature). Off when the scenario switches
    /// the Markov ingredient off.
    #[serde(default)]
    pub noise_mid: Option<Matern>,
    #[serde(default)]
    pub noise_diff: Option<Matern>,
    /// Per-petal variation of the targets (drawn once).
    #[serde(default)]
    pub jitter_mid: Option<Matern>,
    #[serde(default)]
    pub jitter_diff: Option<Matern>,
    /// Per-petal variation of log-thickness (drawn once).
    #[serde(default)]
    pub jitter_thick: Option<Matern>,
}

impl Default for BilayerInputs {
    fn default() -> Self {
        serde_json::from_str("{}").expect("defaults")
    }
}
