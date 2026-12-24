"""The tug's crew: one seated crew member, as the game model.

The figure sits in the tug's own seats (assets/tug/build.py), strapped in, with
the hands on the hand controllers and the boots on the foot treads. Everyone
aboard wears the same flight suit and helmet, so one figure stands for any of
the crew.

- `Crew · Body`, `Crew · Head`, `Crew · Left arm` and `Crew · Right arm` make up
  the figure. The head's origin is its pivot in the neck, and each arm's is its
  shoulder, so the client can turn them.
- `Crew low` is the whole figure in one mesh, for the other tug.

Blender frame: metres, nose +Y, up +Z, starboard +X, with the origin at the
seated eye point (the tug's `EyePilot` and `EyeCutter`). The glTF exporter turns
this into three.js's nose -Z, up +Y.

Headless:
    Blender -b --factory-startup --python-exit-code 1 --python assets/crew/build.py
Saves assets/crew/crew.blend and exports client/public/models/crew.glb. The
build stops if the figure cuts into anything of the seat but its padding, comes
off the grips, the treads, the armrests or the cushion, has a loose part, or is
over budget. It measures how far the head can tilt at each turn, and exports
that with `Crew · Head`.

The figure takes its flat colours from its vertices and has one material, plus a
glossy one for the visor. So each node is one draw, and the head two.
"""

from importlib.util import module_from_spec, spec_from_file_location
import json
from math import cos, pi, radians, sin
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
BLEND = HERE / "crew.blend"
GLB = REPO / "client" / "public" / "models" / "crew.glb"

_spec = spec_from_file_location("tug", REPO / "assets" / "tug" / "build.py")
tug = module_from_spec(_spec)
_spec.loader.exec_module(tug)

# sRGB. The suit is light so the figure stands out from the dark cab.
COLOURS = {
    "Suit": "#9DABAF",
    "Suit panel": "#55636B",
    "Strap": tug.PALETTE["Cream"][0],  # the webbing of the seat's own harness
    "Metal": "#9A9C98",
    "Buckle": "#EF5B27",
    "Glove": "#7C878A",
    "Boot": "#454E53",
    "Helmet": "#E2DFD6",
    "Trim": "#30373C",
    "Well": "#12171B",  # the dark inside the collar, seen while the head is hidden
    "Visor": "#141D24",
    "Skin": "#A9775A",
}
ROUGHNESS = {"Crew": 0.72, "Crew visor": 0.16}
VISOR_DOWN = True  # over the eyes; raised, it shows a face with no eyes in it
BUDGET = {"figure": 7000, "low": 900}  # triangles
NODES = ("Crew · Body", "Crew · Head", "Crew · Left arm", "Crew · Right arm")
LOW = "Crew low"
NECK = Vector((0, -0.095, -0.135))
SHOULDER = Vector((0.188, -0.112, -0.265))  # the right one
SHOULDER_LEFT = Vector((-SHOULDER.x, SHOULDER.y, SHOULDER.z))

_low = False  # building the low version
_pieces = {}  # node name: its objects
_missed = []  # straps and fittings laid where there's nothing under them
_paint = {}  # object name: a function from a face's middle and normal to a colour, or None for the object's own


def at(u, d, w):
    """A point from the seat's line, the eye and the deck, as in the tug's `cab`."""
    return Vector((u, d, w - tug.EYE_HEIGHT))


# --- Shapes ------------------------------------------------------------------------------


def add(node, ob, colour, paint=None):
    """Files `ob` under `node`, in `colour`; `paint` picks another colour for some of its faces."""
    ob["colour"] = colour
    if paint:
        _paint[ob.name] = paint
    _pieces.setdefault(LOW if _low else node, []).append(ob)
    return ob


