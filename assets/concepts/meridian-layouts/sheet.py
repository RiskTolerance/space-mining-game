"""Present the three layouts at a common overview scale."""

import json
from pathlib import Path
import sys

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "tug-layouts"))
from sheets import BG, COLUMN, GUTTER, MUTED, ORANGE, PANEL, WHITE, Sheet

COPY = [
    ("Causeway","STARBOARD QUAY",
     "An uninterrupted spine carries the habitat forward and the tank farm aft. Tugs and harvesters work the same starboard quay.",
     "Side-entry cradles beside the ice intake"),
    ("Foundry","VENTRAL FLIGHT DECK",
     "The refinery and hangar hang below the thrust axis. Broad armor shoulders protect the habitat and carry the Titan landers.",
     "Split bay roofs below the tank banks"),
    ("Trestle","TWIN TANK BOOMS",
     "Tank and cargo booms flank a raised dock. Four crosswise radiator panels leave the working apron ahead of them.",
     "Open dorsal berths between the booms"),
]


def main(previews):
    dims = json.loads((previews/"dimensions.json").read_text())
    systems_views = {
        name: Image.open(previews/f"{name.lower()}-systems.png").convert("RGBA")
        for name, _, _, _ in COPY
    }
    group_bounds = [view.getchannel("A").getbbox() for view in systems_views.values()]
    top = max(0, min(bounds[1] for bounds in group_bounds)-12)
    bottom = max(bounds[3] for bounds in group_bounds)+12
    sheet=Sheet(2056)
    sheet.text(36,32,"TITAN COLONY TRANSPORT",27,ORANGE,True)
    sheet.text(36,74,"EEV Meridian",76,display=True)
    sheet.text(39,169,"Three layouts for the same 900-person transport",30,MUTED)
    sheet.rule(229)
    for i,(name,deck,detail,bay) in enumerate(COPY):
        x=36+i*(COLUMN+GUTTER)
        stem=name.lower()
        sheet.text(x,261,deck,24,ORANGE,True)
        sheet.text(x,309,name,56,WHITE,True)
        sheet.wrap(x,380,detail,27,COLUMN-22)
        y=509
        sheet.shot(previews/f"{stem}-exterior.png",x,y)
        bar_x, bar_y = x+21, y+496
        length=COLUMN*50/505
        sheet.draw.line((bar_x,bar_y,bar_x+length,bar_y),width=2,fill=MUTED)
        for end in (bar_x,bar_x+length):
            sheet.draw.line((end,bar_y-5,end,bar_y+5),width=2,fill=MUTED)
        sheet.text(bar_x+length+13,bar_y-9,"50 m",21,MUTED)
        length,width,_=(round(value) for value in dims[name])
        sheet.text(x,1063,f"{length} m long   /   {width} m deployed beam",28,WHITE,True)
        sheet.text(x,1111,bay,25,MUTED)
        sheet.shot(previews/f"{stem}-bay.png",x,1156)
        # A common-scale silhouette with the editable allotments still visible.
        strip=Image.new("RGB",(COLUMN,231),PANEL)
        systems=systems_views[name]
        systems=systems.crop((0,top,systems.width,bottom))
        systems.thumbnail((525,231),Image.Resampling.LANCZOS)
        ox=(COLUMN-systems.width)//2
        oy=(231-systems.height)//2
        strip.paste(systems,(ox,oy),systems)
        sheet.image.paste(strip,(x,1742))
    sheet.rule(1718)
    sheet.draw.rectangle((36,1727,352,1761),fill=BG)
    sheet.text(36,1728,"SYSTEMS IN PLACE",22,ORANGE,True)
    sheet.rule(1990)
    sheet.text(36,2015,"2 shielded drums  /  4 reaction-water tanks  /  2 Sidecars  /  8 Clamshells  /  massing for 6 Titan landers",
               23,MUTED)
    sheet.save("meridian-layouts.jpg")


def foundry(previews):
    dims = json.loads((previews/"dimensions.json").read_text())
    length, beam, _ = (round(value) for value in dims["Foundry"])
    sheet = Sheet(2180)
    sheet.text(36, 34, "EEV MERIDIAN  /  TITAN COLONY TRANSPORT", 26, ORANGE, True)
    sheet.text(36, 75, "Foundry", 76, display=True)
    sheet.text(39, 170, "Ventral flight deck and shoulder-mounted lander cradles", 30, MUTED)
    sheet.rule(228)

    sheet.text(36, 264, "STARBOARD VENTRAL QUARTER", 24, ORANGE, True)
    sheet.shot(previews/"foundry-exterior.png", 36, 313, 1525)
    sheet.text(60, 1241, f"{length} m long   /   {beam} m deployed beam   /   900 people",
               33, WHITE, True)

    x = 1601
    sheet.text(x, 264, "TITAN LANDER 04  /  CLEAR OF CRADLE", 24, ORANGE, True)
    sheet.shot(previews/"foundry-lander.png", x, 313, 955)
    sheet.text(x, 982, "24 m lateral release", 42, WHITE, True)
    sheet.wrap(x, 1045, "The six cradles face outboard. The timeline shows Lander 04 releasing "
               "along its cradle rails and clearing the shoulder.",
               29, 930)
    sheet.text(x, 1161, "Each handling cell is 40 × 16 × 15 m.", 25, MUTED)

    sheet.rule(1337)
    details = [
        ("VENTRAL WORKING DECK", "bay",
         "Two 30 × 18 × 12 m berths with edge guides, task lighting and a shared service deck."),
        ("CREW AISLE AT STANDING HEIGHT", "aisle",
         "The 4 m centre aisle leads from the tug cradles to the pressure airlock. Crew figure shown at 1.8 m."),
        ("CLAMSHELL BAG HANDOVER", "intake",
         "A bridge hoist can reach either bag saddle and the 150 t bunker aft of them."),
    ]
    for column, (label, suffix, description) in enumerate(details):
        x = 36 + column*(COLUMN+GUTTER)
        sheet.text(x, 1374, label, 24, ORANGE, True)
        sheet.shot(previews/f"foundry-{suffix}.png", x, 1420)
        sheet.wrap(x, 1989, description, 27, COLUMN-24)
    sheet.rule(2100)
    sheet.text(36, 2127,
               "Foundry carries two shielded drums, four reaction-water tanks, two Sidecars and eight Clamshells.",
               24, MUTED)
    sheet.save("foundry-refinement.jpg")


if __name__=="__main__":
    previews = Path(sys.argv[1])
    if sys.argv[2:] == ["Foundry"]:
        foundry(previews)
    else:
        main(previews)
