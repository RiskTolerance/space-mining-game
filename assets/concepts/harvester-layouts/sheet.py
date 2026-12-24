"""Compose the harvester comparison from build_harvesters.py's PNGs."""

from pathlib import Path
import sys

from PIL import Image

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent/"tug-layouts"))
from sheets import COLUMN, GUTTER, MUTED, ORANGE, PANEL, Sheet

CONCEPTS = {
    "Skimmer": ("LOW PICKUP SHOE / CLEATED BELT",
                "A wide shoe skims the ice face. A short belt sweeps loose fragments into the bag on the deck.",
                "A shallow pickup lip handles small, loose fragments."),
    "Gantry": ("CENTRAL THROAT / OPPOSED PADDLES",
               "Two paddles sweep inward between fixed skids. The bag hangs in the open frame for handover.",
               "The wide frame gives both paddles room to sweep."),
    "Clamshell": ("FIXED COWL / HINGED BUCKET",
                  "A bucket closes against a fixed cowl and tips loose ice into the tall bag behind the spine.",
                  "A single hinge moves the bucket through its loading stroke."),
}


def distance_crop(sheet, filename, x, y):
    # Resize the full frame to the column width before cropping empty sky.
    source = Image.open(filename).convert("RGBA")
    source.thumbnail((COLUMN,900), Image.Resampling.LANCZOS)
    height = 200
    inset = (source.height-height)//2
    view = source.crop((0,inset,source.width,inset+height))
    sheet.draw.rectangle((x,y,x+view.width,y+height), fill=PANEL)
    sheet.image.paste(view,(x,y),view)


def make_sheet(previews):
    sheet = Sheet(1900)
    sheet.text(36,34,"EEV MERIDIAN  /  HARVESTER FLEET",26,ORANGE,True)
    sheet.text(36,78,"Harvester drone studies",68,display=True)
    sheet.text(39,167,"Each drone collects ice loosened by a tug and returns a detachable 15 t bag to the refinery.",28,MUTED)
    sheet.rule(224)
    for i,(name,(method,summary,empty_caption)) in enumerate(CONCEPTS.items()):
        x = 36+i*(COLUMN+GUTTER)
        path = previews/name.lower()
        sheet.text(x,253,method,24,ORANGE,True)
        sheet.text(x,294,name,57,display=True)
        sheet.wrap(x,365,summary,27,COLUMN-12)
        sheet.text(x,464,"LOADED",21,ORANGE,True)
        sheet.shot(f"{path}-loaded.png",x,496)
        sheet.text(x,1040,"EMPTY PICKUP POSE",21,ORANGE,True)
        sheet.shot(f"{path}-empty.png",x,1073)
        sheet.wrap(x,1550,empty_caption,23,COLUMN-12)
        distance_crop(sheet,f"{path}-80m.png",x,1624)
    sheet.text(36,1595,"80 M IN BELT LIGHT   /   60° VERTICAL FOV   /   CENTRE CROP",21,ORANGE,True)
    sheet.rule(1848)
    sheet.text(36,1866,"30 m³ per filled bag   ·   Close views use a shared scale   ·   Work lights face the pickup path",23,MUTED)
    sheet.save("meridian-harvesters.jpg")


def clamshell_sheet(previews):
    sheet = Sheet(1956)
    sheet.text(36,34,"EEV MERIDIAN  /  HARVESTER FLEET",26,ORANGE,True)
    sheet.text(36,78,"Clamshell",68,display=True)
    sheet.text(39,167,"One hinged bucket feeds a detachable 30 m³ bag of loosened ice.",28,MUTED)
    sheet.rule(224)
    sheet.text(36,259,"LOADED RETURN",24,ORANGE,True)
    sheet.shot(previews/"clamshell-loaded.png",36,304,1376)
    sheet.text(1456,259,"REAR BAG HANDOVER",24,ORANGE,True)
    sheet.shot(previews/"clamshell-handover.png",1456,304,1100)
    sheet.wrap(1456,1078,"The bag and its frame slide aft along two fixed guides. "
               "The render shows the pack partway out, with the orange grapple exposed.",28,1070)
    sheet.rule(1215)
    details = [
        ("PICKUP  /  0°","pickup","The replaceable wear edge slides under loose fragments."),
        ("TRANSFER  /  80°","transfer","The bucket lifts the ice to the fixed transfer throat under the cowl."),
    ]
    for i,(heading,suffix,caption) in enumerate(details):
        x = 36+i*(COLUMN+GUTTER)
        sheet.text(x,1254,heading,24,ORANGE,True)
        sheet.shot(previews/f"clamshell-{suffix}.png",x,1298)
        sheet.wrap(x,1840,caption,26,COLUMN-18)
    far_x = 36+2*(COLUMN+GUTTER)
    sheet.text(far_x,1254,"80 M IN BELT LIGHT",24,ORANGE,True)
    distance_crop(sheet,previews/"clamshell-80m.png",far_x,1298)
    sheet.wrap(far_x,1538,"Centre crop from a 60° vertical field of view. The pale cowl, rear bag, "
               "and work lights give the drone its read at distance.",26,COLUMN-18)
    sheet.save("clamshell-refinement.jpg")


if __name__ == "__main__":
    previews = Path(sys.argv[1])
    make_sheet(previews)
    clamshell_sheet(previews)
