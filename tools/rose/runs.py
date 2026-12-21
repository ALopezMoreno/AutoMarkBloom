"""Run bilayer scenarios through the sandbox and read the grown petals back.

Scenarios are written to a scratch folder, run with
`target/release/examples/bilayer_sandbox`, and read from the ledger.
"""
import json, os, subprocess, glob
import numpy as np
import shapes as S

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SANDBOX = os.environ.get("AMB_SANDBOX", os.path.join(ROOT, "target/release/examples/bilayer_sandbox"))


def scenario(name, bilayer, rings=24, thickness=0.02, claw=0.2, seed=1, description=""):
    return {"name": name, "kind": "single_petal", "description": description, "seed": seed,
            "rings": rings, "thickness": thickness, "claw": claw, "models": {"bilayer": bilayer}}


def run(sc, ledger, seed=None, extra=(), timeout=None):
    os.makedirs(ledger, exist_ok=True)
    path = os.path.join(ledger, f"_{sc['name']}.json")
    json.dump(sc, open(path, "w"), indent=1)
    args = [SANDBOX, path, ledger] + (["--seed", str(seed)] if seed else []) + list(extra)
    p = subprocess.run(args, capture_output=True, text=True, cwd=ROOT, timeout=timeout)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    line = p.stderr.strip().splitlines()[-1]
    return line.split("-> ")[-1].strip(), line


def read(run_dir):
    fr = json.load(open(os.path.join(run_dir, "frames.json")))
    frames = fr["frames"] if isinstance(fr, dict) else fr
    tris = next(f["tris"] for f in frames if f.get("tris"))
    return [np.array(f["pos"]) for f in frames], np.array(tris)


def boundary_loop(tris):
    from collections import defaultdict
    cnt = defaultdict(int)
    for t in tris:
        for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            cnt[(min(a, b), max(a, b))] += 1
    nb = defaultdict(list)
    for (a, b), c in cnt.items():
        if c == 1:
            nb[a].append(b)
            nb[b].append(a)
    start = 0 if 0 in nb else min(nb)
    loop, prev, cur = [start], None, start
    while True:
        nxt = [v for v in nb[cur] if v != prev]
        if not nxt or nxt[0] == start:
            break
        prev, cur = cur, nxt[0]
        loop.append(cur)
    return np.array(loop)


def best_plane(x):
    c = x.mean(0)
    u, s, vt = np.linalg.svd(x - c)
    n = vt[2]
    return c, n if n[2] >= 0 else -n


def projected_outline(x, tris):
    """The petal's boundary projected on its best plane (as bilayer_outline.rs), base first."""
    lp = boundary_loop(tris)
    c, n = best_plane(x)
    d = n[0]
    e1 = np.array([1 - d * n[0], -d * n[1], -d * n[2]])
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(n, e1)
    q = x[lp] - c
    pts = np.stack([q @ e1, q @ e2], 1)
    base = int(np.where(lp == 0)[0][0])
    return pts, base


def outline_descriptor(x, tris):
    pts, base = projected_outline(x, tris)
    return S.descriptor(pts, base)
