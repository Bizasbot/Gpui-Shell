"""Builds the two halos drawn behind Alan and his props: their silhouette,
grown a little and blurred, once in white (for dark terminal backgrounds) and
once in black (for light ones). Alpha only matters; run after `post.py`.

    python halo.py ../sprites
"""
import json, sys
from PIL import Image, ImageFilter, ImageChops

DEST = sys.argv[1]
K = 2
PARTS = ["mon_base", "torso", "head_base", "mus_body", "glasses", "brows", "arms", "kbd",
         "hand_l", "hand_r", "rose_stem", "rose_bloom", "eg_body", "eg_head",
         "eg_earl_0", "eg_earr_0", "eg_trunk_0"]
man = {m["name"]: m for m in json.load(open(f"{DEST}/manifest.json"))}
mask = Image.new("L", (600 * K, 300 * K), 0)
for name in PARTS:
    m = man[name]
    a = Image.open(f"{DEST}/{m['file']}").convert("RGBA").getchannel("A")
    layer = Image.new("L", mask.size, 0)
    layer.paste(a, (round(m["x"] * K), round(m["y"] * K)))
    mask = ImageChops.lighter(mask, layer)
mask = mask.point(lambda v: 255 if v > 24 else 0).filter(ImageFilter.MaxFilter(3))
grown = mask.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(5))
box = grown.point(lambda v: 255 if v > 3 else 0).getbbox()
grown = grown.crop(box)
for tone, rgb in (("light", 255), ("dark", 0)):
    im = Image.new("RGBA", grown.size, (rgb, rgb, rgb, 0))
    im.putalpha(grown)
    im.save(f"{DEST}/halo_{tone}.png", optimize=True)
    man[f"halo_{tone}"] = dict(name=f"halo_{tone}", file=f"halo_{tone}.png",
                               x=box[0] / K, y=box[1] / K, w=grown.width / K, h=grown.height / K)
names = list(man)
out = [man[n] for n in names]
lines = ["["] + ["  " + json.dumps(v, separators=(",", ":")) + ("," if i < len(out) - 1 else "") for i, v in enumerate(out)] + ["]"]
open(f"{DEST}/manifest.json", "w", newline="\n").write("\n".join(lines) + "\n")
print("halo", box, [round(grown.width / K), round(grown.height / K)])
