"""Three blockout layouts for the Sidecar tug's cab interior: Brow, Spine and Cradle.

A concept round: massing and placement only, in flat greys with one orange
accent (what the crew's hands grab). The pressure shell, canopy glazing and
frames come straight from the shipped tug's own code (assets/tug/build.py), so
the sightlines are the game's. The shipped seats and consoles are left out.

The seated eye is 1.28 m above the deck, 0.17 m lower than the tug first
shipped with (1.45 m), and the seat is lowered with it. From there the
windscreen's top edge is as far above straight ahead as a low sill at its foot
is below, so the crosshair sits in the middle of the glass. Each layout also
has level lines parallel to the hull, which meet at the crosshair.

    Blender -b --factory-startup --python build.py -- [scratch folder] [--draft] [--cpu] [--only=Spine]
    python3 sheet.py [scratch folder]        (any Python with Pillow)

build.py saves cab-layouts.blend (one scene per layout) and writes the raw
renders and measurements to the scratch folder; sheet.py turns those into
renders/*.jpg and docs/design/concepts/cab-layouts.jpg.

Every position below is in cab coordinates, in metres:
  u  starboard of the cab's centreline     (seats at u = -0.95 and +0.95)
  d  forward of the seated eyes
  w  above the deck                        (seated eyes at w = 1.28)
"""

import importlib.util
import json
import sys
from contextlib import contextmanager
from math import acos, asin, atan2, cos, degrees, pi, radians, sin, tan
from pathlib import Path

sys.dont_write_bytecode = True

import bmesh
import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BLEND = HERE / "cab-layouts.blend"

spec = importlib.util.spec_from_file_location("tug", REPO / "assets/tug/build.py")
tug = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tug)

X0, DECK = tug.CABIN[0], tug.CABIN[1]
EYE_W = 1.28
DROP = 1.45 - EYE_W  # the seat and crew are drawn for the first eye height, then lowered
SEATS = {"pilot": -0.95, "cutter": 0.95}
NAMES = ("Brow", "Spine", "Cradle")

# The game's camera (client/src/render/view.ts, client/src/game/look.ts).
H_FOV, ASPECT = 100, 16 / 9
YAW_LIMIT, PITCH_DOWN, PITCH_UP = 130, 57, 69
REACH = 0.75
SHOULDER = (0.20, -0.11, 1.22 - DROP)  # outward from the seat's centre, d, w

# Greys: the shipped shell darker, the new furniture lighter, screens near black.
GREYS = {
    "Hull ceramic": "#8E9194", "Hull graphite": "#4A4E52", "Ceramic": "#8E9194", "Cream": "#7D8184",
    "Backing": "#5A5E62", "Gasket": "#34383B", "Deck": "#5C6063", "Slate": "#6F7377", "Livery": "#6F7377",
    "Titanium": "#6F7377", "Radiator ceramic": "#8E9194", "Woven footplate": "#666A6D", "Cabin liner": "#A4A7A8",
    "Plinth enamel": "#74787B", "Screen face": "#1B1E20", "Safety yellow": "#8E9194", "Windscreen": "#9AA3A8",
    "Hot": "#DADCDC", "Cool": "#7D8184", "Text": "#8E9194", "Marking dark": "#5A5E62", "Marking light": "#8E9194",
}
OURS = {
    "Console": "#C9CBCA", "Console shade": "#9C9FA0", "Seat": "#6C7073", "Seat pad": "#83878A",
    "Panel": "#4B5054", "Screen": "#0F1214", "Lamp": "#2A2E31", "Crew": "#E6E4DD", "Rock": "#8A8884",
    "Accent": "#EF5B27", "Label": "#E8EBEB",
}


def greys():
    for name, colour in GREYS.items():
        tug.PALETTE[name] = (colour, 0.75, 0.0)
    for name, colour in OURS.items():
        tug.PALETTE[name] = (colour, 0.75, 0.0)
    tug.EMISSION.clear()
    tug.EMISSION.update({"Hot": 0.6, "Label": 0.9})
    tug.DOUBLE_SIDED.add("Label")
    tug.GLASS_ALPHA = 0.05


def L(u, d, w):
    """Cab coordinates to the tug's Blender frame."""
    return Vector((X0 + u, tug.SEAT_Y + d, DECK + w))


def eye(seat):
    return L(SEATS[seat], 0, EYE_W)


def roof(d):
    """Height of the roof's inside face over the cab, above the deck."""
    return 2.05 + 0.3706 * (1.99 - d) - 0.07


# --- Massing helpers -------------------------------------------------------------------

_items = {name: [] for name in NAMES}  # every screen, panel and lamp strip
_labels = []


@contextmanager
def group(name, parent=None):
    if name not in bpy.data.collections:
        (parent or bpy.context.scene.collection).children.link(bpy.data.collections.new(name))
    with tug.part(name):
        yield


def hull(name, points, mat, bevel=0.02):
    """The convex hull of points in cab coordinates."""
    bm = bmesh.new()
    for p in points:
        bm.verts.new(L(*p))
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.delete(bm, geom=[g for g in set(out["geom_interior"] + out["geom_unused"])
                               if isinstance(g, bmesh.types.BMVert)], context="VERTS")
    bmesh.ops.dissolve_limit(bm, angle_limit=radians(1), verts=bm.verts, edges=bm.edges)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return tug._object(name, bm, mat, bevel)


def box(name, size, at, mat, bevel=0.02):
    return tug.box(name, size, L(*at), mat, bevel=bevel)


def ball(name, at, radii, mat):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=24, v_segments=16, radius=1)
    bmesh.ops.scale(bm, vec=Vector(radii), verts=bm.verts)
    bmesh.ops.translate(bm, vec=L(*at), verts=bm.verts)
    return tug._object(name, bm, mat, smooth=True)


