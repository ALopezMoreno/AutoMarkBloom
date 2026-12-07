//! Branch A of the petal plan: a petal as two growing faces (C6).
//!
//! A petal is the reference half-disc with two faces, upper and lower, each
//! carrying a log-growth tensor field, plus a thickness field. Every field
//! is a coefficient vector in one spectral basis of the half-disc (`basis`,
//! A1). The faces' mean growth sets the petal's rest metric and their
//! difference over thickness its rest curvature (`mechanics`, A2). Growth
//! is a Markov chain on the coefficients: rates revert to per-petal targets
//! with Matérn noise, and increments never shrink tissue (`dynamics`, A3).
//! Targets come from scenario inputs only (`inputs`), including the
//! species' blade growth field read as the angular spectrum of radial
//! growth (`outline`, A5). `sandbox` runs one petal through development and
//! relaxes it with the shared shell energy (A4).
//!
//! The model's state is held in the channel machinery (`channels`): each
//! coefficient vector is a petal-scope channel whose dims are the basis
//! size, and each random draw has its own named stream.

pub mod basis;
pub mod dynamics;
pub mod inputs;
pub mod mechanics;
pub mod outline;
pub mod sandbox;

use super::exchange::Scenario;
use super::{Body, Fields, Ingredients, PetalModel, Signals, Sym2, CANONICAL_RINGS};
use crate::channels::{channel_rng, Channels, Kind, Scope};
use crate::math;
use crate::rng::Pcg32;
use basis::{basis, quadrature, table, Basis, MeshTable};
use dynamics::{axpy, into_cone, ou, step_seed, tensor_noise, zeros, TensorCoeffs};
use inputs::{BilayerInputs, Term};
use mechanics::{rest_from_samples, Sample};
use std::sync::Arc;

/// Rings of the mesh the never-shrink cone is checked on.
pub const CHECK_RINGS: usize = 16;

/// The bilayer petal model.
#[derive(Clone, Debug)]
pub struct Bilayer {
    pub inputs: BilayerInputs,
    /// Rings of the mesh the petal is relaxed on (independent of complexity).
    pub rings: usize,
    /// Initial thickness, in primordium radii.
    pub thickness: f64,
    /// Radius of the pinned claw.
    pub claw: f64,
    /// Ingredient switches from the scenario (for ablation).
    pub switches: Ingredients,
}

/// The model's state: development clock and its channels.
#[derive(Clone, Debug)]
pub struct BilayerState {
    pub seed: u64,
    pub step: u64,
    pub t: f64,
    pub channels: Channels,
    /// Uniform growth the never-shrink cone had to add, summed over steps
    /// (a diagnostic: large values mean the targets ask tissue to shrink).
    pub cone_lift: f64,
}

const FACES: [&str; 2] = ["upper", "lower"];

fn flat(t: &TensorCoeffs) -> Vec<f64> {
    t.iter().flatten().copied().collect()
}

fn unflat(v: &[f64]) -> TensorCoeffs {
    let k = v.len() / 3;
    [v[..k].to_vec(), v[k..2 * k].to_vec(), v[2 * k..].to_vec()]
}

