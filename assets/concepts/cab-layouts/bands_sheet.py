"""Save the Bands renders and lay out the cab-bands sheet.

Usage: python3 bands_sheet.py /path/to/render-folder      (needs Pillow; bands.py fills the folder)
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

from sheet import MUTED, ORANGE, PANEL, RENDERS, RULE, SPACE, WHITE, WIDTH, Sheet, flat, font

OUT = Path(__file__).resolve().parents[3] / "docs/design/concepts/cab-bands.jpg"
MARGIN, GAP = 36, 24
SIDE = WIDTH - 2 * MARGIN - 1920 - 36  # the column beside a view shown at its own size
SCREENS = {
    "pilot": (("DOCKING pilot", "Docking screen"), ("DOCK CAMERA pilot", "Dock camera"), ("TANKS pilot", "Tanks page"),
              ("HOLD pilot", "Hold and crew page")),
    "cutter": (("KERF cutter", "Kerf screen"), ("HEAD CAMERA cutter", "Head camera"), ("HEAT cutter", "Heat and power page"),
               ("HOLD cutter", "Hold and blocks page")),
}
GREEN = "#5fe0b4"


def crosshair(view):
    """The game's crosshair, small enough to leave the target visible."""
    draw = ImageDraw.Draw(view)
    w, h = view.size
    for colour, width, grow in (("#0b1116", 5, 1), ("#ffffff", 2, 0)):
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            draw.line((w / 2 + dx * (8 - grow), h / 2 + dy * (8 - grow), w / 2 + dx * (24 + grow), h / 2 + dy * (24 + grow)),
                      fill=colour, width=width)
    draw.ellipse((w / 2 - 2, h / 2 - 2, w / 2 + 2, h / 2 + 2), fill="#ffffff")
    return view