def limb(name, ends, mat):
    """The hull of spheres: ends is [(point, radius), ...]."""
    bm = bmesh.new()
    for p, r in ends:
        ball_ = bmesh.ops.create_uvsphere(bm, u_segments=20, v_segments=12, radius=r)
        bmesh.ops.translate(bm, vec=L(*p), verts=ball_["verts"])
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.delete(bm, geom=[g for g in set(out["geom_interior"] + out["geom_unused"])
                               if isinstance(g, bmesh.types.BMVert)], context="VERTS")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = tug._object(name, bm, mat, smooth=True)
    tug._autosmooth(ob, 35)
    return ob


def ribbon(name, a, b, normal, mat, width=0.045, thick=0.016):
    a, b, n = L(*a), L(*b), Vector(normal).normalized()
    y = (b - a).normalized()
    x = y.cross(n).normalized()
    n = x.cross(y)
    return tug.box(name, (width, (b - a).length + 0.012, thick), (a + b) / 2, mat,
                   rot=Matrix((x, y, n)).transposed(), bevel=0.004)


def face(layout, name, kind, seats, centre, normal, up, w, h, text=None):
    """A flat screen, panel or lamp strip, with its label, noted for measuring."""
    c, n = L(*centre), Vector(normal).normalized()
    x = Vector(up).cross(n).normalized()
    u = n.cross(x)
    mat = {"key": "Screen", "panel": "Panel", "lamps": "Lamp"}[kind]
    ob = tug.panel(f"{layout} {name}", c + n * 0.006, n, u, w, h, 0.012, mat)
    front = c + n * 0.0125
    rot = Matrix((x, u, n)).transposed().to_4x4()
    if kind == "lamps":
        # Five lights (OPTICS, THERMAL, POWER, HULL, JETS) and the master, as blank cells.
        for i in range(6):
            tug.panel(f"{layout} {name} light", front + x * w * (i - 2.5) / 6.3, n, u, w / 7.4, h * 0.62, 0.006,
                      "Console shade")
    else:
        size = min(h * 0.30, w * 1.35 / max(len(line) for line in (text or name).split("\n")))
        body = (text or name)
        rows = body.count("\n") + 1
        ob_t = tug.label(f"{layout} {name} label", body, front + n * 0.002, size, mat="Label")
        ob_t.data.align_y = "CENTER"
        ob_t.data.space_line = 0.95
        ob_t.matrix_world = Matrix.Translation(front + n * 0.002) @ rot
        _labels.append((ob_t, w * 0.86, h * (0.34 if rows == 1 else 0.6)))
    corners = [c + n * 0.0125 + x * sx * w / 2 + u * sy * h / 2 for sx, sy in ((-1, 1), (1, 1), (1, -1), (-1, -1))]
    _items[layout].append({"name": name, "kind": kind, "seats": seats, "centre": front, "normal": n,
                           "corners": corners, "w": w, "h": h})
    return ob


def fit_labels():
    bpy.context.view_layer.update()
    for ob, w, h in _labels:
        size = ob.dimensions
        ob.data.size *= min(w / max(size.x, 1e-6), h / max(size.y, 1e-6), 1.0)


# --- Seats and crew ----------------------------------------------------------------------


def low(p):
    return (p[0], p[1], p[2] - DROP)


def seat(name, s0, armrests=(-1, 1)):
    """A seat with armrests and a hand controller on each; s0 is its centre."""
    box(name + " pedestal", (0.42, 0.46, 0.27), (s0, 0.0, 0.135), "Seat")
    box(name + " cushion", (0.54, 0.56, 0.145), low((s0, 0.02, 0.5125)), "Seat pad", 0.04)
    box(name + " back", (0.52, 0.12, 0.86), low((s0, -0.30, 0.96)), "Seat", 0.04)
    box(name + " headrest", (0.27, 0.10, 0.22), low((s0, -0.265, 1.48)), "Seat pad", 0.035)
    for side in armrests:
        box(name + " armrest", (0.10, 0.50, 0.05), low((s0 + side * 0.365, 0.04, 0.735)), "Seat pad", 0.02)
        box(name + " armrest bracket", (0.06, 0.12, 0.29), low((s0 + side * 0.30, -0.12, 0.59)), "Seat", 0.012)


def controllers(name, s0):
    for side in (-1, 1):
        u = s0 + side * 0.365
        tug.cyl(name + " controller base", 0.040, 0.04, L(*low((u, 0.235, 0.775))), (0, 0, 1), "Seat", bevel=0.006)
        tug.cyl(name + " controller stem", 0.015, 0.08, L(*low((u, 0.235, 0.82))), (0, 0, 1), "Seat")
        limb(name + " controller grip", [(low((u, 0.235, 0.85)), 0.022), (low((u, 0.245, 0.965)), 0.027)], "Accent")


