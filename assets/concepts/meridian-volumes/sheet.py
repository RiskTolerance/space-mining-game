"""Compose the Meridian study board from Blender renders.

Usage: python3 sheet.py /tmp/meridian-volumes
"""

import json
from pathlib import Path
import sys

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "tug-layouts"))
from sheets import MUTED, ORANGE, PANEL, RULE, WHITE, Sheet

OUT = HERE.parents[2] / "docs/design/concepts/meridian-volumes.jpg"


def view(sheet, source, scales, key, xy, size, bar):
    image = Image.open(source / f"{key}.png").convert("RGBA")
    image.thumbnail(size, Image.Resampling.LANCZOS)
    x, y = xy
    x += (size[0] - image.width) // 2
    y += (size[1] - image.height) // 2
    sheet.image.paste(image, (x, y), image)
    return image.width * bar / scales[key]["horizontal_metres"]


def scale_bar(sheet, x, y, length, metres):
    sheet.draw.line((x, y, x+length, y), fill=MUTED, width=2)
    for position in (x, x+length):
        sheet.draw.line((position, y-4, position, y+5), fill=MUTED, width=2)
    sheet.text(x+length+12, y-10, f"{metres} m", 21, MUTED)


def swatch(sheet, x, y, color, title, size=23):
    sheet.draw.rounded_rectangle((x, y+1, x+18, y+19), radius=2, fill=color)
    sheet.text(x+29, y, title, size, MUTED)


def main(previews):
    scales = json.loads((previews / "scales.json").read_text())
    sheet = Sheet(2160)
    sheet.text(36, 34, "TITAN COLONY TRANSPORT", 27, ORANGE, True)
    sheet.text(36, 78, "EEV Meridian", 74, display=True)
    sheet.text(39, 172, "System volumes for 900 people on a 6.6-year voyage", 31, MUTED)
    sheet.rule(235)

    sheet.draw.rectangle((36, 269, 1685, 1332), fill=PANEL)
    sheet.text(60, 294, "VOLUMES AT A SHARED SCALE", 23, ORANGE, True)
    length = view(sheet, previews, scales, "catalog", (44, 325), (1620, 972), 50)
    scale_bar(sheet, 62, 1294, length, 50)
    sheet.text(1063, 1284, "Solid  /  allocated space       Wire  /  clear space", 22, MUTED)

    systems = [
        ("HABITAT & SHIELDING", "181,000 m³ of rotating volume",
         "Two 450-person drums inside a 180 kt water jacket. The core alone is Ø67 × 140 m.", "#80aeca"),
        ("FLIGHT OPERATIONS", "2 tugs / 8 + 4 drones",
         "Turnaround, cargo handling and a 150 t ice bunker feed a 0.7 kt/day refinery with two growth bays.", "#d29a70"),
        ("RATIONS & COLONY PAYLOAD", "4.53 kt food / ~18 kt freight",
         "Packaged rations for the voyage, surface equipment and six provisional lander cells.", "#c2b17e"),
        ("REACTION WATER", "100.9 kt capacity",
         "Four Ø19 × 100 m tanks. The final-leg operating target is 40–46 kt.", "#7297c4"),
        ("HEAT REJECTION", "16,640 m² cold / 6,720 m² hot",
         "Panels radiate from both faces at 350 K and 1,500 K. Growth area is reserved for refinery upgrades.", "#a1c6c9"),
        ("POWER & DRIVE", "120 m separation allowance",
         "Independent blocks for power, shadow shield, drive, debris protection and comms.", "#b8a0c0"),
    ]
    for i, (key, headline, description, color) in enumerate(systems):
        x, y = 1725, 280 + i*174
        if i:
            sheet.draw.line((x, y-13, 2556, y-13), fill=RULE, width=1)
        sheet.text(x, y, key, 23, color, True)
        sheet.text(x, y+34, headline, 41, WHITE, True)
        sheet.wrap(x, y+90, description, 27, 803)

    sheet.rule(1364)
    sheet.text(36, 1390, "Habitat cutaway", 43, WHITE, True)
    sheet.text(1336, 1390, "Flight operations", 43, WHITE, True)
    sheet.text(38, 1448, "Four radial decks per drum  ·  0.48–0.73 g at the floors", 25, MUTED)
    sheet.text(1338, 1448, "Sidecar and Clamshell shown at their actual model dimensions", 25, MUTED)

    sheet.draw.rectangle((36, 1496, 1297, 2010), fill=PANEL)
    sheet.draw.rectangle((1336, 1496, 2556, 2010), fill=PANEL)
    sheet.text(60, 1517, "GROSS SPACE BY USE", 21, ORANGE, True)
    section_bar = view(sheet, previews, scales, "section", (51, 1556), (445, 405), 10)
    habitat_bar = view(sheet, previews, scales, "habitat", (437, 1511), (843, 481), 20)
    scale_bar(sheet, 63, 1980, section_bar, 10)
    scale_bar(sheet, 890, 1980, habitat_bar, 20)
    ops_bar = view(sheet, previews, scales, "operations", (1336, 1499), (1220, 502), 20)
    scale_bar(sheet, 1360, 1980, ops_bar, 20)

    legend = [
        ("#e1b56f", "Cabins & hygiene  36%"),
        ("#e39362", "Commons  15%"),
        ("#bba8dc", "School  8%"),
        ("#e1999a", "Hospital  5%"),
        ("#a5ca8a", "Garden  14%"),
        ("#8ea9bf", "Life support  8%"),
        ("#c6d1d6", "Cross galleries  14%"),
        ("#66a5c6", "Water jacket"),
    ]
    for i, (color, label) in enumerate(legend):
        swatch(sheet, 39+i%4*300, 2040+i//4*38, color, label)
    swatch(sheet, 1338, 2040, "#e09864", "Clear berth 30 × 18 × 12 m")
    swatch(sheet, 1960, 2040, "#80b6c0", "Drone cell 8 × 10 × 7 m")
    swatch(sheet, 1338, 2078, "#97c7dc", "Bag handover and bunker")
    swatch(sheet, 1960, 2078, "#65a596", "Melt and filter plant")
    sheet.image.save(OUT, quality=94, subsampling=0, optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
