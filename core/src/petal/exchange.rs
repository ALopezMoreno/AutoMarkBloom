//! Exchange format and scenarios (cross-study architecture, parts 2 and 3).
//!
//! **Scenario**: a JSON file of inputs only, in `studies/scenarios/`. Its
//! shared part (name, kind, seed, ingredient switches, mesh and thickness)
//! is read by every model; each model reads its own section under `models`
//! and ignores the others. A scenario never holds a target shape.
//!
//! **Run**: every run, on any branch, writes one folder
//! `<ledger>/runs/<run id>/` with
//! - `manifest.json`: model, branch, commit, scenario (copied whole), seed,
//!   ingredients, wall time, and how many frames;
//! - `frames.json`: per frame, t, positions and (first frame only)
//!   triangles, plus the common-currency `Fields` when the model has them;
//! - `measures.json`: the measurement kit's numbers for the last frame;
//!
//! and appends one line to `<ledger>/index.jsonl` (run id, model, branch,
//! scenario, key measures), so a comparison page can list and pair runs
//! from either branch without running any code from them.

use super::measure::Measures;
use super::{Fields, Ingredients};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    /// "single_petal" or "flower".
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub ingredients: Ingredients,
    /// Rings of the reference half-disc for single-petal runs.
    #[serde(default = "default_rings")]
    pub rings: usize,
    /// Petal thickness in primordium radii.
    #[serde(default = "default_thickness")]
    pub thickness: f64,
    /// Radius of the pinned claw, in primordium radii.
    #[serde(default = "default_claw")]
    pub claw: f64,
    /// Per-model inputs, keyed by model name.
    #[serde(default)]
    pub models: BTreeMap<String, serde_json::Value>,
}

fn default_rings() -> usize {
    24
}
fn default_thickness() -> f64 {
    0.01
}
fn default_claw() -> f64 {
    0.2
}

impl Scenario {
    pub fn load(path: &Path) -> Result<Scenario, String> {
        let s = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub run_id: String,
    pub model: String,
    pub branch: String,
    pub commit: String,
    pub scenario: Scenario,
    pub seed: u64,
    pub ingredients: Ingredients,
    pub seconds: f64,
    pub frames: usize,
    /// Anything model-specific worth keeping (iterations, rebuilds, ...).
    #[serde(default)]
    pub info: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub t: f64,
    pub pos: Vec<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tris: Option<Vec<[usize; 3]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Fields>,
}

/// One line of the ledger index.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IndexEntry {
    pub run_id: String,
    pub model: String,
    pub branch: String,
    pub commit: String,
    pub scenario: String,
    pub seed: u64,
    pub ingredients: Ingredients,
    pub seconds: f64,
    pub margin_waves: f64,
    pub margin_rms: f64,
    pub total_gaussian: f64,
    /// Curvature away from the claw (`Measures::away`), when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_mean_curvature_abs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_total_gaussian: Option<f64>,
}

/// A run id that sorts by scenario, then model, then seed, then commit.
pub fn run_id(scenario: &str, model: &str, seed: u64, commit: &str) -> String {
    let short: String = commit.chars().take(8).collect();
    format!("{scenario}__{model}__s{seed}__{short}")
}

/// Write a run folder and append it to the ledger index.
pub fn write_run(ledger: &Path, manifest: &Manifest, frames: &[Frame], measures: &Measures) -> std::io::Result<std::path::PathBuf> {
    let dir = ledger.join("runs").join(&manifest.run_id);
    std::fs::create_dir_all(&dir)?;
    let w = |name: &str, s: String| std::fs::write(dir.join(name), s);
    w("manifest.json", serde_json::to_string_pretty(manifest).expect("manifest serialises"))?;
    w("frames.json", serde_json::to_string(frames).expect("frames serialise"))?;
    w("measures.json", serde_json::to_string_pretty(measures).expect("measures serialise"))?;
    let entry = IndexEntry {
        run_id: manifest.run_id.clone(),
        model: manifest.model.clone(),
        branch: manifest.branch.clone(),
        commit: manifest.commit.clone(),
        scenario: manifest.scenario.name.clone(),
        seed: manifest.seed,
        ingredients: manifest.ingredients,
        seconds: manifest.seconds,
        margin_waves: measures.margin_waves,
        margin_rms: measures.margin_rms,
        total_gaussian: measures.total_gaussian,
        away_mean_curvature_abs: measures.away.as_ref().map(|r| r.mean_curvature_abs),
        away_total_gaussian: measures.away.as_ref().map(|r| r.total_gaussian),
    };
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(ledger.join("index.jsonl"))?;
    writeln!(f, "{}", serde_json::to_string(&entry).expect("entry serialises"))?;
    Ok(dir)
}
