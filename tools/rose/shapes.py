"""Shared outline maths for the rose fits, ported from core (efd.rs, the
bilayer's outline.rs and blade::field) so fits can run in Python and be
checked against the Rust runs.
"""
import json
import numpy as np

NH = 8          # harmonics in the comparison descriptor (as in the branch chart)
FLOOR = 0.02    # floor of the normalised growth field (outline.rs)
DATA = "/mnt/project-files/automark-bloom/references/measured/rose-photo-datasets"


def signed_area(p):
    x, y = p[:, 0], p[:, 1]
    return 0.5 * np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)


def centroid(p):
    x, y = p[:, 0], p[:, 1]
    xn, yn = np.roll(x, -1), np.roll(y, -1)
    c = x * yn - xn * y
    a2 = c.sum()
    return np.array([((x + xn) * c).sum() / (3 * a2), ((y + yn) * c).sum() / (3 * a2)])


def petal_frame(p, base):
    q = np.roll(np.asarray(p, float), -base, axis=0)
    if signed_area(q) < 0:
        q = np.concatenate([q[:1], q[1:][::-1]])
    b, c = q[0], centroid(q)
    ang = np.arctan2(c[0] - b[0], c[1] - b[1])
    s, co = np.sin(ang), np.cos(ang)
    k = 1 / np.sqrt(abs(signed_area(q)))
    x, y = q[:, 0] - b[0], q[:, 1] - b[1]
    return np.stack([k * (co * x - s * y), k * (s * x + co * y)], 1)


def efd(p, nh=NH):
    d = np.roll(p, -1, axis=0) - p
    dt = np.hypot(d[:, 0], d[:, 1])
    m = dt > 0
    d, dt = d[m], dt[m]
    t1 = np.cumsum(dt)
    t0 = t1 - dt
    T = t1[-1]
    out = []
    for n in range(1, nh + 1):
        w = 2 * np.pi * n / T
        dc = np.cos(w * t1) - np.cos(w * t0)
        ds = np.sin(w * t1) - np.sin(w * t0)
        f = T / (2 * n * n * np.pi ** 2)
        out += [f * np.sum(d[:, 0] / dt * dc), f * np.sum(d[:, 0] / dt * ds),
                f * np.sum(d[:, 1] / dt * dc), f * np.sum(d[:, 1] / dt * ds)]
    return np.array(out)


def descriptor(p, base, nh=NH):
    return efd(petal_frame(p, base), nh)


def field(h, theta):
    g = np.ones_like(theta)
    for k, (a, b) in enumerate(h):
        n = k + 1
        g = g + a * np.cos(n * theta) + b * np.sin(n * theta)
    return g


PSI_GRID = -np.pi / 2 + np.pi * np.arange(401) / 400


def target_outline(h, ext, n=200):
    """outline.rs target_outline: base point, then the margin psi = -pi/2..pi/2."""
    gmax = max(field(h, 2 * PSI_GRID).max(), 1e-9)
    psi = -np.pi / 2 + np.pi * np.arange(n + 1) / n
    g = field(h, 2 * psi) / gmax
    g = np.where(g <= FLOOR, FLOOR, g)
    rad = 1 + ext * g
    return np.concatenate([[[0.0, 0.0]], np.stack([rad * np.sin(psi), rad * np.cos(psi)], 1)])


def load_roses(only_clean=True):
    o = json.load(open(f"{DATA}/rose-photo-outlines.json"))["outlines"]
    if only_clean:
        o = [r for r in o if not r["flags"]]
    return o


def load_ct_outlines():
    d = json.load(open("/mnt/project-files/automark-bloom/fourier-petals/real-rose-outlines.json"))
    return d["outlines"]


def knn_unusualness(ref, q, k=10, self_in_ref=False):
    """Mean distance from each row of q to its k nearest rows of ref."""
    out = []
    for i in range(0, len(q), 256):
        d = np.sqrt(((q[i:i + 256, None, :] - ref[None]) ** 2).sum(-1))
        d.sort(1)
        s = 1 if self_in_ref else 0
        out.append(d[:, s:s + k].mean(1))
    return np.concatenate(out)


def nearest(ref, q):
    out = []
    for i in range(0, len(q), 256):
        d = np.sqrt(((q[i:i + 256, None, :] - ref[None]) ** 2).sum(-1))
        out.append(d.min(1))
    return np.concatenate(out)