impl Bilayer {
    pub fn from_scenario(sc: &Scenario) -> Result<Bilayer, String> {
        let inputs: BilayerInputs = match sc.models.get("bilayer") {
            Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("models.bilayer: {e}"))?,
            None => return Err(format!("scenario {} has no models.bilayer inputs", sc.name)),
        };
        Ok(Bilayer {
            inputs,
            rings: sc.rings,
            thickness: sc.thickness,
            claw: sc.claw,
            switches: sc.ingredients,
        })
    }

    pub fn basis(&self) -> Arc<Basis> {
        basis(self.inputs.complexity)
    }

    fn k(&self) -> usize {
        self.inputs.complexity
    }

    fn dt(&self) -> f64 {
        1.0 / self.inputs.steps.max(1) as f64
    }

    fn markov_on(&self) -> bool {
        self.switches.markov && (self.inputs.noise_mid.is_some() || self.inputs.noise_diff.is_some())
    }

    fn logistic_on(&self) -> bool {
        self.switches.logistic_map && [&self.inputs.upper, &self.inputs.lower, &self.inputs.both].iter().any(|l| l.iter().any(Term::is_logistic))
    }

    /// Each face's target rate coefficients over development time [t0, t1]
    /// (terms plus per-petal jitter).
    pub fn targets(&self, seed: u64, t0: f64, t1: f64) -> [TensorCoeffs; 2] {
        let quad = quadrature(self.k());
        let b = self.basis();
        let ready = |list: &[Term], face: &str| -> Vec<inputs::Ready> {
            list.iter()
                .enumerate()
                .filter(|(_, t)| self.switches.logistic_map || !t.is_logistic())
                .map(|(i, t)| t.ready(&mut channel_rng(seed, &format!("bilayer.{face}.term{i}"))))
                .collect()
        };
        let both = ready(&self.inputs.both, "both");
        let mut out = [zeros(self.k()), zeros(self.k())];
        for (f, own) in [ready(&self.inputs.upper, "upper"), ready(&self.inputs.lower, "lower")].iter().enumerate() {
            let c = quad.project_many(|r, psi| {
                let mut s: Sym2 = [0.0; 3];
                for t in own.iter().chain(both.iter()) {
                    let v = t.rate(r, psi, t0, t1);
                    s = [s[0] + v[0], s[1] + v[1], s[2] + v[2]];
                }
                s
            });
            out[f] = c;
        }
        if let Some(m) = &self.inputs.jitter_mid {
            let n = tensor_noise(m, &b, seed, "bilayer.jitter.mid");
            axpy(&mut out[0], 1.0, &n);
            axpy(&mut out[1], 1.0, &n);
        }
        if let Some(m) = &self.inputs.jitter_diff {
            let n = tensor_noise(m, &b, seed, "bilayer.jitter.diff");
            axpy(&mut out[0], 1.0, &n);
            axpy(&mut out[1], -1.0, &n);
        }
        out
    }

    /// Rate noise for one step, per face.
    fn noise(&self, seed: u64, step: u64) -> [TensorCoeffs; 2] {
        let b = self.basis();
        let mut out = [zeros(self.k()), zeros(self.k())];
        if !self.markov_on() {
            return out;
        }
        let s = step_seed(seed, step);
        if let Some(m) = &self.inputs.noise_mid {
            let n = tensor_noise(m, &b, s, "bilayer.noise.mid");
            axpy(&mut out[0], 1.0, &n);
            axpy(&mut out[1], 1.0, &n);
        }
        if let Some(m) = &self.inputs.noise_diff {
            let n = tensor_noise(m, &b, s, "bilayer.noise.diff");
            axpy(&mut out[0], 1.0, &n);
            axpy(&mut out[1], -1.0, &n);
        }
        out
    }

    pub fn coeffs(state: &BilayerState, name: &str) -> TensorCoeffs {
        unflat(state.channels.get(name).expect("bilayer channel"))
    }

    /// The faces and thickness at every point of a mesh table.
    pub fn samples(&self, state: &BilayerState, table: &MeshTable) -> Vec<Sample> {
        let up = Self::coeffs(state, "bilayer.upper.growth");
        let lo = Self::coeffs(state, "bilayer.lower.growth");
        let th = state.channels.get("bilayer.log_thick").expect("thickness channel");
        (0..table.points())
            .map(|p| Sample {
                upper: [table.eval(p, &up[0]), table.eval(p, &up[1]), table.eval(p, &up[2])],
                lower: [table.eval(p, &lo[0]), table.eval(p, &lo[1]), table.eval(p, &lo[2])],
                thick: math::exp(table.eval(p, th)),
            })
            .collect()
    }

    /// Body on a mesh with `rings` rings (the model's own by default).
    pub fn body_at(&self, state: &BilayerState, rings: usize) -> Body {
        let tb = table(rings, self.k());
        let s = self.samples(state, &tb);
        let rest = rest_from_samples(&tb.hd, &s[..tb.gauss0], &s[tb.gauss0..tb.mid0], &s[tb.mid0..]);
        let hd = &tb.hd;
        let pinned = (0..hd.mesh.n).map(|v| hd.base[v] && hd.polar[v][0] <= self.claw + 1e-9).collect();
        Body {
            start: hd.pos.clone(),
            pinned,
            rest,
            mesh: hd.mesh.clone(),
        }
    }
}

impl PetalModel for Bilayer {
    type State = BilayerState;

