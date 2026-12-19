"""Renders assets/Siphon.icns (needs Pillow and macOS iconutil): python3 assets/make-icon.py"""
import math, os, subprocess, tempfile
from PIL import Image, ImageDraw

S = 1024 * 4  # supersample
PLUM, INK, TEAL = (37, 30, 33), (234, 223, 214), (63, 193, 176)

def master():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    m = int(S * 0.098)  # macOS icon grid margin
    d.rounded_rectangle([m, m, S - m, S - m], radius=int((S - 2 * m) * 0.225), fill=PLUM)
    k = (S - 2 * m) / 96 * 0.9
    ox = oy = S / 2 - 48 * k
    P = lambda x, y: (ox + x * k, oy + y * k)
    w = 9.5 * k
    pts = [P(28, 22), P(28, 50)] + [P(48 - 20 * math.cos(math.pi * i / 40), 50 + 20 * math.sin(math.pi * i / 40)) for i in range(41)] + [P(68, 58)]
    d.line(pts, fill=INK, width=int(w), joint="curve")
    for x, y in (P(28, 22), P(68, 58)):
        d.ellipse([x - w / 2, y - w / 2, x + w / 2, y + w / 2], fill=INK)
    d.polygon([P(56, 68), P(80, 68), P(68, 88)], fill=TEAL)
    return im

with tempfile.TemporaryDirectory() as t:
    iconset = os.path.join(t, "Siphon.iconset")
    os.mkdir(iconset)
    big = master()
    for base in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            px = base * scale
            big.resize((px, px), Image.LANCZOS).save(os.path.join(iconset, f"icon_{base}x{base}{'@2x' if scale == 2 else ''}.png"))
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "Siphon.icns")
    subprocess.run(["iconutil", "-c", "icns", iconset, "-o", out], check=True)
    big.resize((512, 512), Image.LANCZOS).save(os.path.join(os.path.dirname(out), "icon-preview.png"))
print("wrote assets/Siphon.icns")
