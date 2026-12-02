"""Fetch open-licence (CC0 / CC BY) flower photos from iNaturalist, with credits
and contact sheets for checking by eye.

    python3 inat_fetch.py OUTDIR --taxon 53438 [--captive true|false|any]
        [--flowering] [--max 6000] [--photos-per-obs 1] [--size medium]

OUTDIR/photos/<obs>_<photo>.jpg, OUTDIR/index.jsonl (one line per photo:
observation, taxon, licence, attribution, place, date, annotations),
OUTDIR/CREDITS.csv and OUTDIR/contact/sheet_NNN.jpg (100 per sheet, labelled
with the observation id). Only photos whose own licence is cc0 or cc-by are
kept, whatever the observation's other photos carry.
"""
import argparse, concurrent.futures as cf, csv, json, os, time, urllib.parse, urllib.request

API = "https://api.inaturalist.org/v1/observations"
UA = {"User-Agent": "AutoMarkBloom-reference-fetch/0.1 (research; flower morphology)"}
OPEN = {"cc0", "cc-by"}


def get_json(url):
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                return json.load(r)
        except Exception:
            time.sleep(3 * 2 ** attempt)
    raise RuntimeError(url)


def observations(a):
    p = {"taxon_id": a.taxon, "photo_license": "cc0,cc-by", "per_page": 200, "order_by": "id", "order": "desc"}
    if a.captive != "any":
        p["captive"] = a.captive
    if a.flowering:
        p.update(term_id=12, term_value_id=13)
    below, n = None, 0
    while n < a.max:
        q = dict(p, **({"id_below": below} if below else {}))
        res = get_json(API + "?" + urllib.parse.urlencode(q))["results"]
        if not res:
            return
        for o in res:
            yield o
            n += 1
            if n >= a.max:
                return
        below = res[-1]["id"]
        time.sleep(1.1)  # iNaturalist asks for about one request a second


def annotations(o):
    out = []
    for an in o.get("annotations") or []:
        out.append(f"{(an.get('controlled_attribute') or {}).get('label', an.get('controlled_attribute_id'))}="
                   f"{(an.get('controlled_value') or {}).get('label', an.get('controlled_value_id'))}")
    return out


def fetch(job):
    url, path = job
    if os.path.exists(path) and os.path.getsize(path) > 0:
        return True
    for attempt in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                data = r.read()
            with open(path + ".part", "wb") as f:
                f.write(data)
            os.replace(path + ".part", path)
            return True
        except Exception:
            time.sleep(2 * 2 ** attempt)
    return False


def contact_sheets(out, rows):
    from PIL import Image, ImageDraw
    os.makedirs(os.path.join(out, "contact"), exist_ok=True)
    cell, per = 160, 100
    for s in range(0, len(rows), per):
        sheet = Image.new("RGB", (10 * cell, 10 * cell), "white")
        d = ImageDraw.Draw(sheet)
        for i, r in enumerate(rows[s:s + per]):
            try:
                im = Image.open(os.path.join(out, r["file"])).convert("RGB")
            except Exception:
                continue
            im.thumbnail((cell, cell - 12))
            x, y = (i % 10) * cell, (i // 10) * cell
            sheet.paste(im, (x + (cell - im.width) // 2, y))
            d.text((x + 2, y + cell - 12), str(r["observation"]), fill="black")
        sheet.save(os.path.join(out, "contact", f"sheet_{s // per:03d}.jpg"), quality=85)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--taxon", type=int, required=True)
    ap.add_argument("--captive", default="any", choices=["true", "false", "any"])
    ap.add_argument("--flowering", action="store_true", help="only observations annotated as flowering")
    ap.add_argument("--max", type=int, default=6000)
    ap.add_argument("--photos-per-obs", type=int, default=1)
    ap.add_argument("--size", default="medium", choices=["small", "medium", "large", "original"])
    a = ap.parse_args()
    os.makedirs(os.path.join(a.out, "photos"), exist_ok=True)
    rows, jobs = [], []
    for o in observations(a):
        for ph in [p for p in o.get("photos") or [] if p.get("license_code") in OPEN][: a.photos_per_obs]:
            f = f"photos/{o['id']}_{ph['id']}.jpg"
            rows.append({"file": f, "observation": o["id"], "photo": ph["id"], "uri": o.get("uri"),
                         "taxon": (o.get("taxon") or {}).get("name"), "quality": o.get("quality_grade"),
                         "captive": o.get("captive"), "observed_on": o.get("observed_on"),
                         "place": o.get("place_guess"), "license": ph["license_code"],
                         "attribution": ph.get("attribution"), "annotations": annotations(o)})
            jobs.append((ph["url"].replace("/square.", f"/{a.size}."), os.path.join(a.out, f)))
        if len(rows) % 1000 == 0 and rows:
            print(f"listed {len(rows)} photos", flush=True)
    print(f"listed {len(rows)} photos; downloading", flush=True)
    with cf.ThreadPoolExecutor(8) as ex:
        ok = list(ex.map(fetch, jobs))
    rows = [r for r, k in zip(rows, ok) if k]
    with open(os.path.join(a.out, "index.jsonl"), "w") as f:
        for r in rows:
            f.write(json.dumps(r) + "\n")
    with open(os.path.join(a.out, "CREDITS.csv"), "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["file", "attribution", "license", "source"])
        for r in rows:
            w.writerow([r["file"], r["attribution"], r["license"], r["uri"]])
    contact_sheets(a.out, rows)
    print(f"done: {len(rows)} photos, {sum(not k for k in ok)} failed", flush=True)


if __name__ == "__main__":
    main()
