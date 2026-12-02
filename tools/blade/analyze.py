"""Figures and numbers for the Fourier growth-field petal study.

    python3 analyze.py <dir>

<dir> holds the outputs of `blade_study`: species.json, transfer.json,
real_measured.json, fit.json, and species_fit.json (the presets plus the
species fitted to the real rose). Writes PNGs and summary.json into <dir>.
"""
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

D = sys.argv[1]
NH = 12
COLORS = {"rose": "#c2185b", "peony": "#ef6c00", "tulip": "#2e7d32", "carnation": "#6a1b9a",
          "pinwheel": "#1565c0", "rose-fit": "#00897b"}
REAL = "#222222"


def load(name):
    return json.load(open(f"{D}/{name}"))


# The five outermost CT organs (petF_0 to petF_4) are long and narrow: the
# rose's five sepals, labelled as petals in the mesh. Left out.
SEPALS = {f"petF_{i}" for i in range(5)}


def is_sepal(r):
    return r["name"] in SEPALS


def efd_vec(b, nh=NH):
    return np.array(b["efd"][: 4 * nh])


def draw(ax, o, color, lw=0.8, fill=True, alpha=1.0):
    o = np.asarray(o)
    if fill:
        ax.fill(o[:, 0], o[:, 1], color=color, alpha=0.25 * alpha, lw=0)
    ax.plot(np.r_[o[:, 0], o[0, 0]], np.r_[o[:, 1], o[0, 1]], color=color, lw=lw, alpha=alpha)
    ax.set_aspect("equal")
    ax.axis("off")


def silhouette(x, labels):
    d = np.linalg.norm(x[:, None] - x[None], axis=2)
    out = np.zeros(len(x))
    labs = np.unique(labels)
    for i in range(len(x)):
        same = labels == labels[i]
        same[i] = False
        a = d[i, same].mean()
        b = min(d[i, labels == l].mean() for l in labs if l != labels[i])
        out[i] = (b - a) / max(a, b)
    return out


def summary_species(sp, real):
    blades = sp["blades"]
    names = [p["name"] for p in sp["presets"]]
    x = np.array([efd_vec(b) for b in blades])
    lab = np.array([b["species"] for b in blades])
    plant = np.array([f'{b["species"]}/{b["plant"]}' for b in blades])
    out = {"species": names, "blades": len(blades)}
    # Nested variance: petal around its plant, plant around its species,
    # species around the grand mean (mean squared EFD distance).
    pm = {p: x[plant == p].mean(0) for p in np.unique(plant)}
    sm = {s: x[lab == s].mean(0) for s in names}
    g = x.mean(0)
    v_petal = np.mean([np.sum((x[i] - pm[plant[i]]) ** 2) for i in range(len(x))])
    v_plant = np.mean([np.sum((pm[plant[i]] - sm[lab[i]]) ** 2) for i in range(len(x))])
    v_species = np.mean([np.sum((sm[lab[i]] - g) ** 2) for i in range(len(x))])
    tot = v_petal + v_plant + v_species
    out["variance_share"] = {"between_species": v_species / tot, "between_plants": v_plant / tot,
                             "between_petals": v_petal / tot}
    sil = silhouette(x, lab)
    out["silhouette"] = {s: float(sil[lab == s].mean()) for s in names}
    out["silhouette_mean"] = float(sil.mean())
    # Leave-one-plant-out nearest species centroid.
    hits = 0
    for i in range(len(x)):
        keep = plant != plant[i]
        cents = {s: x[keep & (lab == s)].mean(0) for s in names}
        guess = min(cents, key=lambda s: np.sum((x[i] - cents[s]) ** 2))
        hits += guess == lab[i]
    out["loo_plant_accuracy"] = hits / len(x)
    # Real petals against the species centroids.
    if real is not None:
        cents = {s: x[lab == s].mean(0) for s in names}
        spread = {s: float(np.sqrt(np.mean(np.sum((x[lab == s] - cents[s]) ** 2, 1)))) for s in names}
        res = {}
        for r in real:
            v = efd_vec(r)
            dist = {s: float(np.linalg.norm(v - cents[s])) for s in names}
            res[r["name"]] = {"nearest": min(dist, key=dist.get), "distance": dist}
        out["real_vs_centroids"] = res
        out["species_rms_radius"] = spread
    return out, x, lab


def pca(x, k=2):
    m = x.mean(0)
    u, s, vt = np.linalg.svd(x - m, full_matrices=False)
    return m, vt[:k], (s ** 2 / np.sum(s ** 2))[:k]


