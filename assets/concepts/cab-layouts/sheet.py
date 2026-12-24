"""Label the plans, save the individual renders and lay out the cab-layouts sheet.

Usage: python3 sheet.py /path/to/render-folder      (needs Pillow; build.py fills the folder)
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / "docs/design/concepts/cab-layouts.jpg"
RENDERS = HERE / "renders"
FONTS = Path("/System/Library/Fonts/Supplemental")
FONT_DISPLAY = FONTS / "DIN Alternate Bold.ttf"
FONT_BODY = FONTS / "Arial.ttf"
BG = "#0e151b"
PANEL = "#16222b"
SPACE = "#0b1116"
RULE = "#344751"
WHITE = "#eeeee5"
MUTED = "#abc0c9"
ORANGE = "#f79e71"
WIDTH = 2592
GUTTER = 40
COLUMN = 816

LAYOUTS = {
    "Brow": {
        "method": "ROOF-HUNG / SHARED PANELS",
        "idea": "Every screen hangs in a band above the glass, where the roof already fills the frame. "
                "The maintenance panels sit overhead between the seats, and the floor stays empty.",
        "aft": "Way aft: straight back between the seats",
        "drawback": "The crew look up at every instrument, and the panels are half a metre or more beyond a strapped-in reach.",
    },
    "Spine": {
        "method": "CENTRE ISLAND / SHARED PANELS",
        "idea": "One island runs down the middle. Its head turns two screens to each seat, and the maintenance "
                "panels lie along its top, where both crew can see and work them.",
        "aft": "Way aft: outboard of either seat",
        "drawback": "The island fills the aisle, so the crew climb out on the outboard side, and both read its panels side-on.",
    },
    "Cradle": {
        "method": "TWO WRAPAROUND STATIONS",
        "idea": "Each seat gets a complete station of its own: a console on both sides, and two large screens at "
                "arm's length either side of the crosshair.",
        "aft": "Way aft: between the stations",
        "drawback": "The screens hide over a third of the glass, every panel is built twice, and the inboard console must swing aside to get out.",
    },
}
SHORT = {"FLIGHT": "Flight display", "DOCK / DECK CAM": "Docking / deck camera", "HEAD / DECK CAM": "Head / deck camera",
         "KERF": "Kerf cutting display", "WARNING LIGHTS": "Warning lights"}
PANELS = ("OPTICS", "BUS", "COOLANT", "PRESSURE", "JETS")


SEAT_VIEWS = ("pilot", "cutter", "down", "turned", "panels")


def font(size, display=False):
    return ImageFont.truetype(str(FONT_DISPLAY if display else FONT_BODY), size)


def base_name(name):
    return name.removesuffix(" pilot").removesuffix(" cutter")


def flat(path, colour):
    view = Image.open(path).convert("RGBA")
    page = Image.new("RGBA", view.size, colour)
    page.alpha_composite(view)
    return page.convert("RGB")


def crosshair(view):
    """The game's crosshair, at the centre of the frame."""
    draw = ImageDraw.Draw(view)
    w, h = view.size
    k = w / 1600
    for colour, width, grow in (("#0b1116", 9, 2), ("#ffffff", 4, 0)):
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            draw.line((w / 2 + dx * (12 - grow) * k, h / 2 + dy * (12 - grow) * k, w / 2 + dx * (36 + grow) * k,
                       h / 2 + dy * (36 + grow) * k), fill=colour, width=max(1, round(width * k)))
    draw.ellipse((w / 2 - 3 * k, h / 2 - 3 * k, w / 2 + 3 * k, h / 2 + 3 * k), fill="#ffffff")
    return view


# --- The labelled plan --------------------------------------------------------------------


