"""The Clamshell harvester drone: the game model.

The geometry follows the Clamshell study (assets/concepts/harvester-layouts/
build_harvesters.py, `clamshell`) part for part, in the study's coordinates,
made ready for the game. docs/design/clamshell.md lists what changed. The
script needs none of the study's files.

- Two detail levels: `HighDetail`, with the moving `Bucket` and `Bag`, and
  `LowDetail`, with the moving `LowBucket`.
- The bag has two states (`BagFull`, `BagEmpty`) and the hull eight sets of
  lettering (`Numeral01` to `Numeral08`); the client shows one of each.
- Each set of lettering is one mesh, as on the tug. Every other node above is an
  empty that holds one mesh per material.
- Childless empties are the anchors the client reads.

Blender frame: metres, nose +Y, up +Z, starboard +X. The study's origin sits
0.89 m above the main nozzles; `ORIGIN` moves it onto the thrust axis. The
glTF exporter turns this frame into three.js's nose -Z, up +Y.

Headless:
    Blender -b --factory-startup --python-exit-code 1 --python assets/clamshell/build.py
Saves assets/clamshell/clamshell.blend and exports
client/public/models/clamshell.glb. The build stops if a closed part is wound
inwards, a part floats free of its group, a buried end or edge shows, the bucket
or the bag runs into the hull, the frame cuts into the full bag, the bag's drawn
shape is far from 30 m³, or a detail level is over budget.
Materials are flat base colours until the model is final (no texture pass).
"""

from collections import defaultdict
from contextlib import contextmanager
from itertools import batched
from math import atan2, ceil, copysign, cos, pi, radians, sin
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
BLEND = HERE / "clamshell.blend"
GLB = REPO / "client" / "public" / "models" / "clamshell.glb"

# The model's origin in the study's coordinates: on the thrust axis, between
# the main nozzles in height, amidships.
ORIGIN = Vector((0, 0, -0.89))
# The bucket's hinge axis runs along X through this point (study coordinates).
HINGE = Vector((0, 1.72, -0.55))
# The bag's origin: the middle of the full bag, as in the study.
BAG = Vector((0, -3.08, 0.32))
BUCKET_SWING = 80  # degrees, from pickup (0°) to transfer
BAG_VOLUME = 30.0  # m³: 15 t of loose ice

DRONES = 8
BUDGET = {"HighDetail": 12_000, "LowDetail": 1_000}  # triangles drawn at once

# --- Materials -----------------------------------------------------------------

# name: (sRGB base colour, roughness, metallic), from the study and the tug.
PALETTE = {
    "Hull ceramic": ("#E2DFD6", 0.44, 0.09),
    "Hull graphite": ("#30373C", 0.5, 0.35),
    "Gasket": ("#101C24", 0.38, 0.1),
    "Slate": ("#718891", 0.53, 0.32),
    "Livery": ("#EF5B27", 0.42, 0.13),
    "Titanium": ("#8D7459", 0.35, 0.67),
    "Bucket steel": ("#687378", 0.69, 0.51),
    "Bag fabric": ("#D1C9B7", 0.84, 0.0),
    "Bag webbing": ("#616C6E", 0.79, 0.03),
    "Sensor glass": ("#2C657C", 0.13, 0.0),
    "Work light": ("#FFF1D8", 0.27, 0.0),
    "Marking dark": ("#30373C", 0.5, 0.2),
}
EMISSION = {"Work light": 2.5}  # the client's cap (MAX_GLOW in models.ts); the study has 5
# Hull lettering is a single sheet of faces, drawn from both sides as on the tug.
DOUBLE_SIDED = {"Marking dark"}


def srgb(h):
    h = h.lstrip("#")
    c = [int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def material(name):
    m = bpy.data.materials.get(name)
    if m:
        return m
    hexc, rough, metal = PALETTE[name]
    m = bpy.data.materials.new(name)
    try:
        m.use_nodes = True
    except Exception:
        pass
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    colour = (*srgb(hexc), 1)
    bsdf.inputs["Base Color"].default_value = colour
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    if name in EMISSION:
        bsdf.inputs["Emission Color"].default_value = colour
        bsdf.inputs["Emission Strength"].default_value = EMISSION[name]
    m.use_backface_culling = name not in DOUBLE_SIDED
    m.diffuse_color = colour
    return m


# --- Nodes -------------------------------------------------------------------------

NUMERALS = [f"Numeral{i:02d}" for i in range(1, DRONES + 1)]
# node: (parent node, origin in study coordinates). A node's meshes hang under it.
NODES = {
    "HighDetail": (None, ORIGIN),
    **{name: ("HighDetail", ORIGIN) for name in NUMERALS},
    "Bucket": ("HighDetail", HINGE),
    "Bag": ("HighDetail", BAG),
    "BagFull": ("Bag", BAG),
    "BagEmpty": ("Bag", BAG),
    "LowDetail": (None, ORIGIN),
    "LowBucket": ("LowDetail", HINGE),
    "LowBagFull": ("LowDetail", BAG),
    "LowBagEmpty": ("LowDetail", BAG),
}
# What the client hides at first: the other detail level, bag state and numbers.
HIDDEN = ("LowDetail", "BagEmpty", "LowBagEmpty", *NUMERALS[1:])

_parts = defaultdict(list)  # node: the unbaked objects that make it up
_node = None


@contextmanager
def node(name):
    global _node
    previous, _node = _node, name
    try:
        yield
    finally:
        _node = previous


def _link(ob):
    bpy.context.scene.collection.objects.link(ob)
    _parts[_node].append(ob)


def seat(ob, hosts, points):
    """Notes that `points` of part `ob` are buried in the parts called `hosts`
    (one name or several); check_seated() holds the build to it."""
    ob["hosts"] = [hosts] if isinstance(hosts, str) else list(hosts)
    ob["seated"] = [c for p in points for c in p]


# --- Geometry helpers (as in assets/tug/build.py) -----------------------------------


def _object(name, bm, mat, bevel=0.0, segments=1, smooth=False):
    """Links a closed bmesh, wound outward, as a part of the current node."""
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bm.calc_volume(signed=True) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    _link(ob)
    me.materials.append(material(mat))
    if bevel > 0:
        mod = ob.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segments
        mod.limit_method = "ANGLE"
        mod.angle_limit = radians(30)
        mod.harden_normals = True
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
        me.set_sharp_from_angle(angle=radians(40))
    return ob


def _place(bm, loc, rot=None):
    m = Matrix.Translation(Vector(loc))
    if rot is not None:
        m = m @ rot.to_4x4()
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)