def fig_gallery(sp, real, path):
    names = [p["name"] for p in sp["presets"]]
    blades = sp["blades"]
    cols = 8
    rows = len(names) + 1
    fig, axs = plt.subplots(rows, cols, figsize=(cols * 1.6, rows * 1.75))
    for i, n in enumerate(names):
        bs = [b for b in blades if b["species"] == n]
        # Two petals from each of four plants.
        pick = [b for b in bs if b["plant"] < 4 and b["petal"] < 2]
        for j, b in enumerate(pick[:cols]):
            draw(axs[i, j], b["outline"], COLORS.get(n, "#555"))
            if j % 2 == 0:
                axs[i, j].set_title(f"plant {b['plant']}", fontsize=7, color="#666")
        axs[i, 0].text(-0.15, 0.5, n, transform=axs[i, 0].transAxes, ha="right", va="center", fontsize=10)
    reals = [r for r in real if r["name"].startswith("petal")] + [r for r in real if r["name"].startswith("petF")][::7]
    for j in range(cols):
        if j < len(reals):
            draw(axs[-1, j], reals[j]["outline"], REAL)
            axs[-1, j].set_title(reals[j]["name"].replace(".bmp", " photo"), fontsize=7, color="#666")
        else:
            axs[-1, j].axis("off")
    axs[-1, 0].text(-0.15, 0.5, "real rose\n(RIKEN)", transform=axs[-1, 0].transAxes, ha="right", va="center",
                    fontsize=10)
    fig.suptitle("Grown petals (two per plant, four plants per species) and real rose petals, petal frame",
                 fontsize=11)
    plt.tight_layout()
    plt.savefig(path, dpi=110)
    plt.close()


def fig_transfer(tr, path):
    blades = tr["blades"]
    combos = sorted({(b["cohesion"], b["noise_sigma"]) for b in blades})
    res = {}
    fig, axs = plt.subplots(1, 2, figsize=(11, 4))
    for (coh, sig) in combos:
        bs = [b for b in blades if b["cohesion"] == coh and b["noise_sigma"] == sig]
        gin = np.array([np.array(b["input"]) for b in bs])  # (runs, NH, 2)
        gout = np.array([np.array(b["radial"]) for b in bs])
        gains, r2 = [], []
        for n in range(1, 10):
            xi = gin[:, n, :].ravel()
            yo = gout[:, n, :].ravel()
            xc, yc = xi - xi.mean(), yo - yo.mean()
            slope = (xc @ yc) / (xc @ xc)
            resid = yc - slope * xc
            gains.append(slope)
            r2.append(1 - resid @ resid / (yc @ yc))
        key = f"cohesion {coh:g}, noise {sig:g}"
        res[key] = {"harmonic": list(range(2, 11)), "gain": gains, "r2": r2,
                    "mean_in_n1": float(gin[:, 0, 0].mean()), "mean_out_n1": float(gout[:, 0, 0].mean()),
                    "mean_in_n2": float(gin[:, 1, 0].mean()), "mean_out_n2": float(gout[:, 1, 0].mean())}
        ls = "-" if sig > 0 else "--"
        axs[0].plot(range(2, 11), gains, ls, marker="o", ms=3, label=key)
        axs[1].plot(range(2, 11), r2, ls, marker="o", ms=3, label=key)
    axs[0].axhline(1, color="#999", lw=0.6)
    axs[0].set_title("Gain: grown coefficient per unit of input coefficient")
    axs[1].set_title("Share of the grown coefficient's variance the input explains")
    for a in axs:
        a.set_xlabel("harmonic n (of the growth field, theta = 2 psi)")
        a.grid(alpha=0.3)
    axs[1].set_ylim(0, 1)
    axs[0].legend(fontsize=7)
    plt.tight_layout()
    plt.savefig(path, dpi=110)
    plt.close()
    return res


def fig_input_vs_grown(sp, path):
    """Per preset: the growth field's harmonics vs the grown blades' radial harmonics."""
    names = [p["name"] for p in sp["presets"]]
    fig, axs = plt.subplots(1, len(names), figsize=(3 * len(names), 3), sharey=True)
    out = {}
    for a, n in zip(axs, names):
        bs = [b for b in sp["blades"] if b["species"] == n]
        gin = np.array([np.array(b["input"]) for b in bs])[:, :, 0]
        gout = np.array([np.array(b["radial"]) for b in bs])[:, :, 0]
        k = np.arange(1, NH + 1)
        a.bar(k - 0.2, gin.mean(0), 0.4, color="#bbb", label="growth field a_n")
        a.bar(k + 0.2, gout.mean(0), 0.4, color=COLORS.get(n, "#555"), label="grown outline")
        a.errorbar(k + 0.2, gout.mean(0), gout.std(0), fmt="none", ecolor="#333", lw=0.6)
        a.set_title(n)
        a.set_xlabel("harmonic n")
        a.set_xticks(range(1, NH + 1, 2))
        a.axhline(0, color="#999", lw=0.5)
        out[n] = {"input": gin.mean(0).tolist(), "grown": gout.mean(0).tolist(), "grown_sd": gout.std(0).tolist()}
    axs[0].legend(fontsize=7)
    axs[0].set_ylabel("cosine coefficient / mean radius")
    plt.tight_layout()
    plt.savefig(path, dpi=110)
    plt.close()
    return out


