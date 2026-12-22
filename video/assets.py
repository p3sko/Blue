"""Turns `blue --dump` folders (scale 3, dark then light) into the trailer's pictures: assets.py <dark> <light> <splash folder>."""
import os, sys
import numpy as np
from PIL import Image, ImageFilter, ImageEnhance
dark, light, art = sys.argv[1:4]
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "a2", "img"); os.makedirs(out, exist_ok=True)
def page(d, n, to, w=None):
    im = Image.open(f"{d}/{n}.bmp").convert("RGB")
    if w: im = im.resize((w, w * im.height // im.width), Image.LANCZOS)
    im.save(f"{out}/{to}.webp", quality=94)
def overlay(n, to, box=None):
    """The dumps hold premultiplied pixels: divide the alpha back out."""
    raw = open(f"{dark}/{n}.bmp", "rb").read(); w, h = (int.from_bytes(raw[i:i+4], "little") for i in (18, 22))
    a = np.frombuffer(raw, np.uint8, w * h * 4, 54).reshape(h, w, 4)[::-1].astype(float)
    rgb = np.where(a[..., 3:] > 0, a[..., :3] * 255 / np.maximum(a[..., 3:], 1), 0).clip(0, 255)
    im = Image.fromarray(np.dstack([rgb[..., ::-1], a[..., 3]]).astype(np.uint8), "RGBA")
    (im.crop(box) if box else im).save(f"{out}/{to}.png")
for n, to in [("1-select", "select"), ("26-home", "home"), ("7-profile", "profile"), ("2s0-shop-scrolled", "shop0"), ("2s1-shop-scrolled", "shop1"), ("2s2-shop-scrolled", "shop2"), ("2s3-shop-scrolled", "shop3")]: page(dark, n, to)
for n in ["1-select", "2-live", "3-champions", "4-champion", "5-tiers", "6-items", "7-profile", "10-friends", "22-game-detail", "26-home", "17-search"]:
    page(dark, n, "w-" + n, 900); page(light, n, "l-" + n, 900)
for l in range(1, 19): overlay(f"27-level-{l:02}-alpha", f"level{l}")
overlay("25-board-alpha", "board"); overlay("9-notices-alpha", "notices")
for c, r, b in [("Jinx", 5, .5), ("Caitlyn", 7, .4), ("Kaisa", 7, .4), ("Aatrox", 7, .4)]:
    im = Image.open(f"{art}/{c}.jpg").convert("RGB").resize((2112, 1246), Image.LANCZOS).filter(ImageFilter.GaussianBlur(r))
    ImageEnhance.Brightness(ImageEnhance.Color(im).enhance(.8)).enhance(b).save(f"{out}/bg-{c}.jpg", quality=92)
rng = np.random.default_rng(7); n = rng.normal(128, 44, (540, 960)).clip(0, 255).astype(np.uint8)
Image.fromarray(n, "L").save(f"{out}/grain.png")
