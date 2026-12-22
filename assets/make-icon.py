"""Draws icon.ico from the logo geometry (64-unit space). Needs Pillow; run only when the logo changes."""
import pathlib
from PIL import Image, ImageDraw
S = 16
def draw(small):
    im = Image.new("RGBA", (64 * S, 64 * S)); d = ImageDraw.Draw(im)
    p = lambda *xy: [(x * S, y * S) for x, y in xy]
    d.rounded_rectangle([0, 0, 64 * S - 1, 64 * S - 1], 13 * S, fill="#7e1f34")
    d.polygon(p((17, 11), (40, 11), (49, 20), (49, 53), (17, 53)), fill="#fbf7ef")
    d.polygon(p((40, 11), (40, 20), (49, 20)), fill="#cfa95b")
    def curve(a, b, c, e, n=60):
        return [tuple(((1-t)**3*a[k] + 3*(1-t)**2*t*b[k] + 3*(1-t)*t*t*c[k] + t**3*e[k]) * S for k in (0, 1)) for t in [i / n for i in range(n + 1)]]
    pts = curve((40, 27), (37.6, 24), (27, 23.5), (27, 29.5)) + curve((27, 29.5), (27, 36.5), (40, 33), (40, 40)) + curve((40, 40), (40, 46), (29, 45.5), (26, 42))
    r = (6 if small else 4.4) * S / 2
    for x, y in pts: d.ellipse([x - r, y - r, x + r, y + r], fill="#7e1f34")
    return im
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
images = [draw(s <= 24).resize((s, s), Image.LANCZOS) for s in sizes]
out = pathlib.Path(__file__).parent.parent / "src-tauri/icons"
out.mkdir(exist_ok=True)
images[-1].save(out / "icon.ico", append_images=images[:-1], sizes=[(s, s) for s in sizes])