    fn name(&self) -> &'static str {
        "bilayer"
    }

    fn init(&self, seed: u64) -> BilayerState {
        let k = self.k();
        let b = self.basis();
        let targets = self.targets(seed, 0.0, self.dt());
        let noise = self.noise(seed, 0);
        let mut ch = Channels::default();
        let mut log_thick = vec![0.0; k];
        log_thick[0] = math::ln(self.thickness.max(1e-12)) / b.constant();
        if let Some(m) = &self.inputs.jitter_thick {
            let j = m.sample(&b, &mut channel_rng(seed, "bilayer.jitter.thick"));
            log_thick.iter_mut().zip(j).for_each(|(a, b)| *a += b);
        }
        for (f, face) in FACES.iter().enumerate() {
            // Rates start in the chain's stationary state.
            let mut rate = targets[f].clone();
            axpy(&mut rate, 1.0, &noise[f]);
            ch.declare(&format!("bilayer.{face}.target"), Scope::Petal, 3 * k, None, Kind::Target, flat(&targets[f]));
            ch.declare(&format!("bilayer.{face}.rate"), Scope::Petal, 3 * k, None, Kind::State, flat(&rate));
            ch.declare(&format!("bilayer.{face}.growth"), Scope::Petal, 3 * k, None, Kind::State, vec![0.0; 3 * k]);
        }
        ch.declare("bilayer.log_thick", Scope::Petal, k, None, Kind::State, log_thick);
        BilayerState {
            seed,
            step: 0,
            t: 0.0,
            channels: ch,
            cone_lift: 0.0,
        }
    }

    /// One Markov step of development. The step's noise comes from streams
    /// keyed by the petal's seed, the step and the field's name, so `rng` is
    /// not drawn from: that keeps every field's draws independent of what
    /// else is switched on.
    fn step(&self, state: &mut BilayerState, _signals: &Signals, _rng: &mut Pcg32) {
        let b = self.basis();
        let check = table(CHECK_RINGS, self.k());
        let dt = self.dt();
        let (decay, sd) = ou(self.inputs.reversion, dt);
        let noise = self.noise(state.seed, state.step + 1);
        let t0 = state.step as f64 * dt;
        let targets = self.targets(state.seed, t0, t0 + dt);
        for (f, face) in FACES.iter().enumerate() {
            // The rate's deviation from its target is the OU process, so the
            // mean growth follows the target exactly.
            let old_target = Self::coeffs(state, &format!("bilayer.{face}.target"));
            let mut rate = Self::coeffs(state, &format!("bilayer.{face}.rate"));
            let target = &targets[f];
            for c in 0..3 {
                for i in 0..rate[c].len() {
                    rate[c][i] = target[c][i] + decay * (rate[c][i] - old_target[c][i]) + sd * noise[f][c][i];
                }
            }
            state.channels.values.insert(format!("bilayer.{face}.target"), flat(target));
            let mut inc = rate.clone();
            inc.iter_mut().for_each(|v| v.iter_mut().for_each(|x| *x *= dt));
            state.cone_lift += into_cone(&check, &b, &mut inc, 3);
            let mut growth = Self::coeffs(state, &format!("bilayer.{face}.growth"));
            axpy(&mut growth, 1.0, &inc);
            state.channels.values.insert(format!("bilayer.{face}.rate"), flat(&rate));
            state.channels.values.insert(format!("bilayer.{face}.growth"), flat(&growth));
        }
        let th = state.channels.values.get_mut("bilayer.log_thick").expect("thickness channel");
        th[0] += self.inputs.thick_growth * dt / b.constant();
        state.step += 1;
        state.t = state.step as f64 * dt;
    }

    fn body(&self, state: &BilayerState) -> Body {
        self.body_at(state, self.rings)
    }

    fn to_fields(&self, state: &BilayerState) -> Fields {
        let tb = table(CANONICAL_RINGS, self.k());
        let n = tb.hd.mesh.n;
        let s = self.samples(state, &tb);
        Fields {
            rings: CANONICAL_RINGS,
            upper: s[..n].iter().map(|x| x.upper).collect(),
            lower: s[..n].iter().map(|x| x.lower).collect(),
            thick: s[..n].iter().map(|x| x.thick).collect(),
        }
    }

    fn from_fields(&self, fields: &Fields, seed: u64) -> BilayerState {
        let tb = table(fields.rings, self.k());
        let mut state = self.init(seed);
        for (face, vals) in [("upper", &fields.upper), ("lower", &fields.lower)] {
            let c: TensorCoeffs = std::array::from_fn(|c| tb.fit_vertices(&vals.iter().map(|t| t[c]).collect::<Vec<_>>()));
            state.channels.values.insert(format!("bilayer.{face}.growth"), flat(&c));
        }
        let lt: Vec<f64> = fields.thick.iter().map(|h| math::ln(h.max(1e-12))).collect();
        state.channels.values.insert("bilayer.log_thick".into(), tb.fit_vertices(&lt));
        state
    }

    fn ingredients(&self) -> Ingredients {
        Ingredients {
            cellular_automaton: false,
            markov: self.markov_on(),
            logistic_map: self.logistic_on(),
        }
    }
}
