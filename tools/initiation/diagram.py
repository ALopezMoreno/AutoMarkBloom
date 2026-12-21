"""Floral diagrams of petal primordia, before (batch) and after (sequential)
initiation. Usage: diagram.py layouts.json out.png (layouts from
core/examples/initiation_study.rs)."""
import json, sys, math, numpy as np, matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib import cm
from matplotlib.patches import Ellipse
L = json.load(open(sys.argv[1])); out = sys.argv[2]
seeds = [2, 5, 11]
fig, axes = plt.subplots(4, 4, figsize=(17, 17.5), facecolor="white", gridspec_kw={"width_ratios":[1,1,1,1.15]})
for si, sp in enumerate(["rose", "peony"]):
    for mi, mode in enumerate(["before", "after"]):
        row = 2*si+mi
        for ci, seed in enumerate(seeds):
            ax = axes[row, ci]
            f = next(x for x in L if x["species"]==sp and x["mode"]==mode and x["seed"]==seed)
            R = f["radius"]; n = f["layers"]
            for r in R: ax.add_patch(plt.Circle((0,0), r, fill=False, color="#ddd", lw=0.6))
            for p in f["petals"]:
                r = R[p["layer"]]; a = p["angle"]
                c = cm.RdPu(0.25 + 0.65*p["layer"]/max(n-1,1))
                w = 0.9*(R[1]-R[0] if n>1 else 0.1)
                h = 0.22 + 0.25*p["max_rows"]/28
                e = Ellipse((r*math.cos(a), r*math.sin(a)), width=w*1.6, height=h, angle=math.degrees(a), color=c, ec="#5a1a3a", lw=0.5)
                ax.add_patch(e)
            per = [sum(1 for p in f["petals"] if p["layer"]==k) for k in range(n)][::-1]
            ax.set_xlim(-R[-1]*1.25, R[-1]*1.25); ax.set_ylim(-R[-1]*1.25, R[-1]*1.25); ax.set_aspect("equal"); ax.axis("off")
            ax.set_title(f"{sp} {mode}, seed {seed}: {len(f['petals'])} petals\nper layer, outer→inner: {' '.join(map(str,per))}", fontsize=10)
        ax = axes[row, 3]
        fl = [x for x in L if x["species"]==sp and x["mode"]==mode]
        maxl = max(x["layers"] for x in fl)
        for x in fl:
            per = [sum(1 for p in x["petals"] if p["layer"]==k) for k in range(x["layers"])][::-1]
            ax.plot(range(1, len(per)+1), per, color="#c8507a" if mode=="before" else "#3f7fbf", alpha=0.18, lw=1)
        means = []
        for k in range(maxl):
            v = [ [sum(1 for p in x["petals"] if p["layer"]==kk) for kk in range(x["layers"])][::-1][k] for x in fl if x["layers"]>k]
            if len(v)>=10: means.append(np.mean(v))
        ax.plot(range(1, len(means)+1), means, color="#7a1040" if mode=="before" else "#1d4f86", lw=2.5, marker="o")
        ax.set_ylim(0, 12); ax.set_xlabel("layer, 1 = outermost"); ax.set_ylabel("petals in layer")
        ax.set_title(f"{sp} {mode}: 40 seeds (thin) and mean", fontsize=10); ax.grid(alpha=0.3)
fig.suptitle("Where petals start: floral diagram of the bud's primordia (colour = layer, length = how far the petal may grow)\n"
             "before = batch initiation (inner shell first, random order, layer below vetoes)   after = sequential (outer first, lowest-inhibition site)", fontsize=12)
fig.tight_layout(rect=[0,0,1,0.96]); fig.savefig(out, dpi=90)
