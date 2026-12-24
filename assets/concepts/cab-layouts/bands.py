"""A fourth blockout layout for the Sidecar tug's cab: Bands.

Two bands of screens run across the cab, one above the glass and one below it.
Each seat's screens are centred on that seat's own crosshair. What the crew
can't miss (speed, distance, alignment, beam, kerf, warnings) is projected on
the windscreen within 12° of the crosshair. Nothing stands on the floor between,
beside or behind the seats: each seat's repair panels sit on the canopy sill
outboard of it.

    Blender -b --factory-startup --python bands.py -- <scratch folder> [--draft] [--measure] [--view=pilot ...] [--save]
    python3 bands_sheet.py <scratch folder>        (any Python with Pillow)

--measure writes only the measurements, --view renders only the views named, and
--save writes cab-bands.blend. The shell, seats, crew, measuring and cameras come
from build.py, whose cab coordinates (u, d, w) this file shares.
"""

import heapq
import importlib.util
import json
import sys
from math import acos, atan, atan2, cos, degrees, hypot, pi, radians, sin, tan
from pathlib import Path

sys.dont_write_bytecode = True

import bmesh
import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("cab", HERE / "build.py")
cab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cab)
tug, L, X0, DECK = cab.tug, cab.L, cab.X0, cab.DECK
EYE_W, SEATS = cab.EYE_W, cab.SEATS

ME = "Bands"
BLEND = HERE / "cab-bands.blend"
FONT = "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf"

# Both bands: the face's middle is 26° above or below straight ahead and 1.5 m from the
# eye, and the two bands mirror each other about eye level. A face square to the eye (a
# 26° tilt) draws as a trapezoid; at 10° its sides stay nearly upright in the view.
PITCH, RANGE, TILT = radians(26), 1.5, radians(10)
LIP, HEEL = -0.190, 0.200  # the face's edges, from its middle away from the crosshair
SCREEN = (-0.176, 0.169)  # a screen's edges, likewise
CAMERA = (-0.176, 0.119)  # the camera picture stops short, for the strip of lights beyond it
STRIP = (0.129, 0.169)
MAIN = 0.33  # half the width of a main screen
FLANK = (0.347, 0.747)  # a lower side screen, from the seat's line outward

# Readouts. Unlit, so they keep their colours in shadow.
INKS = {
    "Ink": ("#E8EBEB", 1.0), "Dim": ("#9AABB5", 0.75), "Faint": ("#47545C", 0.7), "Mine": ("#FF7A2E", 1.1),
    "Nominal": ("#5FE0B4", 0.9), "Caution": ("#FFD34D", 1.0), "Cell": ("#222A2F", 0.6),
    "Cam sky": ("#07090B", 1.0), "Halo": ("#12181C", 0.8), "Cam dark": ("#23292D", 0.8), "Cam mid": ("#4C545A", 0.8), "Cam light": ("#8D969B", 0.8),
}