def crew(name, s0):
    """A strapped-in figure, 0.87 m from cushion to eye. The parts the player's
    own eye sits inside go in a collection of their own."""
    parent = bpy.data.collections[name + " figure"]

    def bone(title, *ends):
        limb(title, [(low((s0 + p[0], p[1], p[2])), r) for p, r in ends], "Crew")

    with group(name + " head and torso", parent):
        ball("Head", low((s0, -0.085, 1.465)), (0.080, 0.100, 0.122), "Crew")
        bone("Neck", ((0, -0.11, 1.22), 0.055), ((0, -0.09, 1.38), 0.05))
        bone("Torso", *(((i * 0.085, -0.125, 0.70), 0.105) for i in (-1, 1)),
             *(((i * 0.125, -0.12, 1.12), 0.105) for i in (-1, 1)))
        for i in (-1, 1):
            path = [((i * 0.105, -0.235, 1.265), (0, 0.2, 1)), ((i * 0.105, -0.12, 1.238), (0, 0.3, 1)),
                    ((i * 0.095, -0.010, 1.13), (0, 1, 0.4)), ((i * 0.022, -0.004, 0.84), (0, 1, 0))]
            for (a, na), (b, nb) in zip(path, path[1:]):
                ribbon("Harness", low((s0 + a[0], *a[1:])), low((s0 + b[0], *b[1:])), Vector(na) + Vector(nb), "Accent")
            ribbon("Harness", low((s0 + i * 0.20, -0.10, 0.735)), low((s0 + i * 0.03, 0.0, 0.80)), (i * 0.5, 1, 0.5),
                   "Accent")
        box("Harness buckle", (0.075, 0.025, 0.075), low((s0, 0.0, 0.815)), "Accent", 0.012)
    with group(name + " limbs", parent):
        for i in (-1, 1):
            bone("Upper arm", ((i * 0.20, -0.11, 1.18), 0.060), ((i * 0.335, -0.07, 0.855), 0.046))
            bone("Forearm", ((i * 0.335, -0.07, 0.845), 0.046), ((i * 0.365, 0.17, 0.865), 0.034))
            bone("Hand", ((i * 0.365, 0.19, 0.88), 0.040), ((i * 0.365, 0.24, 0.895), 0.046))
            bone("Thigh", ((i * 0.095, -0.08, 0.675), 0.085), ((i * 0.12, 0.42, 0.665), 0.066))
            bone("Shin", ((i * 0.12, 0.43, 0.65), 0.060), ((i * 0.12, 0.69, 0.285), 0.045))
            box("Boot", (0.10, 0.27, 0.09), (s0 + i * 0.12, 0.74, 0.047), "Crew", 0.025)


# --- Shared by the layouts: the sill and the level rails -----------------------------------------


def chin_sill():
    """A low sill across the windscreen's foot. Its top edge is as far below straight
    ahead (19°) as the windscreen's top edge is above."""
    tug.prism("Chin sill", [tuple(L(0, d, w)[1:]) for d, w in (
        (2.06, 0.0), (2.06, 0.40), (2.10, 0.455), (2.34, 0.455), (2.42, 0.10), (2.44, 0.0))], "x",
              X0 - 1.52, X0 + 1.58, "Console", bevel=0.02)


def level_rail(name, u, w, d0, d1, size=0.06):
    """A rail parallel to the hull's axis: perspective takes it to the crosshair."""
    tug.span(name, L(u - size / 2, d0, w - size / 2), L(u + size / 2, d1, w + size / 2), "Console", 0.012)


def overhead_rails(d1, inner=None):
    """Level rails under the roof. With `inner`, a second pair makes each seat's rails
    symmetrical about its crosshair (0.43-0.47 m either side of the eye)."""
    for i in (-1, 1):
        for u, end in ((1.38, d1), (0.48, inner)):
            if end is None:
                continue
            level_rail("Overhead rail", i * u, 1.94, -0.84, end)
            for d in (-0.74, 0.45):
                tug.rod("Overhead rail hanger", L(i * u, d, 1.95), L(i * u, d, roof(d) + 0.02), 0.018, "Console shade")


def side_rails(d0=-1.05):
    """Level side rails inside the glass, from d0 forward. Aft of the knees they'd
    block an outboard way out of the seat, so Spine's start ahead of it."""
    for i in (-1, 1):
        u, w = i * 1.62, 1.02
        level_rail("Side rail", u, w, d0, 2.12)
        tug.rod("Side rail stanchion", L(u, max(d0 + 0.06, 0.62), 0.0), L(u, max(d0 + 0.06, 0.62), w), 0.022, "Console shade")
        if d0 < -1:
            tug.rod("Side rail bracket", L(u, -1.02, w), L(i * 2.02, -1.02, w), 0.018, "Console shade")
        tug.rod("Side rail bracket", L(u, 2.10, w), L(i * 1.70 + 0.03, 2.24, w), 0.018, "Console shade")


# --- Layout 1: Brow. Everything hangs from the roof, above the glass. ----------------------------


