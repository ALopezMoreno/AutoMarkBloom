"""Search Wikimedia Commons for flower-opening videos and print candidates
with licence, author, duration and size, as JSON lines.

usage: python3 commons_search.py "query one" "query two" ... > candidates.jsonl
"""
import json, re, sys, time, urllib.parse, urllib.request

API = "https://commons.wikimedia.org/w/api.php"
UA = {"User-Agent": "AutoMarkBloom-reference-fetch/0.1 (research; flower morphology)"}


def get(params):
    params = dict(params, format="json")
    req = urllib.request.Request(API + "?" + urllib.parse.urlencode(params), headers=UA)
    for attempt in range(6):
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return json.load(r)
        except Exception as e:  # rate limits: back off and retry
            time.sleep(5 * 2 ** attempt)
    raise RuntimeError(f"Commons API failed for {params}")


def strip(html):
    return re.sub(r"<[^>]+>", "", html or "").strip()


def main(queries):
    seen = set()
    for q in queries:
        res = get({"action": "query", "list": "search", "srsearch": q + " filetype:video", "srnamespace": 6, "srlimit": 50})
        titles = [h["title"] for h in res["query"]["search"] if h["title"] not in seen]
        seen.update(titles)
        for i in range(0, len(titles), 20):
            time.sleep(2)
            info = get({"action": "query", "titles": "|".join(titles[i:i + 20]), "prop": "imageinfo",
                        "iiprop": "url|size|mime|extmetadata|mediatype"})
            for page in info["query"]["pages"].values():
                ii = (page.get("imageinfo") or [{}])[0]
                md = ii.get("extmetadata", {})
                print(json.dumps({
                    "query": q, "title": page["title"], "url": ii.get("url"),
                    "page": ii.get("descriptionurl"), "width": ii.get("width"), "height": ii.get("height"),
                    "duration": ii.get("duration"), "bytes": ii.get("size"),
                    "license": strip(md.get("LicenseShortName", {}).get("value")),
                    "license_url": md.get("LicenseUrl", {}).get("value"),
                    "artist": strip(md.get("Artist", {}).get("value")),
                    "description": strip(md.get("ImageDescription", {}).get("value"))[:400],
                }), flush=True)
        time.sleep(3)


if __name__ == "__main__":
    main(sys.argv[1:])
