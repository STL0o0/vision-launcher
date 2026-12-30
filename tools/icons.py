"""Draws every mod's icon.png: its glyph of Vision's icon font on the one Vision tile."""
import pathlib, re, tomllib
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops

ROOT = pathlib.Path(__file__).resolve().parent.parent
FONT = ROOT.parent / "vision-horizon/crates/horizon-client-render/src/vision"
GLYPHS = {n: chr(int(c, 16)) for n, c in re.findall(
    r'\("([^"]+)", \'\\u\{(\w+)\}\'\)', (FONT / "icons.rs").read_text("utf-8"))}
BIG, OUT = 1024, 256
TOP, BOTTOM = (0x1B, 0x24, 0x30), (0x0D, 0x12, 0x18)
LIGHT, DEEP = (0x7C, 0x93, 0xFF), (0x2B, 0x4B, 0xFF)

def fade(top, bottom):
    ramp = Image.linear_gradient("L").resize((BIG, BIG))
    return Image.composite(Image.new("RGB", (BIG, BIG), bottom), Image.new("RGB", (BIG, BIG), top), ramp)

def rounded(inset, radius):
    mask = Image.new("L", (BIG, BIG), 0)
    ImageDraw.Draw(mask).rounded_rectangle((inset, inset, BIG - 1 - inset, BIG - 1 - inset), radius, fill=255)
    return mask

# What the font has no glyph for, in its style: lines from point to point on a square of 24.
DRAWN = {
    "snowflake": [[(12, 2), (12, 22)], [(3.34, 7), (20.66, 17)], [(3.34, 17), (20.66, 7)],
                  [(9, 4), (12, 7), (15, 4)], [(9, 20), (12, 17), (15, 20)],
                  [(3.6, 11), (7.6, 9.5), (6.9, 5.3)], [(20.4, 13), (16.4, 14.5), (17.1, 18.7)],
                  [(3.6, 13), (7.6, 14.5), (6.9, 18.7)], [(20.4, 11), (16.4, 9.5), (17.1, 5.3)]],
    "hotbar": [[(2, 8), (22, 8), (22, 16), (2, 16), (2, 8)], [(9, 8), (9, 16)], [(15, 8), (15, 16)],
               [(11.4, 12), (12.6, 12)]],
    "level": [[(2, 12), (6, 12)], [(18, 12), (22, 12)], [(8, 12), (12, 16), (16, 12)], [(12, 5), (12, 6)]],
    "sword": [[(20, 4), (9, 15)], [(20, 4), (20, 8.5), (11, 17)], [(20, 4), (15.5, 4), (7, 13)],
              [(5.5, 11.5), (12.5, 18.5)], [(8.5, 15.5), (4, 20)]],
}

def draw(name):
    glyph = Image.new("L", (BIG, BIG), 0)
    pen = ImageDraw.Draw(glyph)
    at = lambda p: tuple(BIG / 2 + (v - 12) * 25 for v in p)
    for line in DRAWN[name]:
        points = [at(p) for p in line]
        pen.line(points, 255, 44, "curve")
        for x, y in points:
            pen.ellipse((x - 22, y - 22, x + 22, y + 22), 255)
    return glyph

def letter(name):
    # Every glyph the same size by its longer side, in the middle of the tile.
    font = ImageFont.truetype(str(FONT / "icons.ttf"), 600)
    box = font.getbbox(GLYPHS[name])
    font = ImageFont.truetype(str(FONT / "icons.ttf"), int(600 * 500 / max(box[2] - box[0], box[3] - box[1])))
    box = font.getbbox(GLYPHS[name])
    glyph = Image.new("L", (BIG, BIG), 0)
    at = ((BIG - box[0] - box[2]) / 2, (BIG - box[1] - box[3]) / 2)
    ImageDraw.Draw(glyph).text(at, GLYPHS[name], 255, font)
    return glyph

def icon(name):
    glyph = draw(name) if name in DRAWN else letter(name)
    tile = fade(TOP, BOTTOM)
    glow = Image.new("L", (BIG, BIG), 0)
    ImageDraw.Draw(glow).ellipse((192, 192, 832, 832), fill=90)
    tile.paste(DEEP, mask=glow.filter(ImageFilter.GaussianBlur(130)))
    rim = ImageChops.subtract(rounded(0, 224), rounded(14, 212))
    tile.paste(fade(LIGHT, DEEP), mask=rim.point(lambda v: v * 2 // 5))
    tile.paste(fade((0xF4, 0xF6, 0xFF), (0x9A, 0xAC, 0xFF)), mask=glyph)
    out = tile.convert("RGBA")
    out.putalpha(rounded(0, 224))
    return out.resize((OUT, OUT), Image.LANCZOS)

mods = tomllib.loads((ROOT / "tools/mods.toml").read_text("utf-8"))
done = []
for id, mod in mods.items():
    image = icon(mod["icon"])
    image.save(ROOT / "mods" / id / "icon.png", optimize=True)
    done.append(image)
across = 6
sheet = Image.new("RGBA", (across * 280 + 24, -(-len(done) // across) * 280 + 24), (0x11, 0x17, 0x1C, 255))
for n, image in enumerate(done):
    sheet.alpha_composite(image, (24 + n % across * 280, 24 + n // across * 280))
(ROOT / "target").mkdir(exist_ok=True)
sheet.convert("RGB").save(ROOT / "target/icons.png")
