"""Draws the icon for .musico song files (musico-file.ico and a PNG preview).

A dark page with a folded corner, the Musi-Co bars and dot, and an orange band with ".musico".
Run: python installer/art/make_file_icon.py  (needs Pillow; Inter Display Bold is used when installed)
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

INK = (14, 15, 19, 255)
PAGE = (26, 28, 34, 255)
FOLD = (58, 61, 70, 255)
EDGE = (78, 82, 94, 255)
BONE = (243, 241, 236, 255)
ORANGE = (255, 90, 60, 255)
OUT = Path(__file__).resolve().parents[2] / "app" / "musico" / "assets"


def font(px):
    for name in ("/usr/share/fonts/opentype/inter/InterDisplay-Bold.otf", "/usr/share/fonts/opentype/inter/Inter-Bold.otf",
                 "C:/Windows/Fonts/segoeuib.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(name, px)
        except OSError:
            continue
    return ImageFont.load_default()


def page(size: int, detail: bool) -> Image.Image:
    S = 8  # draw large, then shrink: smooth edges
    W = size * S
    im = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # the page: taller than wide, like a document, with a folded top-right corner
    l, t, r, b = W * 0.14, W * 0.04, W * 0.86, W * 0.96
    fold = W * (0.2 if detail else 0.24)
    rad = W * 0.06
    def shape(k, color):  # the page outline, inset by k
        L, T, R, B, rr = l + k, t + k, r - k, b - k, max(1, rad - k)
        pts = [(L + rr, T), (R - fold, T), (R, T + fold), (R, B - rr), (R - rr, B), (L + rr, B), (L, B - rr), (L, T + rr)]
        d.polygon(pts, fill=color)
        for cx, cy in ((L + rr, B - rr), (R - rr, B - rr), (L + rr, T + rr)):
            d.ellipse((cx - rr, cy - rr, cx + rr, cy + rr), fill=color)
        d.rectangle((L, T + rr, L + rr, B - rr), fill=color)
        d.rectangle((L + rr, B - rr, R - rr, B), fill=color)
        d.rectangle((R - rr, T + fold, R, B - rr), fill=color)
        return pts
    # soft shadow, then a thin light edge so the page shows on dark backgrounds too
    poly = [(l + rad, t), (r - fold, t), (r, t + fold), (r, b - rad), (r - rad, b), (l + rad, b), (l, b - rad), (l, t + rad)]
    sh = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    ImageDraw.Draw(sh).polygon([(x + W * 0.012, y + W * 0.018) for x, y in poly], fill=(0, 0, 0, 90))
    im.alpha_composite(sh)
    shape(0, EDGE)
    shape(max(S, W * 0.008), PAGE)
    # the folded corner
    d.polygon([(r - fold, t), (r - fold, t + fold - rad * 0.4), (r - fold + rad * 0.4, t + fold), (r, t + fold)], fill=FOLD)
    # the Musi-Co bars, as in the app icon
    bars_top = t + W * (0.2 if detail else 0.24)
    base = b - W * (0.3 if detail else 0.16)
    n = 5 if detail else 3
    heights = [1.0, 0.62, 0.42, 0.62, 1.0] if detail else [1.0, 0.55, 1.0]
    span_l, span_r = l + W * 0.12, r - W * 0.12
    gap = (span_r - span_l) / n
    bw = gap * (0.42 if detail else 0.5)
    full = base - bars_top
    for i, hgt in enumerate(heights):
        cx = span_l + gap * (i + 0.5)
        y0 = base - full * hgt
        d.rounded_rectangle((cx - bw / 2, y0, cx + bw / 2, base), radius=bw / 2, fill=BONE)
    mid = span_l + gap * (n / 2)
    dot = bw * (1.25 if detail else 1.1)
    dy = base - full * heights[n // 2] - dot * 1.25
    d.ellipse((mid - dot / 2, dy - dot / 2, mid + dot / 2, dy + dot / 2), fill=ORANGE)
    if detail:
        # an orange band with the file type
        bt, bb = b - W * 0.2, b - W * 0.07
        d.rounded_rectangle((l + W * 0.07, bt, r - W * 0.07, bb), radius=(bb - bt) / 2, fill=ORANGE)
        f = font(int((bb - bt) * 0.62))
        txt = ".musico"
        tw = d.textlength(txt, font=f)
        d.text(((l + r) / 2 - tw / 2, (bt + bb) / 2), txt, font=f, fill=INK, anchor="lm")
    return im.resize((size, size), Image.LANCZOS)


def main():
    sizes = [16, 24, 32, 48, 64, 128, 256]
    imgs = {s: page(s, detail=s >= 48) for s in sizes}
    imgs[256].save(OUT / "musico-file.png")
    imgs[256].save(OUT / "musico-file.ico", sizes=[(s, s) for s in sizes], append_images=[imgs[s] for s in sizes if s != 256])
    print("wrote", OUT / "musico-file.ico")


if __name__ == "__main__":
    main()