def box(name, size, loc, mat, rot=None, bevel=0.06):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    _place(bm, loc, rot)
    return _object(name, bm, mat, bevel)


def mirror(part, side):
    """A starboard box, (size, centre), moved to `side`."""
    size, (x, y, z) = part
    return size, (side * x, y, z)


def enclosing(*parts):
    """The (size, centre) of the box round several (size, centre) boxes."""
    lo = [min(at[i] - size[i] / 2 for size, at in parts) for i in range(3)]
    hi = [max(at[i] + size[i] / 2 for size, at in parts) for i in range(3)]
    return tuple(b - a for a, b in zip(lo, hi)), tuple((a + b) / 2 for a, b in zip(lo, hi))


def _frame_to(axis):
    return Vector((0, 0, 1)).rotation_difference(Vector(axis).normalized()).to_matrix()


def cyl(name, r, length, loc, axis, mat, verts=24, bevel=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=verts, radius1=r, radius2=r, depth=length)
    _place(bm, loc, _frame_to(axis))
    return _object(name, bm, mat, bevel, smooth=True)


def rod(name, a, b, r, mat, verts=12):
    a, b = Vector(a), Vector(b)
    return cyl(name, r, (b - a).length, (a + b) / 2, b - a, mat, verts=verts)


def rim(centre, axis, r, count=8):
    """Points round the edge of a rod's end."""
    turn = _frame_to(axis)
    angles = [2 * pi * i / count for i in range(count)]
    return [Vector(centre) + turn @ Vector((r * cos(a), r * sin(a), 0)) for a in angles]


