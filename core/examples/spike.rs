//! Measure sharp folds on petals, bud and open:
//! `cargo run --release --example spike -- <species> <seed> [<seed> ...]`
//!
//! A fold is the angle between the normals of neighbouring quads of the
//! evaluated surface (what the viewer draws). Per region (side margins of
//! the upper third, the tip rows, the rest), it reports the share of quads
//! folded more than 45 degrees and the 99th percentile fold, for the packed
//! bud and the open flower (last frame), plus the worst side-margin fold on
//! the guard (outermost) layer.
//!
//! Env: FRAMES, ITERS, KBEND, KPOSE, SET="name=value,..." (pins a petal
//! channel to a fixed value), FLOWER, BUDONLY.
use automark_core::bloom::{self, BloomSettings, ChannelSpec, Rule};
use automark_core::sheet::Sheet;
use automark_core::{grow_bud, PackSettings, PlantSeed, Species};

fn n_of(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let d1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let d2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [d1[1] * d2[2] - d1[2] * d2[1], d1[2] * d2[0] - d1[0] * d2[2], d1[0] * d2[1] - d1[1] * d2[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-15);
    [n[0] / l, n[1] / l, n[2] / l]
}

/// Region of a quad: 0 side margin (upper third), 1 tip rows, 2 rest.
const REGIONS: [&str; 3] = ["side", "tip", "rest"];

/// Folds (degrees) of one control grid's evaluated surface, by region.
pub fn folds(ctrl: &[[f64; 3]]) -> [Vec<f64>; 3] {
    let sh = Sheet { petal: 0, layer: 0, pos: ctrl.to_vec(), thick: vec![0.0; ctrl.len()] };
    let s = 2;
    let (x, _) = sh.evaluate(s, s);
    let (nc, na) = (Sheet::across(s), Sheet::along(s));
    let qn = |c: usize, a: usize| {
        let p = |c: usize, a: usize| x[a * nc + c];
        let n1 = n_of(p(c, a), p(c + 1, a), p(c, a + 1));
        let n2 = n_of(p(c + 1, a + 1), p(c, a + 1), p(c + 1, a));
        let n = [n1[0] + n2[0], n1[1] + n2[1], n1[2] + n2[2]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-15);
        [n[0] / l, n[1] / l, n[2] / l]
    };
    let ang = |a: [f64; 3], b: [f64; 3]| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees();
    let mut out: [Vec<f64>; 3] = Default::default();
    for a in 0..na - 1 {
        for c in 0..nc - 1 {
            let n = qn(c, a);
            let mut here = 0.0f64;
            if c + 2 < nc {
                here = here.max(ang(n, qn(c + 1, a)));
            }
            if a + 2 < na {
                here = here.max(ang(n, qn(c, a + 1)));
            }
            let r = if a + 2 * s >= na - 1 {
                1
            } else if (c < 2 * s || c + 2 * s >= nc - 1) && 3 * a >= 2 * (na - 1) {
                0
            } else {
                2
            };
            if here > 60.0 && std::env::var("LOCQ").is_ok() {
                print!(" ({c},{a}:{here:.0})");
            }
            out[r].push(here);
        }
    }
    out
}

fn summary(v: &mut [f64]) -> (f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let over = v.iter().filter(|&&x| x > 45.0).count() as f64 / v.len().max(1) as f64;
    (100.0 * over, v[((v.len() as f64 * 0.99) as usize).min(v.len() - 1)])
}

fn report(label: &str, grids: &[&[[f64; 3]]]) -> String {
    let mut all: [Vec<f64>; 3] = Default::default();
    for g in grids {
        let f = folds(g);
        for r in 0..3 {
            all[r].extend_from_slice(&f[r]);
        }
    }
    let mut s = format!("{label}:");
    for r in 0..3 {
        let (o, p) = summary(&mut all[r]);
        s += &format!(" {} {o:4.1}%>45 p99 {p:5.1} |", REGIONS[r]);
    }
    s
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let species = Species::builtin(&a[0]).expect("species");
    let flower: u64 = std::env::var("FLOWER").map_or(0, |v| v.parse().unwrap());
    let env = |k: &str| std::env::var(k).ok().map(|v| v.parse::<f64>().unwrap());
    let mut s = BloomSettings::default();
    if let Some(v) = env("FRAMES") {
        s.frames = v as usize;
    }
    if let Some(v) = env("ITERS") {
        s.relax.iterations = v as usize;
    }
    if let Some(v) = env("KBEND") {
        s.relax.k_bend = v;
    }
    if let Some(v) = env("KCONTACT") {
        s.relax.k_contact = v;
    }
    if let Some(v) = env("KPOSE") {
        s.relax.k_pose = v;
    }
    let sets: Vec<(String, f64)> = std::env::var("SET")
        .unwrap_or_default()
        .split(',')
        .filter(|x| !x.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').expect("name=value");
            (k.to_string(), v.parse().unwrap())
        })
        .collect();
    for seed in a[1..].iter().map(|x| x.parse::<u64>().unwrap()) {
        let bud = grow_bud(PlantSeed(seed), flower, &species, &PackSettings::default());
        let bud_grids: Vec<&[[f64; 3]]> = bud.sheets.iter().map(|s| s.pos.as_slice()).collect();
        println!("seed {seed:>4} {}", report("bud ", &bud_grids));
        let laid: Vec<Vec<[f64; 3]>> = bloom::bud_grids(&bud).into_iter().map(|g| g.laid).collect();
        let laid_g: Vec<&[[f64; 3]]> = laid.iter().map(|p| p.as_slice()).collect();
        println!("          {}", report("laid", &laid_g));
        if std::env::var("XSTATS").is_ok() { excess_stats(&bud); }
        if std::env::var("BUDONLY").is_ok() {
            continue;
        }
        let mut specs = bloom::program::default_program(&bud.species);
        for (k, v) in &sets {
            specs.retain(|c| &c.name != k);
            specs.push(ChannelSpec::new(k, bloom::Scope::Petal, 1, Rule::Fixed, vec![*v]));
        }
        let mut inputs = bloom::bud_inputs(&bud);
        inputs.retain(|i| !sets.iter().any(|(k, _)| &i.name == k));
        let o = bloom::open_with(&bud, &specs, &inputs, &s).unwrap();
        let last = o.frames.last().unwrap();
        if std::env::var("LOC").is_ok() {
            for (p, sh) in bud.sheets.iter().enumerate() {
                let f = folds(&last.pos[p]);
                let w = f[1].iter().cloned().fold(0.0, f64::max).max(f[0].iter().cloned().fold(0.0, f64::max));
                if w > 60.0 {
                    std::env::set_var("LOCQ", "1");
                    folds(&last.pos[p]);
                    std::env::remove_var("LOCQ");
                    let grids = bloom::bud_grids(&bud);
                    let fl = bloom::relax::Flower::new(&grids, &bud.shells, &s.relax);
                    let t = fl.petals[p].targets(&last.channels, p);
                    let pf = folds(&t.pose);
                    let pw = pf.iter().flatten().cloned().fold(0.0, f64::max);
                    let ol = last.channels.get("outline", p).map(|v| v.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "));
                    if std::env::var("DUMP").is_ok() {
                        for v in 0..19 {
                            let row: Vec<String> = [0, 5, 10].iter().map(|&u| { let q = t.pose[v * 11 + u]; format!("({:.2},{:.2},{:.2})", q[0], q[1], q[2]) }).collect();
                            println!("     v{v:2} {}", row.join(" "));
                        }
                    }
                    println!("\n    pose worst {pw:.0}  outline {ol:?}");
                    let sp = o.frames.last().unwrap().channels.scalar("splay", p, -1.0);
                    println!("  petal {p} layer {} worst {w:.0} splay {sp:.2}", sh.layer);
                }
            }
        }
        let open: Vec<&[[f64; 3]]> = last.pos.iter().map(|p| p.as_slice()).collect();
        let top = bud.sheets.iter().map(|s| s.layer).max().unwrap();
        let guard = bud
            .sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| s.layer == top)
            .map(|(p, _)| folds(&last.pos[p])[0].iter().cloned().fold(0.0, f64::max))
            .fold(0.0, f64::max);
        println!("          {} guard side max {guard:5.1} overlap {:.2}", report("open", &open), last.max_overlap);
    }
}

#[allow(dead_code)]
fn excess_stats(bud: &automark_core::Bud) {
    let g = &bud.growth[bud.growth.len() - 1];
    for v in (0..19).rev() {
        let row: Vec<String> = (0..11).map(|u| format!("{:.2}/{:.2}", g.along[v * 11 + u], g.across[v * 11 + u])).collect();
        println!("v{v:2} {}", row.join(" "));
    }
}
