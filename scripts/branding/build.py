# /// script
# requires-python = ">=3.11"
# dependencies = [
#   "fonttools>=4.50", "pillow>=10", "resvg-py>=0.2", "skia-pathops>=0.8", "uharfbuzz>=0.40",
# ]
# ///
import io

import brand
import resvg_py
from PIL import Image

OUT = brand.HERE.parents[1] / "docs" / "site" / "img" / "brand"

OG_W, OG_H = 1200, 630
OG_WORD_W = 640
OG_TAG_SIZE = 30
OG_LINE = 46
OG_GAP = 72
TOUCH = 180
# the clock spans 75% of the icon, inside the corners iOS rounds off
TOUCH_VIEW = 320

CONTRAST = [
    ("ink on white", brand.INK, brand.WHITE),
    ("paper on ink", brand.PAPER, brand.INK),
    ("rose on white", brand.ROSE, brand.WHITE),
    ("rose on ink", brand.ROSE, brand.INK),
]


def write(name, data):
    path = OUT / name
    if isinstance(data, str):
        path.write_text(data)
    else:
        data.save(path, optimize=True)
    print(f"wrote {path.relative_to(brand.HERE.parents[1])}")


def raster(svg, width):
    png = bytes(resvg_py.svg_to_bytes(svg_string=svg, width=width))
    return Image.open(io.BytesIO(png)).convert("RGBA")


def sized(width, height, view, body):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" '
        f'width="{width}" height="{height}">{body}</svg>'
    )


def touch_icon():
    off = (brand.BOX - TOUCH_VIEW) // 2
    body = f'<rect x="{off}" y="{off}" width="{TOUCH_VIEW}" height="{TOUCH_VIEW}" '
    body += f'fill="{brand.LIGHT["surface"]}"/>' + brand.mark_body()
    return sized(TOUCH, TOUCH, f"{off} {off} {TOUCH_VIEW} {TOUCH_VIEW}", body)


def og_card(mode):
    colours = brand.MODES[mode]
    word, (x, y, w, h) = brand.wordmark_parts(mode)
    scale = OG_WORD_W / w
    top = (OG_H - (h * scale + OG_GAP + OG_LINE * (len(brand.TAGLINE) - 1))) / 2
    body = f'<rect width="{OG_W}" height="{OG_H}" fill="{colours["surface"]}"/>'
    body += (
        f'<g transform="translate({brand.num((OG_W - OG_WORD_W) / 2 - x * scale)} '
        f'{brand.num(top - y * scale)}) scale({brand.num(scale)})">{word}</g>'
    )
    for row, line in enumerate(brand.TAGLINE):
        d, width = brand.text(line, brand.TAG_FONT, OG_TAG_SIZE)
        tx, ty = (OG_W - width) / 2, top + h * scale + OG_GAP + row * OG_LINE
        body += (
            f'<path transform="translate({brand.num(tx)} {brand.num(ty)})" '
            f'd="{d}" fill="{colours["ink"]}"/>'
        )
    return sized(OG_W, OG_H, f"0 0 {OG_W} {OG_H}", body)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    full = brand.mark_svg()
    small = brand.small_mark_svg()
    write("nondum-mark.svg", full)
    write("nondum-mark-small.svg", small)
    write("nondum-mark-mono-dark.svg", brand.mark_svg(brand.INK))
    write("nondum-mark-mono-white.svg", brand.mark_svg(brand.PAPER))
    for mode, suffix in (("light", ""), ("dark", "-dark")):
        write(f"nondum-wordmark{suffix}.svg", brand.wordmark_svg(mode))
        write(f"og-card-{mode}.png", raster(og_card(mode), OG_W).convert("RGB"))
    for size in (256, 512):
        write(f"nondum-mark-{size}.png", raster(full, size))
    icons = {size: raster(small if size < 32 else full, size) for size in (16, 24, 32, 48)}
    for size in (16, 32, 48):
        write(f"favicon-{size}.png", icons[size])
    ico = OUT / "favicon.ico"
    icons[48].save(ico, sizes=[(s, s) for s in icons], append_images=list(icons.values())[:-1])
    print(f"wrote {ico.relative_to(brand.HERE.parents[1])}")
    write("apple-touch-icon.png", raster(touch_icon(), TOUCH).convert("RGB"))
    print()
    for label, fg, bg in CONTRAST:
        print(f"{brand.contrast(fg, bg):5.2f}:1  {label} ({fg} on {bg})")


if __name__ == "__main__":
    main()