def plan(folder, name, marks):
    image = flat(folder / f"{name.lower()}-plan.png", PANEL).resize((1600, 1200), Image.Resampling.LANCZOS)
    w, h = image.size
    px = lambda p: (p[0] * w, (1 - p[1]) * h)
    over = Image.new("RGBA", image.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(over)
    # Reach, in plan: 0.75 m from either shoulder.
    r = 0.75 * marks["metre"] * w
    for seat in marks["shoulders"].values():
        mask = Image.new("L", image.size, 0)
        inside = ImageDraw.Draw(mask)
        for x, y in map(px, seat):
            inside.ellipse((x - r, y - r, x + r, y + r), fill=255)
        edge = ImageChops.subtract(mask, mask.filter(ImageFilter.MinFilter(5)))
        over.paste((238, 238, 229, 255), (0, 0), edge.point(lambda v: 190 if v else 0))
    # The way aft.
    route = [px(p) for p in marks["aft"]]
    for (x0, y0), (x1, y1) in zip(route, route[1:]):
        length = max(((x1 - x0) ** 2 + (y1 - y0) ** 2) ** 0.5, 1)
        for s in range(0, int(length), 30):
            a, b = s / length, min(s + 17, length) / length
            draw.line((x0 + (x1 - x0) * a, y0 + (y1 - y0) * a, x0 + (x1 - x0) * b, y0 + (y1 - y0) * b),
                      fill=(238, 238, 229, 210), width=5)
    x, y = route[-1]
    draw.polygon([(x - 17, y - 14), (x + 17, y - 14), (x, y + 18)], fill=(238, 238, 229, 230))
    sides = {-1: [], 1: []}
    for item in marks["items"]:
        quad = [px(p) for p in item["quad"]]
        key = item["kind"] != "panel"
        draw.polygon(quad, fill=(239, 91, 39, 150) if key else (238, 238, 229, 60))
        draw.line(quad + [quad[0]], fill=ORANGE if key else WHITE, width=4)
        cx, cy = (sum(p[k] for p in quad) / 4 for k in (0, 1))
        label = base_name(item["name"])
        label = SHORT.get(label, label)
        if item["name"].endswith((" pilot", " cutter")):
            side = -1 if item["name"].endswith(" pilot") else 1
        elif label in ("Flight display", "Docking / deck camera"):
            side = -1
        elif label in ("Head / deck camera", "Kerf cutting display", "Warning lights"):
            side = 1
        else:  # shared panels: alternate, so neither margin fills up
            side = -1 if label in ("PRESSURE", "BUS") else 1
        sides[side].append((cy, cx, label, key))
    f = font(35)
    for side, rows in sides.items():
        rows.sort()
        gap, top = 56, 150
        ys = []
        for cy, *_ in rows:
            ys.append(max(cy, ys[-1] + gap if ys else top))
        shift = max(0, ys[-1] - (h - 330)) if ys else 0
        ys = [v - shift for v in ys]
        for (cy, cx, label, key), ly in zip(rows, ys):
            length = draw.textlength(label, font=f)
            lx = 28 if side < 0 else w - 28 - length
            stop = lx + length + 12 if side < 0 else lx - 12
            draw.line((stop, ly, stop - side * 26, ly, cx, cy), fill=(238, 238, 229, 170), width=2, joint="curve")
            draw.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), fill=WHITE)
            draw.text((lx, ly), label, font=f, fill=ORANGE if key else WHITE, anchor="lm")
    small = font(29)
    draw.text((28, 28), "PLAN, NOSE UP", font=font(31, True), fill=MUTED, anchor="lt")
    draw.text((28, h - 28), "Pale outlines: 0.75 m reach", font=small, fill=MUTED, anchor="lb")
    draw.text((w - 28, 30), LAYOUTS[name]["aft"], font=small, fill=MUTED, anchor="rt")
    image.paste(over, (0, 0), over)
    return image


# --- The sheet ------------------------------------------------------------------------------


class Sheet:
    def __init__(self, height):
        self.image = Image.new("RGB", (WIDTH, height), BG)
        self.draw = ImageDraw.Draw(self.image)

    def text(self, x, y, content, size, color=WHITE, display=False, anchor="lt"):
        self.draw.text((x, y), content, fill=color, font=font(size, display), anchor=anchor)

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
        return y + round(size * 1.32)

    def rule(self, y, x0=36, x1=WIDTH - 36):
        self.draw.line((x0, y, x1, y), fill=RULE, width=2)

    def shot(self, view, x, y, width=COLUMN):
        view = view.resize((width, round(view.height * width / view.width)), Image.Resampling.LANCZOS)
        self.image.paste(view, (x, y))
        return y + view.height


def horizon(pitch):
    return f"{abs(pitch):.0f}° {'above' if pitch > 0 else 'below'}"


def numbers(sheet, x, y, name, data):
    result = data["layouts"][name]
    share = lambda table, s: round(100 * table[s][0])
    row = 34
    sheet.text(x, y, "Frame left clear", 24, WHITE)
    sheet.text(x + COLUMN, y, "pilot {}%, cutter {}%".format(share(result["clear"], "pilot"), share(result["clear"], "cutter")),
               24, WHITE, anchor="rt")
    y += row
    sheet.text(x, y, "Bare canopy, for comparison", 22, MUTED)
    sheet.text(x + COLUMN, y, "pilot {}%, cutter {}%".format(share(data["baseline"], "pilot"), share(data["baseline"], "cutter")),
               22, MUTED, anchor="rt")
    y += row
    up, down = (result["angles"]["pilot"][k] for k in ("up", "down"))
    sheet.text(x, y, "Glass above / below the crosshair", 24)
    sheet.text(x + COLUMN, y, f"{up:.0f}° / {down:.0f}°", 24, anchor="rt")
    y += row + 8
    sheet.rule(y, x, x + COLUMN)
    y += 14
    for text, xx, anchor in (("KEY DISPLAY", x, "lt"), ("FROM HORIZON", x + 560, "rt"), ("SIZE IN VIEW", x + COLUMN, "rt")):
        sheet.text(xx, y, text, 20, ORANGE, True, anchor)
    y += row - 4
    for item in result["items"]:
        if item["kind"] == "panel" or item["seat"] not in item["for"]:
            continue
        label = SHORT[base_name(item["name"])]
        if item["kind"] == "lamps":
            if item["seat"] == "cutter":
                continue
            label += " (both seats)"
        sheet.text(x, y, label, 23)
        sheet.text(x + 560, y, horizon(item["pitch"]), 23, MUTED, anchor="rt")
        sheet.text(x + COLUMN, y, f"{item['width']:.0f}° × {item['height']:.0f}°", 23, MUTED, anchor="rt")
        y += row
    return y + 4


