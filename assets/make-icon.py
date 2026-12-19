"""Renders assets/Siphon.icns and Siphon.ico (needs Pillow and macOS iconutil): python3 assets/make-icon.py"""
import math, os, subprocess, tempfile
from PIL import Image, ImageDraw

S = 1024 * 4  # supersample
PLUM, INK, TEAL = (37, 30, 33), (234, 223, 214), (63, 193, 176)

def bez(p0, p1, p2, p3, n=400):
    out = []
    for i in range(n + 1):
        t = i / n; u = 1 - t
        out.append(tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d for a, b, c, d in zip(p0, p1, p2, p3)))
    return out

def master():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    m = int(S * 0.098)  # macOS icon grid margin
    d.rounded_rectangle([m, m, S - m, S - m], radius=int((S - 2 * m) * 0.225), fill=TEAL)
    k = (S - 2 * m) / 96 * 0.9
    ox = oy = S / 2 - 48 * k
    P = lambda x, y: (ox + x * k, oy + y * k)
    # the "S": one stroke, drawn in 96-unit logo space (same path as draw_logo in the GUI)
    path = bez((64, 28), (60, 16), (32, 18), (32, 34)) + bez((32, 34), (32, 50), (64, 46), (64, 62)) + bez((64, 62), (64, 78), (36, 78), (32, 66))
    pts = [P(x, y) for x, y in path]
    w = 9.5 * k
    for x, y in pts:  # stamping discs gives a clean round-capped stroke (no joint artifacts)
        d.ellipse([x - w / 2, y - w / 2, x + w / 2, y + w / 2], fill=PLUM)
    x, y = P(32, 68)
    d.ellipse([x - 6.5 * k, y - 6.5 * k, x + 6.5 * k, y + 6.5 * k], fill=INK)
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
    here = os.path.dirname(out)
    big.resize((512, 512), Image.LANCZOS).save(os.path.join(here, "icon-preview.png"))
    big.resize((256, 256), Image.LANCZOS).save(os.path.join(here, "Siphon.ico"), sizes=[(s, s) for s in (16, 32, 48, 64, 128, 256)])
print("wrote assets/Siphon.icns and Siphon.ico")
