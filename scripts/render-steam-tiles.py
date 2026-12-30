#!/usr/bin/env python3
"""Draw the pictures Steam shows for the apps steamling-steam-sync adds to it: Heroic, Moonlight
and Greenlight, each its own logo and name on a plain ground in its colour. ES-DE's come from
render-branding.py, and chiaki-ng's are its own project's.

  scripts/render-steam-tiles.py [chiaki-ng's assets/official-artwork]

The logos in scripts/steam-tiles/ are the projects' own. Needs rsvg-convert, Pillow and the Inter
font; the PNGs are committed, so only a changed picture needs any of it."""
import io
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
LOGOS = ROOT / "scripts/steam-tiles"
OUT = ROOT / "packages/shared/steamling-steam"
FONT = "/usr/share/fonts/opentype/inter/InterDisplay-SemiBold.otf"
APPS = {
    # name: (logo, lines of its name, colour of the glow, ground at the top, at the bottom)
    "heroic": ("heroic.svg", ("Heroic", "Games Launcher"), (255, 191, 0), (38, 33, 22), (12, 11, 9)),
    "moonlight": ("moonlight.svg", ("Moonlight",), (150, 170, 190), (52, 60, 68), (17, 20, 24)),
    "greenlight": ("greenlight.png", ("Greenlight",), (16, 160, 16), (24, 40, 28), (10, 14, 11)),
}


def logo(name, height):
    path = LOGOS / APPS[name][0]
    if path.suffix == ".svg":
        png = subprocess.run(["rsvg-convert", "-a", "-h", str(height), str(path)], check=True, capture_output=True).stdout
        return Image.open(io.BytesIO(png)).convert("RGBA")
    im = Image.open(path).convert("RGBA")
    return im.resize((round(im.width * height / im.height), height), Image.Resampling.LANCZOS)


def ground(name, w, h, cx, cy, radius):
    """Top to bottom from one colour to the other, with a soft glow round cx,cy."""
    _, _, glow, top, bottom = APPS[name]
    im = Image.new("RGB", (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            far = min(1.0, (((x - cx) ** 2 + (y - cy) ** 2) ** 0.5) / radius)
            a = 0.30 * (1 - far) ** 2
            px[x, y] = tuple(round((t + (b - t) * y / h) * (1 - a) + g * a) for t, b, g in zip(top, bottom, glow))
    return im.convert("RGBA")


def text(im, lines, x, y, size, anchor):
    """The name, its first line at `size` and any other smaller. Returns where it ends."""
    d = ImageDraw.Draw(im)
    for i, line in enumerate(lines):
        s = size if i == 0 else round(size * 0.52)
        d.text((x, y), line, font=ImageFont.truetype(FONT, s), fill=(255, 255, 255, 255 if i == 0 else 200), anchor=anchor)
        y += round(s * (1.12 if i == 0 else 1.2))
    return y


def lockup(name, height):
    """The logo with the name beside it, cut to size."""
    im = Image.new("RGBA", (2000, height), (0, 0, 0, 0))
    mark = logo(name, height)
    im.alpha_composite(mark)
    lines = APPS[name][1]
    size = round(height * (0.46 if len(lines) > 1 else 0.5))
    text(im, lines, mark.width + round(height * .22), round(height * (.12 if len(lines) > 1 else .2)), size, "la")
    return im.crop((0, 0, im.getbbox()[2], height))


def draw(name):
    lines = APPS[name][1]
    capsule = ground(name, 600, 900, 300, 380, 520)
    mark = logo(name, 330)
    capsule.alpha_composite(mark, ((600 - mark.width) // 2, 205))
    text(capsule, lines, 300, 600, 84, "ma")
    wide = ground(name, 920, 430, 460, 215, 520)
    whole = lockup(name, 190)
    wide.alpha_composite(whole, ((920 - whole.width) // 2, 120))
    return {"capsule": capsule.convert("RGB"), "wide": wide.convert("RGB"),
            "hero": ground(name, 1920, 620, 960, 310, 1000).convert("RGB"), "logo": lockup(name, 260),
            "icon": square(logo(name, 256))}


def square(mark):
    im = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    k = 256 / max(mark.size)
    mark = mark.resize((round(mark.width * k), round(mark.height * k)), Image.Resampling.LANCZOS)
    im.alpha_composite(mark, ((256 - mark.width) // 2, (256 - mark.height) // 2))
    return im


def chiaki(folder):
    """chiaki-ng's own Steam artwork at the sizes Steam uses."""
    def fit(part, w, h):
        im = Image.open(folder / f"steam capsules chiaki-ng_{part}.png").convert("RGB")
        # The exports have a see-through hairline round them.
        edge = round(im.width * 0.004)
        im = im.crop((edge, edge, im.width - edge, im.height - edge))
        k = max(w / im.width, h / im.height)
        im = im.resize((round(im.width * k), round(im.height * k)), Image.Resampling.LANCZOS)
        x, y = (im.width - w) // 2, (im.height - h) // 2
        return im.crop((x, y, x + w, y + h))
    mark = Image.open(folder / "steam capsules chiaki-ng_Library logo.png").convert("RGBA")
    mark = mark.crop(mark.getbbox())
    mark.thumbnail((640, 360), Image.Resampling.LANCZOS)
    icon = Image.open(folder / "steam capsules chiaki-ng_client icon.png").convert("RGBA")
    return {"capsule": fit("Library capsule", 600, 900), "wide": fit("Header Capsule", 920, 430),
            "hero": fit("Library hero", 1920, 620), "logo": mark, "icon": square(icon)}


def main():
    Image.MAX_IMAGE_PIXELS = None
    tiles = {name: draw(name) for name in APPS}
    if len(sys.argv) > 1:
        tiles["chiaki-ng"] = chiaki(Path(sys.argv[1]))
    for name, pictures in tiles.items():
        for part, im in pictures.items():
            out = OUT / f"tile-{name}-{part}.png"
            im.save(out, optimize=True)
            print(f"wrote {out.relative_to(ROOT)} ({out.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
