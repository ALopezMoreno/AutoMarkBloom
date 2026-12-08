"""Resolution checks for bilayer runs in a ledger.

    python tools/bilayer/compare.py <ledger dir> [out.json]

Groups runs by scenario; the run at the scenario's own rings and complexity
is the reference, every other run of that scenario is compared with it:
mean nearest-vertex distance between the final surfaces (both meshes start
on the same half-disc with the same pinned claw, so no alignment is
needed), over the reference petal's diameter, and the measurement kit's
numbers side by side.
"""
import json
import os
import sys

import numpy as np


def nearest_mean(a, b):
    out = 0.0
    for i in range(0, len(a), 512):
        d = np.linalg.norm(a[i : i + 512, None, :] - b[None, :, :], axis=2)
        out += d.min(1).sum()
    return out / len(a)


def main():
    ledger = sys.argv[1]
    runs = {}
    for d in sorted(os.listdir(os.path.join(ledger, "runs"))):
        p = os.path.join(ledger, "runs", d)
        man = json.load(open(os.path.join(p, "manifest.json")))
        if man["model"] != "bilayer":
            continue
        runs.setdefault(man["scenario"]["name"], []).append(p)
    rows = []
    for name, ps in sorted(runs.items()):
        info = []
        for p in ps:
            man = json.load(open(os.path.join(p, "manifest.json")))
            meas = json.load(open(os.path.join(p, "measures.json")))
            pos = np.array(json.load(open(os.path.join(p, "frames.json")))[-1]["pos"])
            sc = man["scenario"]
            own = man["info"]["rings"] == sc["rings"] and man["info"]["complexity"] == sc["models"]["bilayer"].get("complexity", 48)
            info.append((own, man, meas, pos))
        ref = next((i for i in info if i[0]), None)
        if ref is None:
            continue
        rpos = ref[3]
        diam = np.linalg.norm(rpos.max(0) - rpos.min(0))
        for own, man, meas, pos in sorted(info, key=lambda i: not i[0]):
            dist = 0.0 if own else 0.5 * (nearest_mean(pos, rpos) + nearest_mean(rpos, pos)) / diam
            rows.append(
                dict(
                    scenario=name,
                    rings=man["info"]["rings"],
                    complexity=man["info"]["complexity"],
                    vertices=man["info"]["vertices"],
                    seconds=round(man["seconds"], 1),
                    distance_over_diameter=round(dist, 4),
                    margin_waves=meas["margin_waves"],
                    margin_rms=round(meas["margin_rms"], 4),
                    total_gaussian=round(meas["total_gaussian"], 3),
                    mean_curvature_abs=round(meas["mean_curvature_abs"], 3),
                    run_id=man["run_id"],
                )
            )
    keys = ["scenario", "rings", "complexity", "vertices", "seconds", "distance_over_diameter", "margin_waves", "margin_rms", "total_gaussian", "mean_curvature_abs"]
    print("| " + " | ".join(keys) + " |")
    print("|" + "---|" * len(keys))
    for r in rows:
        print("| " + " | ".join(str(r[k]) for k in keys) + " |")
    if len(sys.argv) > 2:
        json.dump(rows, open(sys.argv[2], "w"), indent=1)


if __name__ == "__main__":
    main()