def skin(name, rings, closed=True):
    """A smooth surface through rings of the same number of points; `closed` caps its ends."""
    bm = bmesh.new()
    loops = [[bm.verts.new(p) for p in ring] for ring in rings]
    count = len(rings[0])
    for a, b in zip(loops, loops[1:]):
        for i in range(count):
            j = (i + 1) % count
            bm.faces.new((a[i], a[j], b[j], b[i]))
    if closed:
        bm.faces.new(loops[0][::-1])
        bm.faces.new(loops[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = tug._object(name, bm, "Slate", smooth=True)
    return ob


def smooth(keys, count):
    """`count` samples along a smooth curve through rows of numbers."""
    keys = np.array([np.hstack([np.ravel(part) for part in row]) for row in keys], float)
    padded = np.vstack([2 * keys[0] - keys[1], keys, 2 * keys[-1] - keys[-2]])
    out = []
    for t in np.linspace(0, len(keys) - 1, count):
        i = min(int(t), len(keys) - 2)
        f, (a, b, c, d) = t - i, padded[i : i + 4]
        out.append(0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3))
    return out


def oval(z, front, back, half, seg, power=2.0, middle=None):
    """A level ring with its own front and back depth."""
    yc = (front + back) / 2 if middle is None else middle
    ring = []
    for i in range(seg):
        c, s = cos(2 * pi * i / seg), sin(2 * pi * i / seg)
        k = (abs(c) ** power + abs(s) ** power) ** (-1 / power)
        ring.append(Vector((half * c * k, yc + (front - yc if s > 0 else yc - back) * s * k, z)))
    return ring


def limb(name, keys, seg, count, side=(1, 0, 0)):
    """A tube along keys of (point, radius along `side`, radius across it)."""
    rows = smooth(keys, count)
    points = [Vector(r[:3]) for r in rows]
    rings = []
    for i, row in enumerate(rows):
        along = (points[min(i + 1, count - 1)] - points[max(i - 1, 0)]).normalized()
        a = (Vector(side) - along * along.dot(Vector(side))).normalized()
        b = along.cross(a)
        rings.append([points[i] + a * cos(2 * pi * k / seg) * row[3] + b * sin(2 * pi * k / seg) * row[4] for k in range(seg)])
    return skin(name, rings)


def surface(objects):
    """A tree of the finished shapes, to lay straps and patches on."""
    graph = bpy.context.evaluated_depsgraph_get()
    vertices, faces = [], []
    for ob in objects:
        mesh = ob.evaluated_get(graph).to_mesh()
        start = len(vertices)
        vertices += [ob.matrix_world @ v.co for v in mesh.vertices]
        faces += [[start + i for i in p.vertices] for p in mesh.polygons]
    return BVHTree.FromPolygons(vertices, faces)


def strap(node, name, tree, path, width=0.044, lift=0.004, colour="Strap", lead=(), tail=()):
    """Webbing laid over a surface: `path` rows are (point outside it, direction to press it on).

    `lead` and `tail` are the parts before and after that hang free or lie on something else, as rows of
    (point, which way the outer side faces).
    """
    rows = smooth(path, min(5, len(path)) if _low else len(path) * 2 - 1)
    starts, ways = [Vector(r[:3]) for r in rows], [Vector(r[3:6]).normalized() for r in rows]
    if _low:
        lead, tail = lead[:: max(len(lead) - 1, 1)], tail[:: max(len(tail) - 1, 1)]

    def lay(start, way, gap):
        hit = tree.ray_cast(start, way, 0.5)[0]
        if hit is None:
            _missed.append(f"{name!r} has nothing under it at {tuple(round(v, 3) for v in start)}" + (" (low)" if _low else ""))
            return start
        return hit - way * gap

    free = [[(Vector(p), Vector(n).normalized()) for p, n in part] for part in (lead, tail)]
    middle = [p + n * lift / 2 for p, n in free[0]] + [lay(p, way, lift) for p, way in zip(starts, ways)] + [p + n * lift / 2 for p, n in free[1]]
    out = [n for _, n in free[0]] + [-way for way in ways] + [n for _, n in free[1]]
    first, rings = len(lead), []
    for i, normal in enumerate(out):
        along = (middle[min(i + 1, len(out) - 1)] - middle[max(i - 1, 0)]).normalized()
        across = along.cross(normal).normalized() * width / 2
        if first <= i < first + len(rows):
            # Each edge finds the surface for itself, so the webbing wraps a curve instead of cutting into it.
            edges = [lay(middle[i] + side + normal * 0.12, -normal, lift / 2) for side in (-across, across)]
        else:
            edges = [middle[i] + side - normal * lift / 2 for side in (-across, across)]
        rings.append([edges[0], edges[1], middle[i]])
    # The body bulges between those points: push the webbing out until its faces clear it too.
    for _ in range(12):
        for (a, b), way in zip(zip(rings[first:], rings[first + 1 : first + len(rows)]), ways):
            for m, n in ((0, 2), (2, 1)):
                corners = (a[m], a[n], b[m], b[n])
                for f in (k / 8 for k in range(9)):
                    for g in (k / 6 for k in range(7)):
                        weights = ((1 - f) * (1 - g), (1 - f) * g, f * (1 - g), f * g)
                        point = sum((c * w for c, w in zip(corners, weights)), Vector())
                        hit = tree.ray_cast(point - way * 0.12, way, 0.12 + lift / 2)[0]
                        if hit is not None:
                            short = lift / 2 + (hit - point).dot(-way)
                            for c, w in zip(corners, weights):
                                c -= way * short * w
    ob = skin(name, rings)
    tug._autosmooth(ob, 50)
    return add(node, ob, colour)


def fitting(node, name, tree, start, way, along, size, high, colour, lift=0.0):
    """A small flat part on a surface: found from `start` along `way`, `size` across and along, `high` above it."""
    out, seat = -Vector(way).normalized(), tree.ray_cast(Vector(start), Vector(way).normalized(), 0.5)[0]
    if seat is None:
        _missed.append(f"{name!r} has nothing under it at {tuple(round(v, 3) for v in start)}")
        seat = Vector(start)
    along = (Vector(along) - out * out.dot(Vector(along))).normalized()
    across = along.cross(out)
    corner = lambda x, y, z: seat + across * x * size[0] / 2 + along * y * size[1] / 2 + out * z
    square = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    ob = skin(name, [[corner(x, y, lift - 0.006) for x, y in square], [corner(x, y, lift + high) for x, y in square]])
    for p in ob.data.polygons:
        p.use_smooth = False
    return add(node, ob, colour)


# --- The body --------------------------------------------------------------------------------

# Height above the deck, front, back, half-width, squareness. The seat's back pads are at -0.225.
TORSO = ((0.417, -0.010, -0.175, 0.140, 2.3), (0.440, 0.035, -0.208, 0.178, 2.5), (0.500, 0.050, -0.219, 0.188, 2.6),
         (0.570, 0.044, -0.221, 0.178, 2.5), (0.650, 0.034, -0.219, 0.168, 2.4), (0.740, 0.030, -0.218, 0.170, 2.4),
         (0.830, 0.036, -0.220, 0.180, 2.5), (0.910, 0.038, -0.221, 0.188, 2.5), (0.980, 0.024, -0.221, 0.190, 2.5),
         (1.035, -0.004, -0.216, 0.172, 2.3), (1.075, -0.034, -0.200, 0.128, 2.1), (1.105, -0.048, -0.176, 0.084, 2.0))


def body():
    node = "Crew · Body"
    seg, count = (8, 7) if _low else (20, 15)
    rows = smooth(TORSO, count)
    torso = add(node, skin("Torso", [oval(w - tug.EYE_HEIGHT, f, b, h, seg, p) for w, f, b, h, p in rows]), "Suit")
    legs = []
    for i in (-1, 1):
        thigh = [(at(i * 0.092, -0.120, 0.500), 0.084, 0.076), (at(i * 0.104, 0.060, 0.506), 0.084, 0.080),
                 (at(i * 0.118, 0.240, 0.522), 0.073, 0.072), (at(i * 0.126, 0.375, 0.528), 0.062, 0.062),
                 (at(i * 0.127, 0.440, 0.490), 0.058, 0.062), (at(i * 0.125, 0.490, 0.400), 0.056, 0.060),
                 (at(i * 0.122, 0.560, 0.280), 0.050, 0.053), (at(i * 0.120, 0.630, 0.160), 0.036, 0.040)]
        if _low:
            thigh[-1] = (at(i * 0.120, 0.640, 0.115), 0.042, 0.046)
        # A pad over the top of the knee and down the shin.
        pad = lambda p, n: "Suit panel" if 0.34 < p.y < 0.50 and n.y + n.z > 0.75 else None
        legs.append(add(node, limb("Leg", thigh, *((6, 6) if _low else (12, 14))), "Suit", pad))
        boot(node, i * 0.120)
    if _low:
        belts(node, [torso, *legs])
        return

    # A collar that the helmet's neck seal sits in, open and dark inside, and the suit's front closure.
    collar = [(1.092, -0.046, -0.176, 0.082), (1.118, -0.036, -0.170, 0.074), (1.134, -0.032, -0.166, 0.069), (1.134, -0.037, -0.161, 0.0635),
              (1.106, -0.040, -0.158, 0.060)]
    inside = lambda p, n: "Well" if p.z < 1.130 - tug.EYE_HEIGHT and (abs(n.z) > 0.9 or n.x * p.x + n.y * (p.y + 0.099) < 0) else None
    add(node, skin("Collar", [oval(w - tug.EYE_HEIGHT, f, b, h, 16) for w, f, b, h in collar]), "Suit panel", inside)
    tree = surface([torso, *legs])
    front = lambda u, w: ((u, 0.3, w - tug.EYE_HEIGHT), (0, -1, 0))
    strap(node, "Closure", tree, [front(0, w) for w in (1.060, 0.940, 0.820, 0.700)], 0.018, 0.0015, "Suit panel")
    belts(node, [torso, *legs])
    # The headset's lead comes up out of the collar, over its lip, and plugs in on the chest.
    lead = [at(0.030, -0.066, 1.110), at(0.0365, -0.0505, 1.1345), at(0.0415, -0.0420, 1.1345), at(0.0455, -0.0345, 1.118)]
    lead += [tree.ray_cast(Vector((u, 0.3, w - tug.EYE_HEIGHT)), Vector((0, -1, 0)))[0] + Vector((0, 0.005, 0)) for u, w in (
        (0.048, 1.070), (0.047, 1.010), (0.046, 0.965), (0.044, 0.930))]
    add(node, tug.tube("Headset lead", lead, 0.0032, "Slate", seg=5, bend=0.006), "Trim")
    fitting(node, "Headset plug", tree, *front(0.044, 0.918), (0, 0, 1), (0.022, 0.034), 0.014, "Trim")
    fitting(node, "Closure pull", tree, *front(0, 1.040), (0, 0, 1), (0.010, 0.024), 0.006, "Metal")
    # A kneeboard on the left thigh: a card, its clip, its lines and a pencil.
    down = (0, 0, -1)
    knee = lambda u, d: (at(u, d, 0.80), down)
    strap(node, "Kneeboard strap", surface(legs[:1]), [(at(-0.112 + 0.16 * sin(a), 0.180, 0.516 + 0.16 * cos(a)), (-sin(a), 0, -cos(a))) for a in (-1.7, -0.9, 0, 0.9, 1.7)],
          0.030, 0.003, "Trim")
    fitting(node, "Kneeboard", tree, *knee(-0.112, 0.180), (0, 1, 0), (0.112, 0.160), 0.010, "Trim")
    fitting(node, "Kneeboard card", tree, *knee(-0.112, 0.172), (0, 1, 0), (0.096, 0.132), 0.0125, "Strap")
    fitting(node, "Kneeboard clip", tree, *knee(-0.112, 0.246), (0, 1, 0), (0.050, 0.016), 0.018, "Metal")
    for k in range(4):
        fitting(node, "Kneeboard line", tree, *knee(-0.116 + 0.005 * (k == 3), 0.216 - 0.024 * k), (0, 1, 0), (0.070 - 0.022 * (k == 3), 0.004), 0.0140, "Trim")


def belts(node, suit):
    """The seat's five-point harness, worn over the parts of the `suit`: it leaves the seat at the same slots and anchors as the empty seat's."""
    tree = surface(suit)
    up = lambda w: w - tug.EYE_HEIGHT
    front = lambda u, w: ((u, 0.3, up(w)), (0, -1, 0))
    for i in (-1, 1):
        shoulder = [((i * 0.106, -0.165, up(1.30)), (0, 0, -1)), ((i * 0.106, -0.090, up(1.30)), (0, 0, -1)), ((i * 0.100, 0.10, up(1.12)), (0, -1, -0.8)),
                    front(i * 0.088, 0.960), front(i * 0.070, 0.860), front(i * 0.050, 0.760), front(i * 0.030, 0.660)]
        rise = [(at(i * tug.STRAP_OUT, *p), n) for p, n in tug.STRAP_RISE]
        worn = strap(node, "Shoulder strap", tree, shoulder, lead=rise)
        lap = [((i * 0.40, -0.150, up(0.500)), (-1 * i, 0, 0)), ((i * 0.34, -0.030, up(0.720)), (-0.8 * i, -0.25, -0.75)),
               ((i * 0.18, 0.20, up(0.720)), (-0.3 * i, -1, -0.55)), ((i * 0.035, 0.30, up(0.628)), (0, -1, 0))]
        rise = [(at(i * u, d, w), (i * n[0], *n[1:])) for (u, d, w), n in tug.BELT_RISE[:3]]
        strap(node, "Lap belt", tree, lap, lead=rise)
        if not _low:
            # An adjuster on each shoulder strap, and the pull tab that tightens it.
            run, on = Vector((i * 0.018, 0, 0.100)), surface([worn, *suit])
            strap(node, "Strap adjuster", on, [front(i * u, w) for u, w in ((0.0860, 0.944), (0.0835, 0.930))], 0.048, 0.003, "Metal")
            loose = strap(node, "Strap tail", on, [front(i * u, w) for u, w in ((0.0820, 0.928), (0.0775, 0.902), (0.0735, 0.878))], 0.022, 0.003)
            fitting(node, "Strap pull", surface([loose]), *front(i * 0.0740, 0.881), run, (0.026, 0.014), 0.004, "Buckle")
    if _low:
        return
    down = [(at(0, 0.072, 0.470), (0, 1, 0.6)), (at(0, 0.100, 0.4215), (0, 0.5, 1)), (at(0, 0.121, 0.4200), (0, 0, 1))]
    strap(node, "Crotch strap", tree, [front(0, w) for w in (0.630, 0.595, 0.560)], 0.038, tail=down)
    hit = tree.ray_cast(at(0, 0.3, 0.638), Vector((0, -1, 0)))[0]
    buckle = tug.lathe("Harness buckle", [(0, 0), (0.036, 0), (0.036, 0.012), (0.026, 0.020), (0, 0.020)], hit + Vector((0, 0.004, 0)), (0, 1, 0.1), "Livery", seg=12)
    add(node, buckle, "Buckle")


def boot(node, u):
    """A boot flat on its tread, which rises 8° towards the toe."""
    slope = (0.048 - 0.012) / 0.255
    sole = lambda d: 0.0185 + (d - 0.640) * slope  # on the tread's ribs
    seg = 6 if _low else 12
    rows = [(0.612, 0.030, 0.052), (0.622, 0.037, 0.098), (0.655, 0.043, 0.112), (0.710, 0.045, 0.100), (0.775, 0.047, 0.078), (0.835, 0.046, 0.064),
            (0.880, 0.038, 0.052), (0.902, 0.022, 0.036)]
    if _low:
        rows = rows[1::3] + rows[-1:]
    rings = []
    for d, half, high in rows:
        base, ring = sole(d), []
        for k in range(seg):
            c, s = cos(2 * pi * k / seg), sin(2 * pi * k / seg)
            f = (abs(c) ** 3.2 + abs(s) ** 3.2) ** (-1 / 3.2)
            ring.append(at(u + half * c * f, d, base + high / 2 + high / 2 * s * f))
        rings.append(ring)
    add(node, skin("Boot", rings), "Boot")
    if not _low:
        shaft = [(at(u, 0.672, 0.090), 0.046, 0.052), (at(u, 0.647, 0.140), 0.049, 0.054), (at(u, 0.611, 0.200), 0.053, 0.059)]
        add(node, limb("Ankle", shaft, 12, 4), "Boot")


# --- The arms --------------------------------------------------------------------------------


def arm(node, side):
    """A sleeve from the shoulder to the wrist, with the elbow on the armrest."""
    i = side
    wrist = (at(0.369, 0.142, 0.712), 0.030, 0.028) if i > 0 else (at(-0.366, 0.138, 0.752), 0.031, 0.026)
    middle = (at(i * 0.354, 0.030, 0.684), 0.041, 0.040) if i > 0 else (at(-0.354, 0.028, 0.700), 0.041, 0.040)
    keys = [(at(i * 0.150, -0.112, 1.036), 0.050, 0.060), (at(i * 0.190, -0.112, 1.018), 0.063, 0.070), (at(i * 0.226, -0.114, 0.930), 0.058, 0.064),
            (at(i * 0.268, -0.117, 0.810), 0.052, 0.056), (at(i * 0.318, -0.116, 0.690), 0.047, 0.051), (at(i * 0.337, -0.070, 0.6375), 0.046, 0.047),
            middle, wrist]
    sleeve = add(node, limb("Sleeve", keys, *((6, 6) if _low else (12, 15)), side=(0, 1, 0.3)), "Suit")
    (right_hand if i > 0 else left_hand)(node)
    if not _low and i < 0:
        tree = surface([sleeve])
        outside = lambda d, w: ((-0.42, d, w - tug.EYE_HEIGHT), (1, 0, -0.12))
        fitting(node, "Pen pocket", tree, *outside(-0.114, 0.905), (0, 0, 1), (0.052, 0.070), 0.006, "Suit panel")
        for d, colour in ((-0.126, "Trim"), (-0.108, "Strap")):
            fitting(node, "Pen", tree, *outside(d, 0.928), (0, 0, 1), (0.008, 0.066), 0.011, colour)
        wrist, turns = at(-0.363, 0.078, 0.724), [k * pi / 5 for k in range(-3, 4)]
        round_wrist = [(wrist + Vector((sin(a), -0.35 * cos(a), cos(a))) * 0.09, Vector((-sin(a), 0.35 * cos(a), -cos(a)))) for a in turns]
        strap(node, "Watch band", tree, round_wrist, 0.018, 0.003, "Trim")
        top, normal, _, _ = tree.ray_cast(*round_wrist[3], 0.5)
        dial = tug.lathe("Watch", [(0, 0.010), (0.013, 0.010), (0.0165, 0.007), (0.0165, 0)], top, normal, "Slate", seg=10)
        add(node, dial, "Strap")


def finger(node, points, r):
    """A gloved finger: a tube through its joints, rounded at the tip."""
    keys = [(Vector(p), r, r) for p in points]
    tip = (keys[-1][0] - keys[-2][0]).normalized()
    keys.append((keys[-1][0] + tip * r * 0.7, r * 0.55, r * 0.55))
    rows = smooth(keys, len(keys) + 1)
    rings, points = [], [Vector(row[:3]) for row in rows]
    for k, row in enumerate(rows):
        along = (points[min(k + 1, len(rows) - 1)] - points[max(k - 1, 0)]).normalized()
        a = along.orthogonal().normalized() if k == 0 else (a - along * along.dot(a)).normalized()
        b = along.cross(a)
        rings.append([points[k] + (a * cos(pi * j / 3) + b * sin(pi * j / 3)) * row[3] for j in range(6)])
    add(node, skin("Finger", rings), "Glove")


def right_hand(node):
    """The right hand round the stick: three fingers wrap it, the index lies along it, off the trigger."""
    cuff = [(at(0.366, 0.118, 0.708), 0.036, 0.034), (at(0.371, 0.150, 0.713), 0.034, 0.033)]
    palm = [(at(0.372, 0.146, 0.712), 0.027, 0.027), (at(0.381, 0.168, 0.704), 0.036, 0.022), (at(0.391, 0.196, 0.692), 0.046, 0.017),
            (at(0.397, 0.226, 0.688), 0.046, 0.0145), (at(0.398, 0.248, 0.690), 0.040, 0.011)]
    add(node, limb("Palm", palm, *((6, 3) if _low else (12, 7)), side=(0, 0, 1)), "Glove")
    if _low:
        add(node, limb("Fingers", [(at(0.397, 0.244, 0.688), 0.036, 0.012), (at(0.362, 0.288, 0.682), 0.034, 0.011), (at(0.334, 0.262, 0.682), 0.030, 0.009)],
                       5, 3, side=(0, 0, 1)), "Glove")
        return
    add(node, limb("Cuff", cuff, 12, 3, side=(0, 0, 1)), "Suit panel")
    for w, reach in ((0.6785, 0.0), (0.6605, 0.001), (0.6430, 0.003)):
        finger(node, [at(0.397, 0.236, w), at(0.393, 0.270, w), at(0.370, 0.2775 - reach, w), at(0.346, 0.268 - reach, w), at(0.3355, 0.243, w)], 0.0088)
    finger(node, [at(0.397, 0.236, 0.714), at(0.3965, 0.270, 0.724), at(0.391, 0.300, 0.728), at(0.387, 0.318, 0.726)], 0.0088)
    finger(node, [at(0.386, 0.178, 0.722), at(0.366, 0.190, 0.742), at(0.342, 0.208, 0.750), at(0.3325, 0.236, 0.752)], 0.0105)


def left_hand(node):
    """The left hand over the squared knob: fingers down its front, thumb along its inboard side."""
    cuff = [(at(-0.365, 0.112, 0.744), 0.037, 0.033), (at(-0.366, 0.146, 0.754), 0.035, 0.032)]
    palm = [(at(-0.366, 0.142, 0.753), 0.029, 0.025), (at(-0.366, 0.168, 0.762), 0.038, 0.020), (at(-0.367, 0.202, 0.7685), 0.046, 0.0165),
            (at(-0.367, 0.236, 0.7685), 0.046, 0.0140), (at(-0.367, 0.258, 0.764), 0.041, 0.011)]
    add(node, limb("Palm", palm, *((6, 3) if _low else (12, 7))), "Glove")
    if _low:
        add(node, limb("Fingers", [(at(-0.367, 0.262, 0.758), 0.038, 0.011), (at(-0.367, 0.279, 0.735), 0.037, 0.010), (at(-0.367, 0.272, 0.708), 0.034, 0.008)],
                       5, 3), "Glove")
        return
    add(node, limb("Cuff", cuff, 12, 3), "Suit panel")
    # The outer two sit further back, where the knob's corners curve away; the little finger is short.
    for u, back, short in ((-0.3905, 0.004, 0.006), (-0.3735, 0, 0), (-0.3565, 0, 0), (-0.3395, 0.004, 0)):
        finger(node, [at(u, 0.234, 0.7615), at(u, 0.2595 - back, 0.7565), at(u, 0.2700 - back, 0.738), at(u, 0.2690 - back, 0.716 + short)], 0.0090)
    finger(node, [at(-0.336, 0.180, 0.758), at(-0.3225, 0.204, 0.746), at(-0.3195, 0.228, 0.734), at(-0.3205, 0.246, 0.728)], 0.0105)


# --- The head --------------------------------------------------------------------------------

# Height from the eyes, front, back, half-width, squareness.
FACE = ((0.092, -0.010, -0.170, 0.058, 2.2), (0.060, 0.006, -0.184, 0.071, 2.2), (0.030, 0.013, -0.187, 0.075, 2.2),
        (0.014, 0.0155, -0.187, 0.0755, 2.2), (0.000, 0.0095, -0.185, 0.075, 2.2), (-0.018, 0.0085, -0.180, 0.0735, 2.2),
        (-0.036, 0.0095, -0.170, 0.071, 2.2), (-0.050, 0.0105, -0.158, 0.068, 2.2), (-0.062, 0.0135, -0.146, 0.0645, 2.1),
        (-0.070, 0.0105, -0.140, 0.062, 2.1), (-0.078, 0.0125, -0.134, 0.059, 2.1), (-0.088, 0.0065, -0.126, 0.055, 2.1),
        (-0.101, 0.0105, -0.116, 0.048, 2.0), (-0.113, 0.0055, -0.106, 0.040, 2.0), (-0.121, -0.012, -0.096, 0.030, 2.0))
# The helmet's shell, 22 mm outside the head.
SHELL = ((0.146, -0.060, -0.112, 0.030), (0.139, -0.022, -0.150, 0.056), (0.122, 0.006, -0.178, 0.076), (0.098, 0.024, -0.197, 0.090),
         (0.068, 0.033, -0.207, 0.0975), (0.038, 0.036, -0.210, 0.1005), (0.006, 0.036, -0.208, 0.1010), (-0.026, 0.034, -0.202, 0.0995),
         (-0.056, 0.030, -0.192, 0.0960), (-0.078, 0.024, -0.180, 0.0910))


def shell_ring(row, seg, grow=0.0):
    z, front, back, half = row
    return oval(z + (grow if z > 0.13 else 0), front + grow, back - grow, half + grow, seg, 2.15)


def head():
    node = "Crew · Head"
    if _low:
        eyes = lambda p, n: "Visor" if p.z > -0.03 else None
        add(node, skin("Face", [oval(z, f, b, h, 8, p) for z, f, b, h, p in (FACE[0], FACE[6], FACE[10], FACE[12])]), "Skin", eyes)
        add(node, skin("Neck", [oval(z, f, b, h, 6) for z, f, b, h in ((-0.075, -0.045, -0.150, 0.056), (-0.19, -0.045, -0.165, 0.060))]), "Suit panel")
        shell(node, 8, (0, 2, 4, 7, 9))
        return
    face = [oval(z, f, b, h, 22, p) for z, f, b, h, p in FACE[3 if VISOR_DOWN else 1 :]]  # the helmet and visor hide the rest
    add(node, skin("Face", face), "Skin")
    # The nose: bridge, tip and the underside back to the lip.
    nose = []
    for z, tip, half, root in ((0.010, 0.0175, 0.0065, 0.006), (-0.006, 0.0175, 0.0080, 0.002), (-0.020, 0.0245, 0.0105, 0.002), (-0.032, 0.0305, 0.0140, 0.002),
                               (-0.040, 0.0310, 0.0165, 0.002), (-0.046, 0.0235, 0.0145, 0.002), (-0.049, 0.0120, 0.0100, 0.002)):
        nose.append([Vector((half * x, root + (tip - root) * y, z)) for x, y in (
            (-1.15, 0.0), (-0.95, 0.42), (-0.55, 0.82), (0, 1.0), (0.55, 0.82), (0.95, 0.42), (1.15, 0.0))])
    add(node, skin("Nose", nose), "Skin")
    neck = [(-0.070, -0.050, -0.152, 0.056, 2.0), (-0.110, -0.048, -0.158, 0.057, 2.0), (-0.150, -0.050, -0.160, 0.059, 2.0), (-0.185, -0.052, -0.164, 0.060, 2.0)]
    add(node, skin("Neck", [oval(z, f, b, h, 14, p) for z, f, b, h, p in neck]), "Suit panel")
    shell(node, 26, range(len(SHELL)))
    headset(node)


def shell(node, seg, rows):
    """The helmet's shell: open over the face from the brow down."""
    rings = [shell_ring(SHELL[k], seg) for k in rows]
    heights = [SHELL[k][0] for k in rows]
    bm = bmesh.new()
    loops = [[bm.verts.new(p) for p in ring] for ring in rings]
    bm.faces.new(loops[0])
    # The opening's edge: half its angle at each height, from straight ahead.
    opening = lambda z: 0 if z > 0.050 else 68 if z > 0.010 else 74
    for (a, b), z in zip(zip(loops, loops[1:]), heights[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            away = abs(((i + 0.5) / seg * 360 - 90 + 180) % 360 - 180)
            if away >= opening(z):
                bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if sum(f.calc_center_median().dot(f.normal) for f in bm.faces) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    ob = tug._object("Helmet shell", bm, "Slate", smooth=True)
    if not _low:
        rim = ob.modifiers.new("Shell", "SOLIDIFY")
        rim.thickness, rim.offset, rim.use_rim_only = 0.018, -1, True
        tug._autosmooth(ob, 40)
    add(node, ob, "Helmet")


def headset(node):
    """The visor, the ear cups and the boom microphone."""
    if VISOR_DOWN:
        # A cover along the brow, and the smoked visor hanging from it to the nose.
        curved(node, "Visor cover", "Trim", 0.007, ((0.086, 0.74), (0.076, 0.86), (0.050, 0.90), (0.042, 0.88)))
        curved(node, "Visor", "Visor", 0.003, ((0.046, 0.87), (0.012, 0.87), (-0.016, 0.82), (-0.032, 0.66)))
    else:
        curved(node, "Visor", "Visor", 0.006, ((0.112, 0.60), (0.092, 0.80), (0.066, 0.88), (0.046, 0.84)))
    for i in (-1, 1):  # each cup's pad presses on the head, which is what holds the helmet on
        cup = tug.lathe("Ear cup", [(0, -0.023), (0.028, -0.023), (0.036, 0), (0.038, 0.008), (0.032, 0.018), (0, 0.020)], (i * 0.094, -0.088, -0.018), (i, 0, 0), "Slate", seg=12)
        add(node, cup, "Trim")
        pivot = tug.cyl("Visor pivot", 0.013, 0.010, (i * 0.108, -0.050, 0.048), (1, 0, 0), "Slate", verts=10)
        add(node, pivot, "Trim")
        chin = tug.webbing("Chin strap", [(i * 0.080, -0.060, -0.070), (i * 0.060, -0.048, -0.104), (i * 0.030, -0.036, -0.126), (0, -0.032, -0.131)], (i * 0.6, 0.2, -1), 0.016)
        add(node, chin, "Trim")
    boom = tug.tube("Microphone boom", [(-0.104, -0.070, -0.034), (-0.094, -0.010, -0.066), (-0.060, 0.034, -0.076), (-0.030, 0.040, -0.074)], 0.0028, "Slate", seg=5, bend=0.03)
    add(node, boom, "Trim")
    add(node, tug.loft("Microphone", [(Vector((x, 0.0405, -0.074)), Vector((0, r, 0)), Vector((0, 0, r))) for x, r in ((-0.034, 0.004), (-0.030, 0.0075), (-0.016, 0.0075), (-0.012, 0.004))], "Slate", seg=8), "Trim")


def curved(node, name, colour, lift, rows, columns=12):
    """A curved sheet `lift` off the helmet's front: rows of (height, share of a quarter turn to each side)."""
    profile = smooth(SHELL[::-1], 60)
    bm, grid = bmesh.new(), []
    for z, share in rows:
        _, front, back, half = min(profile, key=lambda r: abs(r[0] - z))
        middle, grid_row = (front + back) / 2, []
        for k in range(columns + 1):
            angle = pi / 2 + (2 * k / columns - 1) * share * pi / 2
            f = (abs(cos(angle)) ** 2.15 + abs(sin(angle)) ** 2.15) ** (-1 / 2.15)
            grid_row.append(bm.verts.new(((half + lift) * cos(angle) * f, middle + (front + lift - middle) * sin(angle) * f, z)))
        grid.append(grid_row)
    for a, b in zip(grid, grid[1:]):
        for k in range(columns):
            bm.faces.new((a[k], b[k], b[k + 1], a[k + 1]))
    ob = tug._object(name, bm, "Slate", smooth=True)
    if ob.data.polygons[columns // 2].normal.y < 0:
        ob.data.flip_normals()
    thick = ob.modifiers.new("Thickness", "SOLIDIFY")
    thick.thickness, thick.offset = 0.004, 1
    tug._autosmooth(ob, 40)
    return add(node, ob, colour)


# --- Putting it together -------------------------------------------------------------------


def figure():
    body()
    head()
    arm("Crew · Right arm", 1)
    arm("Crew · Left arm", -1)


def joined(name, origin, objects):
    """One mesh of `objects` with its origin at `origin`, coloured by vertex."""
    graph = bpy.context.evaluated_depsgraph_get()
    bm = bmesh.new()
    colour = bm.loops.layers.color.new("Color")
    for ob in objects:
        mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
        mesh.transform(ob.matrix_world)
        first = len(bm.faces)
        bm.from_mesh(mesh)
        bm.faces.ensure_lookup_table()
        paint = _paint.get(ob.name, lambda middle, normal: None)
        for face in bm.faces[first:]:
            shade = paint(face.calc_center_median(), face.normal) or ob["colour"]
            face.material_index = int(shade == "Visor" and name != LOW)
            for loop in face.loops:
                loop[colour] = (*(int(COLOURS[shade][k : k + 2], 16) / 255 for k in (1, 3, 5)), 1)  # the layer keeps sRGB
        bpy.data.meshes.remove(mesh)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bmesh.ops.translate(bm, vec=-Vector(origin), verts=bm.verts)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for material in ("Crew", "Crew visor") if any(p.material_index for p in mesh.polygons) else ("Crew",):
        mesh.materials.append(bpy.data.materials[material])
    mesh.color_attributes.active_color_index = mesh.color_attributes.render_color_index = 0  # the exporter takes the render one
    ob = bpy.data.objects.new(name, mesh)
    ob.location = origin
    bpy.data.collections["Crew"].objects.link(ob)
    return ob


def crew_materials():
    for name, roughness in ROUGHNESS.items():
        material = bpy.data.materials.new(name)
        material.use_nodes = True
        nodes, links = material.node_tree.nodes, material.node_tree.links
        shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
        shader.inputs["Roughness"].default_value = roughness
        paint = nodes.new("ShaderNodeVertexColor")
        paint.layer_name = "Color"
        links.new(paint.outputs["Color"], shader.inputs["Base Color"])
        material.use_backface_culling = True


# What the figure may press into, and how far: the seat's padding, and the grips in the hands.
SOFT = ("Seat cushion", "Seat bolster", "Seat back pad", "Seat back bolster", "Head rest", "Armrest pad", "Stick grip", "Translation grip", "Foot tread rib")
PRESS = 0.030
# Webbing goes into what holds it to the seat.
HOLDERS = {"Shoulder strap": "Strap slot", "Crotch strap": "Strap slot", "Lap belt": "Lap belt anchor"}
WEBBING = ("Shoulder strap", "Strap tail", "Lap belt", "Crotch strap", "Kneeboard strap", "Watch band")
# Hands on the grips, elbows on the armrests, boots on the treads, weight on the cushion, straps at their slots and anchors.
CONTACTS = (("Crew · Right arm", "Finger", "Stick grip"), ("Crew · Left arm", "Finger", "Translation grip"), ("Crew · Right arm", "Sleeve", "Armrest pad"),
            ("Crew · Left arm", "Sleeve", "Armrest pad"), ("Crew · Body", "Boot", "Foot tread rib"), ("Crew · Body", "Torso", "Seat cushion"),
            ("Crew · Body", "Shoulder strap", "Strap slot"), ("Crew · Body", "Crotch strap", "Strap slot"), ("Crew · Body", "Lap belt", "Lap belt anchor"))


def fit(faults):
    """Checks the figure in each of the tug's seats, whose own harness is out of the way."""
    graph, checks = bpy.context.evaluated_depsgraph_get(), tug.cab_checks
    stowed = {ob.name for name in tug.HARNESSES.values() for ob in bpy.data.collections[name].objects}
    seats = [checks.Piece(ob, graph) for ob in bpy.data.objects if ob.name in tug._cab and ob.name not in stowed]
    for seat, s0 in tug.SEATS.items():
        eye = np.array(tug.cab(s0, 0, tug.EYE_HEIGHT))
        near = [p for p in seats if abs((p.lo + p.hi)[0] / 2 - eye[0]) < 0.9 and not p.name.startswith("Label")]
        for node in NODES:
            for ob in _pieces[node]:
                piece = checks.Piece(ob, graph)
                piece.v = piece.v + eye
                for other in near:
                    holder = next((b for a, b in HOLDERS.items() if piece.name.startswith(a)), None)
                    if holder and other.name.startswith(holder) or not piece.tree().overlap(other.tree()):
                        continue
                    if not other.name.startswith(SOFT):
                        faults.append(f"{node}'s {ob.name!r} cuts into the {seat}'s {other.name!r}")
                        continue
                    deep = max((other.tree().find_nearest(Vector(v))[3] for v in piece.v if checks.within(other, v)), default=0)
                    if deep > PRESS:
                        faults.append(f"{node}'s {ob.name!r} is {deep * 1000:.0f} mm into the {seat}'s {other.name!r}")
        for node, mine, theirs in CONTACTS:
            other = [p for p in near if p.name.startswith(theirs)]
            for piece in (checks.Piece(ob, graph) for ob in _pieces[node] if ob.name.startswith(mine)):
                piece.v = piece.v + eye
                gap = min(0 if checks.within(p, v) else p.tree().find_nearest(Vector(v))[3] for v in piece.v for p in other)
                if gap > 0.004 and not (mine == "Finger" and gap < 0.03 and piece.name in INDEX):
                    faults.append(f"{node}'s {piece.name!r} is {gap * 1000:.0f} mm off the {seat}'s {theirs}")


def made(faults):
    """Checks the figure itself: every part joined on, legs inside their boots, webbing on top of the suit."""
    graph, checks = bpy.context.evaluated_depsgraph_get(), tug.cab_checks
    faults += _missed
    for nodes, close in ((NODES, 0.0015), ((LOW,), 0.0050)):
        pieces = [checks.Piece(ob, graph) for node in nodes for ob in _pieces[node]]
        front = [k for k, p in enumerate(pieces) if k == 0 or nodes == (LOW,) and p.name.startswith("Helmet")]  # the low helmet has no ear cups
        held = set(front)
        while front:
            front = [k for k, p in enumerate(pieces) if k not in held and any(
                checks.gap(pieces[j], p, close) <= close or checks.within(pieces[j], p.v[0]) for j in front)]
            held.update(front)
        faults += [f"{p.name!r} floats: nothing joins it to the figure" for k, p in enumerate(pieces) if k not in held]
    pieces = [checks.Piece(ob, graph) for node in NODES for ob in _pieces[node]]
    boots = [p for p in pieces if p.name.startswith(("Boot", "Ankle"))]
    for p in pieces:
        shaft = next((b for b in boots if b.name.startswith("Ankle") and (b.v[:, 0].mean() > 0) == (p.v[:, 0].mean() > 0)), None)
        if p.name.startswith("Leg"):
            rim = shaft.v[-12:]
            up = np.cross(rim[3] - rim[0], rim[6] - rim[0])
            spots = np.concatenate([p.v[p.t] * (np.array(w).reshape(3, 1) / 4) for w in ((4, 0, 0), (2, 2, 0), (0, 2, 2), (2, 0, 2), (2, 1, 1))]).sum(1)
            depth = (rim.mean(0) - spots) @ (up * np.sign(up[2]) / np.linalg.norm(up))
            out = sum(d > 0.002 and not any(checks.within(b, v) for b in boots) for d, v in zip(depth, spots))
            if out:
                faults.append(f"{p.name!r} comes through its boot at {out} points")
        if p.name.startswith(WEBBING):
            # The underside, a strap's first two points in each ring of three, may sink in: nobody sees it.
            p.t = p.t[(p.t % 3 == 2).any(1) & (p.t // 3 != p.t[:, :1] // 3).any(1)]
            faults += [f"{p.name!r} cuts into {q.name!r}" for q in pieces
                       if q.name.startswith(("Torso", "Leg", "Sleeve", "Collar", "Helmet", "Neck")) and p.tree().overlap(q.tree())]


TURN, STEP, ROOM = 90, 10, 2  # degrees: the furthest turn either way, between the turns measured, and left clear


def head_limits():
    """How far the head can tilt up and down at each turn from ahead to `TURN`, in degrees, before the helmet meets something."""
    graph, checks = bpy.context.evaluated_depsgraph_get(), tug.cab_checks
    eye = np.array(tug.cab(tug.SEATS["Pilot"], 0, tug.EYE_HEIGHT))
    fixed = [checks.Piece(ob, graph) for node in NODES if node != "Crew · Head" for ob in _pieces[node]]
    for ob in bpy.data.objects:
        if ob.name in tug._cab and ob.name.startswith(("Seat back", "Head rest", "Strap slot")):
            piece = checks.Piece(ob, graph)
            piece.v = piece.v - eye
            if abs(piece.v[:, 0].mean()) < 0.5:
                fixed.append(piece)
    around, _ = checks.joined(fixed)
    helmet = [checks.Piece(ob, graph) for ob in _pieces["Crew · Head"] if not ob.name.startswith("Neck")]  # the neck turns in its collar
    vertices, faces = [], []
    for p in helmet:
        faces += (p.t + len(vertices)).tolist()
        vertices += [Vector(v) - NECK for v in p.v]

    def clear(turn, tilt):
        spin = Matrix.Rotation(radians(turn), 3, "Z") @ Matrix.Rotation(radians(tilt), 3, "X")
        return not BVHTree.FromPolygons([spin @ v + NECK for v in vertices], faces, all_triangles=True).overlap(around)

    def reach(turn, way, most):
        return next((k - 1 for k in range(most + 1) if not (clear(turn, way * k) and clear(-turn, way * k))), most) - ROOM

    fine = range(0, TURN + 1, STEP // 2)
    measured = {turn: (reach(turn, 1, 45), reach(turn, -1, 45)) for turn in fine}
    turns = range(0, TURN + 1, STEP)
    # Between two rows the client goes straight from one to the other, so each row also covers its neighbourhood.
    return list(turns), *([min(measured[t][k] for t in fine if abs(t - turn) < STEP) for turn in turns] for k in (0, 1))


def sight(faults):
    """Checks what each seat sees with both aboard, the viewer's own head left out as in the game."""
    graph, checks, sizes = bpy.context.evaluated_depsgraph_get(), tug.cab_checks, {}
    cab = [checks.Piece(ob, graph) for name in ("Exterior", "Interior", "Screens", "Controls") for ob in bpy.data.collections[name].objects]
    cab = [p for p in cab if len(p.t)]
    eyes = {seat: tug.cab(s0, 0, tug.EYE_HEIGHT) for seat, s0 in tug.SEATS.items()}
    for seat, eye in eyes.items():
        crew = []
        for other, place in eyes.items():
            for node in NODES if other != seat else NODES[:1] + NODES[2:]:
                for ob in _pieces[node]:
                    piece = checks.Piece(ob, graph)
                    piece.v = piece.v + np.array(place)
                    crew.append(piece)
        share = checks.clear_share(checks.joined(cab + crew)[0], eye)
        sizes[f"{seat} frame clear"] = round(share, 4)
        if share < checks.CLEAR_SHARE[seat]:
            faults.append(f"only {share:.1%} of the {seat}'s frame is clear with both aboard")
        bodies, owner = checks.joined(crew)
        for name in sorted(n for n in checks.SCREENS if f" {seat} " in n):
            ob = bpy.data.objects[name]
            corners = [ob.matrix_world @ v.co for v in ob.data.vertices]
            for i in range(9):
                for j in range(5):
                    spot = corners[0].lerp(corners[1], i / 8) + (corners[3] - corners[0]) * j / 4
                    _, _, face, far = bodies.ray_cast(eye, (spot - eye).normalized())
                    if face is not None and far < (spot - eye).length:
                        faults.append(f"{crew[owner[face]].name!r} hides {name!r} from the {seat} at {i / 8:.2f}, {j / 4:.2f}")
        for title, pivot, *_ in tug._controls.values():
            if next((who for start, who in checks.OPERATOR.items() if title.startswith(start)), None) == seat:
                way = Vector(pivot) - eye
                _, _, face, far = bodies.ray_cast(eye, way.normalized())
                if face is not None and far < way.length:
                    faults.append(f"{crew[owner[face]].name!r} hides {title!r} from the {seat}")
    return sizes


def check_file():
    """Reads the exported file back: every node is there, every surface has its colours, and the head its limits."""
    data = GLB.read_bytes()
    scene = json.loads(data[20 : 20 + int.from_bytes(data[12:16], "little")])
    nodes = {node["name"]: scene["meshes"][node["mesh"]]["primitives"] for node in scene["nodes"]}
    if set(nodes) != {*NODES, LOW} or not all("COLOR_0" in p["attributes"] for ps in nodes.values() for p in ps):
        raise SystemExit(f"{GLB.name} lacks a node or its colours: {sorted(nodes)}")
    limits = next(node for node in scene["nodes"] if node["name"] == "Crew · Head").get("extras", {})
    if not len(limits.get("turns", ())) == len(limits.get("up", ())) == len(limits.get("down", ())) > 1:
        raise SystemExit(f"{GLB.name} lacks the head's limits: {limits}")


INDEX = set()  # the finger that lies off the trigger


def main(save=True):
    global _low
    scene = tug.build()
    for name in ("Pieces", "Crew"):
        scene.collection.children.link(bpy.data.collections.new(name))
    crew_materials()
    _pieces.clear()
    _paint.clear()
    _missed.clear()
    with tug.part("Pieces"):
        figure()
        _low = True
        figure()
        _low = False
    bpy.context.view_layer.update()
    fingers = [ob for ob in _pieces["Crew · Right arm"] if ob.name.startswith("Finger")]
    INDEX.add(max(fingers, key=lambda ob: max(v.co.y for v in ob.data.vertices)).name)
    faults = []
    made(faults)
    fit(faults)
    turns, up, down = head_limits()
    if min(up) < 5 or min(down) < 6:
        faults.append(f"the head can't tilt enough: {up}° up and {down}° down, turned {turns}°")
    sizes = sight(faults)
    origins = dict(zip(NODES, (Vector(), NECK, SHOULDER_LEFT, SHOULDER)))
    counts = {}
    for name in (*NODES, LOW):
        counts[name] = len(joined(name, origins.get(name, Vector()), _pieces[name]).data.polygons)
    head = bpy.data.objects["Crew · Head"]
    for name, angles in (("turns", turns), ("up", up), ("down", down)):
        head[name] = [radians(a) for a in angles]
    totals = {"figure": sum(counts[n] for n in NODES), "low": counts[LOW]}
    faults += [f"the {name} has {totals[name]} triangles, over {most}" for name, most in BUDGET.items() if totals[name] > most]
    # Only the figure goes in the file; the tug was here to fit it to.
    for ob in list(bpy.data.objects):
        if ob.name not in bpy.data.collections["Crew"].objects:
            bpy.data.objects.remove(ob, do_unlink=True)
    for group in list(bpy.data.collections):
        if group.name != "Crew":
            bpy.data.collections.remove(group)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    if faults:
        raise SystemExit("The crew figure doesn't fit:\n  " + "\n  ".join(dict.fromkeys(faults)))
    if save:
        bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
        for ob in scene.objects:
            ob.select_set(True)
        bpy.ops.export_scene.gltf(
            filepath=str(GLB), export_format="GLB", use_selection=True, export_apply=True, export_yup=True, export_texcoords=False,
            export_normals=True, export_materials="EXPORT", export_vertex_color="ACTIVE", export_all_vertex_colors=False,
            export_cameras=False, export_lights=False, export_animations=False, export_extras=True,
        )
        check_file()
    return {**counts, **totals, **sizes, "head turned": turns, "tilts up": up, "tilts down": down}


if __name__ == "__main__" and bpy.app.background:
    print(main())