def brow():
    me = "Brow"
    chin_sill()
    overhead_rails(1.38)
    side_rails()
    # The brow's face is square to the seated eyes, in the band of roof above the windscreen.
    c = Vector((0, 1.345, 1.945))
    n = Vector((0, -c.y, EYE_W - c.z)).normalized()
    t = Vector((0, n.z, -n.y))  # up the face
    at = lambda s: c + t * s
    lip, crown = at(-0.222), at(0.190)
    tug.prism("Brow housing", [tuple(L(0, d, w)[1:]) for d, w in (
        (lip.y, lip.z), (crown.y, crown.z), (crown.y, roof(crown.y) + 0.02), (1.90, roof(1.90) + 0.02),
        (1.90, 1.925))], "x", X0 - 1.42, X0 + 1.46, "Console", bevel=0.02)

    def on(u, s):
        p = at(s)
        return (u, p.y, p.z)

    up = tuple(t)
    face(me, "FLIGHT", "key", ("pilot",), on(-0.95, 0.005), n, up, 0.58, 0.34)
    face(me, "DOCK / DECK CAM", "key", ("pilot",), on(-0.36, 0.005), n, up, 0.56, 0.34, "DOCK /\nDECK CAM")
    face(me, "HEAD / DECK CAM", "key", ("cutter",), on(0.95, 0.005), n, up, 0.68, 0.34, "HEAD /\nDECK CAM")
    face(me, "KERF", "key", ("cutter",), on(0.355, 0.005), n, up, 0.47, 0.34)
    for seat_name, s0 in SEATS.items():
        face(me, "WARNING LIGHTS " + seat_name, "lamps", (seat_name,), on(s0, -0.194), n, up, 0.60, 0.038)

    # One overhead block between the seats: the shared maintenance panels.
    tilt = radians(36)
    c2 = Vector((0, 0.38, 2.10))
    n2 = Vector((0, -sin(tilt), -cos(tilt)))
    t2 = Vector((0, -cos(tilt), sin(tilt)))
    front, aft = c2 - t2 * 0.35, c2 + t2 * 0.35
    tug.prism("Overhead block", [tuple(L(0, d, w)[1:]) for d, w in (
        (front.y, front.z), (aft.y, aft.z), (aft.y, roof(aft.y) + 0.02), (front.y + 0.06, roof(front.y + 0.06) + 0.02),
        (front.y + 0.06, front.z + 0.03))], "x", X0 - 0.55, X0 + 0.55, "Console", bevel=0.02)
    tug.span("Overhead tie to the brow", L(-0.17, 0.60, 2.14), L(0.17, 1.45, 2.22), "Console shade", 0.02)
    both = ("pilot", "cutter")

    def over(u, s):
        p = c2 + t2 * s
        return (u, p.y, p.z)

    face(me, "PRESSURE", "panel", both, over(-0.35, -0.17), n2, t2, 0.33, 0.30)
    face(me, "OPTICS", "panel", both, over(0.0, -0.17), n2, t2, 0.33, 0.30)
    face(me, "JETS", "panel", both, over(0.35, -0.17), n2, t2, 0.33, 0.30)
    face(me, "BUS", "panel", both, over(-0.265, 0.165), n2, t2, 0.50, 0.30)
    face(me, "COOLANT", "panel", both, over(0.265, 0.165), n2, t2, 0.50, 0.30)


# --- Layout 2: Spine. One shared island down the middle. -------------------------------------


def spine():
    me = "Spine"
    chin_sill()
    overhead_rails(1.90, inner=1.90)
    side_rails(0.80)
    top = 0.80
    outline = [(-0.17, 0.0), (0.17, 0.0), (0.17, 0.10), (0.27, 0.20), (0.27, top), (-0.27, top), (-0.27, 0.20),
               (-0.17, 0.10)]
    tug.prism("Spine island", [(X0 + u, DECK + w) for u, w in outline], "y", tug.SEAT_Y - 0.62, tug.SEAT_Y + 0.70,
              "Console", bevel=0.02)
    hull("Spine neck", [(i * u, d, w) for i in (-1, 1) for u, d, w in (
        (0.17, 0.66, 0.0), (0.17, 1.50, 0.0), (0.25, 0.66, 0.20), (0.25, 1.50, 0.20), (0.25, 0.66, 0.50),
        (0.25, 1.50, 0.54))], "Console shade")

    # The head: a facet turned to the pilot, one to the cutter, and a nose between them for both.
    # Its top edge is 17-18° below straight ahead.
    bottom, height, lean = 0.520, 0.315, 0.138
    a = Vector((0.23, 1.12))
    along = Vector((cos(radians(17)), sin(radians(17))))
    away = Vector((-along.y, along.x))  # level, from the cutter's seat
    b = a + along * 0.965
    a2, b2 = a + away * lean, b + away * lean
    a2 = Vector((a2.x, a.y + lean * 0.96))
    crest = bottom + height
    hull("Spine head", [(i * p.x, p.y, w) for i in (-1, 1) for p, w in (
        (a, bottom), (b, bottom), (a2, crest), (b2, crest), (Vector((1.02, 1.66)), bottom + 0.08),
        (Vector((1.02, 1.66)), crest - 0.12))], "Console")

    rise = Vector((away.x * lean, away.y * lean, height))
    up = rise.normalized()
    level = Vector((along.x, along.y, 0))
    n = level.cross(up).normalized()
    if n.y > 0:
        n = -n
    mid = Vector((a.x, a.y, bottom)) + rise * 0.5

    def on(i, s):
        p = mid + level * s
        return (i * p.x, p.y, p.z)

    def side(v, i):
        return (i * v.x, v.y, v.z)

    face(me, "FLIGHT", "key", ("pilot",), on(-1, 0.705), side(n, -1), side(up, -1), 0.48, 0.30)
    face(me, "DOCK / DECK CAM", "key", ("pilot",), on(-1, 0.225), side(n, -1), side(up, -1), 0.44, 0.30, "DOCK /\nDECK CAM")
    face(me, "HEAD / DECK CAM", "key", ("cutter",), on(1, 0.645), side(n, 1), side(up, 1), 0.60, 0.30, "HEAD /\nDECK CAM")
    face(me, "KERF", "key", ("cutter",), on(1, 0.165), side(n, 1), side(up, 1), 0.32, 0.30)

    both = ("pilot", "cutter")
    slope = Vector((0, lean * 0.96, height)).normalized()
    nose = Vector((0, -slope.z, slope.y))
    face(me, "JETS", "panel", both, (0, a.y + lean * 0.96 * 0.5, bottom + height * 0.5), nose, slope, 0.32, 0.28)
    for name, d in (("OPTICS", 0.52), ("BUS", 0.20), ("PRESSURE", -0.12), ("COOLANT", -0.44)):
        face(me, name, "panel", both, (0, d, top), (0, 0, 1), (0, 1, 0), 0.46, 0.29)

    # One set of warning lights for both, on the header over the centre mullion.
    hull("Header lamp housing", [(i * 0.40, d, w) for i in (-1, 1) for d, w in (
        (1.63, 1.875), (1.60, 1.99), (1.90, 1.96), (1.60, roof(1.60) + 0.02), (1.90, roof(1.90) + 0.02))], "Console")
    nl = Vector((0, -0.115, -0.03)).normalized()
    ul = Vector((0, -0.03, 0.115)).normalized()
    face(me, "WARNING LIGHTS", "lamps", both, (0, 1.6145, 1.9325), nl, ul, 0.74, 0.085)


