"""Draws the app icon: two bars and a colon, 2 : 1. Every size is drawn on its own so that small ones stay sharp."""
import sys
from PIL import Image, ImageDraw, ImageFilter

BLUE, BLUE2, GREEN, GREEN2, GOLD = (92, 190, 214), (38, 116, 138), (163, 200, 84), (92, 122, 38), (246, 224, 150)


def draw(n):
    k = 8  # drawn larger, then made smaller
    s = n * k
    u = s / 64
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    shape = Image.new("L", (s, s), 0)
    edge = 0 if n <= 20 else 2 * u
    r = (11 if n <= 24 else 14) * u
    ImageDraw.Draw(shape).rounded_rectangle([edge, edge, s - 1 - edge, s - 1 - edge], r, fill=255)

    def fade(a, b, top=0.0, end=1.0):
        g = Image.new("RGB", (1, s))
        for y in range(s):
            t = min(max((y / s - top) / (end - top), 0), 1)
            g.putpixel((0, y), tuple(round(p + (q - p) * t) for p, q in zip(a, b)))
        return g.resize((s, s))

    im.paste(fade((49, 53, 54), (19, 21, 21)), (0, 0), shape)
    if n >= 32:
        # A thin light on the upper edge.
        rim = shape.copy()
        inner = Image.new("L", (s, s), 0)
        w = 1.2 * u
        ImageDraw.Draw(inner).rounded_rectangle([edge + w, edge + w, s - 1 - edge - w, s - 1 - edge - w], r - w, fill=255)
        rim.paste(0, (0, 0), inner)
        light = Image.new("RGBA", (s, s), (255, 255, 255, 0))
        light.putalpha(Image.composite(fade((70, 70, 70), (12, 12, 12)).convert("L"), Image.new("L", (s, s), 0), rim))
        im = Image.alpha_composite(im, light)

    # Whole pixels at small sizes: left, top, width, height of both bars.
    grid = {16: (3, 3, 4, 10, 9, 9, 4, 4), 20: (4, 4, 5, 12, 11, 11, 5, 5), 24: (4, 4, 6, 16, 14, 13, 6, 7)}
    if n in grid:
        x1, y1, w1, h1, x2, y2, w2, h2 = [v * k for v in grid[n]]
    else:
        x1, y1, w1, h1, x2, y2, w2, h2, d = [v * u for v in (13, 13, 14, 38, 37, 32, 14, 19, 5)]
    bars = [((x1, y1, w1, h1), BLUE, BLUE2), ((x2, y2, w2, h2), GREEN, GREEN2)]
    rr = max(w1 * 0.24, k)
    if n >= 32:
        low = Image.new("RGBA", (s, s), (0, 0, 0, 0))
        for (x, y, w, h), *_ in bars:
            ImageDraw.Draw(low).rounded_rectangle([x, y + 1.6 * u, x + w - 1, y + h + 1.6 * u], rr, fill=(0, 0, 0, 130))
        im = Image.alpha_composite(im, low.filter(ImageFilter.GaussianBlur(1.6 * u)))
    for (x, y, w, h), a, b in bars:
        m = Image.new("L", (s, s), 0)
        ImageDraw.Draw(m).rounded_rectangle([x, y, x + w - 1, y + h - 1], rr, fill=255)
        im.paste(fade(a, b, y / s, (y + h) / s), (0, 0), m)
    if n >= 32:
        # The colon stands above the short bar: 2 : 1.
        p = ImageDraw.Draw(im)
        for cy in (15.5, 24.5):
            p.ellipse([44 * u - d / 2, cy * u - d / 2, 44 * u + d / 2, cy * u + d / 2], fill=GOLD + (255,))
    else:
        p = ImageDraw.Draw(im)
        x = x2 + (w2 // k - 2 + 1) // 2 * k
        for y in (y1, y1 + 3 * k if n < 24 else y1 + 4 * k):
            p.rectangle([x, y, x + 2 * k - 1, y + 2 * k - 1], fill=GOLD + (255,))
    return im.resize((n, n), Image.LANCZOS)


if __name__ == "__main__":
    sizes = [256, 128, 64, 48, 40, 32, 24, 20, 16]
    all_ = [draw(n) for n in sizes]
    all_[0].save("assets/icon.ico", sizes=[(n, n) for n in sizes], append_images=all_[1:])
    all_[0].save("assets/icon.png")
    if len(sys.argv) > 1:
        o = Image.new("RGB", (900, 560), (32, 32, 32))
        ImageDraw.Draw(o).rectangle([0, 280, 900, 560], fill=(238, 240, 243))
        for row in (0, 280):
            x = 12
            for im in all_:
                if im.width != 128:
                    o.paste(im, (x, row + 12), im)
                    x += im.width + 14
            for j, im in enumerate(all_[-3:]):
                b = im.resize((im.width * 5, im.height * 5), Image.NEAREST)
                o.paste(b, (290 + j * 135, row + 90), b)
        o.save(sys.argv[1])