def lathe(name, profile, loc, axis, mat, seg=20):
    """Revolves (r, t) points about `axis` through `loc`; t runs along the axis."""
    bm = bmesh.new()
    rings = [[bm.verts.new((r * cos(2 * pi * i / seg), r * sin(2 * pi * i / seg), t)) for i in range(seg)]
             for r, t in profile]
    for a, b in zip(rings, rings[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    _place(bm, loc, _frame_to(axis))
    return _object(name, bm, mat, smooth=True)


def ring(name, R, r, loc, axis, mat, seg=20, minor=6):
    prof = [(R + r * cos(2 * pi * i / minor), r * sin(2 * pi * i / minor)) for i in range(minor + 1)]
    return lathe(name, prof, loc, axis, mat, seg=seg)


def panel(name, centre, normal, w, h, t, mat):
    """Flat upright plate of size w × h and thickness t, facing `normal`."""
    n = Vector(normal).normalized()
    x = Vector((0, 0, 1)).cross(n).normalized()
    return box(name, (w, h, t), centre, mat, rot=Matrix((x, n.cross(x), n)).transposed(), bevel=0.0)


def prism(name, outline, lo, hi, mat, bevel=0.0):
    """Extrudes a (y, z) outline from x = lo to x = hi."""
    bm = bmesh.new()
    a = [bm.verts.new((lo, y, z)) for y, z in outline]
    b = [bm.verts.new((hi, y, z)) for y, z in outline]
    bm.faces.new(a[::-1])
    bm.faces.new(b)
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        bm.faces.new((a[i], a[j], b[j], b[i]))
    return _object(name, bm, mat, bevel)


def slab(name, corners, thickness, mat, bevel):
    """A flat plate through four corners, `thickness` centred on their plane."""
    n = (Vector(corners[1]) - Vector(corners[0])).cross(Vector(corners[2]) - Vector(corners[1])).normalized()
    bm = bmesh.new()
    a, b = ([bm.verts.new(Vector(c) + n * s * thickness / 2) for c in corners] for s in (-1, 1))
    bm.faces.new(a[::-1])
    bm.faces.new(b)
    for i in range(4):
        j = (i + 1) % 4
        bm.faces.new((a[i], a[j], b[j], b[i]))
    return _object(name, bm, mat, bevel)


def sweep(name, path, r, mat, sides=8, closed=False, hosts=()):
    """A round (or, with four sides, square) member along `path`, mitred at
    every joint. For a square member `r` is half its width. `hosts` names the
    parts its two ends are buried in."""
    pts = [Vector(p) for p in path]
    count = len(pts)
    ways = [(pts[(i + 1) % count] - pts[i]).normalized() for i in range(count if closed else count - 1)]
    d = ways[-1] if closed else ways[0]
    side = d.cross(Vector((0, 0, 1)) if abs(d.z) < 0.8 else Vector((1, 0, 0))).normalized()
    up = d.cross(side)
    reach, turn = (r * 2**0.5, pi / 4) if sides == 4 else (r, 0.0)
    section = [pts[0] + (side * cos(2 * pi * i / sides + turn) + up * sin(2 * pi * i / sides + turn)) * reach
               for i in range(sides)]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts):
        before = ways[i - 1] if i or closed else ways[0]
        after = ways[i] if i < len(ways) else ways[-1]
        plane = (before + after).normalized()
        # Run the last section on along its own segment to the joint's mitre plane.
        section = [v + before * ((p - v).dot(plane) / before.dot(plane)) for v in section]
        rings.append([bm.verts.new(v) for v in section])
    for a, b in zip(rings, rings[1:] + rings[:1] if closed else rings[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((a[i], a[j], b[j], b[i]))
    if not closed:
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
    ends = [v.co.copy() for v in (*rings[0], *rings[-1])]
    ob = _object(name, bm, mat, smooth=sides > 4)
    if hosts:
        seat(ob, hosts, ends)
    return ob


def section(y, centre, half, floor, roof, chamfer):
    """Eight vertices of a chamfered cross section, beginning at the underside."""
    x, c = centre, chamfer
    return [(x - half + c, y, floor), (x + half - c, y, floor),
            (x + half, y, floor + c), (x + half, y, roof - c),
            (x + half - c, y, roof), (x - half + c, y, roof),
            (x - half, y, roof - c), (x - half, y, floor + c)]


def fairing(name, profiles, mat, low=False, seams=False):
    """A chamfered hull form through cross sections. `low` leaves its edges
    sharp; `seams` rounds only its long edges and its ends, so the inner cross
    sections stay as crisp seams."""
    bm = bmesh.new()
    rings = [[bm.verts.new(p) for p in section(*profile)] for profile in profiles]
    for a, b in zip(rings, rings[1:]):
        for i in range(8):
            k = (i + 1) % 8
            bm.faces.new((a[i], a[k], b[k], b[i]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    if seams:
        weight = bm.edges.layers.float.new("bevel_weight_edge")
        inner = [set(r) for r in rings[1:-1]]
        for e in bm.edges:
            e[weight] = float(not any(set(e.verts) <= r for r in inner))
    ob = _object(name, bm, mat, 0.0 if low else 0.075, segments=2)
    if seams and not low:
        ob.modifiers["Bevel"].limit_method = "WEIGHT"
    return ob


def label(name, body, location, size, rotation, mat):
    data = bpy.data.curves.new(name, "FONT")
    data.body = body
    data.align_x = "CENTER"
    data.size = size
    data.resolution_u = 2
    ob = bpy.data.objects.new(name, data)
    _link(ob)
    ob.location = location
    ob.rotation_euler = rotation
    data.materials.append(material(mat))
    return ob


# --- The hull ------------------------------------------------------------------------

# Cross sections from the study: y, centre x, half-width, floor, roof, chamfer.
SPINE = [(-1.57, 0, 1.38, -1.92, 2.25, 0.43), (-0.91, 0, 1.90, -2.12, 2.63, 0.59), (0.52, 0, 1.94, -2.08, 2.70, 0.55)]
THROAT = [(0.38, 0, 1.69, -2.10, -0.47, 0.38), (1.35, 0, 1.54, -1.86, -0.47, 0.34)]
COWL = [(-1.10, 0, 1.46, 1.65, 2.80, 0.27), (0.63, 0, 1.99, 1.27, 2.98, 0.48), (1.42, 0, 1.91, 0.92, 2.76, 0.50),
        (2.47, 0, 1.71, 0.88, 2.30, 0.46), (3.09, 0, 1.45, 0.89, 1.72, 0.29)]
LIP = [(2.69, 0, 1.49, 0.72, 1.09, 0.13), (3.14, 0, 1.47, 0.77, 1.12, 0.115)]
# The starboard pod; the port one mirrors it.
POD = [(-3.55, 2.22, 0.38, -1.94, -0.22, 0.28), (-2.65, 2.25, 0.49, -2.03, 0.43, 0.37),
       (-0.14, 2.21, 0.53, -2.09, 0.50, 0.33), (0.58, 2.02, 0.54, -2.03, 0.42, 0.32), (1.52, 1.88, 0.39, -1.79, -0.04, 0.30)]
POD_SKIN = POD[1][1] + POD[1][2]  # x of the pod's flat outboard side, where the lettering goes

NOZZLE = Vector((2.14, -3.58, -0.89))
NOZZLE_EXIT = 0.20  # aft of NOZZLE
LAMP = Vector((0.94, 3.171, 1.02))
LAMP_AIM = Vector((0, 1, -0.36)).normalized()
LENS, LENS_THICKNESS = 0.061, 0.031  # the lens's middle, ahead of LAMP
LAMP_FACE = LENS + LENS_THICKNESS / 2
RADIATOR = (1.22, 0.86)  # length, width
# Flush jet banks on the pods' graphite ends: which pod faces, and how high.
JETS = {"Aft": (POD[0], POD[1]), "Forward": (POD[3], POD[4])}
JET_Z = -0.95
JET_LIP = 0.022  # thickness of an outlet's lip
JET_FACE = 0.032  # the lips' outer face, proud of the pod

# Boxes that both detail levels or the anchors share: (size, centre), starboard side.
CHUTE_BACK = ((2.59, 0.08, 1.45), (0, 0.53, 0.22))
CHUTE_CHEEK = ((0.27, 1.08, 1.37), (1.43, 0.935, 0.19))
BAG_GUIDE = ((0.22, 3.21, 0.265), (1.44, -2.605, -1.7875))


def mirrored(profiles, side):
    return [(y, side * x, *rest) for y, x, *rest in profiles]


def pod(side, low=False):
    """A pod: ceramic round its middle, graphite at its ends and underneath."""
    ob = fairing("Skid and abrasion shell", mirrored(POD, side), "Hull graphite", low, seams=True)
    ob.data.materials.append(material("Hull ceramic"))
    ob["jacket"] = True  # evaluate() paints it


def paint_jacket(mesh):
    """Gives the pod's jacket its ceramic faces, once the pod's edges are rounded.
    The study painted the faces first, which left the colour break ragged."""
    for p in mesh.polygons:
        y, z = p.center.y, p.center.z
        for a, b in zip(POD[1:3], POD[2:4]):
            if a[0] < y <= b[0]:
                t = (y - a[0]) / (b[0] - a[0])
                shoulder = (a[3] + a[5]) * (1 - t) + (b[3] + b[5]) * t
                p.material_index = int(z > shoulder)


def jet(side, end):
    """Where a jet bank sits on its pod, and the way it fires."""
    a, b = (Vector((side * (p[1] + p[2]), p[0], JET_Z)) for p in JETS[end])
    along = (b - a).normalized()
    out = along.cross(Vector((0, 0, 1)))
    return (a + b) / 2, along, out * copysign(1, out.x * side)


def radiators(low=False):
    """Two panels on the cowl's aft roof, parallel to its slope."""
    (y0, *_, r0, _), (y1, *_, r1, _) = COWL[0], COWL[1]
    slope = atan2(r1 - r0, y1 - y0)
    rot = Matrix.Rotation(slope, 3, "X")
    length, width = RADIATOR
    y = -0.02
    roof = Vector((0, y, r0 + (r1 - r0) * (y - y0) / (y1 - y0)))
    for x in (-0.78, 0.78):
        def at(dx, dz):
            return roof + rot @ Vector((x + dx, 0, dz))

        box("Radiator panel", (width, length, 0.115), at(0, 0.043), "Hull ceramic", rot, 0.0 if low else 0.048)
        if not low:
            for i in range(6):
                box("Radiator channel", (0.034, length - 0.20, 0.026), at((i - 2.5) * width / 7, 0.110), "Slate", rot, 0.0)


def hull():
    fairing("Vertical collector spine", SPINE, "Hull graphite")
    fairing("Lower throat support", THROAT, "Hull graphite")
    fairing("Fixed cowl transfer hood", COWL, "Hull ceramic")
    fairing("Replaceable cowl lip", LIP, "Hull graphite")
    radiators()
    chute()
    slab("Stationary transfer sill", [(-1.15, 0.55, -0.26), (1.15, 0.55, -0.26), (1.29, 1.66, -0.49), (-1.29, 1.66, -0.49)],
         0.115, "Bucket steel", 0.044)
    cyl("Pickup rangefinder bezel", 0.172, 0.115, (0, 3.133, 1.375), (0, 1, 0), "Hull graphite", verts=16, bevel=0.03)
    cyl("Pickup rangefinder face", 0.088, 0.023, (0, 3.200, 1.375), (0, 1, 0), "Sensor glass", verts=16)
    box("Bag throat gasket", (1.12, 0.10, 1.10), (0, -1.548, 0.44), "Gasket", bevel=0.03)
    for side in (-1, 1):
        pod(side)
        sole(side)
        box("Fixed handover guide", *mirror(BAG_GUIDE, side), "Slate", bevel=0.065)
        box("Handover lock housing", (0.29, 0.30, 0.37), (side * 1.44, -1.61, -1.66), "Hull graphite", bevel=0.06)
        main_nozzle(side)
        hinge(side)
        for end in JETS:
            centre, along, out = jet(side, end)
            panel("Skin-mounted jet bank", centre, out, 0.46, 0.22, 0.032, "Gasket")
            for s in (-0.105, 0.105):
                at = centre + along * s + out * (JET_FACE - JET_LIP / 2)
                panel("Jet outlet lip", at, out, 0.14, 0.066, JET_LIP, "Titanium")
        lamp = Vector((side * LAMP.x, LAMP.y, LAMP.z))
        panel("Recessed work light frame", lamp, LAMP_AIM, 0.54, 0.184, 0.105, "Gasket")
        panel("Work light lens", lamp + LAMP_AIM * LENS, LAMP_AIM, 0.455, 0.091, LENS_THICKNESS, "Work light")


def chute(low=False):
    """The back and side walls of the throat under the cowl."""
    box("Recessed chute back", *CHUTE_BACK, "Hull graphite" if low else "Gasket", bevel=0.0)
    (w, d, h), (x, y, z) = CHUTE_CHEEK
    bevel = 0.092
    for side in (-1, 1):
        cheek = box("Chute cheek wall", *mirror(CHUTE_CHEEK, side), "Hull graphite", bevel=0.0 if low else bevel)
        seat(cheek, "Vertical collector spine",
             [(side * (x + i * w / 2), y - d / 2 + bevel, z + k * h / 2) for i in (-1, 1) for k in (-1, 1)])


def sole(side):
    """The skid under a pod, its top edges sunk past the pod's chamfers."""
    aft, fore, top, bevel, x, half = -2.50, 0.0, -1.88, 0.03, side * 2.225, 0.21
    skid = prism("Face skid sole", [(aft, top), (aft, -2.075), (-0.14, -2.13), (fore, -2.13), (fore, top)],
                 x - half, x + half, "Hull graphite", bevel)
    seat(skid, "Skid and abrasion shell", [(x + s * half, y, top - bevel) for s in (-1, 1) for y in (aft, fore)])


def main_nozzle(side):
    at = Vector((side * NOZZLE.x, NOZZLE.y, NOZZLE.z))
    aft = Vector((0, -1, 0))
    lathe("Recessed main bell", [(0, -0.02), (0.16, -0.02), (0.285, 0.15), (0.32, 0.18), (0.33, 0.16), (0.31, -0.04),
                                 (0.23, -0.115), (0, -0.115)], at, aft, "Hull graphite")
    ring("Bell rim", 0.315, 0.027, at + aft * 0.175, aft, "Titanium")
    cyl("Bell throat", 0.142, 0.027, at + aft * -0.014, aft, "Gasket", verts=16)


def hinge(side, low=False):
    """The bucket's fixed bearing on a pod's nose."""
    out = (side, 0, 0)
    y, z = HINGE.y, HINGE.z
    bearing = (0.32, 0.19, (side * 1.845, y, z), out)
    if low:
        cyl("Scoop pivot bearing", *bearing, "Hull graphite", verts=8)
        return
    box("Outboard hinge mount", (0.17, 0.50, 0.74), (side * 1.845, 1.47, z), "Hull graphite", bevel=0.05)
    cyl("Scoop pivot bearing", *bearing, "Titanium", verts=24, bevel=0.038)
    cyl("Bearing service cover", 0.205, 0.085, (side * 1.975, y, z), out, "Hull graphite", verts=16, bevel=0.03)
    for i in range(4):
        a = pi / 4 + i * pi / 2
        cyl("Bearing cover fixing", 0.023, 0.03, (side * 2.021, y + 0.135 * cos(a), z + 0.135 * sin(a)), out, "Titanium", verts=6)


def lettering():
    for i, name in enumerate(NUMERALS, 1):
        with node(name):
            for side in (-1, 1):
                rot = (pi / 2, 0, side * pi / 2)
                x = side * (POD_SKIN + 0.006)
                label("Fleet registration", "EEV MERIDIAN", (x, -1.34, -0.41), 0.135, rot, "Marking dark")
                label("Harvester identifier", f"H{i:02d}", (x, -1.34, -0.73), 0.355, rot, "Marking dark")


# --- The bucket ------------------------------------------------------------------------

# The liner's middle line and the walls' outline, (y, z), at pickup (0°).
LINER = [(1.87, -1.23), (2.64, -1.75), (3.94, -2.101)]
WALL = [(1.87, -1.26), (2.64, -1.77), (3.96, -2.132), (3.45, -1.73), (2.42, -1.10), (2.04, -0.94)]


def offset(line, by):
    """A (y, z) polyline moved sideways by `by`, with mitred corners."""
    pts = [Vector(p) for p in line]
    normals = []
    for a, b in zip(pts, pts[1:]):
        d = (b - a).normalized()
        normals.append(Vector((-d.y, d.x)))
    moved = []
    for i, p in enumerate(pts):
        n = normals[max(i - 1, 0)] + normals[min(i, len(normals) - 1)]
        n.normalize()
        moved.append(tuple(p + n * (by / n.dot(normals[min(i, len(normals) - 1)]))))
    return moved


# The replaceable edge along the bucket's lip, (size, centre) at pickup.
WEAR_EDGE = ((3.31, 0.223, 0.126), (0, 3.94, -2.09))


def bucket(low=False):
    """The bucket at pickup. The low-detail one leaves out the small parts and is
    steel all over: one mesh, about as bright from a distance as the real one."""
    bevel, frame = (0.0, "Bucket steel") if low else (0.03, "Hull graphite")
    prism("Formed bucket liner", offset(LINER, -0.06) + offset(LINER, 0.06)[::-1], -1.56, 1.56, "Bucket steel", bevel)
    for side in (-1, 1):
        prism("Bucket wall", WALL, side * 1.60 - 0.0575, side * 1.60 + 0.0575, frame, bevel)
        hub, heel = Vector((side * 1.70, HINGE.y, HINGE.z)), Vector((side * 1.655, 2.12, -1.24))
        if low:
            sweep("Short pivot link", [hub, heel], 0.088, frame, sides=4)
            continue
        link = rod("Short pivot link", hub, heel, 0.088, "Titanium", verts=10)
        cyl("Pivot link hub", 0.15, 0.16, (side * 1.68, HINGE.y, HINGE.z), (1, 0, 0), "Titanium", verts=16)
        seat(link, ("Pivot link hub", "Scoop pivot bearing"), rim(hub, heel - hub, 0.088))
    if low:
        return
    size, (_, edge, z) = WEAR_EDGE
    box("Continuous replaceable wear edge", *WEAR_EDGE, "Titanium", bevel=0.05)
    for x in (-1.28, -0.64, 0, 0.64, 1.28):
        at = (x, edge - 0.003, z + size[2] / 2 + 0.007)
        cyl("Wear edge fastener", 0.044, 0.03, at, (0, 0, 1), "Hull graphite", verts=8)
    (y0, z0), (y1, z1) = offset(LINER, 0.06)[1:]
    slope = atan2(z1 - z0, y1 - y0)
    on = (3.765 - y0) / (y1 - y0)
    for x in (-1.40, 1.40):
        box("Scoop corner marker", (0.182, 0.17, 0.038), (x, 3.765, z0 + (z1 - z0) * on + 0.008), "Livery",
            rot=Matrix.Rotation(slope, 3, "X"), bevel=0.012)


# --- The bag -----------------------------------------------------------------------------

# The filled bag's rings: height and girth, each a share of SHAPE.
RINGS = [(-0.50, 0.59), (-0.43, 0.78), (-0.23, 0.91), (0.05, 1.0), (0.29, 0.99), (0.43, 0.82), (0.50, 0.68)]
SHAPE = (3.33, 2.79, 3.79)
ROUNDNESS = 0.48
# The study's bag stood through its own fill flange; this clears the flange's face.
BAG_AFT = Vector((0, -0.03, 0))

# The frame's boxes that both detail levels or the anchors share: (size, centre), starboard side.
SLIDE_SHOE = ((0.23, 2.70, 0.18), (1.43, -3.03, -1.57))
AFT_BEAM = ((2.97, 0.23, 0.22), (0, -4.19, -1.59))
FORWARD_BEAM = ((2.90, 0.12, 0.09), (0, -1.82, -1.59))
SADDLE = ((2.18, 0.34, 0.20), (0, -3.78, 2.342))
LATCH_BASE = ((1.40, 0.54, 0.117), (0, -3.78, 2.435))
HANDLE_SHOE = ((0.23, 0.34, 0.14), (0.48, -3.78, 2.535))
HANDLE = ((0.082, 0.26, 0.082), (0.48, -3.78, 2.615))
# The starboard rib's path, just outside the full bag from the saddle down to the
# aft beam. Beginning level at the saddle keeps the square section's corners off the bag.
RIB = [(0.98, -3.86, 2.36), (1.21, -4.38, 2.36), (1.49, -4.43, 1.45), (1.49, -4.40, -0.78), (1.45, -4.17, -1.60)]


def cloth(sides=32, folded=False):
    """The bag's rings of points round BAG, scaled to hold BAG_VOLUME exactly.
    RINGS and SHAPE have to come near that volume by themselves: a bag that
    needs more scaling than this no longer has the drawn size."""
    points = []
    for k, (z, girth) in enumerate(RINGS):
        for j in range(sides):
            a = 2 * pi * j / sides
            wave = 1 + 0.012 * sin(4 * a + k * 0.83) + 0.006 * cos(9 * a - k * 0.48)
            x = copysign(abs(cos(a)) ** ROUNDNESS, cos(a))
            y = copysign(abs(sin(a)) ** ROUNDNESS, sin(a))
            points.append(Vector((x * girth * wave * SHAPE[0] / 2, y * girth * wave * SHAPE[1] / 2, z * SHAPE[2])))
    bm = cloth_mesh(points, sides)
    scale = (BAG_VOLUME / abs(bm.calc_volume())) ** (1 / 3)
    bm.free()
    assert abs(scale - 1) < 0.05, f"the bag as drawn holds {BAG_VOLUME / scale**3:.1f} m³"
    points = [p * scale for p in points]
    if folded:
        front = max(p.y for p in points)
        for i, p in enumerate(points):
            p.y = front + (p.y - front) * 0.13 + 0.022 * sin(i * 0.91)
    return points


def cloth_mesh(points, sides):
    bm = bmesh.new()
    verts = [bm.verts.new(p) for p in points]
    for row in range(len(RINGS) - 1):
        for j in range(sides):
            a, b = row * sides + j, row * sides + (j + 1) % sides
            bm.faces.new((verts[a], verts[b], verts[b + sides], verts[a + sides])).smooth = True
    bm.faces.new(verts[:sides][::-1])
    bm.faces.new(verts[-sides:])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def bag_body(name, sides=32, folded=False):
    bm = cloth_mesh(cloth(sides, folded), sides)
    _place(bm, BAG + BAG_AFT)
    return _object(name, bm, "Bag fabric")


def bag_full():
    sides = 32
    bag_body("Filled fabric", sides)
    centre = BAG + BAG_AFT
    points = cloth(sides)
    top = len(RINGS) - 1

    def at(row, column, proud):
        return centre + points[row * sides + column] * proud

    # A strap each side runs from the saddle over the top, down the front
    # corner and back underneath to the crossmember. The frame's ribs hold the
    # aft corners, where the study's straps ran through them.
    for side, front, aft in ((1, 4, 28), (-1, 12, 20)):
        over, under = at(top, aft, 1.016), at(0, aft, 1.016)
        over.y = -3.80  # inside the saddle
        path = [over, *(at(row, front, 1.016) for row in range(top, -1, -1)), under, (under.x, -4.14, -1.60)]
        sweep("Load webbing", path, 0.039, "Bag webbing", sides=6,
              hosts=("Transfer handle saddle", "Aft bag crossmember"))
    for row in (1, top - 1):
        sweep("Fabric seam", [at(row, j, 1.005) for j in range(sides)], 0.011, "Bag webbing", sides=4, closed=True)


def bag_ribs_and_beams(low=False):
    """The frame's members, from the slide shoes up to the saddle."""
    def edge(bevel):
        return 0.0 if low else bevel

    for side in (-1, 1):
        sweep("Bag frame side rib", [(side * x, y, z) for x, y, z in RIB], 0.058, "Hull graphite", sides=4,
              hosts=("Transfer handle saddle", "Aft bag crossmember", "Bag slide shoe", "Bag guide and shoe"))
    box("Aft bag crossmember", *AFT_BEAM, "Hull graphite", bevel=edge(0.06))
    box("Forward bag crossmember", *FORWARD_BEAM, "Hull graphite", bevel=edge(0.02))
    saddle = enclosing(SADDLE, LATCH_BASE) if low else SADDLE
    box("Transfer handle saddle", *saddle, "Hull graphite", bevel=edge(0.061))


def bag_frame():
    bag_ribs_and_beams()
    for side in (-1, 1):
        box("Bag slide shoe", *mirror(SLIDE_SHOE, side), "Hull graphite", bevel=0.057)
        box("Release handhold shoe", *mirror(HANDLE_SHOE, side), "Livery", bevel=0.05)
        (r, length, _), (x, y, z) = HANDLE
        rod("Bag release handle", (side * x, y - length / 2, z), (side * x, y + length / 2, z), r / 2, "Livery", verts=8)
    box("Bag transfer latch base", *LATCH_BASE, "Hull graphite", bevel=0.05)
    (_, _, h), (x, y, z) = LATCH_BASE
    label("Bag transfer marking", "BAG RELEASE", (x, y - 0.07, z + h / 2 + 0.0075), 0.115, (0, 0, 0), "Hull ceramic")
    box("Bag-side fill flange", (1.05, 0.17, 1.02), (0, -1.68, 0.44), "Hull ceramic", bevel=0.04)


# --- The low-detail drone -------------------------------------------------------------------


def low_detail():
    """The same silhouette in sharp-edged forms, from the same dimensions."""
    with node("LowDetail"):
        fairing("Vertical collector spine", SPINE, "Hull graphite", low=True)
        fairing("Lower throat support", THROAT, "Hull graphite", low=True)
        fairing("Fixed cowl transfer hood", COWL, "Hull ceramic", low=True)
        fairing("Replaceable cowl lip", LIP, "Hull graphite", low=True)
        radiators(low=True)
        chute(low=True)
        bag_ribs_and_beams(low=True)
        for side in (-1, 1):
            pod(side, low=True)
            hinge(side, low=True)
            bell = (side * NOZZLE.x, NOZZLE.y - NOZZLE_EXIT + 0.15, NOZZLE.z)
            cyl("Main bell", 0.33, 0.30, bell, (0, 1, 0), "Hull graphite", verts=8)
            panel("Work light", (side * LAMP.x, LAMP.y, LAMP.z), LAMP_AIM, 0.455, 0.10, 2 * LAMP_FACE, "Work light")
            box("Bag guide and shoe", *mirror(enclosing(BAG_GUIDE, SLIDE_SHOE), side), "Hull graphite", bevel=0.0)
            box("Release handhold", *mirror(enclosing(HANDLE_SHOE, HANDLE), side), "Livery", bevel=0.0)
    with node("LowBucket"):
        bucket(low=True)
    with node("LowBagFull"):
        bag_body("Low filled fabric", sides=16)
    with node("LowBagEmpty"):
        bag_body("Low folded fabric", sides=16, folded=True)


# --- Anchors ---------------------------------------------------------------------------------


def anchors():
    """name: (parent node, position in study coordinates, the way it points).

    An anchor's own frame matches the drone's: a jet's exhaust leaves along its
    aft axis (three.js +Z), as the main nozzles' does, and a lamp shines along
    its nose axis (three.js -Z).
    """
    exit_y = NOZZLE.y - NOZZLE_EXIT
    edge, edge_at = WEAR_EDGE
    handle, handle_at = HANDLE
    points = {
        "Drive": (None, (0, exit_y, NOZZLE.z), None),
        "ScoopMouth": ("Bucket", (0, edge_at[1] + edge[1] / 2, edge_at[2]), None),
        "BagGrapple": ("Bag", (0, handle_at[1], handle_at[2] + handle[2] / 2), None),
    }
    for side, name in ((-1, "Port"), (1, "Starboard")):
        points[f"Drive{name}"] = (None, (side * NOZZLE.x, exit_y, NOZZLE.z), None)
        lens = Vector((side * LAMP.x, LAMP.y, LAMP.z)) + LAMP_AIM * LAMP_FACE
        points[f"Lamp{name}"] = (None, lens, LAMP_AIM)
        for end in JETS:
            centre, _, out = jet(side, end)
            points[f"Jet{name}{end}"] = (None, centre + out * JET_FACE, -out)
    return points


# --- Bake and export ---------------------------------------------------------------------------


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = "Clamshell"
    scene.unit_settings.system = "METRIC"
    _parts.clear()
    return scene


def build():
    with node("HighDetail"):
        hull()
    lettering()
    with node("Bucket"):
        bucket()
    with node("Bag"):
        bag_frame()
    with node("BagFull"):
        bag_full()
    with node("BagEmpty"):
        bag_body("Folded fabric", folded=True)
    low_detail()


def signed_volume(mesh):
    """The mesh's signed volume, positive when wound outward; None if it isn't closed."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    closed = all(e.is_contiguous for e in bm.edges)
    volume = bm.calc_volume(signed=True)
    bm.free()
    return volume if closed else None


class Part:
    """A finished part: its mesh in study coordinates, and what the checks ask of it."""

    def __init__(self, ob, mesh):
        self.name = ob.name.split(".")[0]
        self.mesh = mesh
        self.lettering = ob.type == "FONT"
        self.hosts = list(ob.get("hosts", ()))
        self.seated = [Vector(p) for p in batched(ob.get("seated", ()), 3)]
        self.tree = self.turned(Matrix())

    def turned(self, matrix):
        """A search tree of the part's surface, moved by `matrix`."""
        return BVHTree.FromPolygons([matrix @ v.co for v in self.mesh.vertices], [p.vertices for p in self.mesh.polygons])

    def surface(self, step=0.03):
        """Points all over the part's surface, about `step` apart."""
        self.mesh.calc_loop_triangles()
        for t in self.mesh.loop_triangles:
            a, b, c = (self.mesh.vertices[i].co for i in t.vertices)
            n = max(1, ceil(max((b - a).length, (c - b).length, (a - c).length) / step))
            for i in range(n + 1):
                for j in range(n + 1 - i):
                    yield a + (b - a) * (i / n) + (c - a) * (j / n)


# Three odd directions, so that a ray grazing an edge is outvoted.
RAYS = [Vector(v).normalized() for v in ((0.577, 0.601, 0.553), (-0.31, 0.82, 0.48), (0.13, -0.41, 0.9))]


def inside(tree, point):
    """Whether `point` is inside a closed part: a ray from there crosses the surface an odd number of times."""
    votes = 0
    for way in RAYS:
        crossings = 0
        hit = tree.ray_cast(point, way)[0]
        while hit is not None:
            crossings += 1
            hit = tree.ray_cast(hit + way * 1e-5, way)[0]
        votes += crossings % 2
    return votes >= 2


def depth(part, tree):
    """How far the deepest point of `part` lies inside the closed part `tree`."""
    return max((tree.find_nearest(p)[3] for p in part.surface() if inside(tree, p)), default=0.0)


def evaluate():
    """Each node's parts as meshes in study coordinates, modifiers applied. Every
    part but the lettering must be closed and wound outward."""
    graph = bpy.context.evaluated_depsgraph_get()
    baked = defaultdict(list)
    for name, objects in _parts.items():
        for ob in objects:
            mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
            mesh.transform(ob.matrix_world)
            volume = signed_volume(mesh)
            if ob.type == "FONT":
                assert volume is None
            else:
                assert volume is not None, f"{name} / {ob.name} isn't a closed mesh"
                assert volume > 0, f"{name} / {ob.name} is wound inside out"
            if ob.get("jacket"):
                paint_jacket(mesh)
            baked[name].append(Part(ob, mesh))
    for objects in _parts.values():
        for ob in objects:
            bpy.data.objects.remove(ob, do_unlink=True)
    return baked


def check_attached(baked):
    """Every part must touch the rest of its group: nothing floats, and nothing
    is sealed out of sight inside another part."""
    for group in (["HighDetail"], ["Bucket"], ["Bag", "BagFull"], ["Bag", "BagEmpty"], ["LowDetail", "LowBagFull"],
                  ["LowDetail", "LowBagEmpty"], ["LowBucket"]):
        solid = [part for name in group for part in baked[name] if not part.lettering]
        trees = [part.tree for part in solid]
        reached, todo = {0}, [0]
        while todo:
            tree = trees[todo.pop()]
            for i, other in enumerate(trees):
                if i not in reached and tree.overlap(other):
                    reached.add(i)
                    todo.append(i)
        loose = [solid[i].name for i in range(len(solid)) if i not in reached]
        assert not loose, f"{' + '.join(group)}: floating or buried parts: {loose}"


def level(name):
    """The detail level a node belongs to."""
    parent = NODES[name][0]
    return level(parent) if parent else name


def check_seated(baked):
    """Every point given to seat() must be inside one of its hosts, so no cut end
    or edge that should be buried shows."""
    for name, parts in baked.items():
        around = [part for other, others in baked.items() if level(other) == level(name) for part in others]
        for part in parts:
            hosts = [other.tree for other in around if other.name in part.hosts]
            out = [tuple(round(c, 3) for c in p) for p in part.seated if not any(inside(tree, p) for tree in hosts)]
            assert not out, f"{name} / {part.name} sticks out of {' and '.join(part.hosts)} at {out}"


def check_bucket(baked):
    """Through its swing, and 2° past both ends, the bucket must hang from both
    bearings and touch nothing but its hinges."""
    to_hinge, back = Matrix.Translation(HINGE), Matrix.Translation(-HINGE)
    for hull, name in (("HighDetail", "Bucket"), ("LowDetail", "LowBucket")):
        for angle in range(-2, BUCKET_SWING + 3, 4):
            turn = to_hinge @ Matrix.Rotation(radians(angle), 4, "X") @ back
            touched = [part.name for moving in baked[name] for part in baked[hull]
                       if not part.lettering and moving.turned(turn).overlap(part.tree)]
            stray = set(touched) - {"Scoop pivot bearing", "Outboard hinge mount"}
            assert not stray, f"at {angle}° {name} runs into {sorted(stray)}"
            hung = sum(any(link.turned(turn).overlap(part.tree) for link in baked[name])
                       for part in baked[hull] if part.name == "Scoop pivot bearing")
            assert hung == 2, f"at {angle}° {name} hangs from {hung} of its 2 bearings"


# How far the frame's parts may press into the full bag, in metres. The parts not
# named here, the ribs above all, have to stay outside.
GRIP = {"Transfer handle saddle": 0.06, "Aft bag crossmember": 0.06, "Bag-side fill flange": 0.13}


def check_bag(baked):
    """The full bag must stay clear of the hull all along its slide, and its frame
    must hold the bag without cutting into the fabric."""
    for hull, frame, name in (("HighDetail", "Bag", "BagFull"), ("LowDetail", "LowDetail", "LowBagFull")):
        fabric = next(part for part in baked[name] if part.name.endswith("fabric"))
        for part in baked[frame]:
            if part.lettering or not part.tree.overlap(fabric.tree):
                continue
            sunk = max(depth(part, fabric.tree), depth(fabric, part.tree))
            assert sunk <= GRIP.get(part.name, 0), f"{name}: {part.name} sinks {sunk * 1000:.0f} mm into the bag"
        if frame == hull:
            continue  # the low-detail bag doesn't slide
        for step in range(0, 27):
            slid = Matrix.Translation((0, -step / 10, 0))
            hit = {part.name for moving in baked[name] for part in baked[hull] if moving.turned(slid).overlap(part.tree)}
            assert not hit, f"{name}, {step / 10} m out, runs into {sorted(hit)}"


def join(name, mat, meshes, origin):
    """One mesh of every face of `meshes` painted `mat`, keeping its shading, round `origin`."""
    verts, faces, normals = [], [], []
    for mesh in meshes:
        index = {}
        for p in mesh.polygons:
            if mesh.materials[p.material_index].name != mat:
                continue
            for v in p.vertices:
                if v not in index:
                    index[v] = len(verts)
                    verts.append(mesh.vertices[v].co - origin)
            faces.append([index[v] for v in p.vertices])
            normals.extend(mesh.corner_normals[c].vector.copy() for c in p.loop_indices)
    joined = bpy.data.meshes.new(name)
    joined.from_pydata(verts, [], faces)
    joined.materials.append(material(mat))
    joined.normals_split_custom_set(normals)
    joined.calc_loop_triangles()
    return joined


def bake(scene):
    """Makes the node tree, with one mesh per material under each node."""
    baked = evaluate()
    for check in (check_attached, check_seated, check_bucket, check_bag):
        check(baked)
    nodes = {}
    for name, (parent, origin) in NODES.items():
        # showTugNumber (models.ts) hides anything called Numeral… but the exact
        # name it wants, so a numeral is the mesh itself, with nothing under it.
        numeral = name in NUMERALS
        meshes = [part.mesh for part in baked[name]]
        ob = bpy.data.objects.new(name, join(name, "Marking dark", meshes, origin) if numeral else None)
        ob.empty_display_size = 0.5
        ob.parent = nodes.get(parent)
        ob.location = origin - (NODES[parent][1] if parent else ORIGIN)
        scene.collection.objects.link(ob)
        nodes[name] = ob
        if numeral:
            continue
        for mat in sorted({m.materials[p.material_index].name for m in meshes for p in m.polygons}):
            part = f"{name} · {mat}"
            child = bpy.data.objects.new(part, join(part, mat, meshes, origin))
            child.parent = ob
            scene.collection.objects.link(child)
    for name, (parent, at, aim) in anchors().items():
        ob = bpy.data.objects.new(name, None)
        ob.empty_display_type = "ARROWS"
        ob.empty_display_size = 0.3
        ob.parent = nodes.get(parent)
        ob.location = Vector(at) - (NODES[parent][1] if parent else ORIGIN)
        if aim is not None:
            ob.rotation_mode = "QUATERNION"
            ob.rotation_quaternion = Vector((0, 1, 0)).rotation_difference(Vector(aim))
        scene.collection.objects.link(ob)
    bpy.data.orphans_purge(do_recursive=True)
    return nodes


def stats(nodes):
    """Triangles and meshes of every node, and of each detail level as it's drawn."""
    own = {}
    for name, ob in nodes.items():
        meshes = [c.data for c in (ob, *ob.children) if c.type == "MESH" and (c == ob or c.name not in nodes)]
        own[name] = (sum(len(m.loop_triangles) for m in meshes), len(meshes))
    drawn = {
        "HighDetail": ("HighDetail", "Numeral01", "Bucket", "Bag", "BagFull"),
        "LowDetail": ("LowDetail", "LowBucket", "LowBagFull"),
    }
    totals = {level: tuple(sum(own[n][i] for n in names) for i in (0, 1)) for level, names in drawn.items()}
    for level, (triangles, _) in totals.items():
        assert triangles <= BUDGET[level], f"{level} draws {triangles} triangles"
    return own, totals


def export():
    GLB.parent.mkdir(parents=True, exist_ok=True)
    for ob in bpy.context.scene.objects:
        ob.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(GLB), export_format="GLB", use_selection=True, export_apply=True, export_yup=True,
        export_texcoords=False, export_normals=True, export_tangents=False, export_materials="EXPORT",
        export_cameras=False, export_lights=False, export_extras=False, export_animations=False,
    )


def main():
    assert bpy.app.background, "run this headless: it empties the open file"
    scene = clear()
    build()
    nodes = bake(scene)
    own, totals = stats(nodes)
    export()
    # The saved scene opens as the client first shows the drone.
    for name in HIDDEN:
        for ob in (nodes[name], *nodes[name].children_recursive):
            ob.hide_render = True
            ob.hide_set(True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
    for name, (triangles, meshes) in own.items():
        print(f"{name:12s} {triangles:6d} triangles  {meshes} meshes")
    for level, (triangles, meshes) in totals.items():
        print(f"{level} as drawn: {triangles} triangles in {meshes} meshes")


if __name__ == "__main__":
    main()