def plan(folder, marks, access):
    image = flat(folder / "bands-plan.png", PANEL)
    w, h = image.size
    ox, oy = marks["origin"]
    up = marks["ahead"][1] - oy
    px = lambda u, d: ((ox + u * marks["metre"]) * w, (1 - oy - d * up) * h)
    over = Image.new("RGBA", image.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(over)
    metre = marks["metre"] * w
    # The way in: up the aisle, then across in front of the seat. Drawn as wide as it measures.
    for seat, i in (("pilot", -1), ("cutter", 1)):
        a = access[seat]
        way = [px(0, -1.95), px(0, 0.80), px(i * 0.95, 0.80)]
        for (x0, y0), (x1, y1), wide in ((way[0], way[1], a["aisle"]), (way[1], way[2], a["front"])):
            half = wide * metre / 2 - 2
            box = (min(x0, x1) - (half if x0 == x1 else 0), min(y0, y1) - (half if y0 == y1 else 0),
                   max(x0, x1) + (half if x0 == x1 else 0), max(y0, y1) + (half if y0 == y1 else 0))
            draw.rectangle(box, fill=(95, 224, 180, 46))
    for i in (-1, 1):
        way = [px(0, -1.95), px(0, 0.80), px(i * 0.80, 0.80)]
        for (x0, y0), (x1, y1) in zip(way, way[1:]):
            n = max(1, int(max(abs(x1 - x0), abs(y1 - y0)) / 28))
            for k in range(n):
                a, b = k / n, (k + 0.6) / n
                draw.line((x0 + (x1 - x0) * a, y0 + (y1 - y0) * a, x0 + (x1 - x0) * b, y0 + (y1 - y0) * b), fill=GREEN, width=5)
        x, y = way[-1]
        draw.polygon([(x - i * 4, y - 14), (x - i * 4, y + 14), (x + i * 20, y)], fill=GREEN)
    image.paste(over, (0, 0), over)
    draw = ImageDraw.Draw(image)

    def width_mark(p, q, text, at, anchor):
        draw.line((*p, *q), fill=WHITE, width=3)
        flat_ = p[1] == q[1]
        for x, y in (p, q):
            draw.line((x, y - 12, x, y + 12) if flat_ else (x - 12, y, x + 12, y), fill=WHITE, width=3)
        draw.text(at, text, font=font(32, True), fill=WHITE, anchor=anchor)

    half = access["pilot"]["aisle"] / 2
    p, q = px(-half, -0.62), px(half, -0.62)
    width_mark(p, q, f"{access['pilot']['aisle']:.2f} m", ((p[0] + q[0]) / 2, p[1] + 16), "mt")
    half = access["cutter"]["front"] / 2
    p, q = px(0.58, 0.80 - half), px(0.58, 0.80 + half)
    width_mark(p, q, f"{access['cutter']['front']:.2f} m", (p[0] - 14, (p[1] + q[1]) / 2 + 34), "rm")

    quads = {}
    for item in marks["items"]:
        quad = [(x * w, (1 - y) * h) for x, y in item["quad"]]
        quads[item["name"]] = (sum(p[0] for p in quad) / 4, sum(p[1] for p in quad) / 4)
        if item["kind"] == "panel":
            draw.line(quad + [quad[0]], fill=ORANGE, width=4)
            x, y = quads[item["name"]]
            u = -1 if x < w / 2 else 1
            draw.line((x + u * 32, y, x + u * 118, y), fill=MUTED, width=2)
            draw.text((x + u * 128, y), item["name"], font=font(30, True), fill=WHITE, anchor="rm" if u < 0 else "lm")
    for text, name, u in (("Pilot's repair panels", "JETS", -1), ("Cutter's repair panels", "OPTICS", 1)):
        draw.text((28 if u < 0 else w - 28, quads[name][1] - 64), text, font=font(30), fill=ORANGE, anchor="lm" if u < 0 else "rm")
    x, y = px(0, 1.75)
    draw.text((x, 40), "Upper band, straight above the lower one", font=font(33), fill=WHITE, anchor="mt")
    draw.line((x, 84, x, y), fill=MUTED, width=2)
    draw.text((28, h - 28), "PLAN, NOSE UP", font=font(31, True), fill=MUTED, anchor="lb")
    draw.text((w - 28, h - 28), "Green: the way from the aft rooms", font=font(29), fill=GREEN, anchor="rb")
    return image


def beside(sheet, x, y, seat, data):
    """What the view shows, most critical first, with each readout's angle from the crosshair."""
    end = x + SIDE

    def head(text, colour):
        nonlocal y
        sheet.text(x, y, text, 25, colour, True)
        sheet.text(end, y + 3, "NEAREST  /  CENTRE", 17, MUTED, True, "rt")
        y += 40
        sheet.rule(y, x, end)
        y += 14

    def row(label, near, centre, note=None):
        nonlocal y
        sheet.text(x, y, label, 25)
        sheet.text(end, y, f"{near}  /  {centre:.0f}°", 25, WHITE, anchor="rt")
        y += 34
        if note:
            y = sheet.wrap(x, y - 2, note, 20, SIDE - 10) + 4
        y += 4

    head("ON THE WINDSCREEN", ORANGE)
    for name, a in data["hud"][seat].items():
        row(name, f"{a['near']:.0f}°", a["centre"])
    y += 18
    head("NEXT TO THE GLASS", ORANGE)
    off = {i["name"]: i for i in data["screens"] if i["seat"] == seat}
    size = {i["name"]: i for i in data["layouts"]["Bands"]["items"] if i["seat"] == seat}
    for k, (key, label) in enumerate(SCREENS[seat]):
        if k == 2:
            y += 18
            head("FOR REFERENCE", ORANGE)
        s = size[key]
        row(label, f"{off[key]['near']:.0f}°", off[key]["centre"], f"{s['width']:.0f}° × {s['height']:.0f}° in view")
    return y


def table(sheet, x, y, width, title, rows):
    sheet.text(x, y, title, 25, ORANGE, True)
    y += 42
    sheet.rule(y, x, x + width)
    y += 16
    for label, value in rows:
        sheet.text(x, y, label, 25, MUTED)
        sheet.text(x + width, y, value, 25, WHITE, anchor="rt")
        y += 38
    return y


def main(folder):
    data = json.loads((folder / "measure.json").read_text())
    marks = json.loads((folder / "marks.json").read_text())
    RENDERS.mkdir(exist_ok=True)
    views = {k: flat(folder / f"bands-{k}.png", PANEL if k == "overview" else SPACE)
             for k in ("pilot", "cutter", "down", "turned", "panels", "overview")}
    for key in ("pilot", "cutter"):
        crosshair(views[key])
    views["plan"] = plan(folder, marks, data["access"])
    for key, view in views.items():
        view.save(RENDERS / f"bands-{key}.jpg", quality=93, subsampling=0, optimize=True)

    sheet = Sheet(5200)
    sheet.text(MARGIN, 34, "EEV MERIDIAN  /  CREWED MINING FLEET", 26, ORANGE, True)
    sheet.text(MARGIN, 78, "Sidecar cab layout 4: Bands", 68, display=True)
    sheet.text(39, 167, "Critical numbers are projected on the windscreen. Working screens sit directly above and below the glass, centred on "
               "each seat's crosshair. The floor between and beside the seats stays clear.", 28, MUTED)
    sheet.rule(224)
    y = 252
    for seat, title in (("pilot", "PILOT, DOCKING: THE GAME'S VIEW AT 1920 × 1080, ACTUAL PIXELS"),
                        ("cutter", "CUTTER, MID-CUT: THE GAME'S VIEW AT 1920 × 1080, ACTUAL PIXELS")):
        sheet.text(MARGIN, y, title, 24, ORANGE, True)
        sheet.image.paste(views[seat], (MARGIN, y + 36))
        beside(sheet, MARGIN + 1920 + 36, y + 36, seat, data)
        y += 36 + 1080 + 32
    third = (WIDTH - 2 * MARGIN - 2 * GAP) // 3
    for i, (key, title) in enumerate((("down", "PILOT, LOOKING 35° DOWN"), ("turned", "PILOT, TURNED TO THE CUTTER"),
                                      ("panels", "PILOT, TURNED TO THE REPAIR PANELS"))):
        x = MARGIN + i * (third + GAP)
        sheet.text(x, y, title, 22, ORANGE, True)
        end = sheet.shot(views[key], x, y + 34, third)
    y = end + 32
    tall = 860
    wide = round(tall * views["overview"].width / views["overview"].height)
    sheet.text(MARGIN, y, "CUTAWAY FROM ASTERN, ROOF AND GLASS OFF", 22, ORANGE, True)
    sheet.shot(views["overview"], MARGIN, y + 34, wide)
    rest = WIDTH - 2 * MARGIN - GAP - wide
    sheet.text(MARGIN + wide + GAP, y, "THE WAY TO EITHER SEAT", 22, ORANGE, True)
    y = max(sheet.shot(views["plan"], MARGIN + wide + GAP, y + 34, rest), y + 34 + tall) + 40

    layout = data["layouts"]["Bands"]
    share = lambda t: "pilot {:.0f}%, cutter {:.0f}%".format(100 * t["pilot"][0], 100 * t["cutter"][0])
    glass, bare = layout["angles"]["pilot"], data["baseline_angles"]["pilot"]
    a = data["access"]
    a1 = table(sheet, MARGIN, y, third, "VIEW OUT", (
        ("Frame left clear", share(layout["clear"])),
        ("Bare canopy, for comparison", share(data["baseline"])),
        ("Glass above / below the crosshair", f"{glass['up']:.1f}° / {glass['down']:.1f}°"),
        ("Bare canopy, for comparison", f"{bare['up']:.1f}° / {bare['down']:.1f}°"),
        ("Side window left clear", f"{100 * data['side'][1]:.0f}% (bare {100 * data['side'][0]:.0f}%)")))
    panels = {i["name"]: i for i in layout["items"] if i["kind"] == "panel" and i["seat"] in i["for"]}
    a2 = table(sheet, MARGIN + third + GAP, y, third, "REPAIR PANELS, FROM THEIR OWN SEAT'S EYE", [
        (f"{p}  /  {q}", f"{panels[p]['distance']:.2f} m, {abs(panels[p]['yaw']):.0f}° outboard, {abs(panels[p]['pitch']):.0f}° down")
        for p, q in (("JETS", "OPTICS"), ("PRESSURE", "COOLANT"), ("BUS A", "BUS B"))]
        + [("Other seat's panels", "{:.1f} m away, out of click reach".format(
            min(i["distance"] for i in layout["items"] if i["kind"] == "panel" and i["seat"] not in i["for"])))])
    a3 = table(sheet, MARGIN + 2 * (third + GAP), y, third, "GETTING TO EITHER SEAT", (
        ("Aisle between the seats", f"{a['pilot']['aisle']:.2f} m"),
        ("Between the seat and the lower band", f"{a['pilot']['front']:.2f} m"),
        ("Parts to move or climb over", "none")))
    y = max(a1, a2, a3) + 10
    sheet.rule(y)
    sheet.text(MARGIN, y + 20, "Angles are from the crosshair   ·   Game camera: 100° wide at 16:9, eye 1.28 m above the deck   ·   Massing only: greys, "
               "with rough readouts; the numbers on the screens are made up", 23, MUTED)
    sheet.image.crop((0, 0, WIDTH, y + 66)).save(OUT, quality=92, subsampling=0, optimize=True)
    print(OUT, y + 66)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
