#!/usr/bin/env python3
"""Fetch the soldier body's sources (sources.json) into the gitignored download folder.

  python3.11 -I native/tools/soldier/fetch.py [--pin]

Each entry: path (under DEST), url, licence, optional zip member (fetched by HTTP range, ziprange.py).
A sha256 per file is recorded in sources.json with --pin and checked on every later fetch.
Generic User-Agent; nothing identifying in requests.
"""
import hashlib, json, os, sys, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ziprange  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DEST = os.path.join(ROOT, "native", "tools", "blueprint", "src", "soldier-body")
MAN = os.path.join(HERE, "sources.json")


def main():
    pin = "--pin" in sys.argv
    man = json.load(open(MAN))
    bad = 0
    for s in man["sources"]:
        out = os.path.join(DEST, s["path"])
        if not os.path.exists(out):
            os.makedirs(os.path.dirname(out), exist_ok=True)
            if "member" in s:
                ziprange.get(s["url"], s["member"], out)
            else:
                req = urllib.request.Request(s["url"], headers={"User-Agent": ziprange.UA})
                with urllib.request.urlopen(req, timeout=180) as r:
                    open(out, "wb").write(r.read())
            print("fetched", s["path"])
        h = hashlib.sha256(open(out, "rb").read()).hexdigest()
        if pin:
            s["sha256"] = h
        elif s.get("sha256") and s["sha256"] != h:
            print("HASH MISMATCH", s["path"]); bad += 1
    if pin:
        json.dump(man, open(MAN, "w"), indent=1)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