# --- Layout 3: Cradle. Each seat is wrapped in its own complete station. -------------------------


def cradle():
    me = "Cradle"
    chin_sill()
    overhead_rails(1.90, inner=1.90)
    for seat_name, s0 in SEATS.items():
        out = 1 if s0 > 0 else -1  # outboard
        own = (seat_name,)

        def shell(name, profile, d0, d1):
            tug.prism(f"{seat_name} {name}", [(X0 + s0 + out * o, DECK + w) for o, w in profile], "y",
                      tug.SEAT_Y + d0, tug.SEAT_Y + d1, "Console", bevel=0.015)

        # Each console's outer lip is level and parallel to the hull, 0.3-0.4 m below the eye.
        shell("outboard console", [(0.31, 0.23), (0.31, 0.59), (0.43, 0.59), (0.455, 0.61), (0.78, 0.81), (0.79, 1.00),
                                   (0.85, 1.00), (0.85, 0.28), (0.68, 0.0), (0.46, 0.0)], -0.46, 0.62)
        shell("outboard sill", [(0.79, 0.93), (0.79, 1.00), (0.85, 1.00), (0.85, 0.93)], 0.60, 1.30)
        shell("inboard console", [(-0.31, 0.23), (-0.31, 0.59), (-0.43, 0.59), (-0.455, 0.61), (-0.635, 0.775),
                                  (-0.645, 0.90), (-0.695, 0.90), (-0.695, 0.28), (-0.60, 0.0), (-0.46, 0.0)], -0.22, 0.62)
        # Outboard: three panels. Inboard: two.
        up_o = Vector((out * 0.325, 0, 0.20)).normalized()
        n_o = Vector((-out * 0.20, 0, 0.325)).normalized()
        for name, d in (("COOLANT", -0.29), ("BUS", 0.02), ("PRESSURE", 0.33)):
            face(me, f"{name} {seat_name}", "panel", own, (s0 + out * 0.6175, d, 0.71), n_o, up_o, 0.29, 0.34, name)
        up_i = Vector((-out * 0.18, 0, 0.165)).normalized()
        n_i = Vector((out * 0.165, 0, 0.18)).normalized()
        for name, d in (("JETS", -0.03), ("OPTICS", 0.31)):
            face(me, f"{name} {seat_name}", "panel", own, (s0 - out * 0.545, d, 0.6925), n_i, up_i, 0.32, 0.215, name)

        # Two wing displays on arms rising from the consoles, over the canopy's own posts.
        for side in (1, -1):
            i = out * side
            c = Vector((s0 + i * 0.372, 0.615, EYE_W - 0.175))
            n = (Vector((s0, 0, EYE_W)) - c).normalized()
            x = Vector((0, 0, 1)).cross(n).normalized()
            u = n.cross(x)
            w, h = 0.42, 0.25
            back = c - n * 0.055
            hull(f"{seat_name} wing", [tuple(p + x * sx * (w / 2 + m) + u * sz * (h / 2 + m))
                                       for p, m in ((c - n * 0.002, 0.014), (back, -0.03)) for sx in (-1, 1) for sz in (-1, 1)],
                 "Console", 0.008)
            near, far, rest = (0.60, 0.78, 0.80) if side == 1 else (0.48, 0.64, 0.76)
            hull(f"{seat_name} wing arm",
                 [(s0 + i * o, d, wz) for o in (near, far) for d, wz in ((0.51, 0.62), (0.61, 0.62), (0.61, rest))]
                 + [tuple(back + n * 0.012 + x * (i * 0.13 + dx) + u * dz) for dx in (-0.05, 0.05) for dz in (-0.09, 0.03)],
                 "Console shade", 0.01)
            if seat_name == "pilot":
                key = ("DOCK / DECK CAM", "DOCK /\nDECK CAM") if side == 1 else ("FLIGHT", "FLIGHT")
            else:
                key = ("HEAD / DECK CAM", "HEAD /\nDECK CAM") if side == 1 else ("KERF", "KERF")
            face(me, key[0], "key", own, tuple(c), n, u, w, h, key[1])

        # A thin bar joins the wings below the crosshair and carries the warning lights.
        p = Vector((s0, 0.655, EYE_W - 0.262))
        m = (Vector((s0, 0, EYE_W)) - p).normalized()
        u = m.cross(Vector((1, 0, 0)))
        hull(f"{seat_name} lamp bar", [tuple(p + Vector((sx * 0.225, 0, 0)) + u * dz - m * dn) for sx in (-1, 1)
                                       for dz in (-0.026, 0.024) for dn in (0.0, 0.035)], "Console", 0.005)
        face(me, "WARNING LIGHTS " + seat_name, "lamps", own, tuple(p), m, u, 0.37, 0.036)


# --- The scene -------------------------------------------------------------------------------


def rock(name, at, radius, seed):
    from mathutils import noise
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1)
    for v in bm.verts:
        p = v.co * 1.3 + Vector((seed, 0, 0))
        v.co *= radius * (1 + 0.30 * noise.noise(p) + 0.12 * noise.noise(p * 2.7))
    bmesh.ops.translate(bm, vec=Vector(at), verts=bm.verts)
    return tug._object(name, bm, "Rock")


