"""Plot the A5 outline comparison written by examples/bilayer_outline.rs.

    python tools/bilayer/outlines.py <outline.json> <out.png>

One panel per species: today's blade outlines (grey), the bilayer's grown
outlines (pink) and the outline the growth field aims for (dashed), all in
the petal frame (base at the origin, axis up, unit area).
"""
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np


def closed(p):
    p = np.array(p)
    return np.vstack([p, p[:1]])


def main():
    doc = json.load(open(sys.argv[1]))
    sp = doc["species"]
    fig, axes = plt.subplots(1, len(sp) + 1, figsize=(3.0 * (len(sp) + 1), 3.6), dpi=120)
    for ax, s in zip(axes, sp):
        for o in s["blade_outlines"]:
            p = closed(o)
            ax.plot(p[:, 0], p[:, 1], color="0.55", lw=1.0)
        for o in s["bilayer_outlines"]:
            p = closed(o)
            ax.plot(p[:, 0], p[:, 1], color="#d9536f", lw=1.2)
        p = closed(s["target_outline"])
        ax.plot(p[:, 0], p[:, 1], "k--", lw=0.8)
        ax.set_aspect("equal")
        ax.set_title(f"{s['name']}\nspread: blade {s['blade_spread']:.3f}, bilayer {s['bilayer_spread']:.3f}", fontsize=9)
        ax.set_xticks([])
        ax.set_yticks([])
    ax = axes[-1]
    d = np.array(doc["distance"])
    ax.imshow(d, cmap="magma_r")
    names = doc["names"]
    ax.set_xticks(range(len(names)), names, rotation=60, fontsize=8)
    ax.set_yticks(range(len(names)), names, fontsize=8)
    ax.set_xlabel("blade species", fontsize=8)
    ax.set_ylabel("bilayer species", fontsize=8)
    for i in range(len(names)):
        for j in range(len(names)):
            ax.text(j, i, f"{d[i, j]:.2f}", ha="center", va="center", fontsize=7, color="w" if d[i, j] > d.mean() else "k")
    ax.set_title("descriptor distance", fontsize=9)
    fig.suptitle("A5: grey = today's blade outlines, pink = bilayer grown outlines, dashed = field's aim", fontsize=10)
    fig.tight_layout()
    fig.savefig(sys.argv[2])


if __name__ == "__main__":
    main()