def ink(name):
    m = bpy.data.materials.get("Readout " + name)
    if m:
        return m
    m = bpy.data.materials.new("Readout " + name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    nodes.clear()
    glow, end = nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeOutputMaterial")
    colour, strength = INKS[name]
    glow.inputs["Color"].default_value = (*tug.srgb(colour), 1)
    glow.inputs["Strength"].default_value = strength * 1.25
    links.new(glow.outputs[0], end.inputs["Surface"])
    m.cycles.emission_sampling = "NONE"
    m.diffuse_color = (*tug.srgb(colour), 1)
    return m


class Canvas:
    """Flat drawing on a plane: x to the reader's right, y up, in units of `unit` metres."""

    def __init__(self, name, origin, x, y, n, unit=0.001, lift=0.0008, halo=0.0):
        self.name, self.o, self.x, self.y, self.n = name, Vector(origin), Vector(x), Vector(y), Vector(n)
        self.unit, self.lift, self.halo = unit, lift, halo  # halo: a dark edge this wide behind every line and letter
        self.meshes = {}
        self.marks = {}  # name → bounds (x0, y0, x1, y1), for measuring

    def _p(self, x, y, layer):
        return self.o + self.x * x * self.unit + self.y * y * self.unit + self.n * self.lift * layer

    def poly(self, points, mat="Ink", layer=2):
        bm = self.meshes.setdefault(mat, bmesh.new())
        bm.faces.new([bm.verts.new(self._p(x, y, layer)) for x, y in points])

    def rect(self, x0, y0, x1, y1, mat="Ink", layer=2):
        self.poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], mat, layer)

    def line(self, a, b, mat="Ink", w=2.0, layer=2):
        dx, dy = b[0] - a[0], b[1] - a[1]
        if self.halo and mat != "Halo":
            k = self.halo / max(hypot(dx, dy), 1e-9)
            self.line((a[0] - dx * k, a[1] - dy * k), (b[0] + dx * k, b[1] + dy * k), "Halo", w + 2 * self.halo, 1)
        k = w / 2 / max(hypot(dx, dy), 1e-9)
        ox, oy = -dy * k, dx * k
        self.poly([(a[0] - ox, a[1] - oy), (b[0] - ox, b[1] - oy), (b[0] + ox, b[1] + oy), (a[0] + ox, a[1] + oy)], mat, layer)

    def path(self, points, mat="Ink", w=2.0, layer=2, closed=False):
        for a, b in zip(points, points[1:] + (points[:1] if closed else [])):
            self.line(a, b, mat, w, layer)

    def frame(self, x0, y0, x1, y1, mat="Ink", w=2.0, layer=2):
        h = w / 2
        self.line((x0 - h, y0), (x1 + h, y0), mat, w, layer)
        self.line((x0 - h, y1), (x1 + h, y1), mat, w, layer)
        self.line((x0, y0 + h), (x0, y1 - h), mat, w, layer)
        self.line((x1, y0 + h), (x1, y1 - h), mat, w, layer)

    def dashes(self, a, b, mat="Ink", w=2.0, dash=8, gap=6, layer=2):
        length = hypot(b[0] - a[0], b[1] - a[1])
        n = max(1, round((length + gap) / (dash + gap)))
        dash = (length - gap * (n - 1)) / n
        at = lambda s: (a[0] + (b[0] - a[0]) * s / length, a[1] + (b[1] - a[1]) * s / length)
        for i in range(n):
            s = i * (dash + gap)
            self.line(at(s), at(s + dash), mat, w, layer)

    def arc(self, x, y, r, a0=0, a1=360, mat="Ink", w=2.0, layer=2):
        n = max(8, int(abs(a1 - a0) / 7.5))
        ring = [(cos(radians(a0 + (a1 - a0) * i / n)), sin(radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]
        for (c0, s0), (c1, s1) in zip(ring, ring[1:]):
            i, o = r - w / 2, r + w / 2
            self.poly([(x + c0 * i, y + s0 * i), (x + c0 * o, y + s0 * o), (x + c1 * o, y + s1 * o), (x + c1 * i, y + s1 * i)], mat, layer)

    def dot(self, x, y, r, mat="Ink", layer=2):
        if self.halo and mat != "Halo":
            self.dot(x, y, r + self.halo, "Halo", 1)
        self.poly([(x + r * cos(i * pi / 10), y + r * sin(i * pi / 10)) for i in range(20)], mat, layer)

    def text(self, body, x, y, cap, mat="Ink", align="l", layer=3):
        """Text with capitals `cap` tall, its capitals' middle at y. Returns its bounds."""
        if self.halo and mat != "Halo":
            for i in range(8):
                self.text(body, x + self.halo * cos(i * pi / 4), y + self.halo * sin(i * pi / 4), cap, "Halo", align, 1)
        mesh = _letters(body)
        k = cap / _cap()
        xs = [v.co.x * k for v in mesh.vertices]
        lo, hi = min(xs), max(xs)
        shift = {"l": x - lo, "c": x - (lo + hi) / 2, "r": x - hi}[align]
        bm = self.meshes.setdefault(mat, bmesh.new())
        verts = [bm.verts.new(self._p(v.co.x * k + shift, v.co.y * k + y - cap / 2, layer)) for v in mesh.vertices]
        for p in mesh.polygons:
            try:
                bm.faces.new([verts[i] for i in p.vertices])
            except ValueError:
                pass
        return (lo + shift, y - cap / 2, hi + shift, y + cap / 2)

    def mark(self, name, *bounds):
        self.marks[name] = (min(b[0] for b in bounds), min(b[1] for b in bounds),
                            max(b[2] for b in bounds), max(b[3] for b in bounds))

    def finish(self, solid=True):
        for mat, bm in self.meshes.items():
            me = bpy.data.meshes.new(f"{self.name} {mat}")
            bm.to_mesh(me)
            bm.free()
            ob = bpy.data.objects.new(me.name, me)
            tug._link(ob)
            me.materials.append(ink(mat))
            if not solid:
                ob.visible_shadow = ob.visible_diffuse = ob.visible_glossy = False
        self.meshes = {}


_text = {}


def _letters(body):
    if body not in _text:
        data = bpy.data.curves.new("Letters", "FONT")
        data.body, data.resolution_u = body, 3
        data.font = bpy.data.fonts.load(FONT, check_existing=True)
        ob = bpy.data.objects.new("Letters", data)
        _text[body] = bpy.data.meshes.new_from_object(ob)
        bpy.data.objects.remove(ob)
        bpy.data.curves.remove(data)
    return _text[body]


def _cap():
    return max(v.co.y for v in _letters("H").vertices)


# --- The two bands ------------------------------------------------------------------------


def on_band(side, s0, x, s):
    """A point on a band's face: side +1 above the glass, -1 below it; x right of the
    seat's line and s away from the crosshair."""
    d, w = RANGE * cos(PITCH), RANGE * sin(PITCH)
    return (s0 + x, d - s * sin(TILT), EYE_W + side * (w + s * cos(TILT)))


def band_axes(side):
    n = Vector((0, -cos(TILT), -side * sin(TILT)))
    up = Vector((0, -side * sin(TILT), cos(TILT)))
    return n, up


def taper(ob, half):
    """Bring a full-width prism's ends in to half(d), to follow the canopy's taper."""
    for v in ob.data.vertices:
        d = v.co.y - tug.SEAT_Y
        v.co.x = X0 + (1 if v.co.x > X0 else -1) * half(d)


def note(name, kind, seats, centre, n, up, w, h):
    c, n, up = L(*centre), Vector(n).normalized(), Vector(up).normalized()
    x = up.cross(n).normalized()
    corners = [c + n * 0.0125 + x * sx * w / 2 + up * sy * h / 2 for sx, sy in ((-1, 1), (1, 1), (1, -1), (-1, -1))]
    cab._items[ME].append({"name": name, "kind": kind, "seats": seats, "centre": c + n * 0.0125, "normal": n,
                           "corners": corners, "w": w, "h": h})
    return Canvas(f"{ME} {name}", c + n * 0.0125, x, up, n)


def screen(seat, name, side, x0, x1, kind="key", span=SCREEN, mat="Screen"):
    """A screen flush in a band, from x0 to x1 right of the seat's line; returns its canvas in mm."""
    n, up = band_axes(side)
    centre = on_band(side, SEATS[seat], (x0 + x1) / 2, (span[0] + span[1]) / 2)
    h = span[1] - span[0]
    tug.panel(f"{ME} {name} {seat}", L(*centre) + n * 0.006, n, up, x1 - x0, h, 0.012, mat)
    return note(f"{name} {seat}", kind, (seat,), centre, n, up, x1 - x0, h)


def structure():
    lip, heel = on_band(-1, 0, 0, LIP), on_band(-1, 0, 0, HEEL)
    lower = tug.prism("Lower band", [tuple(L(0, a, b)[1:]) for a, b in (
        lip[1:], (2.06, 0.49), (2.33, 0.45), (2.42, 0.10), (2.44, 0.0), (1.70, 0.0), (1.64, 0.12), (1.52, 0.32),
        heel[1:])], "x", X0 - 1.8, X0 + 1.8, "Console", bevel=0.012)
    taper(lower, lambda at: 1.86 - 0.22 * (at - 1.265))
    lip, crown = on_band(1, 0, 0, LIP), on_band(1, 0, 0, HEEL)
    upper = tug.prism("Upper band", [tuple(L(0, a, b)[1:]) for a, b in (
        lip[1:], (1.90, 1.94), (1.90, cab.roof(1.90) + 0.02), (crown[1] - 0.05, cab.roof(crown[1] - 0.05) + 0.02),
        crown[1:])], "x", X0 - 1.5, X0 + 1.5, "Console", bevel=0.012)
    taper(upper, lambda at: 1.54 - 0.17 * (at - 1.265))


def lights(seat):
    """The six warning lights, repeated in a strip above the camera picture."""
    on = {"pilot": "JETS", "cutter": "THERMAL"}[seat]
    c = screen(seat, "LIGHTS", 1, -MAIN, MAIN, "lamps", STRIP, "Lamp")
    for i, name in enumerate(("OPTICS", "THERMAL", "POWER", "HULL", "JETS", "MASTER")):
        x, lit = (i - 2.5) * 109, name in (on, "MASTER")
        c.rect(x - 51, -16, x + 51, 16, "Caution" if lit else "Cell", 1)
        c.text(name, x, 0, 15, "Cam sky" if lit else "Dim", "c")
    c.finish()


def value(c, x, y, label, number, unit="", mat="Ink", align="l", cap=34):
    """A label over a large number with its unit after it."""
    c.text(label, x, y + 38, 16, "Dim", align)
    foot = y - cap / 2 + 9
    if align == "r":
        x = c.text(unit, x, foot, 18, "Dim", "r")[0] - 10
    b = c.text(number, x, y, cap, mat, align)
    if align != "r" and unit:
        c.text(unit, b[2] + 10, foot, 18, "Dim")


def bar(c, x0, x1, y, share, mat, tick=None, h=12):
    c.rect(x0, y - h / 2, x1, y + h / 2, "Faint", 1)
    c.rect(x0, y - h / 2, x0 + (x1 - x0) * share, y + h / 2, mat, 2)
    if tick is not None:
        c.rect(x0 + (x1 - x0) * tick - 2, y - h, x0 + (x1 - x0) * tick + 2, y + h, "Caution", 3)


def page(c, title, rows):
    """A reference page: a title, then rows of label, number and bar."""
    c.text(title, -178, 134, 16, "Dim")
    c.line((-178, 116), (178, 116), "Faint", 2)
    for i, (label, number, share, mat) in enumerate(rows):
        y = 82 - i * 82
        c.text(label, -178, y, 18, "Ink")
        c.text(number, 178, y, 24, "Ink", "r")
        bar(c, -178, 178, y - 32, share, mat, h=8)


def pilot_screens():
    c = screen("pilot", "DOCKING", -1, -MAIN, MAIN)
    # The docking cross: the ring is the berth's catch, the diamond is the berth, the dashes its drift.
    c.arc(0, 0, 122, mat="Dim", w=3)
    c.arc(0, 0, 60, mat="Faint", w=2)
    for i in (-1, 1):
        c.line((i * 14, 0), (i * 142, 0), "Ink", 3)
        c.line((0, i * 14), (0, i * 142), "Ink", 3)
    b = (28, -20)
    c.path([(b[0] - 17, b[1]), (b[0], b[1] + 17), (b[0] + 17, b[1]), (b[0], b[1] - 17)], "Mine", 5, 3, closed=True)
    c.dashes((b[0] + 18, b[1] - 14), (92, -69), "Mine", 3, 9, 7)
    value(c, -306, 76, "CLOSING", "1.2", "m/s", cap=42)
    bar(c, -306, -166, 34, 1.2 / 5, "Ink")
    value(c, -306, -78, "DRIFT", "0.3", "m/s", cap=42)
    value(c, 306, 76, "BERTH", "38", "m", align="r", cap=42)
    value(c, 306, -78, "ROLL", "2", "deg", align="r", cap=42)
    c.finish()

    c = screen("pilot", "DOCK CAMERA", 1, -MAIN, MAIN, span=CAMERA)
    w, h = 322, 140
    # The berth from the camera on the tug's back: a mouth, its far wall, four clamps and the catch line.
    c.rect(-w, -h, w, h, "Cam mid", 1)
    c.poly([(-226, -108), (226, -108), (194, 108), (-194, 108)], "Cam sky", 2)
    c.poly([(-122, -52), (122, -52), (110, 62), (-110, 62)], "Cam dark", 3)
    for i in (-1, 1):
        c.poly([(i * 226, -108), (i * 122, -52), (i * 122, -42), (i * 223, -90)], "Cam light", 3)
        c.poly([(i * 194, 108), (i * 110, 62), (i * 110, 53), (i * 196, 92)], "Cam light", 3)
        for y in (-32, 38):
            c.poly([(i * 180, y - 12), (i * 78, y - 7), (i * 78, y + 7), (i * 180, y + 12)], "Cam light", 4)
            c.rect(i * 78 - 6, y - 13, i * 78 + 6, y + 13, "Mine", 5)
    c.line((0, -108), (0, -64), "Ink", 2, 6)
    c.line((0, 72), (0, 108), "Ink", 2, 6)
    c.text("DOCK CAM", -w + 14, h - 20, 15, "Ink", layer=7)
    c.finish()

    page(screen_(c, "pilot", "TANKS", -1), "TANKS", (("PROP", "62 %", 0.62, "Ink"), ("COLD GAS", "88 %", 0.88, "Ink"),
                                                 ("DELTA-V", "410 m/s", 0.55, "Ink")))
    page(screen_(c, "pilot", "HOLD", 1), "HOLD AND CREW", (("HOLD", "24 / 40 t", 0.6, "Ink"), ("IRON", "15 t", 0.375, "Dim"),
                                                      ("SUIT AIR", "6.2 h", 0.78, "Ink")))


_pages = []


def screen_(_, seat, name, side):
    a, b = sorted((side * FLANK[0], side * FLANK[1]))
    c = screen(seat, name, -1, a, b, "ref")
    _pages.append(c)
    return c


def cutter_screens():
    c = screen("cutter", "KERF", -1, -MAIN, MAIN)
    # The cut line unrolled, as the game draws it: cut, under the beam, then crack, vein and stone.
    x = -306
    for length, kind in ((92, "cut"), (64, "cut"), (110, "cut"), (72, "now"), (96, "crack"), (58, "vein"), (90, "stone")):
        x1 = x + length
        if kind == "crack":
            for k in range(8):
                c.rect(x + k * 12, 88, x + k * 12 + 7, 116, "Dim", 2)
        else:
            c.rect(x, 88, x1, 116, {"cut": "Mine", "now": "Mine", "vein": "Cam light", "stone": "Faint"}[kind], 2)
        if kind == "now":
            c.rect(x + 40, 88, x1, 116, "Faint", 3)
            c.frame(x - 3, 82, x1 + 3, 122, "Ink", 3, 4)
        x = x1 + 5
    value(c, -306, 18, "CUT", "62", "%", "Mine", cap=44)
    c.text("IN WINDOW", -306, -50, 18, "Nominal")
    c.text("4 MIN LEFT", -306, -84, 16, "Dim")
    # Charge against its window, and line energy against its band.
    for y, label, number, at, lo, hi in ((26, "CHARGE", "1840 K", 0.56, 0.42, 0.72), (-66, "LINE ENERGY", "3.1 MJ/m", 0.47, 0.34, 0.66)):
        c.text(label, -110, y + 28, 16, "Dim")
        c.text(number, 306, y + 28, 22, "Ink", "r")
        c.rect(-110, y - 11, 306, y + 7, "Faint", 1)
        c.rect(-110 + 416 * lo, y - 11, -110 + 416 * hi, y + 7, "Nominal", 2)
        c.rect(-110 + 416 * at - 3, y - 22, -110 + 416 * at + 3, y + 18, "Ink", 4)
    c.text("POWER 2.4 MW   SWEEP 0.8 m/s   SPOT 12 mm", -306, -134, 15, "Dim")
    c.finish()

    c = screen("cutter", "HEAD CAMERA", 1, -MAIN, MAIN, span=CAMERA)
    w, h = 322, 140
    # The face from the cutting head: facets of rock, the open kerf and the spot.
    c.rect(-w, -h, w, h, "Cam dark", 1)
    c.poly([(-w, -h), (-60, -h), (-140, 40), (-w, 90)], "Cam mid", 2)
    c.poly([(-60, -h), (210, -h), (120, 30), (-140, 40)], "Cam light", 2)
    c.poly([(-140, 40), (120, 30), (60, h), (-190, h), (-w, 90)], "Cam mid", 2)
    c.poly([(210, -h), (w, -h), (w, 60), (120, 30)], "Cam mid", 2)
    kerf = [(-170, 72), (-20, 82), (118, 76), (128, 0), (124, -30)]
    c.path(kerf, "Cam sky", 13, 3)
    c.path(kerf[2:], "Mine", 6, 4)
    c.dashes((122, -40), (112, -104), "Ink", 3, 12, 9, 4)
    c.dashes((112, -104), (-160, -96), "Ink", 3, 12, 9, 4)
    c.dashes((-160, -96), (-170, 64), "Ink", 3, 12, 9, 4)
    c.dot(124, -33, 11, "Ink", 5)
    c.text("HEAD CAM", -w + 14, h - 20, 15, "Ink", layer=7)
    c.finish()

    page(screen_(c, "cutter", "HEAT", -1), "HEAT AND POWER", (("LOOP", "84 %", 0.84, "Caution"), ("BATTERY", "71 %", 0.71, "Ink"),
                                                         ("RADIATOR", "640 K", 0.6, "Ink")))
    page(screen_(c, "cutter", "HOLD", 1), "HOLD AND BLOCKS", (("HOLD", "24 / 40 t", 0.6, "Ink"), ("THIS BLOCK", "5.2 t", 0.13, "Mine"),
                                                         ("OPTICS", "93 %", 0.93, "Ink")))


# --- Projected on the windscreen ------------------------------------------------------------

HUD_AT = 1.85  # the plane the symbols are drawn on, just inside the glass
PX = tan(radians(50)) / 960  # one pixel of the 1920-wide view, as a slope from the eye
HUD_LIMIT = 12


def hud_canvas(seat):
    c = Canvas(f"{ME} HUD {seat}", L(SEATS[seat], HUD_AT, EYE_W), (1, 0, 0), (0, 0, 1), (0, -1, 0), HUD_AT * PX, 0.0005, halo=1.4)
    return c


def hud_block(c, side, title, number, unit, foot, foot_mat="Ink", name=""):
    """A number beside the crosshair, with its label above and its limit below."""
    x, align = (-72, "r") if side < 0 else (72, "l")
    a = c.text(title, x, 28, 11, "Ink", align)
    n = c.text(unit, x, -5, 11, "Ink", "r") if side < 0 else None
    b = c.text(number, n[0] - 5 if n else x, 0, 21, "Ink", align)
    if side > 0:
        n = c.text(unit, b[2] + 5, -5, 11, "Ink")
    f = c.text(foot, x, -27, 11, foot_mat, align)
    c.mark(name, a, b, n, f)


def hud_warning(c, body):
    b = c.text(body, 9, 112, 13, "Caution", "c")
    x = b[0] - 16
    c.path([(x - 8, 105), (x + 8, 105), (x, 119)], "Caution", 2, 3, closed=True)
    f = (x - 16, 99, b[2] + 9, 125)
    c.frame(*f, "Caution", 1.6)
    c.mark("Warning", f)


def nose_guides(c):
    """Two faint lines that run along the hull, 0.34 m to each side of the eye and 0.24 m below
    it: in the view they point at the crosshair, and they stay on the nose as the head turns."""
    for i in (-1, 1):
        c.line((i * 206, -146), (i * 158, -112), "Dim", 1.8)


def pilot_hud():
    c = hud_canvas("pilot")
    nose_guides(c)
    hud_warning(c, "JETS 38% PORT")
    hud_block(c, -1, "CLOSING", "1.2", "m/s", "MAX 5.0", name="Closing speed")
    hud_block(c, 1, "BERTH", "38", "m", "IN 32 s", name="Distance to the berth")
    # Docking alignment: brackets on the berth itself, and where the tug is drifting to.
    x, y, h = BERTH_PX[0], BERTH_PX[1], 54
    for i in (-1, 1):
        for j in (-1, 1):
            c.line((x + i * h, y + j * (h - 15)), (x + i * h, y + j * h), "Mine", 2.2)
            c.line((x + i * (h - 15), y + j * h), (x + i * (h + 1.1), y + j * h), "Mine", 2.2)
    c.mark("Docking alignment", (x - h, y - h, x + h, y + h))
    # Offset on a scale: centred is aligned.
    for i in range(-2, 3):
        c.line((i * 30, -96), (i * 30, -88 if i else -82), "Ink", 1.8)
    c.poly([(x * 2 - 6, -104), (x * 2, -97), (x * 2 + 6, -104)], "Mine")
    a = c.text("0.7 m RIGHT", 0, -120, 11, "Ink", "c")
    c.mark("Alignment scale", (-61, -104, 61, -82), a)
    c.finish(solid=False)
    return c.marks


def cutter_hud():
    c = hud_canvas("cutter")
    nose_guides(c)
    hud_warning(c, "THERMAL 84%")
    hud_block(c, -1, "BEAM", "2.4", "MW", "IN WINDOW", "Nominal", "Beam state")
    hud_block(c, 1, "SPOT", "45", "m", "MAX 100", name="Distance to the spot")
    # The kerf on the rock: cut so far, then what is left, with the spot between them.
    x0, y0, x1, y1 = -52, -46, 52, 50
    c.path([(x0, y1), (x1, y1), (x1, -20)], "Mine", 2.6)
    c.dashes((x1, -26), (x1, y0), "Ink", 1.8, 7, 5)
    c.dashes((x1, y0), (x0, y0), "Ink", 1.8, 7, 5)
    c.dashes((x0, y0), (x0, y1), "Ink", 1.8, 7, 5)
    c.dot(x1, -22, 4.5)
    c.mark("Kerf line", (x0, y0, x1, y1))
    # Above the line: the beam comes up from below, across anything written there.
    c.mark("Kerf progress", c.text("KERF 62%", 0, 71, 13, "Ink", "c"))
    c.finish(solid=False)
    return c.marks


# --- Repair panels -----------------------------------------------------------------------


LEDGE = ((0.705, 0.600), (0.925, 0.780))  # the panels' face, outward from the seat's line: near edge, far edge
PANEL = (0.305, 0.265)
OWN = {"pilot": ("BUS A", "PRESSURE", "JETS"), "cutter": ("BUS B", "COOLANT", "OPTICS")}  # from aft forward


def controls_on(c, name, w, h):
    """A rough repair panel: its name, and the shapes the hands go to."""
    c.text(name, 0, h - 26, 22, "Ink", "c")
    y = -18
    if name.startswith("BUS"):
        for i in range(5):
            up = i != 3 or name == "BUS A"
            x = (i - 2) * 50
            c.rect(x - 14, y - 50, x + 14, y + 40, "Cell", 1)
            c.rect(x - 14, y - 2 if up else y - 50, x + 14, y + 40 if up else y - 8, "Cam light" if up else "Caution", 2)
    elif name == "JETS":
        for i in (-1, 1):
            for j in (-1, 1):
                c.arc(i * 62, y + j * 34, 22, mat="Caution" if (i, j) == (-1, -1) else "Cam light", w=6)
        c.line((-30, y), (30, y), "Cam light", 6)
    elif name == "PRESSURE":
        c.arc(-62, y, 48, -40, 220, "Cam light", 7)
        c.line((-62, y), (-34, y + 30), "Mine", 6)
        for i in range(3):
            c.dot(48 + i * 40, y, 14, "Cam light")
    elif name == "OPTICS":
        for i in range(3):
            c.frame(-116 + i * 82, y - 40, -52 + i * 82, y + 36, "Cam light", 6)
        c.rect(-28, y - 34, 24, y + 30, "Mine")
    elif name == "COOLANT":
        c.path([(-110, y - 30), (-40, y - 30), (-40, y + 30), (40, y + 30), (40, y - 30), (110, y - 30)], "Cam light", 7)
        c.dot(-40, y, 18, "Mine", 3)
        c.dot(40, y, 18, "Cam light", 3)
    c.finish()


def repair_panels():
    """Each seat's three panels, on a rise in a cap that runs along the canopy's sill from the
    bulkhead to the lower band. The cap is fixed to the hull's skin, clear of the floor."""
    (a, wa), (b, wb) = LEDGE
    for seat, s0 in SEATS.items():
        out = 1 if s0 > 0 else -1
        glass = lambda d: 2.01 - 0.145 * d  # just inside the side pane, on both sides
        # The cap falls towards its front end, which keeps it below the frame of the view ahead.
        cab.hull(f"{seat} sill cap", [(out * (glass(d) - x), d, w) for d, top in ((-0.98, 0.40), (1.36, 0.33)) for x, w in (
            (-0.02, 0.09), (0, top), (0.07, top), (0.13, top - 0.05), (0.13, 0.17))], "Console", 0.008)
        near, far = abs(s0) + a, abs(s0) + b
        cab.hull(f"{seat} panel rise", [(out * u, d, w) for d in (-0.30, 0.70) for u, w in (
            (near - 0.012, wa + 0.004), (near - 0.012, wa - 0.040), (glass(d) - 0.13, 0.26), (glass(d), 0.26),
            (glass(d), wb + 0.018), (far + 0.005, wb + 0.018))], "Console", 0.008)
        up = Vector((out * (b - a), 0, wb - wa)).normalized()
        n = Vector((-out * (wb - wa), 0, b - a)).normalized()
        for name, d in zip(OWN[seat], (-0.12, 0.20, 0.52)):
            at = (s0 + out * (a + b) / 2, d, (wa + wb) / 2)
            tug.panel(f"{ME} {name}", L(*at) + n * 0.006, n, up, *PANEL, 0.012, "Panel")
            controls_on(note(name, "panel", (seat,), at, n, up, *PANEL), name, PANEL[0] * 500, PANEL[1] * 500)


def bands():
    structure()
    pilot_screens()
    cutter_screens()
    for c in _pages:
        c.finish()
    for seat in SEATS:
        lights(seat)
    repair_panels()


# --- Outside: a berth ahead of the pilot, a rock ahead of the cutter ------------------------------

BERTH_OFF = (0.70, -0.45)  # the berth's centre from the pilot's line, m
BERTH_D = 40
BERTH_PX = tuple(v / BERTH_D / PX for v in BERTH_OFF)


def berth():
    """The Meridian's bay, blocked out: a mouth in a wall of hull, with four clamps."""
    e = cab.eye("pilot") + Vector((BERTH_OFF[0], BERTH_D, BERTH_OFF[1]))
    at = lambda x, y, z: e + Vector((x, y, z))
    for lo, hi in (((-95, 0, 5), (95, 14, 15)), ((-95, 0, -13), (95, 14, -5)), ((-95, 0, -5), (-9, 14, 5)),
                   ((9, 0, -5), (95, 14, 5)), ((-9, 13, -5), (9, 14, 5))):
        tug.span("Meridian bay", at(*lo), at(*hi), "Hull graphite", 0.15)
    for i in (-1, 1):
        for z in (-4.6, 4.35):
            tug.span("Meridian bay light", at(min(i * 8.8, i * 8.6), 0.3, z), at(max(i * 8.8, i * 8.6), 11, z + 0.25), "Hot", 0)
        for j in (-2.4, 2.4):
            tug.span("Berth clamp", at(min(i * 9, i * 3.4), 5, j - 0.25), at(max(i * 9, i * 3.4), 5.8, j + 0.25), "Console", 0.05)
            tug.span("Berth clamp pad", at(i * 3.3 - 0.2, 4.8, j - 0.5), at(i * 3.3 + 0.2, 6, j + 0.5), "Accent", 0.05)


def beam():
    """The cutting beam, from the head under the chin to the spot on the kerf line."""
    spot = cab.eye("cutter") + Vector((52 * PX, 1, -22 * PX)) * 45
    ob = tug.rod("Beam", Vector(tug.LASER), spot, 0.016, "Screen", verts=8)
    ob.data.materials.clear()
    ob.data.materials.append(ink("Mine"))
    ob.visible_shadow = ob.visible_diffuse = ob.visible_glossy = False


# --- Measuring ------------------------------------------------------------------------------


def from_crosshair(px):
    return degrees(atan(hypot(*px) * PX))


def hud_angles(marks):
    """Degrees from the crosshair to each projected readout: nearest edge, centre and farthest corner."""
    out = {}
    for name, (x0, y0, x1, y1) in marks.items():
        around = x0 < 0 < x1 and y0 < 0 < y1
        near = (min(abs(x0), abs(x1), abs(y0), abs(y1)), 0) if around else (max(x0, -x1, 0), max(y0, -y1, 0))
        far = (max(abs(x0), abs(x1)), max(abs(y0), abs(y1)))
        out[name] = {"near": from_crosshair(near), "centre": from_crosshair(((x0 + x1) / 2, (y0 + y1) / 2)),
                     "far": from_crosshair(far), "around": around}
    return out


def screen_angles():
    """The same for each solid screen, from its own seat."""
    out = []
    for item in cab._items[ME]:
        for seat in item["seats"]:
            at = cab.eye(seat)
            tl, tr, br, bl = item["corners"]
            pts = [tl.lerp(tr, i / 20).lerp(bl.lerp(br, i / 20), j / 10) - at for i in range(21) for j in range(11)]
            off = [degrees(acos(max(-1, min(1, p.normalized().y)))) for p in pts]
            mid = degrees(acos((item["centre"] - at).normalized().y))
            out.append({"name": item["name"], "kind": item["kind"], "seat": seat, "near": min(off), "centre": mid, "far": max(off)})
    return out


def access():
    """The widest way from the passage aft of the cab to the place where each crew member turns and sits. Anything
    solid 0.06-1.85 m above the deck is mapped on a 2 cm grid (the other seat is taken), and
    the way's width is twice the distance to the nearest of it at the tightest point."""
    import numpy as np
    graph = bpy.context.evaluated_depsgraph_get()
    step, u0, d0, nu, nd = 0.02, -2.2, -2.2, 221, 241
    us, ds = u0 + np.arange(nu) * step, d0 + np.arange(nd) * step
    out = {}
    for seat, s0 in SEATS.items():
        other = "cutter" if seat == "pilot" else "pilot"
        bvh, _ = cab.tree(["Exterior", "Interior", "Glass", ME, ME + " seats", f"{other} head and torso", f"{other} limbs"], graph)
        solid = np.zeros((nu, nd), bool)
        for i in range(nu):
            for j in range(nd):
                solid[i, j] = bvh.ray_cast(L(us[i], ds[j], 1.85), Vector((0, 0, -1)), 1.79)[0] is not None
        solid |= np.abs(us)[:, None] > 1.95
        edge = solid & ~(np.roll(solid, 1, 0) & np.roll(solid, -1, 0) & np.roll(solid, 1, 1) & np.roll(solid, -1, 1))
        rim = np.argwhere(edge) * step
        free = np.stack([np.sqrt(((np.stack([np.full(nd, i), np.arange(nd)], 1)[:, None] * step - rim[None]) ** 2).sum(-1)).min(1)
                         for i in range(nu)])
        free[solid] = 0
        cell = lambda u, d: (round((u - u0) / step), round((d - d0) / step))
        start, goal = cell(0, -1.9), cell(s0, 0.80)
        best, back, heap = {start: free[start]}, {}, [(-free[start], 0.0, start)]
        while heap:
            wide, run, at = heapq.heappop(heap)
            if at == goal:
                break
            for di in (-1, 0, 1):
                for dj in (-1, 0, 1):
                    to = (at[0] + di, at[1] + dj)
                    if to == at or not (0 <= to[0] < nu and 0 <= to[1] < nd):
                        continue
                    k = min(-wide, free[to])
                    if k > best.get(to, -1):
                        best[to], back[to] = k, at
                        heapq.heappush(heap, (-k, run + hypot(di, dj), to))
        route, at = [goal], goal
        while at in back and at != start:
            at = back[at]
            route.append(at)
        place = lambda c: (float(us[c[0]]), float(ds[c[1]]))
        aisle = min((float(free[c]) for c in route if ds[c[1]] < 0.30), default=0)
        front = min((float(free[c]) for c in route if ds[c[1]] >= 0.30), default=0)
        out[seat] = {"width": 2 * float(best[goal]), "aisle": 2 * aisle, "front": 2 * front,
                     "at": place(min(route, key=lambda c: free[c])), "route": [place(c) for c in route[::-1]]}
    return out


def side_glass():
    """Share of the view straight out of the pilot's side window that is glass, with and without the layout."""
    graph = bpy.context.evaluated_depsgraph_get()
    at = cab.eye("pilot")
    t = tan(radians(50))
    out = []
    for cols in (["Exterior", "Interior"], ["Exterior", "Interior", ME, ME + " seats"]):
        bvh, _ = cab.tree(cols, graph)
        n = 0
        for j in range(90):
            for i in range(160):
                v = Vector((-1, (2 * (i + 0.5) / 160 - 1) * t, (1 - 2 * (j + 0.5) / 90) * t * 9 / 16))
                n += bvh.ray_cast(at, v.normalized())[0] is None
        out.append(n / 14400)
    return out


# --- Main -----------------------------------------------------------------------------------

VIEWS = {  # camera, size, collections hidden
    "pilot": ("Pilot ahead", (1920, 1080), ("pilot head and torso", "Rocks", "Bands cutter HUD")),
    "cutter": ("Cutter ahead", (1920, 1080), ("cutter head and torso", "Berth", "Bands pilot HUD")),
    "down": ("Pilot down", (1600, 900), ("pilot head and torso", "Rocks", "Bands cutter HUD")),
    "turned": ("Pilot to cutter", (1600, 900), ("pilot head and torso", "Berth", "Bands pilot HUD", "Bands cutter HUD")),
    "panels": ("Pilot at own panels", (1600, 900), ("pilot head and torso", "Berth", "Bands pilot HUD", "Bands cutter HUD")),
    "overview": ("Overview", (1920, 1248), ("Exterior", "Interior", "Glass", "Berth", "Rocks", "Bands pilot HUD", "Bands cutter HUD")),
    "plan": ("Plan", (1600, 1200), ("Exterior", "Interior", "Glass", "Berth", "Rocks", "Bands pilot HUD", "Bands cutter HUD")),
}


def main(out, args):
    draft = "--draft" in args
    cab.NAMES = (ME,)
    cab._items[ME] = []
    cab.greys()
    base = cab.shipped_shell()
    with cab.group(ME):
        bands()
    with cab.group(ME + " seats"):
        for s, s0 in SEATS.items():
            cab.seat(s, s0)
            cab.controllers(s, s0)
    hud = {}
    for s, make in (("pilot", pilot_hud), ("cutter", cutter_hud)):
        with cab.group(f"{ME} {s} HUD"):
            hud[s] = hud_angles(make())
    for s, s0 in SEATS.items():
        with cab.group(s + " figure"):
            cab.crew(s, s0)
    with cab.group("Rocks"):
        cab.world_outside()
        beam()
    with cab.group("Berth"):
        berth()
    with cab.group("Studio"):
        cab.studio()
    with cab.group("Cutaway"):
        cab.cutaway()
    with cab.group("Cameras"):
        cab.camera("Pilot ahead", cab.eye("pilot"))
        cab.camera("Cutter ahead", cab.eye("cutter"))
        cab.camera("Pilot down", cab.eye("pilot"), pitch=-35)
        cab.camera("Pilot to cutter", cab.eye("pilot"), yaw=72, pitch=-10)
        cab.camera("Pilot at own panels", cab.eye("pilot"), yaw=-76, pitch=-26)
        cab.camera("Overview", L(3.9, -5.6, 3.75), look=L(0.05, 0.62, 1.0), fov=36)
        cab.camera("Plan", L(0, 0.22, 12), look=L(0, 0.22, 0), ortho=7.6)
        bpy.data.objects["Plan"].rotation_euler = (0, 0, 0)
    bpy.context.view_layer.update()

    views = [a.removeprefix("--view=") for a in args if a.startswith("--view=")]
    if not views:
        for clash in cab.clashes():
            print("CLASH", *clash)
        data = cab.measure()
        data["hud"], data["screens"], data["side"] = hud, screen_angles(), side_glass()
        data["access"] = access()
        (out / "measure.json").write_text(json.dumps(data, indent=1))
    if "--measure" in args:
        return

    scene = bpy.data.scenes.new(ME)
    cab.setup(scene, draft)
    for name in ("Exterior", "Glass", "Interior", "pilot figure", "cutter figure", "Rocks", "Berth", "Studio", "Cutaway",
                 "Cameras", ME, ME + " seats", ME + " pilot HUD", ME + " cutter HUD"):
        scene.collection.children.link(bpy.data.collections[name])
    bpy.context.window.scene = scene
    bpy.data.scenes.remove(base)
    cams = {c.name: c for c in bpy.data.collections["Cameras"].objects}
    scale = 0.5 if draft else 1.0
    for key in views or VIEWS:
        cam, size, hide = VIEWS[key]
        hidden = [bpy.data.collections[n] for n in (*hide, *(() if key in ("overview", "plan") else ("Cutaway",)))]
        for col in hidden:
            col.hide_render = True
        scene.camera = cams[cam]
        scene.render.resolution_x, scene.render.resolution_y = (round(s * scale) for s in size)
        scene.render.filepath = str(out / f"bands-{key}.png")
        bpy.ops.render.render(write_still=True)
        for col in hidden:
            col.hide_render = False

    scene.render.resolution_x, scene.render.resolution_y = 1600, 1200
    dot = lambda p: tuple(world_to_camera_view(scene, cams["Plan"], p))[:2]
    marks = {
        "items": [{"name": i["name"], "kind": i["kind"], "quad": [dot(p) for p in i["corners"]]} for i in cab._items[ME]],
        "eyes": {s: dot(cab.eye(s)) for s in SEATS}, "metre": 1 / cams["Plan"].data.ortho_scale,
        "origin": dot(L(0, 0, 0)), "ahead": dot(L(0, 1, 0)),
    }
    (out / "marks.json").write_text(json.dumps(marks, indent=1))

    if "--save" in args:
        for name in ("Numeral01", "Numeral02", "Anchors", "Screens", "Controls", "Today (shipped seats and consoles)"):
            col = bpy.data.collections.get(name)
            if col:
                for ob in list(col.objects):
                    bpy.data.objects.remove(ob, do_unlink=True)
                bpy.data.collections.remove(col)
        # Open as the cutaway: the canopy's skin and glass are switched off in the viewport.
        for name in ("Exterior", "Interior", "Glass", "Rocks", "Berth"):
            bpy.data.collections[name].hide_viewport = True
        scene.camera = cams["Overview"]
        bpy.data.orphans_purge(do_recursive=True)
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:]
    folder = Path(next(a for a in argv if not a.startswith("--")))
    folder.mkdir(parents=True, exist_ok=True)
    main(folder, argv)
