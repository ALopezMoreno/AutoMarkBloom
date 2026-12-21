"""Before/after figure for the 3D form fit against the RIKEN CT rose.

    python3 fig_form.py FORM_FIT.json BEFORE_RUN_DIR OUT.png

Per whorl group (outer, middle, inner): the CT petals' cup and bend
profiles (each petal a thin grey line, the mean thick), the petal grown
before fitting (BEFORE_RUN_DIR, the same run in every row) and the fitted
petal; then the CT petal nearest the group mean and the fitted petal,
drawn in the same frame (base at the origin, axis up, adaxial side toward
the viewer).
"""
import json, sys
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import LightSource
import runs as R, form3d as F, fit_form as FF

GREY, BEFORE, AFTER, INK, INK2 = "#9c9c9c", "#f47230", "#257de0", "#191919", "#666666"
plt.rcParams.update({"font.size": 9.5, "axes.edgecolor": INK2, "axes.labelcolor": INK, "xtick.color": INK2, "ytick.color": INK2})


def to_frame(x, b, t, a, n_hint):
    """Coordinates (across, along, adaxial) over L, as form3d.profiles uses."""
    L = np.linalg.norm(t - b)
    _, _, vt = np.linalg.svd(x - x.mean(0), full_matrices=False)
    n = vt[2] - (vt[2] @ a) * a
    n /= np.linalg.norm(n)
    if n @ n_hint < 0:
        n = -n
    ew = np.cross(n, a)
    q = x - b
    return np.stack([q @ ew, q @ a, q @ n], 1) / L


def bilayer_profile(run):
    xs, tris = R.read(run)
    x = xs[-1]
    b, t, a, nh = F.frame_bilayer(x, tris)
    return F.profiles(F.densify(x, tris), b, t, a, nh), to_frame(x, b, t, a, nh), tris


def draw(ax, y, tris, color, title):
    ls = LightSource(azdeg=315, altdeg=35)
    ax.plot_trisurf(y[:, 0], y[:, 2], y[:, 1], triangles=tris, color=color, edgecolor="none", shade=True, lightsource=ls, alpha=0.95)
    ax.view_init(elev=22, azim=-35)
    ax.set_xlim(-0.6, 0.6); ax.set_ylim(-0.6, 0.6); ax.set_zlim(-0.05, 1.15)
    ax.set_box_aspect((1, 1, 1), zoom=1.6)
    ax.set_axis_off()
    ax.set_title(title, fontsize=9.5, color=INK)


def main(fit_p, before_run, out):
    fit = json.load(open(fit_p))
    ct = json.load(open("/home/user/work/ct_form.json"))
    cuts = np.array(ct["cuts"])
    ctp = {p["name"]: p for p in F.ct_petals()}
    bpr, by, btris = bilayer_profile(before_run)
    groups = [g for g in ("outer", "middle", "inner") if g in fit]
    fig = plt.figure(figsize=(15, 4.4 * len(groups)))
    gs = fig.add_gridspec(len(groups), 4, wspace=0.18, hspace=0.32, width_ratios=[1, 1, 0.9, 0.9])
    for gi, g in enumerate(groups):
        rows = [p for p in ct["petals"] if int(p["name"].split("_")[1]) in FF.GROUPS[g]]
        final = fit[g]["history"][-1]
        apr, ay, atris = bilayer_profile(final["run"])
        for col, key, lab in ((0, "cup", "Cup across the petal\n(+ = spoon facing the centre)"), (1, "bend", "Midline off the base-tip chord\n(+ = toward the centre)")):
            ax = fig.add_subplot(gs[gi, col])
            for r in rows:
                ax.plot(cuts, r[key], color=GREY, lw=0.6, alpha=0.6)
            ax.plot(cuts, np.nanmean([r[key] for r in rows], 0), color=GREY, lw=3, label="CT rose petals (thin) and their mean (thick)")
            ax.plot(cuts, bpr[key], color=BEFORE, lw=2, label="before: the rose-like cusp scenario")
            ax.plot(cuts, apr[key], color=AFTER, lw=2, label="after (fitted)")
            ax.axhline(0, color=INK2, lw=0.6)
            ax.set_xlabel("height up the petal (base 0, tip 1)" if gi == len(groups) - 1 else "")
            ax.set_title(lab if gi == 0 else "", loc="left", fontsize=10, color=INK)
            if col == 0:
                ax.set_ylabel(f"{g.upper()} PETALS ({len(rows)})", fontsize=10, color=INK, labelpad=10)
            if gi == 0 and col == 1:
                ax.set_ylim(-0.25, 0.75)
            ax.spines[["top", "right"]].set_visible(False)
            if gi == 0 and col == 0:
                ax.legend(frameon=False, fontsize=8, loc="lower left")
        # The CT petal nearest the group's mean profiles.
        mean = {k: np.nanmean([r[k] for r in rows], 0) for k in ("cup", "bend")}
        best = min(rows, key=lambda r: np.nansum((np.array(r["cup"]) - mean["cup"]) ** 2 + (np.array(r["bend"]) - mean["bend"]) ** 2))
        p = ctp[best["name"]]
        b, t, a, nh = F.frame_ct(p["x"])
        cy = to_frame(p["x"], b, t, a, nh)
        draw(fig.add_subplot(gs[gi, 2], projection="3d"), cy, p["tris"], "#c9c9c9", f"CT rose, {best['name'].replace('petF_', 'petal ')} (nearest the mean)")
        draw(fig.add_subplot(gs[gi, 3], projection="3d"), ay, atris, "#84b9f3", "bilayer, fitted to this group")
    fig.suptitle("Bilayer petal form fitted to the RIKEN CT rose", x=0.06, ha="left", fontsize=13, color=INK)
    fig.savefig(out, dpi=150, bbox_inches="tight")


if __name__ == "__main__":
    main(*sys.argv[1:4])
