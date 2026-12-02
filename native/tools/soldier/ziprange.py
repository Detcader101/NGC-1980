#!/usr/bin/env python3
"""Fetch single members of a remote zip by HTTP range requests (no full download).

  python3 ziprange.py URL list [substring]          list members (name, compressed, size)
  python3 ziprange.py URL get MEMBER OUTFILE        fetch one member and inflate it

Generic User-Agent; nothing identifying in the requests.
"""
import struct, sys, urllib.request, zlib

UA = "texture-tools/1.0"


def rng(url, a, b):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Range": f"bytes={a}-{b}"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()


def size(url):
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=60) as r:
        return int(r.headers["Content-Length"])


def central(url):
    n = size(url)
    tail = rng(url, max(0, n - 70000), n - 1)
    i = tail.rfind(b"PK\x05\x06")
    _, _, _, _, cnt, cdsize, cdoff, _ = struct.unpack("<IHHHHIIH", tail[i:i + 22])
    if cdoff == 0xFFFFFFFF or cnt == 0xFFFF:  # zip64
        j = tail.rfind(b"PK\x06\x06")
        cnt, cdsize, cdoff = struct.unpack("<QQQ", tail[j + 32:j + 56])
    cd = rng(url, cdoff, cdoff + cdsize - 1)
    out, p = [], 0
    for _ in range(cnt):
        (sig, _, _, _, meth, _, _, _, csz, usz, fl, xl, cl, _, _, _, lho) = struct.unpack("<IHHHHHHIIIHHHHHII", cd[p:p + 46])
        name = cd[p + 46:p + 46 + fl].decode("utf-8", "replace")
        out.append((name, meth, csz, usz, lho))
        p += 46 + fl + xl + cl
    return out


def get(url, member, dest):
    for name, meth, csz, usz, lho in central(url):
        if name == member:
            h = rng(url, lho, lho + 29)
            fl, xl = struct.unpack("<HH", h[26:30])
            data = rng(url, lho + 30 + fl + xl, lho + 30 + fl + xl + csz - 1)
            if meth == 8:
                data = zlib.decompress(data, -15)
            assert len(data) == usz, (len(data), usz)
            open(dest, "wb").write(data)
            return usz
    raise SystemExit(f"not in zip: {member}")


if __name__ == "__main__":
    url, cmd = sys.argv[1], sys.argv[2]
    if cmd == "list":
        sub = sys.argv[3] if len(sys.argv) > 3 else ""
        for name, meth, csz, usz, _ in central(url):
            if sub in name:
                print(f"{usz:>10} {name}")
    else:
        print(get(url, sys.argv[3], sys.argv[4]))