def world_outside():
    """The same work ahead of every layout: a rock face at 45 m on the cutting
    head's axis, a freed block close in to starboard, and distant rocks."""
    x, y, z = tug.LASER
    rock("Rock at the cutting distance", (x, y + 58, z), 13, 3)
    rock("Freed block", (x + 7.0, y + 14, z - 0.6), 1.6, 8)
    rock("Far rock", (x - 55, y + 120, z + 12), 10, 21)
    rock("Far rock", (x + 85, y + 130, z - 22), 16, 34)


def studio():
    data = bpy.data.lights.new("Sun", "SUN")
    data.energy, data.angle = 2.6, radians(3)
    sun = bpy.data.objects.new("Sun", data)
    tug._link(sun)
    sun.rotation_euler = Vector((-5, -13, 15)).to_track_quat("Z", "Y").to_euler()
    for name, at, to, power, size in (("Cabin light", (0, -0.75, 2.62), (0, 0.2, 0.8), 75, 1.3),):
        data = bpy.data.lights.new(name, "AREA")
        data.energy, data.size = power, size
        ob = bpy.data.objects.new(name, data)
        tug._link(ob)
        ob.location = L(*at)
        ob.rotation_euler = (ob.location - L(*to)).to_track_quat("Z", "Y").to_euler()


def camera(name, at, look=None, yaw=0.0, pitch=0.0, fov=None, ortho=None):
    data = bpy.data.cameras.new(name)
    ob = bpy.data.objects.new(name, data)
    tug._link(ob)
    ob.location = at
    data.sensor_fit = "HORIZONTAL"
    data.clip_start, data.clip_end = 0.02, 2000
    if ortho:
        data.type, data.ortho_scale = "ORTHO", ortho
    else:
        data.angle = radians(fov or H_FOV)
    if look is not None:
        ob.rotation_euler = (Vector(at) - Vector(look)).to_track_quat("Z", "Y").to_euler()
    else:
        ob.rotation_euler = (pi / 2 + radians(pitch), 0, -radians(yaw))
    return ob


def shipped_shell():
    """The shipped crew module and hull, less the parts these layouts replace."""
    scene = tug.build()
    replaced = ("PILOT ", "CUTTER ", "MFD softkey", "OPTICS ", "Optics cartridge", "Slide release")
    interior = bpy.data.collections["Interior"]
    old = [ob for ob in interior.objects if ob.name.startswith(replaced)]
    # The optics rack's handrail brackets share a name with every other bracket.
    old += [ob for ob in interior.objects if ob.name.startswith("Handrail bracket")
            and abs(ob.location.y - 4.04) < 0.6 and ob.location.x > X0 and ob.location.z < 0.6]
    today = bpy.data.collections.new("Today (shipped seats and consoles)")
    scene.collection.children.link(today)
    for ob in old:
        interior.objects.unlink(ob)
        today.objects.link(ob)
    for name in ("Numeral01", "Numeral02"):
        bpy.data.collections[name].hide_render = True
    # Lettering and floor traces are trim; this round is massing only.
    for ob in list(interior.objects):
        if ob.type == "FONT" or ob.name.startswith("Floor guide"):
            bpy.data.objects.remove(ob, do_unlink=True)
    return scene


def cutaway():
    """The cab forward of its bulkhead, without its roof and glass, for the overview and plan."""
    keep = {
        "Exterior": ("Canopy sill", "Glazing spar", "Windscreen frame", "Windscreen centre mullion", "Lower windscreen"),
        "Interior": ("Non-slip deck", "Tapered cockpit deck", "Pressure hatch threshold", "Hatch jamb"),
    }
    graph = bpy.context.evaluated_depsgraph_get()
    for name, starts in keep.items():
        for ob in list(bpy.data.collections[name].objects):
            if not ob.name.startswith(starts):
                continue
            mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(graph), depsgraph=graph)
            mesh.transform(ob.matrix_world)
            bm = bmesh.new()
            bm.from_mesh(mesh)
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 2.2, 0),
                                   plane_no=(0, -1, 0), clear_outer=True)
            if ob.name.startswith("Hatch jamb"):  # knee-high stubs, to show the doorway
                bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, DECK + 0.35),
                                       plane_no=(0, 0, 1), clear_outer=True)
            bm.to_mesh(mesh)
            bm.free()
            if mesh.polygons:
                tug._link(bpy.data.objects.new("Cutaway " + ob.name, mesh))
            else:
                bpy.data.meshes.remove(mesh)


# --- Measuring ---------------------------------------------------------------------------------


def tree(collections, graph):
    verts, faces, owner = [], [], []
    for name in collections:
        for ob in bpy.data.collections[name].all_objects:
            if ob.type != "MESH":
                continue
            ev = ob.evaluated_get(graph)
            mesh = ev.to_mesh()
            base = len(verts)
            verts += [ob.matrix_world @ v.co for v in mesh.vertices]
            for p in mesh.polygons:
                faces.append([base + i for i in p.vertices])
                owner.append(ob.name)
            ev.to_mesh_clear()
    return BVHTree.FromPolygons(verts, faces), owner


def angles(from_, to):
    v = to - from_
    return degrees(atan2(v.x, v.y)), degrees(asin(v.z / v.length)), v.length


def between(a, b):
    return degrees(acos(max(-1, min(1, a.normalized().dot(b.normalized())))))


def in_frame(v):
    t = tan(radians(H_FOV / 2))
    return v.y > 0 and abs(v.x / v.y) <= t and abs(v.z / v.y) <= t / ASPECT


