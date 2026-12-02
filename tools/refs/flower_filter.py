"""Rank fetched photos by how likely they are a close view of an open flower.

    python3 flower_filter.py FETCH_DIR [--keep 0.12]

Petal pixels: not foliage green, not soil brown/grey, and either saturated
(coloured petals) or bright and near-white (white petals). The score is the
largest petal-pixel blob's share of the frame, so bushes with many small
flowers, leaves, hips and sample tubes score low. Writes FETCH_DIR/flower_score.json
and FETCH_DIR/likely_flowers/sheet_NNN.jpg (highest score first). It is a
coarse sieve for looking at, not a classifier: check the sheets.
"""
import json, os, sys

import numpy as np
from PIL import Image, ImageDraw


def score(path):
    im = Image.open(path).convert("RGB")
    im.thumbnail((200, 200))
    hsv = np.asarray(im.convert("HSV"), float) / 255.0
    h, s, v = hsv[..., 0] * 360, hsv[..., 1], hsv[..., 2]
    green = (h > 45) & (h < 170) & (s > 0.2)
    coloured = (s > 0.35) & (v > 0.35) & ~green & ~((h > 15) & (h < 45) & (v < 0.6))  # not brown
    white = (s < 0.18) & (v > 0.78)
    m = coloured | white
    # Largest 4-connected blob, by a quick labelling on a 50x50 grid.
    small = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).resize((50, 50), Image.BILINEAR)) > 127
    seen = np.zeros_like(small)
    best = 0
    for y0, x0 in zip(*np.nonzero(small)):
        if seen[y0, x0]:
            continue
        stack, n = [(y0, x0)], 0
        seen[y0, x0] = True
        while stack:
            y, x = stack.pop()
            n += 1
            for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                yy, xx = y + dy, x + dx
                if 0 <= yy < 50 and 0 <= xx < 50 and small[yy, xx] and not seen[yy, xx]:
                    seen[yy, xx] = True
                    stack.append((yy, xx))
        best = max(best, n)
    return best / 2500.0


def main(d, keep=0.12):
    rows = [json.loads(l) for l in open(os.path.join(d, "index.jsonl"))]
    for r in rows:
        try:
            r["flower_score"] = round(score(os.path.join(d, r["file"])), 4)
        except Exception:
            r["flower_score"] = 0.0
    rows.sort(key=lambda r: -r["flower_score"])
    json.dump([{"file": r["file"], "observation": r["observation"], "flower_score": r["flower_score"]} for r in rows],
              open(os.path.join(d, "flower_score.json"), "w"), indent=0)
    good = [r for r in rows if r["flower_score"] >= keep]
    out = os.path.join(d, "likely_flowers")
    os.makedirs(out, exist_ok=True)
    cell = 160
    for s in range(0, len(good), 100):
        sheet = Image.new("RGB", (10 * cell, 10 * cell), "white")
        dr = ImageDraw.Draw(sheet)
        for i, r in enumerate(good[s:s + 100]):
            im = Image.open(os.path.join(d, r["file"])).convert("RGB")
            im.thumbnail((cell, cell - 12))
            x, y = (i % 10) * cell, (i // 10) * cell
            sheet.paste(im, (x + (cell - im.width) // 2, y))
            dr.text((x + 2, y + cell - 12), f"{r['observation']}  {r['flower_score']:.2f}", fill="black")
        sheet.save(os.path.join(out, f"sheet_{s // 100:03d}.jpg"), quality=85)
    print(f"{len(good)} of {len(rows)} photos score >= {keep}")


if __name__ == "__main__":
    a = sys.argv[1:]
    main(a[0], float(a[a.index("--keep") + 1]) if "--keep" in a else 0.12)
