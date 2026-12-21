"""Before/after figure for the outline fit.

    python3 fig_outlines.py FITS.json POPULATION.json GROWN.json OUT.png

GROWN.json (from grow_population.py) holds descriptors and outlines of
petals grown in the sandbox from the fitted inputs; its rows replace the
target-outline estimates where present.
"""
import json, sys
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import shapes as S

GREY, BEFORE, AFTER, INK, INK2 = "#9c9c9c", "#f47230", "#257de0", "#191919", "#666666"
plt.rcParams.update({"font.size": 10, "axes.edgecolor": INK2, "axes.labelcolor": INK, "xtick.color": INK2, "ytick.color": INK2})


def main(fits_p, pop_p, grown_p, out):
    fits, pop, grown = json.load(open(fits_p)), json.load(open(pop_p)), json.load(open(grown_p))
    roses = fits["roses"]
    ref = np.array([r["desc"] for r in roses])
    real_u = S.knn_unusualness(ref, ref, self_in_ref=True)
    typ = lambda d: (real_u[None] > S.knn_unusualness(ref, d)[:, None]).mean(1) * 100
    rng = np.random.default_rng(3)
    sample = rng.choice(len(roses), 120, replace=False)
    before = json.load(open("/mnt/project-files/automark-bloom/bilayer/outline-vs-blade.json"))
    bo = before["species"][before["names"].index("rose")]["bilayer_outlines"]
    bdesc = np.array([S.efd(np.array(o)) for o in bo])
    gdesc = np.array(grown["mean"]["desc"])
    pdesc = np.array(grown["population"]["desc"])
    rows = [
        ("real rose petals\n(120 of 3,138)", GREY, (real_u[sample] < real_u[None]).mean(1) * 100 if False else np.array([(real_u > real_u[i]).mean() * 100 for i in sample]), np.array([roses[i]["nearest_rose"] for i in sample])),
        ("before: hand-set\nrose preset", BEFORE, typ(bdesc), S.nearest(ref, bdesc)),
        ("after: fitted mean\n(grown)", AFTER, typ(gdesc), S.nearest(ref, gdesc)),
        (f"after: fitted spread\n({len(pdesc)} grown petals)", AFTER, typ(pdesc), S.nearest(ref, pdesc)),
    ]
    fig = plt.figure(figsize=(13, 8.4))
    gs = fig.add_gridspec(2, 4, height_ratios=[1, 1.05], hspace=0.45, wspace=0.35)
    for col, (title, xl, idx) in enumerate([("How typical among the 3,138 photos", "% of real rose petals that are more unusual\n(50 = a typical rose)", 2),
                                            ("Distance to the nearest real petal", "8-harmonic descriptor distance", 3)]):
        ax = fig.add_subplot(gs[0, 2 * col:2 * col + 2])
        for i, row in enumerate(rows):
            v = row[idx]
            y = len(rows) - 1 - i + rng.uniform(-0.12, 0.12, len(v))
            ax.scatter(v, y, s=22 if len(v) > 1 else 60, color=row[1], edgecolor="white", linewidth=0.8, zorder=3)
            ax.plot([np.median(v)] * 2, [len(rows) - 1 - i - 0.28, len(rows) - 1 - i + 0.28], color=INK, lw=2.2, zorder=4)
        ax.set_yticks(range(len(rows)))
        ax.set_yticklabels([r[0] for r in rows][::-1] if col == 0 else [])
        ax.set_xlabel(xl)
        ax.set_title(title, loc="left", fontsize=11, color=INK)
        ax.grid(axis="x", color="#e6e6e6")
        ax.spines[["top", "right"]].set_visible(False)
        if col == 0:
            ax.axvline(50, color=GREY, lw=1)
            ax.set_xlim(-2, 102)
        else:
            ax.axvline(np.median([r["nearest_rose"] for r in roses]), color=GREY, lw=1)
            ax.text(np.median([r["nearest_rose"] for r in roses]) + 0.002, 3.35, "typical rose-to-rose", color=INK2, fontsize=8.5)
    # Outlines: the most typical real petal, before, after.
    ax = fig.add_subplot(gs[1, 0])
    i0 = int(np.argmin(real_u))
    med = S.petal_frame(np.array(S.load_roses()[i0]["outline"]), S.load_roses()[i0]["base"])
    for pts, c, lab, lw in ((med, GREY, "most typical real petal", 3), (np.array(bo[0]), BEFORE, "before", 1.8), (np.array(grown["mean"]["outline"]), AFTER, "after (fitted mean, grown)", 1.8)):
        q = np.vstack([pts, pts[:1]])
        ax.plot(q[:, 0], q[:, 1], color=c, lw=lw, label=lab)
    ax.set_aspect("equal"); ax.axis("off")
    ax.set_title("Mean petal", loc="left", fontsize=11, color=INK)
    ax.legend(loc="upper center", bbox_to_anchor=(0.5, -0.02), frameon=False, fontsize=8.5)
    # Per-petal fits: twelve real petals with their fitted outline.
    sub = gs[1, 1:].subgridspec(2, 6, wspace=0.05, hspace=0.1)
    allr = S.load_roses()
    fresh = [i for i, r in enumerate(roses) if r["health"] == "fresh"]
    pick = rng.choice(fresh, 12, replace=False)
    K = fits["K"]
    for j, i in enumerate(pick):
        ax = fig.add_subplot(sub[j // 6, j % 6])
        r = allr[i]
        real = S.petal_frame(np.array(r["outline"]), r["base"])
        x = roses[i]["x"]
        fit = S.petal_frame(S.target_outline([[x[2 * k], x[2 * k + 1]] for k in range(K)], x[-1]), 0)
        for pts, c, lw in ((real, GREY, 2.6), (fit, AFTER, 1.4)):
            q = np.vstack([pts, pts[:1]])
            ax.plot(q[:, 0], q[:, 1], color=c, lw=lw)
        ax.set_aspect("equal"); ax.axis("off")
        ax.text(0.5, -0.02, f"{roses[i]['fit_dist']:.3f}", transform=ax.transAxes, ha="center", va="top", fontsize=8, color=INK2)
        if j == 0:
            ax.set_title("Twelve fresh photo petals (grey) and the bilayer field fitted to each (blue); fit distance below",
                         loc="left", fontsize=11, color=INK, x=0)
    fig.suptitle("Bilayer petal outlines fitted to 3,138 rose petal photos", x=0.06, ha="left", fontsize=13, color=INK)
    fig.savefig(out, dpi=150, bbox_inches="tight")


if __name__ == "__main__":
    main(*sys.argv[1:5])