def clear_share(bvh, at, step=240):
    """Share of the forward frame that looks out into space, and of its middle
    (within 20° of the nose either way and 12° up or down)."""
    t = tan(radians(H_FOV / 2))
    rows = round(step / ASPECT)
    clear = middle = middle_clear = 0
    for j in range(rows):
        for i in range(step):
            v = Vector(((2 * (i + 0.5) / step - 1) * t, 1, (1 - 2 * (j + 0.5) / rows) * t / ASPECT))
            open_ = bvh.ray_cast(at, v.normalized())[0] is None
            clear += open_
            if abs(v.x) < tan(radians(20)) and abs(v.z) < tan(radians(12)):
                middle += 1
                middle_clear += open_
    return clear / (rows * step), middle_clear / middle


def clear_angles(bvh, at, azimuths=(-10, -5, 0, 5, 10)):
    """Degrees of clear glass above and below straight ahead: at azimuth 0, and the
    average over 10° either side."""
    def run(azimuth, sign):
        angle = 0.0
        while angle < 60:
            a, e = radians(azimuth), radians(sign * angle)
            v = Vector((sin(a) * cos(e), cos(a) * cos(e), sin(e)))
            if bvh.ray_cast(at, v)[0] is not None:
                break
            angle += 0.1
        return angle

    up, down = ([run(a, sign) for a in azimuths] for sign in (1, -1))
    mid = azimuths.index(0)
    return {"up": up[mid], "down": down[mid], "mean_up": sum(up) / len(up), "mean_down": sum(down) / len(down)}


def measure_item(item, bvh, seat_name):
    at = eye(seat_name)
    tl, tr, br, bl = item["corners"]
    yaw, pitch, dist = angles(at, item["centre"])
    seen = framed = reached = total = 0
    s0 = SEATS[seat_name]
    shoulders = [L(s0 + i * SHOULDER[0], *SHOULDER[1:]) for i in (-1, 1)]
    for i in range(11):
        for j in range(7):
            a, b = (i + 0.5) / 11, (j + 0.5) / 7
            p = tl.lerp(tr, a).lerp(bl.lerp(br, a), b) + item["normal"] * 0.012
            v = p - at
            hit = bvh.ray_cast(at, v.normalized(), v.length - 0.004)
            visible = hit[0] is None and item["normal"].dot(-v) > 0
            total += 1
            seen += visible
            framed += visible and in_frame(v)
            reached += min((p - s).length for s in shoulders) <= REACH
    return {
        "yaw": yaw, "pitch": pitch, "distance": dist,
        "width": between(tl.lerp(bl, 0.5) - at, tr.lerp(br, 0.5) - at),
        "height": between(tl.lerp(tr, 0.5) - at, bl.lerp(br, 0.5) - at),
        "slant": degrees(acos(max(-1, min(1, item["normal"].dot((at - item["centre"]).normalized()))))),
        "seen": seen / total, "framed": framed / total, "reached": reached / total,
        "reach": min((item["centre"] - s).length for s in shoulders),
        "turnable": abs(yaw) <= YAW_LIMIT and -PITCH_DOWN <= pitch <= PITCH_UP,
    }


def measure():
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    shell = ["Exterior", "Interior"]
    crews = {s: [f"{s} {part}" for part in ("head and torso", "limbs")] for s in SEATS}
    out = {"baseline": {}, "baseline_angles": {}, "layouts": {}}
    bare, _ = tree(shell, graph)
    for s in SEATS:
        out["baseline"][s] = clear_share(bare, eye(s))
        out["baseline_angles"][s] = clear_angles(bare, eye(s))
    for layout in NAMES:
        result = {"clear": {}, "angles": {}, "items": []}
        for s in SEATS:
            other = "cutter" if s == "pilot" else "pilot"
            bvh, _ = tree(shell + [layout, layout + " seats"] + crews[other], graph)
            result["clear"][s] = clear_share(bvh, eye(s))
            result["angles"][s] = clear_angles(bvh, eye(s))
            for item in _items[layout]:
                result["items"].append({"name": item["name"], "kind": item["kind"], "for": item["seats"], "seat": s,
                                        "w": item["w"], "h": item["h"], **measure_item(item, bvh, s)})
        out["layouts"][layout] = result
    return out


def clashes():
    """Parts of a layout that cut through a figure, a seat or the canopy's glass and frames."""
    graph = bpy.context.evaluated_depsgraph_get()
    found = []
    crew_names = [f"{s} figure" for s in SEATS]
    for layout in NAMES:
        mine, own = tree([layout], graph)
        for others in (crew_names, [layout + " seats"], ["Glass"]):
            theirs, own2 = tree(others, graph)
            pairs = {(own[a].split(".")[0], own2[b].split(".")[0]) for a, b in mine.overlap(theirs)}
            found += [(layout, *p) for p in sorted(pairs)]
        seats, own3 = tree([layout + " seats"], graph)
        body, own4 = tree(crew_names, graph)
        found += [(layout, *p) for p in sorted({(own3[a].split(".")[0], own4[b].split(".")[0]) for a, b in seats.overlap(body)})]
    return found


# --- Rendering ---------------------------------------------------------------------------------


def setup(scene, draft):
    scene.unit_settings.system = "METRIC"
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    try:
        if "--cpu" in sys.argv:  # the first run on a new Blender compiles its GPU kernels for some minutes
            raise TypeError
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for device in prefs.devices:
            device.use = True
        scene.cycles.device = "GPU"
    except TypeError:
        pass
    scene.cycles.samples = 24 if draft else 40
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.35
    world = bpy.data.worlds.get("Studio") or bpy.data.worlds.new("Studio")
    world.use_nodes = True
    node = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    node.inputs["Color"].default_value = (0.62, 0.66, 0.72, 1)
    node.inputs["Strength"].default_value = 0.42
    scene.world = world
    scene.render.image_settings.file_format = "PNG"


