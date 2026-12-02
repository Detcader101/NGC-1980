"""progtex.py: the body's textures for the program -> native/assets/soldier/soldier.tex

  nice -n 19 ~/.local/share/ngc1980/blender-python native/tools/soldier/progtex.py

The GLB's images are JPEG and PNG; the program decodes WebP (its `image` dependency, as matlib.rs does) and has no
JPEG decoder. This step takes each image out of `soldier.glb`, scales it to a power of two (at most 2048, for the
program's mip chains) and writes it as WebP (lossy, quality 90; with alpha where the source has it) into one file:

  "NGCTEX01"  u32 n  then n x { u8 name length, name (the glTF image's name), u32 byte length, the WebP bytes }
"""
import os, sys, struct, tempfile, shutil
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gltfio import Glb
from skel import ASSETS


def pow2(x, cap=2048):
    p = 1
    while p < x and p < cap:
        p *= 2
    return p


def main():
    g = Glb(os.path.join(ASSETS, "soldier.glb"))
    out = bytearray(b"NGCTEX01")
    imgs = g.json.get("images", [])
    out += struct.pack("<I", len(imgs))
    tmp = tempfile.mkdtemp(prefix="progtex-")
    for i, im in enumerate(imgs):
        bv = g.json["bufferViews"][im["bufferView"]]
        data = g.bin[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        ext = ".png" if im.get("mimeType") == "image/png" else ".jpg"
        src = os.path.join(tmp, f"{i}{ext}")
        open(src, "wb").write(data)
        b = bpy.data.images.load(src)
        w, h = b.size
        tw, th = pow2(w), pow2(h)
        if (tw, th) != (w, h):
            b.scale(tw, th)
        dst = os.path.join(tmp, f"{i}.webp")
        b.file_format = "WEBP"
        b.save(filepath=dst, quality=90)            # raw: no view transform
        wb = open(dst, "rb").read()
        name = im.get("name", f"image{i}").encode()
        out += struct.pack("<B", len(name)) + name + struct.pack("<I", len(wb)) + wb
        print(f"progtex: {im.get('name')} {w}x{h} -> {tw}x{th} webp {len(wb)} bytes", flush=True)
    shutil.rmtree(tmp, ignore_errors=True)
    open(os.path.join(ASSETS, "soldier.tex"), "wb").write(bytes(out))
    print(f"progtex: soldier.tex {len(out)} bytes", flush=True)


if __name__ == "__main__":
    main()
