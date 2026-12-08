"""Summarise the colony gate runs (tools/colony/gate.sh).

    python tools/colony/gate_summary.py <ledger dir> <rose descriptors json> <out dir>

Writes summary.md (B5 timings and cell counts, B6 colony vs coarse-grained
fields, ablations, outlines against the rose photos) and roses.png.
"""
import json
import os
import sys
from collections import defaultdict

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np


def load_runs(ledger):
    runs = []
    for rid in sorted(os.listdir(os.path.join(ledger, "runs"))):
        d = os.path.join(ledger, "runs", rid)
        man = json.load(open(os.path.join(d, "manifest.json")))
        meas = json.load(open(os.path.join(d, "measures.json")))
        frames = json.load(open(os.path.join(d, "frames.json")))
        runs.append({"id": rid, "dir": d, "man": man, "meas": meas, "pos": np.array(frames[-1]["pos"])})
    return runs


def surface_distance(a, b):
    def one(p, q):
        out = []
        for i in range(0, len(p), 256):
            d = np.sqrt(((p[i : i + 256, None, :] - q[None, :, :]) ** 2).sum(-1))
            out.append(d.min(1))
        return np.concatenate(out).mean()

    return 0.5 * (one(a, b) + one(b, a))


def ms(v):
    v = np.array(v, float)
    return f"{v.mean():.2f} ± {v.std(ddof=1) if len(v) > 1 else 0:.2f}"