def render_all(out, draft):
    only = [a.removeprefix("--only=") for a in sys.argv if a.startswith("--only=")]
    marks = json.loads((out / "marks.json").read_text()) if only else {}
    scale = 0.5 if draft else 1.0
    for layout in only or NAMES:
        scene = bpy.data.scenes[layout]
        bpy.context.window.scene = scene
        cams = {c.name.split(".")[0]: c for c in bpy.data.collections["Cameras"].objects}

        def shoot(key, cam, size, hide):
            hidden = [bpy.data.collections[n] for n in hide]
            for col in hidden:
                col.hide_render = True
            scene.camera = cams[cam]
            scene.render.resolution_x, scene.render.resolution_y = (round(s * scale) for s in size)
            scene.render.resolution_percentage = 100
            scene.render.filepath = str(out / f"{layout.lower()}-{key}.png")
            bpy.ops.render.render(write_still=True)
            for col in hidden:
                col.hide_render = False

        inside = ["Cutaway"]
        wide = (1600, 900)
        shoot("pilot", "Pilot ahead", wide, inside + ["pilot head and torso"])
        shoot("cutter", "Cutter ahead", wide, inside + ["cutter head and torso"])
        shoot("down", "Pilot down", wide, inside + ["pilot head and torso"])
        shoot("turned", "Pilot to cutter", wide, inside + ["pilot head and torso"])
        shoot("panels", f"Pilot at the panels, {layout}", wide, inside + ["pilot head and torso"])
        outside = ["Exterior", "Interior", "Glass", "Outside"]
        shoot("overview", "Overview", (1600, 1040), outside)
        shoot("plan", "Plan", (1600, 1200), outside)
        scene.render.resolution_x, scene.render.resolution_y = 1600, 1200
        plan = cams["Plan"]
        dot = lambda p: tuple(world_to_camera_view(scene, plan, p))[:2]
        marks[layout] = {
            "items": [{"name": i["name"], "kind": i["kind"], "quad": [dot(p) for p in i["corners"]]} for i in _items[layout]],
            "eyes": {s: dot(eye(s)) for s in SEATS},
            "shoulders": {s: [dot(L(SEATS[s] + i * SHOULDER[0], *SHOULDER[1:])) for i in (-1, 1)] for s in SEATS},
            "metre": 1 / plan.data.ortho_scale,
            "aft": [dot(L(*p)) for p in {
                "Brow": [(0, 0.45, 0), (0, -2.25, 0)],
                "Spine": [(1.62, 0.30, 0), (1.62, -0.55, 0), (0.0, -1.25, 0), (0, -2.25, 0)],
                "Cradle": [(0, 0.45, 0), (0, -2.25, 0)]}[layout]],
        }
    (out / "marks.json").write_text(json.dumps(marks, indent=1))


def main(out, draft, measure_only=False):
    greys()
    base = shipped_shell()
    for layout, make in zip(NAMES, (brow, spine, cradle)):
        with group(layout):
            make()
        with group(layout + " seats"):
            for s, s0 in SEATS.items():
                seat(s, s0, armrests=() if layout == "Cradle" else (-1, 1))
                controllers(s, s0)
    fit_labels()
    for s, s0 in SEATS.items():
        with group(s + " figure"):
            crew(s, s0)
    with group("Outside"):
        world_outside()
    with group("Studio"):
        studio()
    with group("Cutaway"):
        cutaway()
    with group("Cameras"):
        camera("Pilot ahead", eye("pilot"))
        camera("Cutter ahead", eye("cutter"))
        camera("Pilot down", eye("pilot"), pitch=-35)
        camera("Pilot to cutter", eye("pilot"), yaw=72, pitch=-10)
        for layout, yaw, pitch in (("Brow", 62, 36), ("Spine", 82, -24), ("Cradle", -80, -36)):
            camera(f"Pilot at the panels, {layout}", eye("pilot"), yaw=yaw, pitch=pitch)
        camera("Overview", L(3.9, -5.6, 3.75), look=L(0.05, 0.62, 1.0), fov=36)
        camera("Plan", L(0, 0.22, 12), look=L(0, 0.22, 0), ortho=7.6)
        bpy.data.objects["Plan"].rotation_euler = (0, 0, 0)
    bpy.context.view_layer.update()

    for clash in clashes():
        print("CLASH", *clash)
    if out:
        data = measure()
        (out / "measure.json").write_text(json.dumps(data, indent=1))
    if measure_only:
        return

    # One scene per layout; the shell, crew, light and cameras are shared.
    shared = ["Exterior", "Glass", "Interior", "pilot figure", "cutter figure", "Outside", "Studio", "Cutaway", "Cameras"]
    for layout in NAMES:
        scene = bpy.data.scenes.new(layout)
        setup(scene, draft)
        for name in shared + [layout, layout + " seats"]:
            scene.collection.children.link(bpy.data.collections[name])
        scene.camera = bpy.data.objects["Overview"]
    bpy.context.window.scene = bpy.data.scenes[NAMES[0]]
    bpy.data.scenes.remove(base)
    for name in ("Numeral01", "Numeral02", "Anchors", "Cutters"):
        col = bpy.data.collections.get(name)
        if col and name != "Cutters":
            for ob in list(col.objects):
                bpy.data.objects.remove(ob, do_unlink=True)
            bpy.data.collections.remove(col)
    # Open as the cutaway: the canopy's skin and glass are switched off in the viewport.
    if out:
        render_all(out, draft)
    for name in ("Exterior", "Interior", "Glass", "Outside"):
        bpy.data.collections[name].hide_viewport = True
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    folder = next((Path(a) for a in args if not a.startswith("--")), None)
    if folder:
        folder.mkdir(parents=True, exist_ok=True)
    main(folder, "--draft" in args, "--measure" in args)
