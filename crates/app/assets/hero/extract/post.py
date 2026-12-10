import json, sys, os
from PIL import Image, ImageChops
import numpy as np
OUT = sys.argv[1]; DEST = sys.argv[2]
os.makedirs(DEST, exist_ok=True)
K = 2
man = json.load(open(f"{OUT}/raw-manifest.json"))
imgs = {}
for m in man:
    im = Image.open(f"{OUT}/{m['name']}.raw.png").convert("RGBA")
    if m["bloom"]:
        a = np.asarray(im).astype(np.float32) / 255.0
        rgb = a[..., :3]
        al = rgb.max(axis=2)
        out = np.zeros_like(a)
        nz = al > 1e-4
        out[..., :3][nz] = rgb[nz] / al[nz][:, None]
        out[..., 3] = al
        im = Image.fromarray((out * 255 + 0.5).astype(np.uint8), "RGBA")
    imgs[m["name"]] = im
# bbox per group
def bbox(im):
    a = im.getchannel("A").point(lambda v: 255 if v > 3 else 0)
    return a.getbbox()
groups = {}
for m in man:
    key = m["group"] or m["name"]
    groups.setdefault(key, []).append(m)
res = []
total = 0
for key, ms in groups.items():
    if ms[0]["jpeg"]:
        m = ms[0]
        im = imgs[m["name"]].convert("RGB")
        path = f"{DEST}/{m['name']}.jpg"
        im.save(path, quality=84, optimize=True)
        res.append(dict(name=m["name"], file=os.path.basename(path), x=0, y=0, w=600, h=300))
        total += os.path.getsize(path)
        continue
    bbs = [bbox(imgs[m["name"]]) for m in ms]
    bbs = [b for b in bbs if b]
    if not bbs:
        print("EMPTY", key); continue
    u = (min(b[0] for b in bbs), min(b[1] for b in bbs), max(b[2] for b in bbs), max(b[3] for b in bbs))
    for m in ms:
        im = imgs[m["name"]].crop(u)
        path = f"{DEST}/{m['name']}.png"
        im.save(path, optimize=True)
        total += os.path.getsize(path)
        cx, cy, cw, ch = m["clip"]
        res.append(dict(name=m["name"], file=os.path.basename(path), x=cx + u[0] / K, y=cy + u[1] / K, w=(u[2] - u[0]) / K, h=(u[3] - u[1]) / K))
json.dump(res, open(f"{DEST}/manifest.json", "w"), indent=1)
print("sprites", len(res), "bytes", total)
