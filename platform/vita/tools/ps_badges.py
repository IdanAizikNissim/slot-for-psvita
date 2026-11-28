"""Makes the PlayStation face-button legends (slot_ui::ButtonGlyphs) from
upstream's round badge: the letter is replaced by an interpolated face, then
a symbol is engraved in its place.

    python3 platform/vita/tools/ps_badges.py assets preview.png

Writes assets/buttonlegend_round_{circle,cross,triangle,square,tap}.png and a
preview strip. Needs Pillow."""
import random
import sys
from PIL import Image, ImageDraw, ImageChops

assets, preview = sys.argv[1], sys.argv[2]
S = 8  # supersampling

def blank():
    im = Image.open(f"{assets}/buttonlegend_round_a.png").convert("RGBA"); p = im.load()
    x0, x1, y0, y1 = 16, 42, 14, 43
    rnd = random.Random(7)
    out = im.copy(); po = out.load()
    for y in range(y0, y1 + 1):
        L, R = p[x0, y], p[x1, y]
        for x in range(x0 + 1, x1):
            t = (x - x0) / (x1 - x0)
            n = rnd.randint(-4, 4)
            po[x, y] = tuple(int(round(L[c] + (R[c] - L[c]) * t)) + (n if c < 3 else 0) for c in range(4))
    return out

def mask(draw_fn):
    m = Image.new("L", (58 * S, 58 * S), 0)
    draw_fn(ImageDraw.Draw(m), S)
    return m.resize((58, 58), Image.LANCZOS)

def circle(d, s):
    c, r, w = 29 * s, 9.5 * s, 3.6 * s
    d.ellipse([c - r, c - r, c + r, c + r], outline=255, width=int(w))

def cross(d, s):
    c, a, w = 29 * s, 8.5 * s, int(3.8 * s)
    d.line([c - a, c - a, c + a, c + a], fill=255, width=w)
    d.line([c - a, c + a, c + a, c - a], fill=255, width=w)

def triangle(d, s):
    c, r, w = 29 * s, 11.0 * s, int(3.4 * s)
    pts = [(c, c - r), (c + r * 0.866, c + r * 0.5), (c - r * 0.866, c + r * 0.5)]
    d.polygon(pts, outline=255, width=w)

def square(d, s):
    c, a, w = 29 * s, 8.0 * s, int(3.4 * s)
    d.rectangle([c - a, c - a, c + a, c + a], outline=255, width=w)

def tap(d, s):
    c = 29 * s
    r = 3.4 * s
    d.ellipse([c - r, c - r, c + r, c + r], fill=255)
    R = 8.2 * s
    d.ellipse([c - R, c - R, c + R, c + R], outline=255, width=int(2.2 * s))

def shifted(m, dy):
    return ImageChops.offset(m, 0, dy)

def engrave(face, m, colour):
    out = face.copy()
    for dy, col, a in ((-1, (40, 40, 40), 0.45), (1, (255, 255, 255), 0.5)):
        layer = Image.new("RGBA", (58, 58), col + (0,))
        layer.putalpha(shifted(m, dy).point(lambda v: int(v * a)))
        out = Image.alpha_composite(out, layer)
    ink = Image.new("RGBA", (58, 58), colour + (0,))
    ink.putalpha(m)
    return Image.alpha_composite(out, ink)

face = blank()
made = {
    "circle": engrave(face, mask(circle), (214, 58, 52)),
    "cross": engrave(face, mask(cross), (62, 112, 206)),
    "triangle": engrave(face, mask(triangle), (32, 150, 120)),
    "square": engrave(face, mask(square), (200, 82, 170)),
    "tap": engrave(face, mask(tap), (78, 78, 78)),
}
for name, im in made.items():
    # keep the badge's own alpha (the round outline), as upstream's
    im.putalpha(face.getchannel("A"))
    im.save(f"{assets}/buttonlegend_round_{name}.png", optimize=True)
row = Image.new("RGBA", (68 * len(made), 58), (40, 40, 44, 255))
for i, im in enumerate(made.values()):
    row.alpha_composite(im, (68 * i, 0))
row.resize((row.size[0] * 4, 58 * 4), Image.NEAREST).save(preview)
