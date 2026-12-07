//! What both petal models share (Phase 0 of the two-branch plan): the
//! common currency they convert to and from, and the interface they both
//! implement, so the cross-studies can run either model on the same inputs.
//!
//! **The common currency is `Fields`**: one log-growth tensor per face
//! (upper, lower) and a thickness, at every vertex of a canonical mesh of the
//! reference half-disc (`primordium`). The bilayer branch's coefficients
//! project onto it and back; the colony branch coarse-grains its cells onto
//! it and can populate cells from it. Sampling on a fixed canonical mesh,
//! rather than in a basis, keeps Phase 0 free of the bilayer branch's basis
//! choice.
//!
//! **From fields to rest state** (`rest_from_fields`): with L+ and L- the
//! faces' log-growth (stretch U = exp(L), metric U^2 = exp(2L)), the mid
//! surface's rest metric is exp(L+ + L-) (the faces' mean log-growth) and
//! its rest curvature is the faces' metric difference over twice the
//! thickness, b = (exp(2L-) - exp(2L+)) / (2h): the face that grew more
//! ends up on the outside, convex. A rest length is an edge's length in the
//! rest metric; a rest dihedral is the dihedral of the hinge's four
//! vertices placed on the rest forms' osculating quadric at the edge.

pub mod bilayer;
pub mod colony;
pub mod exchange;
pub mod measure;

use crate::math;
use crate::primordium::{half_disc, HalfDisc};
use crate::rng::Pcg32;
use crate::shell::{self, Mesh, Rest};
use serde::{Deserialize, Serialize};

/// A symmetric 2x2 tensor in the half-disc's plane coordinates: [xx, xy, yy].
pub type Sym2 = [f64; 3];

/// Rings of the canonical half-disc the common currency is sampled on.
pub const CANONICAL_RINGS: usize = 32;

/// The common currency: per-vertex fields on a half-disc mesh.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fields {
    pub rings: usize,
    /// Log-growth of the upper (+normal) face, per vertex.
    pub upper: Vec<Sym2>,
    /// Log-growth of the lower face, per vertex.
    pub lower: Vec<Sym2>,
    /// Thickness per vertex, in primordium radii.
    pub thick: Vec<f64>,
}

impl Fields {
    /// No growth, uniform thickness, on a half-disc with `rings` rings.
    pub fn flat(rings: usize, thick: f64) -> Fields {
        let n = half_disc(rings).mesh.n;
        Fields { rings, upper: vec![[0.0; 3]; n], lower: vec![[0.0; 3]; n], thick: vec![thick; n] }
    }
}

/// Which of the project's three ingredients a model run has switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ingredients {
    pub cellular_automaton: bool,
    pub markov: bool,
    pub logistic_map: bool,
}

impl Default for Ingredients {
    fn default() -> Self {
        Ingredients { cellular_automaton: true, markov: true, logistic_map: true }
    }
}

/// What a model gets from outside the petal at each step.
#[derive(Clone, Debug, Default)]
pub struct Signals {
    /// Opening or development time, 0 to 1.
    pub t: f64,
    /// Contact pressure per vertex of the model's own mesh, if known.
    pub pressure: Option<Vec<f64>>,
}

/// One petal's mechanics, ready for the shell relaxation.
pub struct Body {
    pub mesh: Mesh,
    pub rest: Rest,
    /// Starting positions (the reference plane, or the last frame).
    pub start: Vec<[f64; 3]>,
    pub pinned: Vec<bool>,
}

/// The interface both exploration branches implement.
pub trait PetalModel {
    type State: Clone;
    fn name(&self) -> &'static str;
    fn init(&self, seed: u64) -> Self::State;
    /// One Markov step of the petal's own state.
    fn step(&self, state: &mut Self::State, signals: &Signals, rng: &mut Pcg32);
    /// Rest state on the model's own mesh.
    fn body(&self, state: &Self::State) -> Body;
    /// Project onto the common currency.
    fn to_fields(&self, state: &Self::State) -> Fields;
    /// Build a state from the common currency.
    fn from_fields(&self, fields: &Fields, seed: u64) -> Self::State;
    fn ingredients(&self) -> Ingredients;
}

fn exp_sym(l: Sym2) -> Sym2 {
    // exp of a symmetric 2x2 matrix via its eigen-decomposition.
    let (a, b, d) = (l[0], l[1], l[2]);
    let m = 0.5 * (a + d);
    let r = math::sqrt(0.25 * (a - d) * (a - d) + b * b);
    let (e1, e2) = (math::exp(m + r), math::exp(m - r));
    if r < 1e-12 {
        return [e1, 0.0, e1];
    }
    // P1 = (L - (m - r) I) / (2r), P2 = I - P1.
    let p1 = [(a - (m - r)) / (2.0 * r), b / (2.0 * r), (d - (m - r)) / (2.0 * r)];
    [e2 + (e1 - e2) * p1[0], (e1 - e2) * p1[1], e2 + (e1 - e2) * p1[2]]
}

fn quad(t: Sym2, v: [f64; 2]) -> f64 {
    t[0] * v[0] * v[0] + 2.0 * t[1] * v[0] * v[1] + t[2] * v[1] * v[1]
}

fn scale(t: Sym2, s: f64) -> Sym2 {
    [t[0] * s, t[1] * s, t[2] * s]
}

fn add(a: Sym2, b: Sym2) -> Sym2 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Rest metric and rest curvature at one vertex.
fn forms(f: &Fields, v: usize) -> (Sym2, Sym2) {
    let a = exp_sym(add(f.upper[v], f.lower[v]));
    let (ap, am) = (exp_sym(scale(f.upper[v], 2.0)), exp_sym(scale(f.lower[v], 2.0)));
    let h = f.thick[v].max(1e-12);
    let b = scale(add(am, scale(ap, -1.0)), 0.5 / h);
    (a, b)
}