def panel_notes(sheet, x, y, width, name, data):
    """What either seat can see and reach; the two seats mirror each other."""
    mine = [i for i in data["layouts"][name]["items"] if i["kind"] == "panel" and i["seat"] == "pilot" and "pilot" in i["for"]]
    seen = [i for i in mine if i["seen"] > 0.6 and i["turnable"]]
    arm = [base_name(i["name"]) for i in mine if i["reached"] >= 0.6]
    edge = [base_name(i["name"]) for i in mine if 0 < i["reached"] < 0.6]
    sheet.text(x, y, "From either seat", 26, WHITE, True)
    y = sheet.wrap(x, y + 40, f"Sees {'all five' if len(seen) == 5 else len(seen)} by turning the head", 23, width, WHITE)
    reach = "all five" if len(arm) == 5 else ", ".join(arm) if arm else ""
    if edge:
        reach += ("; " if arm else "") + "the near edge of " + ", ".join(edge)
    sheet.wrap(x, y + 8, "Reaches " + (reach or "none without leaving the straps"), 23, width, MUTED)


def main(folder):
    data = json.loads((folder / "measure.json").read_text())
    marks = json.loads((folder / "marks.json").read_text())
    RENDERS.mkdir(exist_ok=True)
    sheet = Sheet(4000)
    sheet.text(36, 34, "EEV MERIDIAN  /  CREWED MINING FLEET", 26, ORANGE, True)
    sheet.text(36, 78, "Sidecar cab layouts", 68, display=True)
    sheet.text(39, 167, "Three ways to organise the flight compartment behind the shipped canopy. Massing only; orange marks the controls and straps.", 28, MUTED)
    sheet.rule(224)
    bottom = 0
    for i, (name, info) in enumerate(LAYOUTS.items()):
        x = 36 + i * (COLUMN + GUTTER)
        views = {k: flat(folder / f"{name.lower()}-{k}.png", SPACE if k != "overview" else PANEL)
                 for k in SEAT_VIEWS + ("overview",)}
        for key in SEAT_VIEWS:
            crosshair(views[key])
        views["plan"] = plan(folder, name, marks[name])
        for key, view in views.items():
            view.save(RENDERS / f"{name.lower()}-{key}.jpg", quality=92, subsampling=0, optimize=True)
        sheet.text(x, 260, info["method"], 25, ORANGE, True)
        sheet.text(x, 303, f"{i + 1}  {name}", 58, display=True)
        sheet.wrap(x + 2, 381, info["idea"], 26, COLUMN - 20)
        y = 500
        for key, title in (("pilot", "PILOT, LOOKING AHEAD"), ("cutter", "CUTTER, LOOKING AHEAD")):
            sheet.text(x, y, title, 22, ORANGE, True)
            y = sheet.shot(views[key], x, y + 32) + 24
        half = (COLUMN - 16) // 2
        for k, (key, title) in enumerate((("down", "PILOT, 35° DOWN"), ("turned", "PILOT, TURNED TO THE CUTTER"))):
            sheet.text(x + k * (half + 16), y, title, 20, ORANGE, True)
            end = sheet.shot(views[key], x + k * (half + 16), y + 30, half)
        y = end + 22
        sheet.text(x, y, "PILOT, AT THE PANELS", 20, ORANGE, True)
        end = sheet.shot(views["panels"], x, y + 30, half)
        panel_notes(sheet, x + half + 16, y + 30, half, name, data)
        y = end + 24
        sheet.text(x, y, "CUTAWAY FROM ASTERN, ROOF AND GLASS OFF", 22, ORANGE, True)
        y = sheet.shot(views["overview"], x, y + 32) + 16
        y = sheet.shot(views["plan"], x, y) + 30
        y = numbers(sheet, x, y, name, data) + 16
        sheet.text(x, y, "MAIN DRAWBACK", 20, ORANGE, True)
        bottom = max(bottom, sheet.wrap(x, y + 30, info["drawback"], 25, COLUMN - 10, WHITE))
    sheet.rule(bottom + 14)
    sheet.text(36, bottom + 34, "Game camera: 100° wide at 16:9, from an eye 1.28 m above the deck   ·   Same rock ahead at 45 m in every view   ·   "
               "Shipped tug: eye 1.45 m, glass 14.5° above and 28.5° below the crosshair, displays 29–45° below the horizon", 23, MUTED)
    sheet.image.crop((0, 0, WIDTH, bottom + 78)).save(OUT, quality=92, subsampling=0, optimize=True)
    print(OUT, bottom + 78)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