def fig_clusters(x, lab, real, path, title):
    m, comp, var = pca(x)
    p = (x - m) @ comp.T
    fig, ax = plt.subplots(figsize=(7, 6))
    for n in dict.fromkeys(lab):
        q = p[lab == n]
        ax.scatter(q[:, 0], q[:, 1], s=9, color=COLORS.get(n, "#555"), label=n, alpha=0.7)
    if real:
        rv = np.array([efd_vec(r) for r in real])
        rp = (rv - m) @ comp.T
        ct = np.array([r["name"].startswith("petF") for r in real])
        ax.scatter(rp[ct, 0], rp[ct, 1], s=22, marker="x", color=REAL, label="real rose, CT petals")
        ax.scatter(rp[~ct, 0], rp[~ct, 1], s=90, marker="*", color=REAL, label="real rose, flat photos")
    ax.set_xlabel(f"PC1 ({var[0]:.0%} of variance)")
    ax.set_ylabel(f"PC2 ({var[1]:.0%})")
    ax.set_title(title, fontsize=10)
    ax.legend(fontsize=7)
    ax.grid(alpha=0.3)
    plt.tight_layout()
    plt.savefig(path, dpi=110)
    plt.close()


def fig_fit(fit, real, spf, path):
    hist = fit["history"]
    best = min(hist, key=lambda h: h["radial_error"])
    target = next(r for r in real if r["name"] == fit["target_name"])
    fig, axs = plt.subplots(1, 3, figsize=(12, 4))
    axs[0].plot([h["iteration"] for h in hist], [h["radial_error"] for h in hist], "o-", color=COLORS["rose-fit"])
    axs[0].set_title("Fit: radial-harmonic error per correction")
    axs[0].set_xlabel("iteration")
    axs[0].grid(alpha=0.3)
    draw(axs[1], target["outline"], REAL, lw=1.4, fill=False)
    for g in best["grown"][:6]:
        draw(axs[1], g["outline"], COLORS["rose-fit"], lw=0.7, fill=False, alpha=0.8)
    axs[1].set_title(f"Target {target['name']} (black) vs six grown from the fit", fontsize=9)
    k = np.arange(1, NH + 1)
    h0 = np.array(hist[0]["harmonics"])[:, 0]
    h1 = np.array(best["harmonics"])[:, 0]
    axs[2].bar(k - 0.2, np.array(fit["target_radial"])[:, 0], 0.4, color="#333", label="target outline radial a_n")
    axs[2].bar(k + 0.2, h1, 0.4, color=COLORS["rose-fit"], label="fitted growth field a_n")
    axs[2].axhline(0, color="#999", lw=0.5)
    axs[2].legend(fontsize=7)
    axs[2].set_title("Outline harmonics vs growth-field harmonics", fontsize=9)
    plt.tight_layout()
    plt.savefig(path, dpi=110)
    plt.close()


def main():
    sp = load("species.json")
    real = [r for r in load("real_measured.json")["outlines"] if not is_sepal(r)]
    tr = load("transfer.json")
    summary = {}
    s1, x, lab = summary_species(sp, real)
    summary["presets"] = s1
    fig_gallery(sp, real, f"{D}/gallery.png")
    summary["transfer"] = fig_transfer(tr, f"{D}/transfer.png")
    summary["input_vs_grown"] = fig_input_vs_grown(sp, f"{D}/input-vs-grown.png")
    fig_clusters(x, lab, real, f"{D}/clusters.png", "Elliptic Fourier descriptors of grown petals (PCA of 48 numbers)")
    try:
        spf = load("species_fit.json")
        fit = load("fit.json")
    except FileNotFoundError:
        spf = None
    if spf:
        s2, x2, lab2 = summary_species(spf, real)
        summary["with_rose_fit"] = s2
        fig_clusters(x2, lab2, real, f"{D}/clusters-with-fit.png",
                     f"With the growth field fitted to one real CT petal, {fit['target_name']} (rose-fit)")
        fig_fit(fit, real, spf, f"{D}/fit.png")
        summary["fit"] = {"radial_error": [h["radial_error"] for h in fit["history"]],
                          "harmonics": min(fit["history"], key=lambda h: h["radial_error"])["harmonics"], "target_radial": fit["target_radial"]}
    json.dump(summary, open(f"{D}/summary.json", "w"), indent=1)
    print(json.dumps({k: v for k, v in summary.items() if k in ("presets", "with_rose_fit")}, indent=1)[:6000])


if __name__ == "__main__":
    main()