/// Shell rest state of `fields` on their own half-disc mesh.
pub fn rest_from_fields(hd: &HalfDisc, fields: &Fields) -> Rest {
    let mesh = &hd.mesh;
    let p2 = |v: usize| [hd.pos[v][0], hd.pos[v][1]];
    let fv: Vec<(Sym2, Sym2)> = (0..mesh.n).map(|v| forms(fields, v)).collect();
    let mid = |p: usize, q: usize| (scale(add(fv[p].0, fv[q].0), 0.5), scale(add(fv[p].1, fv[q].1), 0.5));
    let length: Vec<f64> = mesh
        .edges
        .iter()
        .map(|e| {
            let d = [p2(e[1])[0] - p2(e[0])[0], p2(e[1])[1] - p2(e[0])[1]];
            math::sqrt(quad(mid(e[0], e[1]).0, d))
        })
        .collect();
    // Rest dihedral: place the hinge's four vertices on the osculating
    // quadric of the rest forms at the edge's midpoint m, in a local chart
    // that is isometric there: (S (p - m), 1/2 (p - m)^T b (p - m)) with
    // S = exp((L+ + L-)/2) the square root of the rest metric; then measure
    // the dihedral of those four points. Exact for any constant rest metric
    // and curvature, whatever the edge's direction.
    let lsum: Vec<Sym2> = (0..mesh.n).map(|v| scale(add(fields.upper[v], fields.lower[v]), 0.5)).collect();
    let angle: Vec<f64> = mesh
        .hinges
        .iter()
        .map(|h| {
            let (_, b) = mid(h.v[0], h.v[1]);
            let s = exp_sym(scale(add(lsum[h.v[0]], lsum[h.v[1]]), 0.5));
            let m = [0.5 * (p2(h.v[0])[0] + p2(h.v[1])[0]), 0.5 * (p2(h.v[0])[1] + p2(h.v[1])[1])];
            let lift = |v: usize| -> [f64; 3] {
                let d = [p2(v)[0] - m[0], p2(v)[1] - m[1]];
                [s[0] * d[0] + s[1] * d[1], s[1] * d[0] + s[2] * d[1], 0.5 * quad(b, d)]
            };
            let mut local = vec![[0.0; 3]; mesh.n.max(1)];
            // Only the hinge's own four vertices are read.
            for v in [h.v[0], h.v[1], h.a, h.b] {
                local[v] = lift(v);
            }
            shell::dihedral(&local, h)
        })
        .collect();
    let thick: Vec<f64> = fields.thick.clone();
    let (k_stretch, k_bend) = shell::weights(mesh, &length, &thick);
    Rest { length, k_stretch, angle, k_bend }
}

/// The simplest model: fields prescribed by a scenario and never stepped.
/// It exercises the interface and the sandbox before either branch has a
/// real model, and is the baseline both branches' cross-runs start from.
pub struct Prescribed {
    pub fields: Fields,
    /// Radius of the pinned claw at the base, in primordium radii.
    pub claw: f64,
}

impl PetalModel for Prescribed {
    type State = Fields;
    fn name(&self) -> &'static str {
        "prescribed"
    }
    fn init(&self, _seed: u64) -> Fields {
        self.fields.clone()
    }
    fn step(&self, _state: &mut Fields, _signals: &Signals, _rng: &mut Pcg32) {}
    fn body(&self, state: &Fields) -> Body {
        let hd = half_disc(state.rings);
        let rest = rest_from_fields(&hd, state);
        let pinned = (0..hd.mesh.n).map(|v| hd.base[v] && hd.polar[v][0] <= self.claw + 1e-9).collect();
        Body { start: hd.pos.clone(), pinned, rest, mesh: hd.mesh }
    }
    fn to_fields(&self, state: &Fields) -> Fields {
        state.clone()
    }
    fn from_fields(&self, fields: &Fields, _seed: u64) -> Fields {
        fields.clone()
    }
    fn ingredients(&self) -> Ingredients {
        Ingredients { cellular_automaton: false, markov: false, logistic_map: false }
    }
}

/// One additive term of a prescribed log-growth field (scenario input).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FieldTerm {
    /// The same tensor everywhere.
    Uniform { t: Sym2 },
    /// Isotropic growth by a factor 1 + amp * r^power (r from the base
    /// point, 0 to 1): growth excess rising toward the margin.
    RadialPower { amp: f64, power: f64 },
}

/// Inputs of the `Prescribed` model: terms added up for each face.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PrescribedInputs {
    #[serde(default)]
    pub upper: Vec<FieldTerm>,
    #[serde(default)]
    pub lower: Vec<FieldTerm>,
}

impl PrescribedInputs {
    pub fn fields(&self, rings: usize, thick: f64) -> Fields {
        let hd = half_disc(rings);
        let mut f = Fields::flat(rings, thick);
        let eval = |terms: &[FieldTerm], v: usize| -> Sym2 {
            terms.iter().fold([0.0; 3], |acc, t| match t {
                FieldTerm::Uniform { t } => add(acc, *t),
                FieldTerm::RadialPower { amp, power } => {
                    let g = 0.5 * math::ln(1.0 + amp * math::pow(hd.polar[v][0], *power));
                    add(acc, [g, 0.0, g])
                }
            })
        };
        for v in 0..hd.mesh.n {
            f.upper[v] = eval(&self.upper, v);
            f.lower[v] = eval(&self.lower, v);
        }
        f
    }
}
