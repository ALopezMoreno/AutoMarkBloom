"""Render colony runs (Branch B) from the ledger.

    python tools/colony/render.py layout out.png <run dir> [...]
        Reference half-disc per run: clonal sectors, base signal, margin
        signal, fate, growth (area stretch) and the triangulation.
    python tools/colony/render.py petal out.png [--plain] <run dir> [...]
        Relaxed petal per run, three views, faces coloured by clone
        (--plain: one colour and an oblique view, so relief reads clearly).

A run dir is in the exchange format plus colony.json (per-cell state).
"""
import json
import os
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import matplotlib.tri as mtri
import numpy as np
from matplotlib.colors import LightSource, ListedColormap
from mpl_toolkits.mplot3d.art3d import Poly3DCollection

FATES = ["proliferative", "expanding", "margin", "lobe"]
FATE_COLOURS = ["#4c72b0", "#dd8452", "#55a868", "#c44e52"]
VIEWS = [("front", 20, -90), ("side", 10, 0), ("top", 89, -90)]


def clone_colours(n):
    rng = np.random.default_rng(7)
    hues = (np.arange(n) * 0.618034) % 1.0
    out = matplotlib.colors.hsv_to_rgb(np.stack([hues, 0.45 + 0.3 * rng.random(n), 0.75 + 0.2 * rng.random(n)], 1))
    return out


def load(run):
    man = json.load(open(os.path.join(run, "manifest.json")))
    col = json.load(open(os.path.join(run, "colony.json")))
    return man, col


def layout(out, runs):
    panels = ["clones", "base signal", "margin signal", "fate", "area stretch", "cells"]
    fig, axes = plt.subplots(len(runs), len(panels), figsize=(3.3 * len(panels), 2.0 * len(runs) + 0.4), dpi=120, squeeze=False)
    for i, run in enumerate(runs):
        man, col = load(run)
        cells = col["cells"]
        pos = np.array([c["pos"] for c in cells])
        tris = np.array(col["tris"])
        tr = mtri.Triangulation(pos[:, 0], pos[:, 1], tris)
        clone = np.array([c["clone"] for c in cells])
        fate = np.array([FATES.index(c["fate"]) for c in cells])
        stretch = np.array([np.exp(0.5 * (c["upper"][0] + c["upper"][2] + c["lower"][0] + c["lower"][2])) for c in cells])
        for j, name in enumerate(panels):
            ax = axes[i, j]
            ax.set_aspect("equal")
            ax.set_axis_off()
            if name == "clones":
                cc = clone_colours(clone.max() + 1)
                ax.tripcolor(tr, facecolors=np.zeros(len(tris)), cmap=ListedColormap([[1, 1, 1]]))
                # A triangle takes its oldest corner's clone.
                fc = cc[clone[tris.min(1)]]
                for t, c in zip(tris, fc):
                    ax.fill(pos[t, 0], pos[t, 1], color=c, lw=0)
            elif name == "fate":
                ax.tripcolor(tr, facecolors=fate[tris.min(1)].astype(float), cmap=ListedColormap(FATE_COLOURS), vmin=-0.5, vmax=3.5)
            elif name == "cells":
                ax.triplot(tr, lw=0.25, color="#333")
                ax.plot(pos[:, 0], pos[:, 1], ".", ms=1.2, color="#c44e52")
            else:
                v = {"base signal": [c["base_signal"] for c in cells], "margin signal": [c["margin_signal"] for c in cells], "area stretch": stretch}[name]
                im = ax.tripcolor(tr, np.array(v, float), shading="gouraud", cmap="viridis")
                fig.colorbar(im, ax=ax, fraction=0.03, pad=0.01)
            if i == 0:
                ax.set_title(name, fontsize=10)
            if j == 0:
                sc = man["scenario"]
                ax.text(-1.05, 1.1, f"{sc['name']} seed {man['seed']}: {len(cells)} cells", fontsize=9)
    handles = [matplotlib.patches.Patch(color=c, label=f) for f, c in zip(FATES, FATE_COLOURS)]
    fig.legend(handles=handles, loc="lower center", ncol=4, fontsize=9, frameon=False)
    fig.tight_layout(rect=(0, 0.04, 1, 1))
    fig.savefig(out)


def draw(ax, pos, tris, face_rgb, elev, azim):
    light = LightSource(azdeg=315, altdeg=45)
    v = pos[tris]
    n = np.cross(v[:, 1] - v[:, 0], v[:, 2] - v[:, 0])
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    shade = light.shade_normals(n, fraction=1.0)
    colors = np.clip(face_rgb * (0.35 + 0.65 * np.abs(shade)[:, None]), 0, 1)
    ax.add_collection3d(Poly3DCollection(v, facecolors=colors, edgecolors="none"))
    lo, hi = pos.min(0), pos.max(0)
    c, s = (lo + hi) / 2, (hi - lo).max() / 2
    ax.set_xlim(c[0] - s, c[0] + s)
    ax.set_ylim(c[1] - s, c[1] + s)
    ax.set_zlim(c[2] - s, c[2] + s)
    ax.set_box_aspect((1, 1, 1))
    ax.view_init(elev=elev, azim=azim)
    ax.set_axis_off()


def petal(out, runs):
    plain = "--plain" in runs
    runs = [r for r in runs if r != "--plain"]
    views = VIEWS + [("oblique", 45, -60)] if plain else VIEWS
    fig = plt.figure(figsize=(4 * len(views), 4 * len(runs)), dpi=110)
    for i, run in enumerate(runs):
        man = json.load(open(os.path.join(run, "manifest.json")))
        frames = json.load(open(os.path.join(run, "frames.json")))
        meas = json.load(open(os.path.join(run, "measures.json")))
        tris = np.array(next(fr["tris"] for fr in frames if fr.get("tris")))
        pos = np.array(frames[-1]["pos"])
        cpath = os.path.join(run, "colony.json")
        if not plain and man["model"] == "colony" and os.path.exists(cpath):
            clone = np.array([c["clone"] for c in json.load(open(cpath))["cells"]])
            face = clone_colours(clone.max() + 1)[clone[tris.min(1)]]
        else:
            face = np.tile(np.array([0.93, 0.55, 0.62]), (len(tris), 1))
        for j, (name, elev, azim) in enumerate(views):
            ax = fig.add_subplot(len(runs), len(views), i * len(views) + j + 1, projection="3d")
            draw(ax, pos, tris, face, elev, azim)
            if j == 0:
                info = man.get("info", {})
                conv = "" if info.get("converged", True) else ", NOT CONVERGED"
                ax.set_title(
                    f"{man['scenario']['name']} / {man['model']} seed {man['seed']}  ({info.get('vertices', '?')} vertices, {man['seconds']:.1f} s{conv})\n"
                    f"waves {meas['margin_waves']:.1f}, margin rms {meas['margin_rms']:.3f}, total K {meas['total_gaussian']:.2f}",
                    loc="left",
                    fontsize=9,
                )
            else:
                ax.set_title(name, fontsize=9)
    fig.tight_layout()
    fig.savefig(out)


if __name__ == "__main__":
    mode, out, runs = sys.argv[1], sys.argv[2], sys.argv[3:]
    {"layout": layout, "petal": petal}[mode](out, runs)
