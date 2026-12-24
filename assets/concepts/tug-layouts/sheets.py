"""Lay out the concept and visibility sheets from build.py's PNGs.

Usage: python3 sheets.py /path/to/render-folder
"""

from pathlib import Path
import sys

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parents[3] / "docs/design/concepts"
FONTS = Path("/System/Library/Fonts/Supplemental")
FONT_DISPLAY = FONTS / "DIN Alternate Bold.ttf"
FONT_BODY = FONTS / "Arial.ttf"
BG = "#0e151b"
PANEL = "#16222b"
RULE = "#344751"
WHITE = "#eeeee5"
MUTED = "#abc0c9"
ORANGE = "#f79e71"
WIDTH = 2592
GUTTER = 40
COLUMN = 816

CONCEPTS = {
    "Slipway": (
        "AFT PALLET / TETHER",
        "An anchor puck and winch pull the block onto an exposed pallet behind the crew.",
        "10.2 m cabin with one pressure hatch",
        "Seats → optics and bus → coolant and pressure",
    ),
    "Sidecar": (
        "SIDE LOADING / FIXED OPEN DECK",
        "Blocks come in from starboard and secure to two fixed stow positions on the thrust axis.",
        "15.3 m cabin with two pressure hatches",
        "Seats → optics → bus and coolant → pressure",
    ),
    "Keel": (
        "BELLY CRADLE / MATING SHOE",
        "A shoe placed on the block mates to a belly latch between the two drive housings.",
        "13.5 m upper deck with ladder to lower bay",
        "Seats → optics and bus → coolant → pressure and clamps below",
    ),
}


def font(size, display=False):
    return ImageFont.truetype(str(FONT_DISPLAY if display else FONT_BODY), size)


class Sheet:
    def __init__(self, height):
        self.image = Image.new("RGB", (WIDTH, height), BG)
        self.draw = ImageDraw.Draw(self.image)

    def text(self, x, y, content, size, color=WHITE, display=False):
        self.draw.text((x, y), content, fill=color, font=font(size, display), anchor="lt")

    def wrap(self, x, y, content, size, width, color=MUTED):
        line = ""
        for word in content.split():
            step = f"{line} {word}".strip()
            if line and self.draw.textlength(step, font=font(size)) > width:
                self.text(x, y, line, size, color)
                line = word
                y += round(size * 1.32)
            else:
                line = step
        self.text(x, y, line, size, color)

    def rule(self, y):
        self.draw.line((36, y, WIDTH-36, y), fill=RULE, width=2)

    def header(self, title, subtitle):
        self.text(36, 34, "EEV MERIDIAN  /  CREWED MINING FLEET", 26, ORANGE, True)
        self.text(36, 78, title, 68, display=True)
        self.text(39, 167, subtitle, 28, MUTED)
        self.rule(224)

    def shot(self, filename, x, y, width=COLUMN):
        view = Image.open(filename).convert("RGBA")
        view.thumbnail((width, 900), Image.Resampling.LANCZOS)
        self.draw.rectangle((x, y, x+view.width, y+view.height), fill=PANEL)
        self.image.paste(view, (x, y), view)
        return view.height

    def save(self, name):
        self.image.save(OUT / name, quality=94, subsampling=0, optimize=True)


def concept_sheet(previews):
    sheet = Sheet(1732)
    sheet.header("Mining tug studies", "Three two-seat tugs designed around walkable maintenance routes and a 60 t load.")
    for i, (name, (method, action, cabin, route)) in enumerate(CONCEPTS.items()):
        x = 36 + i*(COLUMN + GUTTER)
        prefix = previews / name.lower()
        sheet.text(x, 260, method, 25, ORANGE, True)
        sheet.text(x, 303, name, 58, display=True)
        sheet.wrap(x+2, 381, action, 28, COLUMN-25)
        sheet.shot(f"{prefix}-exterior.png", x, 475)
        sheet.text(x, 1022, cabin, 29, WHITE, True)
        sheet.text(x, 1065, route, 22, MUTED)
        sheet.shot(f"{prefix}-cutaway.png", x, 1110)
    sheet.rule(1660)
    sheet.text(36, 1682, "Stock 25 t ice block   ·   1.8 m crew figures   ·   Exterior views at a shared scale", 23, MUTED)
    sheet.save("tug-layouts.jpg")


def sightline_sheet(previews):
    sheet = Sheet(1900)
    sheet.header("Views from the seats", "Same forward target at 13 m. Glazing, frames, tools and consoles in place.")
    for i, name in enumerate(CONCEPTS):
        x = 36 + i*(COLUMN + GUTTER)
        prefix = previews / name.lower()
        sheet.text(x, 258, name, 42, display=True)
        sheet.text(x, 319, "PILOT", 22, ORANGE, True)
        sheet.shot(f"{prefix}-pilot.png", x, 354)
        sheet.text(x, 855, "CUTTER", 22, ORANGE, True)
        sheet.shot(f"{prefix}-cutter.png", x, 891)
    sheet.rule(1396)
    sheet.text(36, 1424, "SIDECAR / CUTTER LOOKING STARBOARD", 25, ORANGE, True)
    sheet.shot(previews/"sidecar-intercept.png", 36, 1466, 690)
    sheet.text(770, 1470, "Side intercept", 40, display=True)
    sheet.wrap(770, 1535, "The cutter can see an incoming block through the wraparound pane on its way to the open deck. A deck camera covers final seating.", 29, 1370)
    sheet.text(770, 1658, "Aft and belly capture", 37, display=True)
    sheet.wrap(770, 1717, "Slipway uses a pallet camera behind the cab. Keel uses a downward camera at the belly latch. Both keep the cockpit nose clear for rock approaches.", 29, 1370)
    sheet.save("tug-layouts-sightlines.jpg")


def sidecar_sheet(previews):
    sheet = Sheet(1944)
    sheet.header("Sidecar", "Offset crew module, open cargo deck and three pressure compartments.")
    sheet.text(36, 258, "STARBOARD QUARTER", 24, ORANGE, True)
    sheet.shot(previews/"sidecar-exterior.png", 36, 302, 1440)
    sheet.text(1516, 258, "CABIN CUTAWAY", 24, ORANGE, True)
    sheet.shot(previews/"sidecar-cutaway.png", 1516, 302, 1040)
    sheet.text(1516, 1000, "15.3 m crew module", 40, display=True)
    sheet.wrap(1516, 1065, "Flight and optics forward, coolant and breakers amidships, pressure systems and suit lockers aft.", 29, 990)
    sheet.text(1516, 1157, "Two pressure hatches with 1.5 m clear openings", 26, MUTED)
    sheet.rule(1239)
    details = [
        ("AFT QUARTER", "aft", "The power housing carries the radiator bank above the paired main drives."),
        ("MAINTENANCE AISLE", "aisle", "The view aft from the flight compartment runs through both pressure hatches."),
        ("CUTTER’S STARBOARD VIEW", "intercept", "The cutter tracks the incoming block through the side pane. The deck camera covers seating."),
    ]
    for i,(title,suffix,caption) in enumerate(details):
        x = 36+i*(COLUMN+GUTTER)
        sheet.text(x,1270,title,24,ORANGE,True)
        sheet.shot(previews/f"sidecar-{suffix}.png",x,1312)
        sheet.wrap(x,1845,caption,26,COLUMN-22)
    sheet.save("sidecar-refinement.jpg")


if __name__ == "__main__":
    preview_dir = Path(sys.argv[1])
    concept_sheet(preview_dir)
    sightline_sheet(preview_dir)
    sidecar_sheet(preview_dir)
