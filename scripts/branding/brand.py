import io
from functools import cache
from pathlib import Path

import pathops
import uharfbuzz as hb
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

HERE = Path(__file__).parent

ROSE = "#E03A7E"
INK = "#1F1B1E"
PAPER = "#F4F0F2"
WHITE = "#FFFFFF"
LIGHT = {"surface": WHITE, "ink": INK}
DARK = {"surface": INK, "ink": PAPER}
MODES = {"light": LIGHT, "dark": DARK}

BOX = 256
MID = BOX // 2
RADIUS = 120
HAND = 32
# the hands' corner sits right of and above the centre, which looks centred to the eye
HANDS_X, HANDS_Y = 8, -4
HOUR_END = 40
MINUTE_END = 188

SMALL_BOX = 16
SMALL_HANDS = "M3 7V9H8V12H10V7Z"

WORD_FONT = ("Outfit.ttf", 600)
XHEIGHT = 118
BASELINE = 188
CLOCK = 122
# gaps between the ink of n, clock, n, d, u, m
GAPS = (13, 13, 13, 23, 23)
PAD = 8

TAGLINE = (
    "A small command-line tool that checks and lists the TODO comments",
    "of any repository, and brings one back on the day it matters.",
)
TAG_FONT = ("Inter.ttf", 500)


def num(v):
    return f"{v:.3f}".rstrip("0").rstrip(".")


def circle(mid, radius):
    left, right, r = mid - radius, mid + radius, radius
    return f"M{left} {mid}A{r} {r} 0 1 1 {right} {mid}A{r} {r} 0 1 1 {left} {mid}Z"


def hands():
    x, y, half = MID + HANDS_X, MID + HANDS_Y, HAND // 2
    return f"M{HOUR_END} {y - half}H{x + half}V{MINUTE_END}H{x - half}V{y + half}H{HOUR_END}Z"


def clock_path(colour, d, transform=""):
    return f'<path fill="{colour}" fill-rule="evenodd"{transform} d="{d}"/>'


def svg(view, body):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" role="img">'
        f"<title>nondum</title>{body}</svg>\n"
    )


def mark_body(colour=ROSE, transform=""):
    return clock_path(colour, circle(MID, RADIUS) + hands(), transform)


def mark_svg(colour=ROSE):
    return svg(f"0 0 {BOX} {BOX}", mark_body(colour))


def small_mark_svg():
    d = circle(SMALL_BOX // 2, SMALL_BOX // 2) + SMALL_HANDS
    return svg(f"0 0 {SMALL_BOX} {SMALL_BOX}", clock_path(ROSE, d))


@cache
def font(name, weight):
    src = TTFont(HERE / "fonts" / name)
    buf = io.BytesIO()
    instancer.instantiateVariableFont(src, {"wght": weight}).save(buf)
    return TTFont(io.BytesIO(buf.getvalue())), buf.getvalue()


def draw(ttf, glyph, matrix, pen, weight=None):
    # an instanced font rounds the outlines, and the letters were drawn from unrounded ones
    glyphs = ttf.getGlyphSet(location={"wght": weight} if weight else None)
    rec = DecomposingRecordingPen(glyphs)
    glyphs[glyph].draw(rec)
    rec.replay(TransformPen(pen, matrix))


def bounds(ttf, glyph, matrix):
    pen = BoundsPen(None)
    draw(ttf, glyph, matrix, pen, WORD_FONT[1])
    return pen.bounds


def letters():
    """The clock's place and each letter's glyph, matrix and bounds, spaced by their ink."""
    ttf = TTFont(HERE / "fonts" / WORD_FONT[0])
    s = XHEIGHT / font(*WORD_FONT)[0]["OS/2"].sxHeight
    upright = (s, 0, 0, -s, 0, BASELINE)
    middle = BASELINE - XHEIGHT / 2
    # the u is the n turned half a circle about the middle of the x-height
    turned = (-s, 0, 0, s, 0, 2 * middle - BASELINE)
    x = PAD
    placed, clock_left = [], 0
    for item, gap in zip(("n", None, "n", "d", "u", "m"), (*GAPS, 0), strict=True):
        if item is None:
            clock_left = x
            x += CLOCK + gap
            continue
        glyph, matrix = ("n", turned) if item == "u" else (item, upright)
        x0, _, x1, _ = bounds(ttf, glyph, matrix)
        matrix = (*matrix[:4], x - x0, matrix[5])
        placed.append((item, glyph, matrix, bounds(ttf, glyph, matrix)))
        x += x1 - x0 + gap
    return ttf, placed, clock_left, middle, x


def wordmark_parts(mode):
    ttf, placed, clock_left, middle, right = letters()
    pen = SVGPathPen(None, ntos=lambda v: f"{v:.2f}")
    for _, glyph, matrix, _ in placed:
        # the variable font draws a letter from overlapping parts
        merged = pathops.Path()
        draw(ttf, glyph, matrix, merged.getPen(), WORD_FONT[1])
        merged.simplify()
        merged.draw(pen)
    scale = CLOCK / (2 * RADIUS)
    dx, dy = clock_left - (MID - RADIUS) * scale, middle - MID * scale
    transform = f' transform="translate({dx:.3f} {dy:.3f}) scale({scale:.5f})"'
    body = f'<path fill="{MODES[mode]["ink"]}" d="{pen.getCommands()}"/>'
    body += mark_body(ROSE, transform)
    top = int(min(b[1] for *_, b in placed) - PAD)
    bottom = -int(-(max(b[3] for *_, b in placed) + PAD) // 1)
    return body, (0, top, round(right + PAD), bottom - top)


def wordmark_svg(mode):
    body, view = wordmark_parts(mode)
    return svg(" ".join(str(v) for v in view), body)


def text(string, face, size):
    ttf, data = font(*face)
    scale = size / ttf["head"].unitsPerEm
    buf = hb.Buffer()
    buf.add_str(string)
    buf.guess_segment_properties()
    hb.shape(hb.Font(hb.Face(data)), buf, {"kern": True, "liga": False})
    order = ttf.getGlyphOrder()
    pen = SVGPathPen(None, ntos=num)
    x = 0
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions, strict=True):
        shift = (scale, 0, 0, -scale, (x + pos.x_offset) * scale, 0)
        draw(ttf, order[info.codepoint], shift, pen)
        x += pos.x_advance
    return pen.getCommands(), x * scale


def luminance(colour):
    rgb = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    lin = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]


def contrast(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)