def main():
    ledger, roses_path, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    runs = load_runs(ledger)
    by = defaultdict(list)
    for r in runs:
        by[(r["man"]["scenario"]["name"], r["man"]["model"])].append(r)
    for k in by:
        by[k].sort(key=lambda r: r["man"]["seed"])
    lines = ["# Colony gate runs", ""]

    # B5: cost and cell counts.
    lines += ["## Cost and cell counts (B5)", "", "| Scenario | Model | Seeds | Cells | Grow (s) | Relax (s) | Iterations |", "|---|---|---|---|---|---|---|"]
    for (sc, model), rs in sorted(by.items()):
        info = [r["man"]["info"] for r in rs]
        lines.append(
            f"| {sc} | {model} | {len(rs)} | {ms([i['cells'] for i in info])} | {ms([i['grow_seconds'] for i in info])} | {ms([i['relax_seconds'] for i in info])} | {ms([i['iterations'] for i in info])} |"
        )

    # B6: colony against its own coarse-grained fields.
    lines += ["", "## Colony against its coarse-grained fields (B6)", ""]
    lines += [
        "Same seed, same rules; `colony_fields` relaxes `to_fields(colony)` with the Prescribed model on the canonical half-disc. Margin height is divided by the square root of the petal's area so sizes compare. Distance is the mean nearest-vertex distance between the two relaxed surfaces, over the square root of area; the last column is the same distance between colonies of different seeds, for scale.",
        "",
        "| Scenario | Waves (colony) | Waves (fields) | Margin rms / √area (colony) | (fields) | Total K (colony) | (fields) | Area (colony) | (fields) | Colony to fields | Seed to seed |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for sc in sorted({k[0] for k in by}):
        c, f = by.get((sc, "colony"), []), by.get((sc, "colony_fields"), [])
        if not c or not f:
            continue
        g = lambda rs, key: [r["meas"][key] for r in rs]
        rel = lambda rs: [r["meas"]["margin_rms"] / np.sqrt(r["meas"]["area"]) for r in rs]
        pair = [surface_distance(a["pos"], b["pos"]) / np.sqrt(a["meas"]["area"]) for a, b in zip(c, f)]
        seeds = [surface_distance(c[i]["pos"], c[i + 1]["pos"]) / np.sqrt(c[i]["meas"]["area"]) for i in range(len(c) - 1)]
        lines.append(
            f"| {sc} | {ms(g(c,'margin_waves'))} | {ms(g(f,'margin_waves'))} | {ms(rel(c))} | {ms(rel(f))} | {ms(g(c,'total_gaussian'))} | {ms(g(f,'total_gaussian'))} | {ms(g(c,'area'))} | {ms(g(f,'area'))} | {ms(pair)} | {ms(seeds)} |"
        )

    # Ablations of the frill.
    lines += ["", "## Frill with one ingredient off", "", "| Run | Waves | Margin rms / √area | Lobe cells |", "|---|---|---|---|"]
    for sc in sorted({k[0] for k in by if k[0].startswith("frill")}):
        rs = by.get((sc, "colony"), [])
        if not rs:
            continue
        lobes = []
        for r in rs:
            col = json.load(open(os.path.join(r["dir"], "colony.json")))
            lobes.append(sum(1 for cl in col["cells"] if cl["fate"] == "lobe"))
        lines.append(f"| {sc} | {ms([r['meas']['margin_waves'] for r in rs])} | {ms([r['meas']['margin_rms'] / np.sqrt(r['meas']['area']) for r in rs])} | {ms(lobes)} |")

    # Outlines against the rose photos.
    roses = json.load(open(roses_path))["outlines"]
    R = np.array([o["efd"][:32] for o in roses if len(o.get("efd", [])) >= 32 and not o.get("flags")])
    rng = np.random.default_rng(0)
    sub = R[rng.choice(len(R), size=min(800, len(R)), replace=False)]
    d_rr = np.sqrt(((sub[:, None, :] - R[None, :, :]) ** 2).sum(-1))
    d_rr[d_rr == 0] = np.inf
    nn_rr = d_rr.min(1)
    mean_r = R.mean(0)
    d_mean_r = np.sqrt(((R - mean_r) ** 2).sum(-1))
    lines += [
        "",
        "## Outlines against the rose photos (B5)",
        "",
        f"Elliptic Fourier descriptors, 8 harmonics in the petal frame, against {len(R)} unflagged rose photo outlines. 'Nearest rose' is the distance to the closest photo; for scale, a rose's distance to its nearest other rose has median {np.median(nn_rr):.3f}. 'To the mean rose' puts the outline among the roses: the column after it is the percentile of roses that lie further from the mean (50% = typical, 0% = further out than every rose).",
        "",
        "| Scenario | Model | Nearest rose | To the mean rose | Roses further out |",
        "|---|---|---|---|---|",
    ]
    pts = {}
    for (sc, model), rs in sorted(by.items()):
        E = np.array([r["meas"]["outline_efd"][:32] for r in rs if len(r["meas"]["outline_efd"]) >= 32])
        if len(E) == 0:
            continue
        nn = np.sqrt(((E[:, None, :] - R[None, :, :]) ** 2).sum(-1)).min(1)
        dm = np.sqrt(((E - mean_r) ** 2).sum(-1))
        pct = [100.0 * (d_mean_r > x).mean() for x in dm]
        lines.append(f"| {sc} | {model} | {ms(nn)} | {ms(dm)} | {ms(pct)}% |")
        pts[(sc, model)] = E
    # PCA picture.
    mu = R.mean(0)
    U, S, Vt = np.linalg.svd(R - mu, full_matrices=False)
    P = (R - mu) @ Vt[:2].T
    fig, ax = plt.subplots(figsize=(7, 6), dpi=130)
    ax.scatter(P[:, 0], P[:, 1], s=3, c="#bbbbbb", label=f"rose photos ({len(R)})")
    markers = {"colony": "o", "colony_fields": "x"}
    colours = plt.rcParams["axes.prop_cycle"].by_key()["color"]
    names = sorted({k[0] for k in pts if not "-no-" in k[0]})
    for (sc, model), E in sorted(pts.items()):
        if "-no-" in sc:
            continue
        Q = (E - mu) @ Vt[:2].T
        ax.scatter(Q[:, 0], Q[:, 1], s=36, marker=markers.get(model, "s"), color=colours[names.index(sc) % len(colours)], label=f"{sc} / {model}")
    ax.set_xlabel("outline PC 1 (rose photos)")
    ax.set_ylabel("outline PC 2")
    ax.legend(fontsize=7, loc="best")
    ax.set_title("Colony outlines among rose petal outlines")
    fig.tight_layout()
    fig.savefig(os.path.join(out, "roses.png"))
    open(os.path.join(out, "summary.md"), "w").write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
