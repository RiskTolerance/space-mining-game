"""The Sidecar mining tug: the game model.

The geometry follows the Sidecar layout study (assets/concepts/tug-layouts/
build.py, picked 2026-11-21) part for part, made ready for the game:

- the payload, tank envelopes, cutaway guides and test props are left out;
- every part is sorted into the hull, its glass, the cabin or a tug numeral;
- the bulkheads round the two pressure hatches are closed;
- labels become meshes; screen readouts are left for the game to draw;
- each display's face and each control stays a named mesh of its own, for the
  game to draw on and work (docs/design/sidecar-tug.md has the naming contract);
- every other mesh is joined per material, and the empties the client reads are added.

Blender frame: metres, nose +Y, up +Z, starboard +X. The origin is the ship's
position on the server: on the thrust axis, at the middle of the cargo deck.
The glTF exporter turns this into three.js's nose -Z, up +Y.

Live Blender (the MCP), with nothing unsaved open:
    import runpy; runpy.run_path("<repo>/assets/tug/build.py", run_name="tug")["main"]()
Headless:
    Blender -b --factory-startup --python assets/tug/build.py
Both save assets/tug/tug.blend and export client/public/models/tug.glb.
Materials are flat base colours until the model is final (no texture pass).
"""

from contextlib import contextmanager
from math import atan, cos, pi, radians, sin
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
REPO = HERE.parent.parent
import cab_checks  # noqa: E402  (next to this file, which Blender doesn't search)

BLEND = HERE / "tug.blend"
GLB = REPO / "client" / "public" / "models" / "tug.glb"

# --- Materials -----------------------------------------------------------------

# name: (sRGB base colour, roughness, metallic), from the layout study.
PALETTE = {
    "Hull ceramic": ("#E2DFD6", 0.44, 0.09),
    "Hull graphite": ("#30373C", 0.5, 0.35),
    "Ceramic": ("#D6D6CB", 0.37, 0.18),
    "Cream": ("#F1EDE0", 0.43, 0.08),
    "Backing": ("#202B34", 0.46, 0.35),
    "Gasket": ("#101C24", 0.38, 0.1),
    "Deck": ("#4E666D", 0.78, 0.0),
    "Slate": ("#718891", 0.53, 0.32),
    "Livery": ("#EF5B27", 0.42, 0.13),
    "Titanium": ("#8D7459", 0.35, 0.67),
    "Radiator ceramic": ("#C9CCCA", 0.55, 0.08),
    "Woven footplate": ("#55636A", 0.76, 0.20),
    "Cabin liner": ("#B7B9B1", 0.64, 0.03),
    "Plinth enamel": ("#6B787C", 0.61, 0.22),
    "Screen face": ("#101C23", 0.32, 0.13),
    "Safety yellow": ("#FFC20F", 0.48, 0.05),
    "Flag": ("#FFC20F", 0.55, 0.0),  # what a tripped breaker or a shut valve uncovers
    "Windscreen": ("#2C657C", 0.13, 0.0),
    # Lit: lamp diffusers, screen and floor traces, and luminous lettering.
    "Hot": ("#FFD9A2", 0.38, 0.0),
    "Cool": ("#9DDFD8", 0.38, 0.0),
    "Text": ("#C5DCDA", 0.55, 0.0),
    # Painted lettering, in the hull's two colours.
    "Marking dark": ("#30373C", 0.5, 0.2),
    "Marking light": ("#E2DFD6", 0.44, 0.05),
}
EMISSION = {"Hot": 1.0, "Cool": 1.1, "Text": 0.32, "Flag": 0.32}
GLASS_ALPHA = 0.15
# Lettering is a single sheet of faces, so it's drawn from both sides.
DOUBLE_SIDED = {"Text", "Marking dark", "Marking light"}
# Labels painted in a hull colour use the matching marking material.
MARKING = {"Hull graphite": "Marking dark", "Backing": "Marking dark", "Hull ceramic": "Marking light"}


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
    if name == "Windscreen":
        bsdf.inputs["Alpha"].default_value = GLASS_ALPHA
        try:
            m.surface_render_method = "BLENDED"
        except (AttributeError, TypeError):
            m.blend_method = "BLEND"
    m.use_backface_culling = name not in DOUBLE_SIDED
    m.diffuse_color = colour
    return m


# --- Parts -------------------------------------------------------------------------

# Exterior: the hull and everything on it. Glass: the cab's panes. Interior:
# the crew module's rooms, drawn for the local crew and through the windows.
PARTS = ("Exterior", "Glass", "Interior", "Numeral01", "Numeral02")
# Each seat's laid-out harness is one mesh, which the client hides while someone sits there in their own.
HARNESSES = {"Pilot": "Harness · Pilot", "Cutter": "Harness · Cutter"}
# Meshes the client addresses one by one, never joined.
SEPARATE = ("Screens", "Controls")
_part = None


@contextmanager
def part(name):
    global _part
    previous = _part
    _part = bpy.data.collections[name]
    try:
        yield
    finally:
        _part = previous


def _link(ob):
    _part.objects.link(ob)


# --- Geometry helpers (from assets/concepts/blockout.py) ---------------------------


def _object(name, bm, mat, bevel=0.0, smooth=False):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
    ob = bpy.data.objects.new(name, me)
    _link(ob)
    ob.data.materials.append(material(mat))
    if bevel > 0:
        mod = ob.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 1
        mod.limit_method = "ANGLE"
        mod.angle_limit = radians(40)
        mod.harden_normals = True
    return ob


def _place(bm, loc, rot):
    m = Matrix.Translation(Vector(loc))
    if rot is not None:
        if isinstance(rot, Matrix):
            m = m @ rot.to_4x4()
        else:
            m = m @ Matrix.Rotation(rot[2], 4, "Z") @ Matrix.Rotation(rot[1], 4, "Y") @ Matrix.Rotation(rot[0], 4, "X")
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)


def box(name, size, loc, mat, rot=None, bevel=0.06):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    _place(bm, loc, rot)
    return _object(name, bm, mat, bevel)


def span(name, lo, hi, mat, bevel=0.06):
    lo, hi = Vector(lo), Vector(hi)
    return box(name, hi - lo, (lo + hi) / 2, mat, bevel=bevel)


def _frame_to(axis):
    return Vector((0, 0, 1)).rotation_difference(Vector(axis).normalized()).to_matrix()


def _autosmooth(ob, angle=40):
    me = ob.data
    for p in me.polygons:
        p.use_smooth = True
    try:
        me.set_sharp_from_angle(angle=radians(angle))
    except Exception:
        pass


def cyl(name, r, length, loc, axis, mat, verts=24, bevel=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=verts, radius1=r, radius2=r, depth=length)
    _place(bm, loc, _frame_to(axis))
    ob = _object(name, bm, mat, bevel)
    _autosmooth(ob)
    return ob


def rod(name, a, b, r, mat, verts=12):
    a, b = Vector(a), Vector(b)
    return cyl(name, r, (b - a).length, (a + b) / 2, b - a, mat, verts=verts)


def bar(name, a, b, w, mat, up=(0, 0, 1)):
    """Square member from point a to point b."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = Vector(up)
    if abs(d.dot(u)) > 0.95:
        u = Vector((1, 0, 0))
    x = d.cross(u).normalized()
    y = d.cross(x)  # right-handed, so the box isn't mirrored inside out
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector((w, w, (b - a).length)), verts=bm.verts)
    _place(bm, (a + b) / 2, Matrix((x, y, d)).transposed())
    return _object(name, bm, mat, 0.0)


def frame_round(name, outline, w, mat):
    """A square member along every side of a flat `outline`, mitred at its corners."""
    points = [Vector(p) for p in outline]
    normal = sum((a.cross(b) for a, b in zip(points, points[1:] + points[:1])), Vector()).normalized()
    bm, rings = bmesh.new(), []
    for a, b, c in zip(points[-1:] + points[:-1], points, points[1:] + points[:1]):
        # Across the side before the corner and across the side after it: the mitre's edge is `w` / 2 along both.
        one, two = normal.cross((b - a).normalized()), normal.cross((c - b).normalized())
        into = (one + two) / (1 + one.dot(two))
        rings.append([bm.verts.new(b + (into * i + normal * j) * w / 2) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    for a, b in zip(rings, rings[1:] + rings[:1]):
        for i in range(4):
            j = (i + 1) % 4
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return _object(name, bm, mat)


def prism(name, outline, axis, lo, hi, mat, bevel=0.06):
    """Extrude a 2D outline between lo and hi along `axis`: x → (y, z), y → (x, z), z → (x, y)."""
    bm = bmesh.new()

    def p3(u, v, w):
        if axis == "x":
            return Vector((w, u, v))
        if axis == "y":
            return Vector((u, w, v))
        return Vector((u, v, w))

    a = [bm.verts.new(p3(u, v, lo)) for u, v in outline]
    b = [bm.verts.new(p3(u, v, hi)) for u, v in outline]
    n = len(outline)
    bm.faces.new(a[::-1])
    bm.faces.new(b)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((a[i], a[j], b[j], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return _object(name, bm, mat, bevel)


def lathe(name, profile, loc, axis, mat, seg=32):
    """Revolve (r, t) points about `axis` through `loc`; t runs along the axis."""
    bm = bmesh.new()
    rings = []
    for r, t in profile:
        rings.append([bm.verts.new((r * cos(2 * pi * i / seg), r * sin(2 * pi * i / seg), t)) for i in range(seg)])
    for k in range(len(rings) - 1):
        for i in range(seg):
            j = (i + 1) % seg
            bm.faces.new((rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    _place(bm, loc, _frame_to(axis))
    ob = _object(name, bm, mat, 0.0)
    _autosmooth(ob)
    return ob


def panel(name, centre, normal, up, w, h, t, mat):
    """Flat plate of size w × h, thickness t, facing `normal`."""
    n = Vector(normal).normalized()
    u = Vector(up).normalized()
    x = u.cross(n).normalized()
    u = n.cross(x)
    return box(name, (w, h, t), centre, mat, rot=Matrix((x, u, n)).transposed(), bevel=0.0)


def ring(name, R, r, loc, axis, mat, seg=24, minor=10):
    prof = [(R + r * cos(2 * pi * i / minor), r * sin(2 * pi * i / minor)) for i in range(minor + 1)]
    return lathe(name, prof, loc, axis, mat, seg=seg)


# --- Layout-study helpers (from assets/concepts/tug-layouts/build.py) ---------------


def panel_mesh(name, points, mat, thickness=0.08, bevel=0.025, faces=None):
    """A plate over `points`: one face round all of them, unless `faces` lists several by their points' numbers."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces or [tuple(range(len(points)))])
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    _link(obj)
    obj.data.materials.append(material(mat))
    if thickness:
        shell = obj.modifiers.new("Plate thickness", "SOLIDIFY")
        shell.thickness = thickness
        shell.offset = 0
    if bevel:
        edge = obj.modifiers.new("Edge radius", "BEVEL")
        edge.width = bevel
        edge.segments = 2
    return obj


def section(y, centre, half, floor, roof, chamfer):
    """Eight vertices of a chamfered cross section, beginning at the underside."""
    x, c = centre, chamfer
    return [(x - half + c, y, floor), (x + half - c, y, floor),
            (x + half, y, floor + c), (x + half, y, roof - c),
            (x + half - c, y, roof), (x - half + c, y, roof),
            (x - half, y, roof - c), (x - half, y, floor + c)]


def fairing(name, profiles, mat):
    rings = [section(*profile) for profile in profiles]
    faces = [tuple(reversed(range(8)))]
    for j in range(len(rings) - 1):
        for i in range(8):
            k = (i + 1) % 8
            faces.append((8 * j + i, 8 * j + k, 8 * (j + 1) + k, 8 * (j + 1) + i))
    faces.append(tuple(range(8 * (len(rings) - 1), 8 * len(rings))))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([p for r in rings for p in r], [], faces)
    mesh.update()
    mesh.flip_normals()  # the faces above wind inwards
    obj = bpy.data.objects.new(name, mesh)
    _link(obj)
    obj.data.materials.append(material(mat))
    edge = obj.modifiers.new("Edge radius", "BEVEL")
    edge.width = 0.075
    edge.segments = 3
    edge.harden_normals = True
    return obj


def label(name, body, location, size=0.16, rotation=(0, 0, 0), mat="Text"):
    data = bpy.data.curves.new(name, "FONT")
    data.body = body
    data.align_x = "CENTER"
    data.size = size
    data.resolution_u = 3
    obj = bpy.data.objects.new(name, data)
    _link(obj)
    obj.location = location
    obj.rotation_euler = rotation
    obj.data.materials.append(material(MARKING.get(mat, mat)))
    return obj


# --- Helpers for the cab's finer parts ------------------------------------------------

# Both faces are macOS's own, like the client's (style.css). The visual identity's Sofia Sans
# Extra Condensed replaces them once the repository hosts it.
FONTS = {"plain": "/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf",
         "narrow": "/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf"}
_caps = {}


def _coarser(points, slack):
    """The outline `points` without the ones that lie within `slack` of the line past them (Douglas-Peucker)."""
    if len(points) < 3:
        return points
    a, b = points[0], points[-1]
    along = b - a
    off = [(q - a - along * ((q - a).dot(along) / max(along.length_squared, 1e-18))).length for q in points[1:-1]]
    far = max(range(len(off)), key=off.__getitem__)
    if off[far] <= slack:
        return [a, b]
    return _coarser(points[: far + 2], slack)[:-1] + _coarser(points[far + 1 :], slack)


def _plain_outline(ob, slack):
    """Refills a line of text from its outline with fewer points, none of them `slack` metres out of place."""
    mesh = bpy.data.meshes.new_from_object(ob)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-7)
    onward = {e.link_loops[0].vert: e.link_loops[0].link_loop_next.vert for e in bm.edges if len(e.link_loops) == 1}
    data = bpy.data.curves.new(ob.name, "CURVE")
    data.dimensions, data.fill_mode = "2D", "BOTH"
    while onward:
        start = max(onward, key=lambda v: (v.co.x, v.co.y))  # an extreme point, so it's a true corner of its letter
        loop, v = [], start
        while v in onward:
            loop.append(v.co.copy())
            v = onward.pop(v)
        far = max(range(len(loop)), key=lambda i: (loop[i] - loop[0]).length)
        loop = _coarser(loop[: far + 1], slack)[:-1] + _coarser(loop[far:] + loop[:1], slack)[:-1]
        if len(loop) > 2:
            spline = data.splines.new("POLY")
            spline.points.add(len(loop) - 1)
            for point, co in zip(spline.points, loop):
                point.co = (co.x, co.y, 0, 1)
            spline.use_cyclic_u = True
    bm.free()
    bpy.data.meshes.remove(mesh)
    return data


def lettering(name, body, at, turn, cap, mat="Text", align="CENTER", font="narrow"):
    """One line of text with capitals `cap` metres tall, its capitals' middle at `at`."""
    def curve(text, size):
        data = bpy.data.curves.new(name, "FONT")
        data.body, data.size, data.align_x = text, size, align
        data.font = bpy.data.fonts.load(FONTS[font], check_existing=True)
        data.resolution_u = 1 if cap < 0.02 else 2
        return data

    if font not in _caps:
        probe = bpy.data.objects.new("Capital", curve("H", 1))
        mesh = bpy.data.meshes.new_from_object(probe)
        _caps[font] = max(v.co.y for v in mesh.vertices)
        bpy.data.objects.remove(probe)
        bpy.data.meshes.remove(mesh)
    # A 25th of a capital's height is under a pixel wherever the cab's lettering is read from.
    whole = bpy.data.objects.new(name, curve(body, cap / _caps[font]))
    data, text = _plain_outline(whole, cap / 25), whole.data
    bpy.data.objects.remove(whole)
    bpy.data.curves.remove(text)
    data.materials.append(material(mat))
    ob = bpy.data.objects.new(name, data)
    _link(ob)
    ob.matrix_world = Matrix.Translation(Vector(at) - Vector(turn.col[1]) * cap / 2) @ turn.to_4x4()
    ob["cap"] = cap  # for the cab's checks
    return ob


def soften(ob, segments=1):
    """Rounds a bevelled part's edges in the light: its faces stay flat, its bevels blend between them."""
    for p in ob.data.polygons:
        p.use_smooth = True
    for m in ob.modifiers:
        if m.type == "BEVEL":
            m.segments = segments
    return ob


def _smooth_path(points, bend, fine=True):
    """The polyline through `points` with each corner cut back by `bend`, and rounded if `fine`."""
    points = [Vector(p) for p in points]
    out = [points[0]]
    for a, b, c in zip(points, points[1:], points[2:]):
        k = min(bend, (a - b).length * 0.45, (c - b).length * 0.45)
        p, q = b + (a - b).normalized() * k, b + (c - b).normalized() * k
        out += [p, p.lerp(b, 0.5).lerp(b.lerp(q, 0.5), 0.5), q] if fine else [p, q]
    return out + [points[-1]]


def loft(name, rings, mat, seg=10, power=2.0, caps=True):
    """A smooth skin through cross-sections: each ring is (centre, half-axis a, half-axis b).

    `power` squares the sections off: 2 is an ellipse, 4 nearly a rounded box.
    """
    bm = bmesh.new()
    loops = []
    for centre, a, b in rings:
        centre, a, b = Vector(centre), Vector(a), Vector(b)
        loop = []
        for i in range(seg):
            c, s = cos(2 * pi * i / seg), sin(2 * pi * i / seg)
            k = (abs(c) ** power + abs(s) ** power) ** (-1 / power)
            loop.append(bm.verts.new(centre + a * c * k + b * s * k))
        loops.append(loop)
    for lo, hi in zip(loops, loops[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            bm.faces.new((lo[i], lo[j], hi[j], hi[i]))
    if caps:
        bm.faces.new(loops[0][::-1])
        bm.faces.new(loops[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = _object(name, bm, mat)
    _autosmooth(ob, 50)
    return ob


def tube(name, points, r, mat, seg=6, bend=0.03, fine=True):
    """A cable or bent rail of radius `r` along `points`, its corners rounded (only cut off, without `fine`)."""
    path = _smooth_path(points, bend, fine)
    rings, side = [], None
    for i, p in enumerate(path):
        along = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        if side is None:
            side = along.orthogonal().normalized()
        side = (side - along * side.dot(along)).normalized()
        rings.append((p, side * r, along.cross(side) * r))
    ob = loft(name, rings, mat, seg)
    ob["ends"] = [*path[0], *path[-1]]  # for the cab's checks
    return ob


def solid(name, points, mat, bevel=0.006):
    """The convex hull of `points`."""
    bm = bmesh.new()
    for p in points:
        bm.verts.new(Vector(p))
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.delete(bm, geom=[g for g in set(out["geom_interior"] + out["geom_unused"])
                               if isinstance(g, bmesh.types.BMVert)], context="VERTS")
    bmesh.ops.dissolve_limit(bm, angle_limit=radians(1), verts=bm.verts, edges=bm.edges)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return soften(_object(name, bm, mat, bevel))


def skin(name, loops, mat, back=False, front=False):
    """A surface through `loops` of as many points each, from back to front; `back` and `front` close its ends."""
    bm = bmesh.new()
    rows = [[bm.verts.new(p) for p in loop] for loop in loops]
    for a, b in zip(rows, rows[1:]):
        for i in range(len(a)):
            j = (i + 1) % len(a)
            bm.faces.new((a[i], a[j], b[j], b[i]))
    if back:
        bm.faces.new(rows[0][::-1])
    if front:
        bm.faces.new(rows[-1])
    ob = _object(name, bm, mat)
    _autosmooth(ob, 30)
    return ob


def strip(name, points, wide, thick, mat, across, bevel=0.0):
    """One flat bar, `wide` along `across` and `thick` the other way, folded at each of `points`."""
    points, across = [Vector(p) for p in points], Vector(across).normalized()
    ways = [(b - a).normalized() for a, b in zip(points, points[1:])]
    bm = bmesh.new()
    rows = []
    for i, p in enumerate(points):
        before, after = ways[max(i - 1, 0)], ways[min(i, len(ways) - 1)]
        out = (before + after).cross(across).normalized()
        k = thick / 2 / out.dot(after.cross(across).normalized())  # a mitre, so the bar keeps its thickness round the fold
        rows.append([bm.verts.new(p + across * u * wide / 2 + out * v * k) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    for a, b in zip(rows, rows[1:]):
        for i in range(4):
            j = (i + 1) % 4
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = _object(name, bm, mat, bevel)
    return soften(ob) if bevel else ob


class Face:
    """A flat face that parts are mounted on: x to the right of whoever reads it, y up it, z out of it."""

    def __init__(self, centre, normal, up):
        self.o, self.n = Vector(centre), Vector(normal).normalized()
        self.x = Vector(up).cross(self.n).normalized()
        self.y = self.n.cross(self.x)
        self.turn = Matrix((self.x, self.y, self.n)).transposed()

    def at(self, x=0.0, y=0.0, z=0.0):
        return self.o + self.x * x + self.y * y + self.n * z

    def moved(self, x=0.0, y=0.0, z=0.0, turn=0.0):
        """The same face about another point of it, turned anticlockwise by `turn`."""
        up = self.y * cos(turn) - self.x * sin(turn)
        return Face(self.at(x, y, z), self.n, up)

    def box(self, name, x, y, w, h, t, mat, z=0.0, bevel=0.003):
        """A block `w` × `h` standing `t` off the level `z`."""
        ob = box(name, (w, h, t), self.at(x, y, z + t / 2), mat, rot=self.turn, bevel=bevel)
        return soften(ob) if bevel else ob

    def plate(self, name, outline, t, mat, z=0.0, bevel=0.002):
        """A plate cut to an outline of (x, y) points, standing `t` off the level `z`."""
        bm = bmesh.new()
        back, front = ([bm.verts.new(self.at(x, y, z + lift)) for x, y in outline] for lift in (0, t))
        bm.faces.new(back[::-1])
        bm.faces.new(front)
        for i in range(len(outline)):
            j = (i + 1) % len(outline)
            bm.faces.new((back[i], back[j], front[j], front[i]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        return soften(_object(name, bm, mat, bevel))

    def disc(self, name, x, y, r, t, mat, z=0.0, seg=16, bevel=0.0):
        ob = cyl(name, r, t, self.at(x, y, z + t / 2), self.n, mat, verts=seg, bevel=bevel)
        return ob

    def mark(self, name, outlines, mat, z=0.0):
        """Flat shapes printed on the face at the level `z`, each an anticlockwise outline of (x, y) points."""
        bm = bmesh.new()
        for outline in outlines:
            bm.faces.new([bm.verts.new(self.at(x, y, z)) for x, y in outline])
        return _object(name, bm, mat)

    def spot(self, name, x, y, r, mat, z=0.0, seg=12):
        """A flat printed disc."""
        return self.mark(name, [[(x + r * cos(2 * pi * i / seg), y + r * sin(2 * pi * i / seg)) for i in range(seg)]], mat, z)

    def text(self, body, x, y, cap, mat="Text", align="CENTER", z=0.0, font="narrow"):
        return lettering("Label " + body, body, self.at(x, y, z + 0.0008), self.turn, cap, mat, align, font)

    def bezel(self, name, x, y, w, h, mat="Gasket", rim=0.006, depth=0.007, z=0.0):
        """A frame round a `w` × `h` opening, its inside edge sloping down to the glass."""
        loops = [(rim, 0.0), (rim, depth * 0.6), (rim - 0.002, depth), (0.0015, depth), (-0.0005, 0.0006)]
        bm = bmesh.new()
        rings = [[bm.verts.new(self.at(x + i * (w / 2 + out), y + j * (h / 2 + out), z + lift))
                  for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for out, lift in loops]
        for a, b in zip(rings, rings[1:]):
            for i in range(4):
                j = (i + 1) % 4
                bm.faces.new((a[i], a[j], b[j], b[i]))
        return _object(name, bm, mat)

    def screws(self, *spots, r=0.0045, mat="Slate", z=0.0):
        """Flush fasteners: low six-sided domes."""
        for x, y in spots:
            bm = bmesh.new()
            foot, top = ([bm.verts.new(self.at(x + k * cos(i * pi / 3), y + k * sin(i * pi / 3), z + lift)) for i in range(6)]
                         for k, lift in ((r, 0.0), (r * 0.7, 0.0018)))
            bm.faces.new(top)
            for i in range(6):
                j = (i + 1) % 6
                bm.faces.new((foot[i], foot[j], top[j], top[i]))
            _object("Fastener", bm, mat)

    def louvre(self, name, x, y, w, h, count, mat="Hull graphite", z=0.0):
        """An air outlet: slats in a dark recess."""
        self.box(name + " recess", x, y, w, h, 0.003, "Gasket", z, bevel=0)
        self.bezel(name + " frame", x, y, w, h, mat, rim=0.008, depth=0.009, z=z)
        pitch = h / count
        for i in range(count):
            slat = self.moved(x, y - h / 2 + pitch * (i + 0.5), z + 0.0055)
            tilt = Matrix.Rotation(radians(32), 3, "X")
            box(name + " slat", (w - 0.002, pitch * 0.62, 0.0022), slat.o, mat, rot=slat.turn @ tilt, bevel=0)

    def grab(self, name, a, b, off=0.045, r=0.0105, mat="Livery"):
        """A grab handle between two (x, y) points, standing `off` the face on its own feet."""
        a, b = Vector(a), Vector(b)
        tube(name, [self.at(*a, -0.002), self.at(*a, off), self.at(*b, off), self.at(*b, -0.002)], r, mat, seg=8, bend=0.022)
        for p in (a, b):
            self.disc(name + " foot", *p, r * 1.75, 0.005, "Hull graphite", seg=10)


# --- Screens and controls --------------------------------------------------------------

# What bake() needs to finish each control, by the object's name while building.
_controls = {}
# The names of the pieces the cab is made of, for its checks.
_cab = set()


def screen(face, seat, name, x, y, w, h, z):
    """Adds the display `Screen · <seat> · <name>`: a bare rectangle `w` × `h` on `face`, centred at x, y, z.

    Its texture coordinates run from 0 to 1 across it as its viewer sees it: u to
    the right, v up. Its bezel is a part of the cab like any other.
    """
    title = f"Screen · {seat} · {name}"
    mesh = bpy.data.meshes.new(title)
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    mesh.from_pydata([face.x * i * w / 2 + face.y * j * h / 2 for i, j in corners], [], [(0, 1, 2, 3)])
    mesh.materials.append(material("Screen face"))
    for loop, (i, j) in zip(mesh.uv_layers.new(name="UVMap").data, corners):
        loop.uv = ((i + 1) / 2, (j + 1) / 2)
    ob = bpy.data.objects.new(title, mesh)
    if ob.name != title:  # Blender numbers a repeated name, which would break the client's lookup
        raise ValueError(f"Two parts are named {title!r}")
    ob.location = face.at(x, y, z)
    bpy.data.collections["Screens"].objects.link(ob)
    return ob


def control(ob, panel, name, pivot, motion, axis, travel, trim=None):
    """Exports `ob` as `Control · <panel> · <name>`, with its origin at `pivot`.

    `motion`, `axis` and `travel` tell the client how the control moves (glTF extras):
    - "press": a key that sinks `travel` metres against `axis`, which points out of the panel;
    - "toggle": a switch that tips about `axis`, which points to its viewer's
      right, so a positive turn of `travel` radians tips the switch's outer end down;
    - "turn": a knob that turns `travel` radians about `axis`, which points out of the panel.
    Controls are built in their healthy state: breakers closed, valves open, pumps running.
    `trim` is a second object that moves with the control, in another material.
    """
    for piece in filter(None, (ob, trim)):
        _part.objects.unlink(piece)
        bpy.data.collections["Controls"].objects.link(piece)
    _controls[ob.name] = (f"{panel} · {name}", Vector(pivot), motion, Vector(axis).normalized(), travel, trim and trim.name)


# --- The crew module -----------------------------------------------------------------

# Crew module: centre x, deck height, aft and forward ends, half-width.
CABIN = (-4.58, -0.11, -7.15, 8.17, 2.12)
SEAT_Y = 6.12
# Above the deck: 0.87 m above the seat cushion, a tall seated crew member.
# From here the glass straight ahead runs from 18.5° above the horizon (the
# camera's case) to 18.0° below it (Main's hood), so the crosshair sits in the
# window's middle.
EYE_HEIGHT = 1.28
BULKHEADS = (2.39, -2.94)
# Pressure shell cross sections: y, centre x, half-width, floor, roof, chamfer.
PROFILES = [(-7.31, -4.58, 2.16, -0.32, 2.83, 0.38), (-5.32, -4.58, 2.25, -0.33, 3.00, 0.41),
            (5.25, -4.58, 2.25, -0.30, 3.00, 0.34), (8.42, -4.55, 1.74, -0.27, 1.94, 0.29)]
RAKE = 0.28
SHELL = 0.14  # pressure skin thickness
# Wall handrails, clear of the bulkheads and over the liners.
HANDRAILS = (-6.2, -3.6, -0.04, 3.04)
STATIONS = [("BUS", 0.06, 1, 5), ("COOLANT", -1.26, -1, 4), ("PRESSURE", -5.51, -1, 3)]
# The aft room's roof rises from PROFILES[0] to PROFILES[1].
AFT_SLOPE = (PROFILES[1][4] - PROFILES[0][4]) / (PROFILES[1][0] - PROFILES[0][0])


def ceiling_at(y):
    """Height of the ceiling (the roof skin's inside face) at y."""
    t = min(max((y - PROFILES[0][0]) / (PROFILES[1][0] - PROFILES[0][0]), 0.0), 1.0)
    return PROFILES[0][4] + (PROFILES[1][4] - PROFILES[0][4]) * t - SHELL / 2


def starboard_skin(y):
    """x of the crew module's starboard skin (its mid-surface) at y."""
    for a, b in zip(PROFILES, PROFILES[1:]):
        if y <= b[0]:
            t = max(0.0, (y - a[0]) / (b[0] - a[0]))
            return a[1] + a[2] + (b[1] + b[2] - a[1] - a[2]) * t
    return PROFILES[-1][1] + PROFILES[-1][2]


def clear_of_cabin(profiles, into=0.0):
    """Trims a fairing's port side back to the crew module's starboard skin, or `into` it."""
    trimmed = []
    for y, centre, half, floor, roof, chamfer in profiles:
        right, left = centre + half, max(centre - half, starboard_skin(y) - into)
        trimmed.append((y, (left + right) / 2, (right - left) / 2, floor, roof, chamfer))
    return trimmed


def pressure_shell():
    rings = [section(*p) for p in PROFILES]
    front = rings[-1]
    centre = (PROFILES[-1][3] + PROFILES[-1][4]) * 0.5
    front[:] = [(x, y + RAKE * (centre - z), z) for x, y, z in front]
    last = len(rings) - 2
    for j, (a, b) in enumerate(zip(rings, rings[1:])):
        for i in range(8):
            k = (i + 1) % 8
            glazed = j == last and i in {2, 3, 5, 6}
            mat = "Windscreen" if glazed else "Backing" if i in {0, 1, 7} else "Hull ceramic"
            with part("Glass" if glazed else "Exterior"):
                panel_mesh("Canopy side pane" if glazed else "Pressure skin", [a[i], a[k], b[k], b[i]],
                           mat, thickness=0.043 if glazed else SHELL, bevel=0 if glazed else 0.03)
        if j == last:
            with part("Exterior"):
                for i in (2, 3, 4, 5, 6, 7):
                    # Each starts 2 cm back in the skin, so its end isn't in one plane with the edge of a pane.
                    start = Vector(a[i]) + (Vector(a[i]) - Vector(b[i])).normalized() * 0.02
                    bar("Canopy sill" if i in (2, 7) else "Glazing spar", start, b[i], 0.092,
                        "Cream" if i in (2, 7) else "Gasket")
    with part("Exterior"):
        panel_mesh("Aft pressure bulkhead", rings[0], "Ceramic", 0.17)
        # The cockpit has a split forward windscreen, and no opaque cap behind it.
        sill = [front[i] for i in (7, 0, 1, 2)]
        panel_mesh("Lower windscreen", sill + [(x, y - 0.012, z + 0.11) for x, y, z in sill], "Gasket", 0.05,
                   faces=[(i, i + 1, i + 5, i + 4) for i in range(3)])
        frame_round("Windscreen frame", front, 0.13, "Gasket")
        bottom = Vector(front[0]).lerp(Vector(front[1]), 0.5)
        top = Vector(front[4]).lerp(Vector(front[5]), 0.5)
        bar("Windscreen centre mullion", bottom, top, 0.10, "Gasket")
    with part("Glass"):
        panel_mesh("Forward windscreen", front, "Windscreen", 0.05, 0)


def inner_section(y):
    """The pressure shell's inside cross section at y, in the straight part of the module."""
    a, b = PROFILES[1], PROFILES[2]
    t = (y - a[0]) / (b[0] - a[0])
    _, x, half, floor, roof, chamfer = (p + (q - p) * t for p, q in zip(a, b))
    inset = SHELL / 2 - 0.005  # bury the edge in the skin, no slit
    # Moving a 45° chamfer in by `inset` shortens its legs by (2 - √2) × inset.
    return x, half - inset, floor + inset, roof - inset, chamfer - inset * (2 - 2**0.5)


def bulkhead(y, floor):
    """The pressure bulkhead round a hatch: the shell's inner section, less the doorway."""
    x, half, low, high, chamfer = inner_section(y)
    outline = [(px, pz) for px, _, pz in section(0, x, half, low, high, chamfer)]
    wall = prism("Pressure bulkhead", outline, "y", y - 0.05, y + 0.05, "Backing", bevel=0.0)
    with part("Cutters"):
        door = box("Doorway", (1.60, 0.4, 2.38), (x, y, floor + 0.99), "Backing", bevel=0.0)
    cut = wall.modifiers.new("Doorway", "BOOLEAN")
    cut.operation = "DIFFERENCE"
    cut.object = door
    try:
        cut.solver = "EXACT"
    except TypeError:
        pass


def hatch(y, x, floor, half, mat="Backing"):
    gap = 0.79
    thickness = half - gap
    for side in (-1, 1):
        zx = x + side * (gap + thickness / 2)
        box("Hatch jamb", (thickness, 0.22, 2.49), (zx, y, floor + 1.245), mat, bevel=0.08)
        box("Seal rail", (0.052, 0.23, 2.19), (x + side * gap, y - 0.01, floor + 1.1), "Livery", bevel=0.02)
    box("Pressure hatch lintel", (1.62, 0.25, 0.31), (x, y, floor + 2.32), mat, bevel=0.06)
    box("Pressure hatch threshold", (1.6, 0.23, 0.055), (x, y, floor + 0.0275), "Slate", bevel=0.02)
    label("Pressure section", "PRESSURE SEAL", (x, y - 0.129, floor + 2.29), 0.12, (pi / 2, 0, 0))
    bulkhead(y, floor)


def deck(x, y0, y1, floor, width):
    span("Non-slip deck", (x - width / 2, y0, floor - 0.13), (x + width / 2, y1, floor), "Deck", 0.025)
    for side in (-1, 1):
        box("Floor guide", (0.031, y1 - y0 - 0.23, 0.007), (x + side * 0.65, (y0 + y1) / 2, floor + 0.009), "Cool", bevel=0)


def station(x, y, floor, side, title, modules):
    rot = (pi / 2, 0, -side * pi / 2)
    face = x - side * 0.314
    box(title + " equipment rack", (0.58, 1.63, 1.73), (x, y, floor + 0.865), "Hull graphite", bevel=0.055)
    box(title + " exchange panel", (0.051, 1.42, 1.20), (face, y, floor + 0.924), "Plinth enamel", bevel=0.046)
    box(title + " ID plate", (0.049, 1.15, 0.19), (face - side * 0.029, y, floor + 1.55), "Hull ceramic", bevel=0.016)
    label(title + " face label", title, (face - side * 0.057, y, floor + 1.512), 0.115, rot, "Hull graphite")
    label(title + " top label", title, (x, y, floor + 1.734), 0.20, (0, 0, -side * pi / 2))
    panel_x = face - side * 0.042

    if title == "BUS":
        for row, suffix in enumerate("AB"):
            z = floor + 0.80 + row * 0.28
            box("Bus " + suffix + " breaker recess", (0.10, 1.16, 0.21), (panel_x, y, z), "Gasket", bevel=0.022)
            for i in range(modules):
                yy = y - side * (i - 2) * 0.197
                box("Circuit breaker toggle", (0.07, 0.12, 0.094), (panel_x - side * 0.064, yy, z), "Hull ceramic", bevel=0.016)
            label("Bus circuit ID", suffix, (panel_x - side * 0.054, y - 0.49, z - 0.034), 0.065, rot)
    elif title == "COOLANT":
        for yy in (y + side * 0.35, y - side * 0.35):
            centre = (panel_x, yy, floor + 0.95)
            cyl("Coolant pump service cap", 0.20, 0.126, centre, (1, 0, 0), "Titanium", verts=12, bevel=0.035)
            ring("Pump isolation grip", 0.139, 0.026, (panel_x - side * 0.089, yy, floor + 0.95), (1, 0, 0), "Livery", seg=20)
            rod("Pump return line", (panel_x, yy, floor + 0.72), (panel_x, yy, floor + 0.37), 0.053, "Slate")
    else:
        box("Zone pressure readout", (0.064, 0.91, 0.25), (panel_x, y, floor + 1.17), "Screen face", bevel=0.021)
        for i in range(3):
            yy = y - side * (i - 1) * 0.38
            cyl("Isolation valve", 0.104, 0.08, (panel_x, yy, floor + 0.77), (1, 0, 0), "Gasket", verts=12)
            box("Isolation valve handle", (0.069, 0.154, 0.045), (panel_x - side * 0.071, yy, floor + 0.77), "Safety yellow", bevel=0.014)
    for dy in (-0.45, 0.45):
        box("Handrail bracket", (0.11, 0.035, 0.035), (face - side * 0.075, y + dy, floor + 0.51), "Hull graphite", bevel=0)
    rod(title + " maintenance handrail", (panel_x - side * 0.088, y - 0.59, floor + 0.51),
        (panel_x - side * 0.088, y + 0.59, floor + 0.51), 0.032, "Livery")


def belly_hatch(x, y, z):
    cyl("Meridian docking flange", 0.74, 0.14, (x, y, z), (0, 0, 1), "Backing", verts=12, bevel=0.04)
    ring("Dock alignment collar", 0.59, 0.046, (x, y, z + 0.086), (0, 0, 1), "Livery")
    cyl("Dock pressure door", 0.49, 0.06, (x, y, z + 0.094), (0, 0, 1), "Ceramic", verts=12)


# --- The cab ---------------------------------------------------------------------------
#
# The layout is "Bands" (docs/design/concepts/cab-bands.jpg, assets/concepts/cab-layouts/bands.py):
# screens above the glass and below it, each seat's own centred on its crosshair, and each seat's
# repair panels on the sill outboard of it. Nothing stands on the floor between, beside or behind
# the seats. The screens' depth is "Wings and Steps" (assets/tug/concepts/wings-and-steps): every
# screen is an instrument in a case of its own, at its own depth, turned to its own eye.
#
# Cab coordinates, in metres: u starboard of the cab's centreline, d forward of the seated eyes,
# w above the deck. The eyes are at u = ±0.95, d = 0, w = 1.28.

SEATS = {"Pilot": -0.95, "Cutter": 0.95}

# Below the glass: Main straight under the crosshair, and on an arm either side of it a wing, the
# screen named Left or Right. Sizes are across and up; tilts are degrees back from upright.
MAIN, MAIN_AT, MAIN_TILT = (0.66, 0.341), (1.332, 0.632), 10
WING, WING_TILT, WING_TURN = (0.372, 0.317), 14, 30  # turned in towards the seat's line
WING_ROOT = (0.430, 1.428)  # the inner edge of a wing's case, from the seat's line and ahead of the eye
WING_HIGH = {True: 0.646, False: 0.612}  # a wing's middle above the deck, by whether it's outboard
KEY_PITCH = 0.160  # 3 cm nearer the eye than Main's glass, so each key looks to be under its quarter of the screen
# The frame that carries them: two rails across the cab, on uprights beside each Main.
RAIL_D, RAILS, RAIL_END, UPRIGHT = 1.545, (0.660, 0.415), 1.765, 0.392
# Above the glass: Camera straight over the crosshair, with the caution lights along its top.
CAMERA_AT, CAMERA_TILT = (1.3482, 1.9376), -10
CAMERA, LIGHTS = (-0.176, 0.119), (0.129, 0.169)  # their bottom and top edges on the case's face

# Repair panels: their middles outboard of the seat's line, forward of the eye and above the deck.
PANEL_OUT, PANEL_HIGH, PANEL_PITCH = 0.815, 0.69, 0.32
PANEL_RISE = Vector((0.22, 0.0, 0.18)).normalized()  # up a panel's face: outboard and up
PANELS = {"Pilot": ("Bus", "Pressure", "Jets"), "Cutter": ("Bus", "Coolant", "Optics")}  # from aft forward
BREAKER_LEAN = radians(30)
CIRCUITS = ("LASER", "PUMPS", "JETS", "SENSORS", "AIR")  # the order of `Circuit::ALL` in maintenance.rs


def cab(u, d, w):
    """Cab coordinates to the tug's frame."""
    return Vector((CABIN[0] + u, SEAT_Y + d, CABIN[1] + w))


def profile(name, points, half, mat, bevel=0.008, centre=0.0):
    """A shape of constant section across the cab: (d, w) points, `half` metres to each side of `centre`."""
    x = CABIN[0] + centre
    return soften(prism(name, [tuple(cab(0, d, w)[1:]) for d, w in points], "x", x - half, x + half, mat, bevel))


def taper(ob, half):
    """Brings a full-width part's ends in to half(d), to follow the canopy."""
    for v in ob.data.vertices:
        u = v.co.x - CABIN[0]
        v.co.x = CABIN[0] + (1 if u > 0 else -1) * half(v.co.y - SEAT_Y)
    return ob


def side_glass(d):
    """u just inside either side pane, `d` metres ahead of the eyes."""
    return 2.01 - 0.145 * d


def cab_roof(d):
    """Height of the roof's inside face above the cab's deck."""
    return 2.05 + 0.3706 * (1.99 - d) - 0.07


def roof_face(u, d):
    """The ceiling at (u, d), looking down into the cab."""
    return Face(cab(u, d, cab_roof(d)), (0, -0.3475, -0.9377), (0, 0.9377, -0.3475))


def facing(u, d, w, turn=0.0, tilt=0.0):
    """A face at a cab point that looks aft, turned `turn`° to starboard and tipped up `tilt`°."""
    a, b = radians(turn), radians(tilt)
    return Face(cab(u, d, w), (sin(a) * cos(b), -cos(a) * cos(b), sin(b)), (0, 0, 1))


def display(face, seat, name, x, y, w, h, rim=0.006, mat="Gasket"):
    """A screen in its bezel, the glass a millimetre off the plate behind it."""
    face.bezel(name + " bezel", x, y, w, h, mat, rim)
    return screen(face, seat, name, x, y, w, h, 0.001)


# The instruments' own parts.


def cut_corners(face, x0, x1, y0, y1, z, cuts):
    """Eight points round a rectangle with its corners cut: bottom left, bottom right, top right, top left."""
    a, b, c, e = (max(k, 0.0004) for k in cuts)
    return [face.at(*p, z) for p in ((x0 + a, y0), (x1 - b, y0), (x1, y0 + b), (x1, y1 - c), (x1 - c, y1), (x0 + e, y1), (x0, y1 - e), (x0, y0 + a))]


def housing(face, name, size, rim, recess, deep, shrink, cuts, y=0.0, top_lean=0.3, square=0.55):
    """The case round a glass of `size`, whose face is the level z = 0 and whose middle is at (0, y).

    `rim` is the lip's width: left, right, bottom, top. The lip stands `recess` in front of the
    glass, the reveal slopes down from it, and the case runs `deep` behind the glass: straight for
    the `square` share of that, then narrowing by `shrink` a side. Returns the lip's outside edges
    x0, x1, y0, y1.
    """
    (w, h), lean, edge = size, 0.3 * recess, 0.004
    i0, i1, j0, j1 = -w / 2, w / 2, y - h / 2, y + h / 2
    inner = (i0 - lean, i1 + lean, j0 - lean, j1 + recess * top_lean)
    x0, x1, y0, y1 = inner[0] - rim[0], inner[1] + rim[1], inner[2] - rim[2], inner[3] + rim[3]
    mouth = cut_corners(face, *inner, recess, (0.003,) * 4)
    skin(name + " case", [
        cut_corners(face, x0 + shrink, x1 - shrink, y0 + shrink, y1 - shrink, -deep, cuts),
        cut_corners(face, x0, x1, y0, y1, -deep * square, cuts), cut_corners(face, x0, x1, y0, y1, recess - edge, cuts),
        cut_corners(face, x0 + edge, x1 - edge, y0 + edge, y1 - edge, recess, [c - edge * 0.4 for c in cuts]), mouth],
         "Plinth enamel", back=True)
    skin(name + " reveal", [mouth, cut_corners(face, i0 - 0.0006, i1 + 0.0006, j0 - 0.0006, j1 + 0.0006, 0.0, (0,) * 4)], "Gasket")
    face.mark(name + " glass bed", [oblong(0, y, w + 0.002, h + 0.002)], "Gasket")
    return x0, x1, y0, y1


def oblong(x, y, w, h, turn=0.0):
    """The outline of a rectangle about (x, y), turned anticlockwise by `turn`."""
    c, s = cos(turn), sin(turn)
    return [(x + a * c - b * s, y + a * s + b * c) for a, b in ((-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2))]


def knob(face, x, y, r, name="", turn=0.0, z=0.0):
    """A small knob over its scale, with its name under it. Its pointer is `turn`° clockwise of upright."""
    face.spot("Knob scale", x, y, r * 1.25, "Gasket", z + 0.0008)
    lathe("Knob", [(r, 0), (r * 0.94, 0.0125), (r * 0.80, 0.016), (0, 0.016)], face.at(x, y, z), face.n, "Hull graphite", seg=10)
    face.moved(x, y, z, turn=-radians(turn)).mark("Knob pointer", [oblong(0, r * 0.42, r * 0.22, r * 0.70)], "Text", 0.0165)
    ticks = [radians(k) for k in (-120, -60, 0, 60, 120)]
    face.mark("Knob ticks", [oblong(x + sin(a) * r * 1.62, y + cos(a) * r * 1.62, 0.0016, r * 0.36, -a) for a in ticks], "Text", z + 0.0008)
    if name:
        cap = 0.0166
        face.text(name, x, y - r * 1.25 - 0.004 - cap / 2, cap, z=z)


def thumb_screw(face, x, y, z=0.0, r=0.0078):
    """A captive screw that comes undone without a tool."""
    face.spot("Thumb screw washer", x, y, r * 1.35, "Gasket", z + 0.0008, seg=10)
    lathe("Thumb screw", [(r, 0), (r, 0.0120), (r * 0.82, 0.0145), (0, 0.0145)], face.at(x, y, z), face.n, "Hull graphite", seg=8)
    face.mark("Thumb screw slot", [oblong(x, y, r * 1.2, 0.0024, 0.6)], "Titanium", z + 0.0150)


def latch(face, x, y, turn=0.0, k=1.0):
    """A draw latch, `k` times 6 cm long: its base, its catch, the strap between them and the lever that a thumb flips."""
    f = face.moved(x, y, turn=turn)
    f.box("Latch base", 0, -0.010 * k, 0.024 * k, 0.024 * k, 0.009, "Hull graphite", bevel=0)
    f.box("Latch catch", 0, 0.026 * k, 0.020 * k, 0.009 * k, 0.010, "Hull graphite", bevel=0)
    f.box("Latch strap", 0, 0.008 * k, 0.012 * k, 0.040 * k, 0.002, "Titanium", z=0.0095, bevel=0)
    strip("Latch lever", [f.at(0, 0.003 * k, 0.0135), f.at(0, -0.026 * k, 0.0135), f.at(0, -0.031 * k, 0.0195)], 0.018 * k, 0.0035, "Titanium", f.x)


def pull_tab(face, a, b, off, wide, z=0.0):
    """A webbing tab to pull, sewn down at two points of a face."""
    a, b = Vector(a), Vector(b)
    way = b - a
    points = [face.at(*a.lerp(b, k), z + lift) for k, lift in ((0, 0.002), (0.18, off * 0.8), (0.5, off), (0.82, off * 0.8), (1, 0.002))]
    _autosmooth(strip("Pull tab", points, wide, 0.0024, "Livery", face.n.cross(face.x * way.x + face.y * way.y)), 60)
    size = (0.008, wide * 1.1) if abs(way.x) > abs(way.y) else (wide * 1.1, 0.008)
    for p in (a, b):
        face.box("Pull tab stitch", *p, *size, 0.0035, "Hull graphite", z=z, bevel=0)


def plug(a, b, r):
    """A cable's round connector, from the case at `a` to the cable at `b`."""
    a, b = Vector(a), Vector(b)
    rod("Connector shell", a, a.lerp(b, 0.45), r, "Titanium", verts=8)
    rod("Connector boot", a.lerp(b, 0.43), b, r * 0.72, "Gasket", verts=6)


# Below the glass.


def frame():
    """What the lower instruments hang on: two rails across the cab, clamped to uprights on the dark body behind them."""
    taper(profile("Frame body", [(1.60, 0.655), (2.06, 0.49), (2.33, 0.45), (2.42, 0.10), (2.44, 0.004), (1.76, 0.004), (1.72, 0.12), (1.63, 0.28),
                                 (1.60, 0.34)], 1.79, "Backing", 0.010), lambda d: 1.80 - 0.22 * (d - 1.45))
    for w in RAILS:
        rod("Frame rail", cab(-RAIL_END, RAIL_D, w), cab(RAIL_END, RAIL_D, w), 0.0135, "Titanium", verts=10)
    for i in (-1, 1):
        box("Frame end plate", (0.010, 0.090, 0.300), cab(i * RAIL_END, 1.560, 0.540), "Hull graphite", bevel=0)
        for s0 in SEATS.values():
            u = s0 + i * UPRIGHT
            box("Frame upright", (0.030, 0.012, 0.390), cab(u, 1.567, 0.495), "Slate", bevel=0)
            for w in RAILS:  # each clamp holds the rail to its upright, and both off the body
                box("Frame clamp", (0.040, 0.076, 0.034), cab(u, 1.567, w), "Hull graphite", bevel=0.003)


def main_unit(seat):
    """A seat's Main, proud of everything else: its hood over the glass, and its four keys on a chin below."""
    s0 = SEATS[seat]
    face = facing(s0, *MAIN_AT, tilt=MAIN_TILT)
    x0, x1, y0, y1 = housing(face, "Main", MAIN, (0.016, 0.016, 0.010, 0.020), 0.020, 0.150, 0.045, (0.012, 0.012, 0.024, 0.024), top_lean=0.35)
    screen(face, seat, "Main", 0, 0, *MAIN, 0.001)

    # The hood keeps the sun off the glass: it comes out of the lip, 8° up, and narrows by 2 cm a side.
    foot, tip, rise = y1 - 0.0135, 0.087, 0.0122
    def slab(name, lo, hi, reach, inset, mat, bevel):
        solid(name, [face.at(i * (x1 - 0.010 - inset - k * 0.022), foot + k * rise + y, z) for i in (-1, 1) for k, z in ((0, -0.030), (1, reach)) for y in (lo, hi)], mat, bevel)
    slab("Main hood", 0, 0.0085, tip, 0, "Hull graphite", 0.0025)
    slab("Main hood lining", -0.002, 0.0005, tip - 0.003, 0.004, "Gasket", 0)
    for i in (-1, 1):
        edge = lambda z: i * (x1 - 0.0105 - 0.022 * (z + 0.030) / (tip + 0.030))
        solid("Main hood cheek", [face.at(edge(z) - i * k, y, z) for y, z in ((foot + 0.0060, 0.010), (foot - 0.050, 0.018), (foot + rise + 0.0020, tip - 0.007))
                                  for k in (0, 0.005)], "Hull graphite", 0)

    # The chin: the four keys on a shelf that slopes up at the crew, proud of the glass.
    solid("Main chin", [face.at(i * (x1 - 0.012), y0 + y, z) for i in (-1, 1)
                        for y, z in ((0.012, -0.060), (0.012, 0.012), (-0.002, 0.022), (-0.034, 0.045), (-0.050, 0.039), (-0.046, -0.020))], "Hull graphite", 0.004)
    lean = atan(0.023 / 0.032)
    keys = Face(face.at(0, y0 - 0.018, 0.0335), face.n * cos(lean) + face.y * sin(lean), face.y)
    keys.mark("Softkey bed", [oblong(0, 0, 4 * KEY_PITCH, 0.035)], "Gasket", 0.0008)
    for i in range(4):
        x = (i - 1.5) * KEY_PITCH
        key = keys.box("Softkey", x, 0, KEY_PITCH - 0.027, 0.026, 0.0085, "Slate", z=0.0010, bevel=0.003)
        keys.mark("Softkey line", [oblong(x, -0.0153, 0.090, 0.0018)], "Text", 0.0014)
        control(key, seat, f"Softkey {i + 1}", keys.at(x, 0, 0.0010), "press", keys.n, 0.005)

    # Two latches a side hold the case: let them go and Main slides out on its cables.
    for i in (-1, 1):
        cheek = Face(face.at(i * x1, 0, -0.020), face.x * i, face.y)
        for y in (0.085, -0.085):
            latch(cheek, 0, y, i * pi / 2, 1.15)
        # Behind it, a bracket runs back to a bar between the two rails.
        u = s0 + i * 0.300
        box("Main mount", (0.050, 0.012, 0.300), cab(u, 1.5255, 0.5375), "Slate", bevel=0)
        back = face.at(i * 0.300, 0, -0.140) - cab(0, 0, 0)
        strip("Main bracket", [cab(*back), cab(u, 1.526, back.z)], 0.036, 0.014, "Slate", (0, 0, 1))
        # Its cables drop from the top of the case to a socket on the body.
        top, socket = face.at(i * 0.200, 0.120, -0.135), cab(s0 + i * 0.160, 1.70, 0.625)
        plug(top, top - face.n * 0.055, 0.017)
        cyl("Frame socket", 0.030, 0.016, socket, (0, 0.337, 0.941), "Slate", verts=10)
        for k in (-0.010, 0.010):
            tube("Main cable", [top + Vector((k * 0.6, 0, 0)) - face.n * 0.045, top + Vector((k, 0, 0.010)) - face.n * 0.100, socket + Vector((k, 0, 0.060)), socket + Vector((k, 0, 0))],
                 0.0075, "Gasket", seg=5, bend=0.05, fine=False)


def wing(seat, side):
    """The screen beside Main, swung in on its arm: the outboard one is the higher, and has the grab handle."""
    s0, (w, h) = SEATS[seat], WING
    outboard = side * s0 > 0
    name, turn, half = "Left" if side < 0 else "Right", radians(WING_TURN), w / 2 + 0.016
    face = facing(s0 + side * (WING_ROOT[0] + half * cos(turn)), WING_ROOT[1] - half * sin(turn), WING_HIGH[outboard], -side * WING_TURN, WING_TILT)
    # The free edge is the wide one, for the screws, and its corners are the ones cut.
    sides = (0.010, 0.032) if side > 0 else (0.032, 0.010)
    x0, x1, y0, y1 = housing(face, "Wing", WING, (*sides, 0.013, 0.013), 0.013, 0.085, 0.045, (*sides, *sides[::-1]), square=0.36)
    screen(face, seat, name, 0, 0, w, h, 0.001)
    root, tip = (x0, x1) if side > 0 else (x1, x0)
    for y in (y1 - 0.052, y0 + 0.052):
        thumb_screw(face, tip - side * 0.016, y, 0.013)
    solid("Wing brow", [face.at(x, y1 + y, z) for x in (x0 + 0.014, x1 - 0.014) for y, z in ((-0.010, 0), (0.001, 0), (0.0035, 0.036), (-0.003, 0.036))],
          "Hull graphite", 0.0025)

    # The arm: a post held off the upright, two links that swing on it, and the lever that locks them.
    back = face.at(root + side * 0.030, 0, -0.075) - cab(0, 0, 0)
    u, d = s0 + side * (UPRIGHT + 0.010), RAIL_D - 0.038
    rod("Wing arm post", cab(u, d, back.z - 0.135), cab(u, d, back.z + 0.118), 0.0105, "Titanium", verts=10)
    for y in (-0.090, 0.078):
        knuckle = cab(u, d, back.z + y)
        cyl("Wing arm knuckle", 0.0195, 0.034, knuckle, (0, 0, 1), "Hull graphite", verts=10)
        # The bracket and the link lie one over the other in the knuckle.
        strip("Wing arm link", [knuckle + Vector((0, 0, 0.007)), face.at(root + side * 0.055, y, -0.074)], 0.012, 0.026, "Slate", (0, 0, 1))
        strip("Wing arm bracket", [knuckle - Vector((0, 0, 0.007)), cab(s0 + side * UPRIGHT, 1.566, back.z + y - 0.007)], 0.012, 0.026, "Slate", (0, 0, 1))
    lock = cab(u, d, back.z - 0.012)
    cyl("Wing arm lock", 0.0165, 0.022, lock, (0, 0, 1), "Slate", verts=10)
    strip("Wing arm lever", [lock, lock + Vector((-side * 0.006, -0.030, 0.004)), lock + Vector((-side * 0.010, -0.052, -0.012))], 0.014, 0.007, "Livery", (1, 0, 0))
    # A stay from the wing's back to the top rail keeps it from drumming.
    a, b = face.at(tip - side * 0.110, -0.040, -0.080), cab(s0 + side * 0.70, RAIL_D, RAILS[0])
    rod("Wing stay sleeve", a, a.lerp(b, 0.55), 0.0105, "Hull graphite", verts=8)
    rod("Wing stay", a.lerp(b, 0.50), b, 0.0070, "Titanium", verts=6)

    if outboard:
        Face(face.at(tip, 0, -0.011), face.x * side, face.y).grab("Grab handle", (0, -0.112), (0, 0.112), off=0.040, r=0.0115)
    else:
        pull_tab(face, (tip - side * 0.016, -0.040), (tip - side * 0.016, 0.040), 0.013, 0.013, 0.013)
    # Under the glass: the dimmer, and the seat's name on its outboard wing.
    chin = face.moved(0, y0 - 0.013, 0.004)
    chin.box("Wing chin", 0, 0, w - 0.020, 0.030, 0.014, "Hull graphite", z=-0.014, bevel=0.003)
    knob(chin, side * 0.135, 0, 0.0095, turn=40)
    chin.text("DIM", side * 0.096, 0, 0.0172)
    if outboard:
        chin.text(seat.upper(), -side * 0.060, 0, 0.0175)
    # Between Main and the wing: two cables down the body, behind the rails.
    for k, mat in ((-0.010, "Gasket"), (0.010, "Slate")):
        x = s0 + side * 0.440 + k
        tube("Frame cable", [cab(x, 1.625, 0.610), cab(x, 1.587, 0.590), cab(x, 1.587, 0.370), cab(x, 1.625, 0.350)], 0.0070, mat, seg=5, bend=0.012, fine=False)
    for w_ in (0.555, 0.455):
        box("Frame cable clip", (0.044, 0.024, 0.012), cab(s0 + side * 0.440, 1.590, w_), "Hull graphite", bevel=0)


def lectern():
    """Between the seats: the crew's checklist on a narrow stand off the rails, lower than the screens round it."""
    half, foot, head = 0.111, Vector((1.118, 0.455)), Vector((1.300, 0.752))
    profile("Lectern", [(1.150, 0.425), tuple(foot), tuple(head), (1.330, 0.745), (1.350, 0.600), (1.250, 0.420)], half, "Plinth enamel", 0.006)
    profile("Lectern neck", [(1.220, 0.470), (1.300, 0.600), (1.620, 0.560), (1.620, 0.330), (1.330, 0.400)], 0.062, "Hull graphite", 0.008)
    for w in RAILS:
        box("Frame clamp", (0.110, 0.042, 0.040), cab(0, RAIL_D, w), "Hull graphite", bevel=0.005)
    strip("Lectern stay", [cab(0, 1.320, 0.690), cab(0, RAIL_D, 0.664)], 0.050, 0.010, "Slate", (1, 0, 0))
    middle, way = (foot + head) / 2, (head - foot).normalized()
    top = Face(cab(0, *middle), (0, -way.y, way.x), (0, way.x, way.y))
    card = top.moved(0, 0.024)
    card.box("Checklist card", 0, 0, 0.200, 0.262, 0.002, "Cream", bevel=0)
    card.box("Checklist clip", 0, 0.130, 0.090, 0.020, 0.009, "Hull graphite", z=0.002, bevel=0.003)
    for y, title, lines in ((0.1000, "DOCKING", ("LINE UP ON BERTH", "CLOSE SLOWLY", "LET CLAMPS HOLD")),
                            (-0.0210, "CUTTING", ("SCAN THE FACE", "KEEP IN WINDOW", "CATCH THE BLOCK"))):
        card.text(title, -0.090, y, 0.0185, "Marking dark", "LEFT", 0.002)
        for i, line in enumerate(lines):
            card.text(f"{i + 1}  {line}", -0.090, y - 0.0290 - i * 0.0258, 0.0172, "Marking dark", "LEFT", 0.002)
    card.mark("Checklist rule", [oblong(0, -0.0020, 0.180, 0.0015)], "Marking dark", 0.0028)
    top.louvre("Windscreen air outlet", 0, -0.137, 0.150, 0.034, 3)
    top.screws(*((i * 0.099, j * 0.160) for i in (-1, 1) for j in (-1, 1)), r=0.004)
    for i in (-1, 1):
        cheek = Face(cab(i * half, 1.235, 0.560), (i, 0, 0), (0, 0, 1))
        latch(cheek, i * 0.055, -0.010)
        cheek.box("Tie-down keeper", 0, 0.0135, 0.014, 0.010, 0.010, "Hull graphite", bevel=0)
        ring("Tie-down ring", 0.0135, 0.0024, cheek.at(0, 0, 0.0065), cheek.n, "Titanium", seg=10, minor=5)


def sill_tray(side):
    """The dark tray over the sill's forward end, and a drink bulb in a sprung ring on it, clear of the grab handle above."""
    solid("Sill tray", [cab(side * u, d, w) for u, d, w in (
        (side_glass(1.05) - 0.02, 1.05, 0.352), (side_glass(1.05) - 0.115, 1.05, 0.338), (1.795, 1.40, 0.370), (1.680, 1.40, 0.340),
        (1.785, 1.58, 0.370), (1.680, 1.58, 0.300))], "Hull graphite", 0.008)
    u, d = side_glass(1.10) - 0.062, 1.10
    solid("Cup clip post", [cab(side * (u + x), y, w) for x in (-0.014, 0.014) for y in (d + 0.0315, d + 0.0435) for w in (0.330, 0.458)], "Hull graphite", 0.003)
    middle = cab(side * u, d, 0.432)
    around = [radians(-135 + 30 * k) for k in range(10)]
    _autosmooth(strip("Cup clip", [middle + Vector((0.032 * sin(a), 0.032 * cos(a), 0)) for a in around], 0.022, 0.0026, "Titanium", (0, 0, 1)), 50)
    across = lambda w, r: (middle + Vector((0, 0, w)), Vector((r, 0, 0)), Vector((0, r, 0)))
    loft("Drink bulb", [across(-0.058, 0.017), across(-0.054, 0.027), across(-0.030, 0.0297), across(0.028, 0.0297), across(0.046, 0.023), across(0.054, 0.0105),
                        across(0.066, 0.0093)], "Cream", seg=12)
    loft("Drink bulb spout", [across(0.064, 0.011), across(0.072, 0.011), across(0.076, 0.005), across(0.088, 0.0043)], "Livery", seg=8)


def lower_instruments():
    """Everything below the glass."""
    frame()
    # Air for the windscreen, out of the body's top behind each Main.
    way = Vector((0.46, -0.165)).normalized()
    for seat, s0 in SEATS.items():
        outlet = Face(cab(s0, 1.910, 0.5438), (0, -way.y, way.x), (0, way.x, way.y))
        outlet.box("Windscreen air plate", 0, 0, 0.520, 0.160, 0.005, "Plinth enamel", bevel=0)
        outlet.louvre("Windscreen air outlet", 0, 0.012, 0.460, 0.085, 4, z=0.005)
        main_unit(seat)
        for side in (-1, 1):
            wing(seat, side)
    lectern()
    for side in (-1, 1):
        sill_tray(side)


# Above the glass.


def camera_unit(seat):
    """A seat's camera screen and caution lights in one case, hung from the roof on a yoke."""
    s0 = SEATS[seat]
    out = 1 if s0 > 0 else -1
    face = facing(s0, *CAMERA_AT, tilt=CAMERA_TILT)
    low, high = CAMERA[0], LIGHTS[1]
    # The rim is wide outboard, for the knobs, and thin below, for 1.75 m of headroom.
    x0, x1, y0, y1 = housing(face, "Camera", (MAIN[0], high - low), (*((0.014, 0.052) if out > 0 else (0.052, 0.014)), 0.0075, 0.014), 0.014, 0.120, 0.030,
                             (0.016,) * 4, y=(low + high) / 2)
    for name, (lo, hi) in (("Camera", CAMERA), ("Lights", LIGHTS)):
        screen(face, seat, name, 0, (lo + hi) / 2, MAIN[0], hi - lo, 0.001)
    face.box("Lights divider", 0, (CAMERA[1] + LIGHTS[0]) / 2, MAIN[0], 0.0085, 0.0024, "Gasket", bevel=0)
    x = (x1 if out > 0 else x0) - out * 0.027
    knob(face, x, 0.075, 0.0115, "VIEW", -60, 0.014)
    knob(face, x, -0.045, 0.0115, "DIM", 45, 0.014)
    for i in (-1, 1):
        # The yoke: an arm from a plate on the roof to a friction knob, which holds the unit's tilt.
        cheek = Face(face.at(x1 if i > 0 else x0, 0.015, -0.050), face.x * i, face.y)
        u, d, w = cheek.at(0, 0, 0.012) - cab(0, 0, 0)
        strip("Camera yoke arm", [cab(u, d, w - 0.022), cab(u, d, w + 0.130), cab(u, d + 0.035, cab_roof(d + 0.035) - 0.004)], 0.044, 0.011, "Slate", (0, 1, 0), 0.0015)
        cyl("Camera yoke boss", 0.026, 0.008, cheek.at(0, 0, 0.0025), cheek.n, "Titanium", verts=12)
        cyl("Camera yoke washer", 0.033, 0.004, cheek.at(0, 0, 0.0195), cheek.n, "Titanium", verts=14)
        lobes = [(0.023 * (1 if k % 2 else 0.84), 2 * pi * k / 16) for k in range(16)]
        cheek.plate("Camera yoke knob", [(r * cos(a), r * sin(a)) for r, a in lobes], 0.020, "Hull graphite", z=0.0215, bevel=0)
        cheek.spot("Camera yoke knob cap", 0, 0, 0.0092, "Slate", 0.0420)
        cheek.moved(0, 0, 0, i * radians(20)).mark("Camera yoke pointer", [oblong(0, 0.0148, 0.0037, 0.0088)], "Text", 0.0420)
        foot = roof_face(u - i * 0.012, d + 0.045)
        foot.box("Overhead foot", 0, 0, 0.090, 0.110, 0.010, "Hull graphite", bevel=0)
        foot.screws(*((j * 0.032, k * 0.040) for j in (-1, 1) for k in (-1, 1)), r=0.007, z=0.010)
        # Its cables go up and over into the roof.
        top, socket = face.at(i * 0.160, y1 - 0.020, -0.085), roof_face(s0 + i * 0.200, 1.20)
        plug(top, top + Vector((0, 0.006, 0.045)), 0.014)
        socket.box("Roof socket", 0, 0, 0.070, 0.046, 0.014, "Slate", bevel=0)
        for k in (-0.015, 0, 0.015):
            across = Vector((k, 0, 0))
            tube("Camera cable", [top + across * 0.4 + Vector((0, 0.004, 0.028)), top + across + Vector((0, 0.004, 0.075)), socket.o + across + Vector((0, 0.060, -0.035)),
                                 socket.o + across], 0.0068, "Gasket", bend=0.045)


def hung_case(name, face, w, h):
    """A closed case that looks along `face`, on two hangers from the roof."""
    corner = lambda inset, z, cut: cut_corners(face, -w / 2 + inset, w / 2 - inset, -h / 2 + inset, h / 2 - inset, z, (cut,) * 4)
    skin(name, [corner(0.020, -0.080, 0.020), corner(0, -0.035, 0.018), corner(0, -0.004, 0.018), corner(0.004, 0, 0.017)], "Plinth enamel", back=True, front=True)
    for k in (-0.28, 0.28):
        top = face.at(k * w, h / 2 - 0.030, -0.055)
        u, d, _ = top - cab(0, 0, 0)
        strip("Overhead hanger", [top, cab(u, d, cab_roof(d) - 0.004)], 0.032, 0.010, "Slate", face.x)
        roof_face(u, d).box("Overhead foot", 0, 0, 0.060, 0.060, 0.008, "Hull graphite", bevel=0)


def mask_locker(seat):
    """Inboard of the camera: the seat's oxygen mask behind a lid that drops open on the hinges along its bottom edge."""
    s0 = SEATS[seat]
    side = -1 if s0 > 0 else 1
    face = facing(s0 + side * (0.442 + 0.175 * cos(radians(32))), 1.425 - 0.175 * sin(radians(32)), 1.932, -side * 32, -12)
    hung_case("Mask locker case", face, 0.350, 0.300)
    w, h = 0.318, 0.272
    face.box("Mask locker seal", 0, 0, w, h, 0.003, "Gasket", bevel=0)
    face.box("Mask locker lid", 0, 0, w - 0.010, h - 0.010, 0.016, "Cabin liner", z=0.003, bevel=0.006)
    for i in (-1, 1):
        rod("Mask locker hinge", face.at(i * 0.095 - 0.030, 0.003 - h / 2, 0.018), face.at(i * 0.095 + 0.030, 0.003 - h / 2, 0.018), 0.006, "Titanium", verts=8)
        x, y = i * (w / 2 - 0.036), h / 2 - 0.036
        lathe("Mask locker latch", [(0.014, 0), (0.014, 0.006), (0, 0.006)], face.at(x, y, 0.019), face.n, "Hull graphite", seg=10)
        face.mark("Mask locker latch slot", [oblong(x, y, 0.020, 0.004)], "Titanium", 0.0256)
    face.text("PULL DOWN", 0, h * 0.20, 0.018, "Marking dark", z=0.019)
    face.text("OXYGEN MASK", 0, -h * 0.10, 0.025, "Marking dark", z=0.019)
    pull_tab(face, (-0.050, h / 2 - 0.036), (0.050, h / 2 - 0.036), 0.024, 0.022, 0.019)


def reading_lamp(seat):
    """Outboard of the camera: a lamp aimed at the seat's lap."""
    s0 = SEATS[seat]
    side = 1 if s0 > 0 else -1
    face = facing(s0 + side * (0.442 + 0.085 * cos(radians(32))), 1.395 - 0.085 * sin(radians(32)), 2.000, -side * 32, -12)
    hung_case("Reading lamp case", face, 0.170, 0.235)
    lathe("Reading lamp seat", [(0.046, 0), (0.046, 0.006), (0.038, 0.012), (0, 0.012)], face.at(0, 0.035), face.n, "Hull graphite", seg=14)
    ball = face.at(0, 0.035, 0.014)
    aim = (cab(s0, 0.45, 0.55) - ball).normalized()
    lathe("Reading lamp", [(0, -0.010), (0.030, -0.010), (0.032, 0.022), (0.030, 0.034), (0.024, 0.034), (0.022, 0.026)], ball, aim, "Slate", seg=14)
    Face(ball, aim, (0, 0, 1)).spot("Reading lamp lens", 0, 0, 0.0232, "Hot", 0.0265, seg=14)
    knob(face, 0, -0.062, 0.013, "LAMP", -60)


def overhead_middle():
    """Between the two mask lockers: the cabin's air outlet and the tug's name plate, on a body that fills the roof's corner."""
    face = facing(0, 1.337, 1.914, tilt=-11)
    top = face.at(0, 0.150, -0.036).y - SEAT_Y
    solid("Overhead body", [face.at(x, y, -0.036) for x in (-0.180, 0.180) for y in (-0.130, 0.150)]
          + [cab(x, d, w) for x in (-0.180, 0.180) for d, w in ((1.62, 1.862), (1.90, 1.945), (1.90, cab_roof(1.90) + 0.02), (top, cab_roof(top) + 0.02))],
          "Hull graphite", 0.008)
    face.plate("Overhead plate", [(-0.195, -0.115), (-0.170, -0.140), (0.170, -0.140), (0.195, -0.115), (0.195, 0.165), (-0.195, 0.165)], 0.036, "Plinth enamel",
               z=-0.036, bevel=0.004)
    face.louvre("Cabin air outlet", 0, 0.050, 0.290, 0.150, 9)
    face.box("Name plate", 0, -0.078, 0.240, 0.056, 0.003, "Cream", bevel=0.001)
    face.text("EEV MERIDIAN", 0, -0.0665, 0.019, "Marking dark", z=0.003)
    face.text("MINING TUG", 0, -0.0910, 0.0180, "Marking dark", z=0.003)


def overhead_instruments():
    """Everything above the glass."""
    for seat in SEATS:
        camera_unit(seat)
        mask_locker(seat)
        reading_lamp(seat)
    overhead_middle()


def cab_cables():
    """The cable runs along the roof's sides and the foot of the frame, and the light there."""
    for i in (-1, 1):
        # Each run goes from one junction box to the other, which take it behind the liner. The front box is short of the camera's yoke.
        for k, r in ((0.0, 0.010), (0.024, 0.008), (0.044, 0.008)):
            tube("Roof cable", [cab(i * (1.350 + k), d, cab_roof(d) - r - 0.004) for d in (1.20, -0.72)], r, "Gasket")
        for d in (-0.745, 1.225):
            face = roof_face(i * 1.372, d)
            face.box("Roof junction box", 0, 0, 0.118, 0.090, 0.036, "Hull graphite", z=-0.004, bevel=0.005)
            face.box("Roof junction box lid", 0, 0, 0.096, 0.068, 0.004, "Slate", z=0.032, bevel=0.0015)
            face.screws(*((x * 0.038, y * 0.024) for x in (-1, 1) for y in (-1, 1)), mat="Hull graphite", z=0.036)
        for d in (0.82, 0.24, -0.34):
            roof_face(i * 1.374, d).box("Roof cable clip", 0, 0, 0.100, 0.022, 0.026, "Slate", bevel=0.004)
        # Along the frame body's foot, into a box behind each Main: any farther out, the sun on the cables shows in the pilot's view.
        box("Footwell cable box", (0.070, 0.090, 0.130), cab(i * 1.200, 1.655, 0.211), "Hull graphite", bevel=0.005)
        for u in (0.12, 0.62):
            box("Footwell cable clip", (0.026, 0.030, 0.110), cab(i * u, 1.639, 0.212), "Slate", rot=(-0.57, 0, 0), bevel=0)
    for k in range(3):
        tube("Footwell cable", [cab(u, 1.620 + 0.022 * k, 0.245 - 0.034 * k) for u in (-1.200, 1.200)], 0.009, "Gasket")


def sill(side):
    """The cap along one side's sill, from the bulkhead to the frame below the windscreen."""
    ends = ((-0.98, 0.40), (1.60, 0.329))
    section_ = lambda d, top: [(side_glass(d) + 0.02, 0.09), (side_glass(d), top), (side_glass(d) - 0.07, top),
                               (side_glass(d) - 0.13, top - 0.05), (side_glass(d) - 0.13, 0.17)]
    solid("Sill cap", [cab(side * u, d, w) for d, top in ends for u, w in section_(d, top)], "Plinth enamel", 0.008)


def repair_panels(seat):
    """A seat's three repair panels, on a rise in the sill cap outboard of it."""
    s0 = SEATS[seat]
    out = 1 if s0 > 0 else -1
    # The rise's top follows the panels' plane, 6 mm behind their faces.
    back = lambda along: (0.95 + PANEL_OUT + PANEL_RISE.x * along + PANEL_RISE.z * 0.006,
                          PANEL_HIGH + PANEL_RISE.z * along - PANEL_RISE.x * 0.006)
    (a, wa), (b, wb) = back(-0.156), back(0.150)
    solid("Panel rise", [cab(out * u, d, w) for d in (-0.295, 0.695) for u, w in (
        (a, wa), (a, wa - 0.040), (side_glass(d) - 0.13, 0.26), (side_glass(d), 0.26), (side_glass(d), wb), (b, wb))],
          "Plinth enamel", 0.008)
    up = Vector((out * PANEL_RISE.x, 0, PANEL_RISE.z))
    normal = Vector((-out * PANEL_RISE.z, 0, PANEL_RISE.x))
    for name, d in zip(PANELS[seat], (-0.12, 0.20, 0.52)):
        face = Face(cab(s0 + out * PANEL_OUT, d, PANEL_HIGH), normal, up).moved(z=0.004)
        face.box(name + " panel", 0, 0, 0.306, 0.274, 0.010, "Backing", z=-0.010, bevel=0.003)
        face.screws((-0.144, 0.128), (0.144, 0.128))
        if name in ("Jets", "Optics"):  # the display's bezel leaves only a strip down each side
            face.screws((-0.1486, -0.095), (0.1486, -0.095), r=0.0032)
        else:
            face.screws((-0.144, -0.128), (0.144, -0.128))
        title = f"BUS {'A' if seat == 'Pilot' else 'B'}" if name == "Bus" else name.upper()
        face.text(title, -0.130, 0.1215, 0.016, align="LEFT")
        {"Bus": bus_panel, "Pressure": pressure_panel, "Coolant": coolant_panel}.get(name, picture_panel)(face, seat, name)
    # A rail along the near edge keeps knees and sleeves off the controls.
    rail = Face(cab(out * a, 0.20, wa - 0.021), (-out, 0, 0), (0, 0, 1))
    rail.grab("Panel guard rail", (-0.44, 0), (0.44, 0), off=0.038, r=0.0095)


def picture_panel(face, seat, name):
    """Jets and optics: all display."""
    display(face, seat, name, 0, -0.011, 0.276, 0.226)


def bus_panel(face, seat, name):
    """Five breakers. A closed breaker's lever points up and lies over its yellow OFF flag; a tripped one's points down over ON.

    The flag is at the bottom of a sloping trough that the closed lever lies in, so no viewpoint sees round the lever.
    """
    display(face, seat, name, 0, 0.049, 0.276, 0.106)
    bus = "A" if seat == "Pilot" else "B"
    row, pitch = -0.063, 0.0552
    for i in range(5):
        x = (i - 2) * pitch
        face.box("Breaker slot", x, row, 0.034, 0.072, 0.0015, "Gasket", bevel=0)
        face.text("ON", x, row - 0.0205, 0.011, z=0.0015)
        hinge = face.moved(x, row, 0.0078)
        # The lever leans 30° off the plate, so its travel is what's left of a half turn.
        along, thick = hinge.y * cos(BREAKER_LEAN) + hinge.n * sin(BREAKER_LEAN), hinge.n * cos(BREAKER_LEAN) - hinge.y * sin(BREAKER_LEAN)
        ramp = Face(hinge.o + along * 0.0185 - thick * 0.0076, thick, along)
        solid("Breaker ramp", [ramp.at(j * 0.0130, k, 0) for j in (-1, 1) for k in (-0.0125, 0.0165)]
              + [face.at(x + j * 0.0130, row + y, 0.0008) for j in (-1, 1) for y in (0.0085, 0.0350)], "Gasket", 0)
        for j in (-1, 1):
            ramp.box("Breaker ramp cheek", j * 0.0131, 0.0020, 0.0012, 0.0290, 0.0074, "Gasket", z=-0.001, bevel=0)
        ramp.box("Breaker off flag", 0, -0.0010, 0.0132, 0.0160, 0.0005, "Flag", bevel=0)
        ramp.text("OFF", 0, -0.0010, 0.0080, "Marking dark", z=0.0002)
        lever = loft("Breaker lever", [(hinge.o + along * k, hinge.x * a, thick * b) for k, a, b in (
            (0.000, 0.0106, 0.0045), (0.012, 0.0112, 0.0048), (0.027, 0.0119, 0.0058), (0.035, 0.0116, 0.0052), (0.037, 0.0085, 0.0030))],
            "Text", seg=8, power=4)  # luminous: which way it points must read in the dark
        control(lever, "Bus", f"Breaker {bus}{i + 1}", hinge.o, "toggle", face.x, pi - 2 * BREAKER_LEAN)
        face.text(f"{i + 1} {CIRCUITS[i]}", x, -0.1145, 0.0105)
    for i in range(6):
        face.box("Breaker guard", (i - 2.5) * pitch, row + 0.003, 0.0035, 0.070, 0.022, "Slate", bevel=0)


def pressure_panel(face, seat, name):
    """A quarter-turn lever for each pressure hatch, on the duct that joins the rooms either side of it.

    A lever in line with the duct has its hatch open, and lies over two yellow flags; a shut
    hatch's lever stands across the duct and uncovers them.
    """
    display(face, seat, name, 0, 0.049, 0.276, 0.106)
    row = -0.066
    rod("Hatch duct", face.at(-0.136, row, 0.006), face.at(0.136, row, 0.006), 0.009, "Slate", verts=8)
    for x in (-0.132, 0.0, 0.132):
        face.box("Hatch duct clamp", x, row, 0.010, 0.030, 0.017, "Hull graphite", bevel=0)
    for i, (x, rooms) in enumerate(((-0.068, "COCKPIT\u2013CABIN"), (0.068, "CABIN\u2013TUNNEL"))):
        face.disc("Hatch lever seat", x, row, 0.024, 0.017, "Hull graphite", seg=14, bevel=0.002)
        hub = face.moved(x, row, 0.0175)
        lever = loft("Hatch lever", [(hub.at(k, 0, 0.0075), hub.y * a, hub.n * b) for k, a, b in (
            (-0.036, 0.0045, 0.0035), (-0.034, 0.0080, 0.0060), (-0.013, 0.0080, 0.0065), (0.0, 0.0135, 0.0070), (0.013, 0.0080, 0.0065),
            (0.034, 0.0080, 0.0060), (0.036, 0.0045, 0.0035))], "Livery", seg=8, power=5)
        control(lever, "Pressure", f"Valve {i + 1}", hub.o, "turn", face.n, radians(90))
        for k in (-0.0258, 0.0258):
            face.box("Hatch flag mount", x + k, row, 0.0120, 0.0125, 0.0070, "Hull graphite", z=0.0105, bevel=0)
            face.box("Hatch flag", x + k, row, 0.0105, 0.0096, 0.0006, "Flag", z=0.0175, bevel=0)
        # Each word is at the end of its own tick: OPEN over the duct, SHUT above the lever's seat.
        face.box("Hatch position tick", x + 0.0445, row, 0.006, 0.004, 0.0012, "Text", z=0.0145, bevel=0)
        face.box("Hatch position tick", x, row + 0.0400, 0.004, 0.006, 0.0012, "Text", bevel=0)
        face.text("OPEN", x + 0.0445, row + 0.0190, 0.0080)
        face.text("SHUT", x, row + 0.0495, 0.0075)
        face.text(rooms, x, -0.1265, 0.0110)
    face.text("IN LINE: OPEN", 0.128, 0.1215, 0.0105, align="RIGHT")


def coolant_panel(face, seat, name):
    """Two pumps in the loop's pipe: a grip in line with the pipe is running."""
    display(face, seat, name, 0, 0.049, 0.276, 0.106)
    row = -0.066
    rod("Coolant pipe", face.at(-0.134, row, 0.006), face.at(0.134, row, 0.006), 0.009, "Slate", verts=8)
    for x in (-0.132, 0.0, 0.132):
        face.box("Coolant pipe clamp", x, row, 0.010, 0.030, 0.017, "Hull graphite", bevel=0)
    for i, x in enumerate((-0.068, 0.068)):
        lathe("Pump housing", [(0, 0), (0.044, 0), (0.044, 0.010), (0.038, 0.016), (0, 0.016)], face.at(x, row), face.n, "Hull graphite", seg=20)
        hub = face.moved(x, row, 0.0165)
        cap = lathe("Pump cap", [(0, 0), (0.031, 0), (0.031, 0.007), (0.027, 0.011), (0, 0.011)], hub.o, face.n, "Titanium", seg=12)
        grip = loft("Pump grip", [(hub.at(k, 0, 0.0175), hub.y * a, hub.n * b) for k, a, b in (
            (-0.029, 0.0045, 0.0040), (-0.026, 0.0075, 0.0068), (0.0, 0.0085, 0.0070), (0.026, 0.0075, 0.0068), (0.029, 0.0045, 0.0040))],
            "Livery", seg=8, power=3)
        control(cap, "Coolant", f"Pump {i + 1}", hub.o, "turn", face.n, radians(90), trim=grip)
        for dx, dy, w, h in ((0.0375, 0, 0.007, 0.004), (-0.0375, 0, 0.007, 0.004), (0, 0.0375, 0.003, 0.007), (0, -0.0375, 0.003, 0.007)):
            face.box("Pump position tick", x + dx, row + dy, w, h, 0.0012, "Text", z=0.0158, bevel=0)
        # Each word is at the end of its own tick: RUN over the pipe, STOP above the housing.
        face.text("RUN", x + 0.0512, row + 0.0185, 0.0080)
        face.text("STOP", x, row + 0.0500, 0.0070)
        face.text(f"PUMP {i + 1}", x, -0.1265, 0.0110)
    face.text("IN LINE: RUNNING", 0.128, 0.1215, 0.0105, align="RIGHT")


def cushion(name, u, d, w, size, mat="Slate", bevel=0.016, rot=None):
    return soften(box(name, size, cab(u, d, w), mat, rot=rot, bevel=bevel), 2)


def webbing(name, points, normals, width=0.044, mat="Cream"):
    """A strap lying along `points`. `normals` is the way its outer side faces: one for all of it, or one a point."""
    points = [Vector(p) for p in points]
    if not hasattr(normals[0], "__len__"):
        normals = [normals] * len(points)
    rings = []
    for i, (p, normal) in enumerate(zip(points, normals, strict=True)):
        along = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        across = along.cross(Vector(normal)).normalized()
        rings.append((p, across * width / 2, across.cross(along) * 0.0015))
    return loft(name, rings, mat, seg=4, power=1e6)


# A shoulder strap's way out of its slot in the seat back's top and over the front edge, as (d, w),
# with the side of it that faces out. assets/crew/build.py starts a seated crew member's straps the same way.
STRAP_OUT = 0.100  # from the seat's line: outboard of the headrest's posts
STRAP_RISE = (((-0.309, 1.1985), (0, -1, 0.3)), ((-0.303, 1.2060), (0, -0.4, 1)), ((-0.285, 1.2060), (0, 0.4, 1)), ((-0.250, 1.1770), (0, 0.7, 0.7)))
# A lap belt's way up from its anchor and over the side bolster, as (u, d, w) to starboard.
BELT_RISE = (((0.2680, -0.190, 0.3300), (1, 0, 0)), ((0.2665, -0.190, 0.4050), (1, 0, 0.1)), ((0.2590, -0.190, 0.4270), (0.7, 0, 0.7)),
             ((0.2430, -0.190, 0.4315), (0.1, 0, 1)), ((0.2060, -0.188, 0.4310), (-0.1, 0, 1)))


def crew_seat(seat):
    """A crew seat: a pedestal, a shell, pads, a five-point harness laid ready, and an armrest each side.

    The cushion's top is 0.415 m above the deck and 0.865 m below the eye. Nothing of the seat
    reaches further inboard than its armrest, 0.42 m from the seat's line.
    """
    s = SEATS[seat]
    at = lambda u, d, w: cab(s + u, d, w)
    box("Seat foot", (0.44, 0.50, 0.026), at(0, -0.01, 0.013), "Hull graphite", bevel=0.006)
    profile("Seat pedestal", [(-0.24, 0.024), (0.21, 0.024), (0.15, 0.250), (-0.21, 0.250)], 0.15, "Backing", 0.014, s)
    for u in (-0.19, 0.19):
        box("Seat slide", (0.034, 0.50, 0.034), at(u, -0.01, 0.258), "Titanium", bevel=0)
        box("Seat strut", (0.030, 0.060, 0.215), at(u, -0.19, 0.133), "Hull graphite", bevel=0)
        box("Seat strut", (0.030, 0.060, 0.215), at(u, 0.15, 0.133), "Hull graphite", bevel=0)
    profile("Seat pan", [(-0.27, 0.275), (0.205, 0.275), (0.240, 0.300), (0.240, 0.345), (-0.27, 0.345)], 0.262, "Plinth enamel", 0.010, s)
    cushion("Seat cushion", s, 0.115, 0.378, (0.392, 0.240, 0.074))
    cushion("Seat cushion", s, -0.128, 0.378, (0.392, 0.240, 0.074))
    for u in (-0.228, 0.228):
        cushion("Seat bolster", s + u, 0.0, 0.384, (0.060, 0.470, 0.086))
    # The back: a shell with a spine, three pads and side bolsters.
    profile("Seat back shell", [(-0.355, 0.300), (-0.262, 0.300), (-0.262, 1.165), (-0.285, 1.195), (-0.330, 1.195), (-0.370, 1.090)],
            0.250, "Cabin liner", 0.012, s)
    profile("Seat back spine", [(-0.400, 0.360), (-0.350, 0.330), (-0.350, 1.060), (-0.392, 1.000)], 0.055, "Hull graphite", 0.008, s)
    for w, h in ((0.560, 0.265), (0.808, 0.215), (1.032, 0.215)):
        cushion("Seat back pad", s, -0.246, w, (0.376, 0.042, h), bevel=0.014)
    for u in (-0.219, 0.219):
        cushion("Seat back bolster", s + u, -0.238, 0.800, (0.054, 0.070, 0.660))
    for u in (-0.060, 0.060):
        rod("Head rest post", at(u, -0.290, 1.150), at(u, -0.290, 1.290), 0.009, "Titanium", verts=8)
    box("Head rest shell", (0.240, 0.026, 0.180), at(0, -0.293, 1.310), "Cabin liner", bevel=0.010)
    cushion("Head rest", s, -0.262, 1.310, (0.252, 0.050, 0.196), bevel=0.018)
    for u in (-1, 1):
        cushion("Head rest wing", s + u * 0.140, -0.238, 1.305, (0.030, 0.090, 0.150), bevel=0.012)

    for i in (-1, 1):
        box("Strap slot", (0.058, 0.020, 0.010), at(i * STRAP_OUT, -0.309, 1.197), "Hull graphite", bevel=0.002)
        box("Lap belt anchor", (0.014, 0.060, 0.050), at(i * 0.268, -0.190, 0.318), "Titanium", bevel=0)
    box("Strap slot", (0.056, 0.016, 0.006), at(0, 0.122, 0.4155), "Hull graphite", bevel=0.002)
    with part(HARNESSES[seat]):
        harness(at)

    for i in (-1, 1):
        armrest(seat, i)
    for u in (-0.12, 0.12):
        footrest(s + u)


def harness(at):
    """The empty seat's harness, laid ready: shoulder straps down the back, lap belts over the cushion, the buckle in the middle."""
    front = -0.2215
    for i in (-1, 1):
        rise = [(at(i * STRAP_OUT, *p), n) for p, n in STRAP_RISE]
        down = [(at(i * u, front, w), (0, 1, 0)) for u, w in ((0.100, 1.128), (0.062, 0.700), (0.037, 0.500))]
        webbing("Shoulder strap", *zip(*rise, *down))
        box("Shoulder strap slider", (0.060, 0.010, 0.030), at(i * 0.0805, front + 0.004, 0.905), "Livery", bevel=0.002)
        over = [(at(i * u, d, w), (i * n[0], *n[1:])) for (u, d, w), n in BELT_RISE]
        across = [(at(i * u, d, w), (0, 0, 1)) for u, d, w in ((0.180, -0.172, 0.4190), (0.030, -0.054, 0.4185))]
        webbing("Lap belt", *zip(*over, *across))
    webbing("Crotch strap", [at(0, 0.122, 0.4200), at(0, 0.108, 0.4205), at(0, 0.090, 0.4185), at(0, -0.020, 0.4185)], (0, 0, 1))
    lathe("Harness buckle", [(0, 0), (0.034, 0), (0.034, 0.012), (0.024, 0.020), (0, 0.020)], at(0, -0.045, 0.4195), (0, 0, 1), "Livery", seg=12)


def armrest(seat, side):
    """An armrest that hinges up out of the way, with a hand controller where the hand falls."""
    s, u = SEATS[seat], SEATS[seat] + side * 0.365
    cyl("Armrest hinge", 0.034, 0.056, cab(u - side * 0.006, -0.225, 0.545), (1, 0, 0), "Hull graphite", verts=12, bevel=0.004)
    # The bracket runs from the seat's shell to the hinge and wraps round its pin.
    nose = [(-0.225 + 0.029 * cos(a), 0.545 + 0.029 * sin(a)) for a in (radians(k) for k in range(-90, 91, 30))]
    profile("Armrest hinge bracket", [(-0.335, 0.516), *nose, (-0.335, 0.574)], 0.0425, "Backing", 0.004, s + side * 0.2895)
    profile("Armrest beam", [(-0.215, 0.520), (0.170, 0.533), (0.170, 0.566), (-0.215, 0.572)], 0.026, "Hull graphite", 0.005, u)
    cushion("Armrest pad", u, -0.035, 0.5785, (0.082, 0.320, 0.026), bevel=0.010)
    # The controller's housing: its gimbal, a rubber boot and the grip.
    box("Controller housing", (0.082, 0.150, 0.052), cab(u, 0.225, 0.545), "Backing", bevel=0.008)
    box("Controller housing plate", (0.066, 0.130, 0.004), cab(u, 0.225, 0.572), "Plinth enamel", bevel=0)
    ring_at = lambda d, w, r: (cab(u, d, w), Vector((r, 0, 0)), Vector((0, r, 0)))
    loft("Controller boot", [ring_at(0.235, 0.574, 0.034), ring_at(0.235, 0.584, 0.030), ring_at(0.235, 0.590, 0.022),
                             ring_at(0.235, 0.600, 0.023), ring_at(0.235, 0.607, 0.014), ring_at(0.235, 0.625, 0.012)], "Gasket", seg=12)
    if side < 0:
        translation_grip(u)
    else:
        rotation_grip(u, guard=seat == "Cutter")


def rotation_grip(u, guard):
    """The right hand's stick: a palm swell leaning forward, a trigger, a hat switch and a button."""
    ring_ = lambda d, w, a, b: (cab(u, d, w), Vector((a, 0, 0)), Vector((0, b, 0.15 * b)))
    loft("Stick grip", [ring_(0.233, 0.620, 0.026, 0.032), ring_(0.233, 0.628, 0.027, 0.034), ring_(0.234, 0.640, 0.019, 0.024),
                        ring_(0.236, 0.675, 0.021, 0.028), ring_(0.240, 0.705, 0.021, 0.026), ring_(0.246, 0.735, 0.020, 0.023),
                        ring_(0.250, 0.752, 0.023, 0.027), ring_(0.253, 0.772, 0.022, 0.026), ring_(0.254, 0.780, 0.016, 0.019)],
         "Gasket", seg=16, power=2.4)
    lathe("Stick hat switch", [(0, 0), (0.006, 0), (0.006, 0.008), (0.010, 0.010), (0.009, 0.014), (0, 0.013)], cab(u - 0.006, 0.246, 0.778),
          (0, -0.25, 1), "Slate", seg=8)
    cyl("Stick button", 0.005, 0.008, cab(u + 0.011, 0.258, 0.780), (0, -0.1, 1), "Livery", verts=8)
    loft("Stick trigger", [(cab(u, 0.262, 0.742), Vector((0.006, 0, 0)), Vector((0, 0.005, 0))),
                           (cab(u, 0.271, 0.726), Vector((0.007, 0, 0)), Vector((0, 0.004, 0))),
                           (cab(u, 0.268, 0.708), Vector((0.005, 0, 0)), Vector((0, 0.003, 0)))], "Livery", seg=6)
    if guard:  # the cutting beam's trigger can't be brushed
        tube("Beam trigger guard", [cab(u, 0.262, 0.756), cab(u, 0.296, 0.748), cab(u, 0.292, 0.700), cab(u, 0.258, 0.690)], 0.0035,
             "Safety yellow", bend=0.012)


def translation_grip(u):
    """The left hand's control: a squared knob on a stalk, pushed the way the tug or the beam's spot should go."""
    rod("Translation stalk", cab(u, 0.235, 0.615), cab(u, 0.235, 0.690), 0.011, "Titanium", verts=8)
    ring_ = lambda w, a, b: (cab(u, 0.235, w), Vector((a, 0, 0)), Vector((0, b, 0)))
    loft("Translation grip", [ring_(0.680, 0.020, 0.016), ring_(0.686, 0.031, 0.022), ring_(0.712, 0.035, 0.025), ring_(0.738, 0.033, 0.023),
                              ring_(0.748, 0.024, 0.016)], "Gasket", seg=16, power=3.2)
    for i in (-1, 1):
        box("Translation grip band", (0.003, 0.026, 0.014), cab(u + i * 0.0342, 0.235, 0.712), "Livery", bevel=0)


def footrest(u):
    """A low tread for one boot: 5 cm at its highest, so it's stepped over without a thought."""
    x = CABIN[0] + u
    soften(prism("Foot tread", [tuple(cab(0, d, w)[1:]) for d, w in ((0.630, -0.002), (0.895, -0.002), (0.895, 0.048), (0.640, 0.012))],
                 "x", x - 0.056, x + 0.056, "Hull graphite", 0.004))
    slope = atan((0.048 - 0.012) / 0.255)
    for k in range(4):
        d = 0.690 + k * 0.050
        box("Foot tread rib", (0.092, 0.016, 0.006), cab(u, d, 0.012 + (d - 0.640) * 0.1412 + 0.002), "Slate", rot=(slope, 0, 0), bevel=0)


def clip(face, x, y, w, mat="Hull graphite"):
    """A spring clip that holds something down on a face."""
    for i in (-1, 1):
        face.box("Spring clip", x + i * w / 2, y, 0.006, 0.020, 0.030, mat, bevel=0)


def stowage():
    """What the crew keeps to hand on the sills: in front of the panels and behind them."""
    for i in (-1, 1):
        sill(i)
    top = lambda i, d: Face(cab(i * (side_glass(d) - 0.035), d, 0.40 - 0.0273 * (d + 0.98)), (0, 0.0273, 1), (0, 1, -0.0273))
    # Pilot: a tablet in its sleeve and a torch. Cutter: a lens case and a driver.
    sleeve = top(-1, 0.88)
    sleeve.box("Tablet sleeve", -0.004, 0, 0.040, 0.260, 0.105, "Hull graphite", bevel=0.006)
    sleeve.box("Tablet", -0.004, 0, 0.012, 0.232, 0.158, "Gasket", z=0.004, bevel=0.004)
    sleeve.box("Tablet pull tab", -0.004, 0.06, 0.004, 0.036, 0.022, "Livery", z=0.160, bevel=0)
    torch = top(-1, -0.62)
    rod("Torch body", torch.at(0, -0.085, 0.024), torch.at(0, 0.050, 0.024), 0.013, "Safety yellow", verts=10)
    lathe("Torch head", [(0, 0), (0.013, 0), (0.020, 0.020), (0.020, 0.042), (0.016, 0.042), (0.015, 0.038), (0, 0.038)],
          torch.at(0, 0.050, 0.024), torch.y, "Gasket", seg=10)
    for y in (-0.060, 0.030):
        clip(torch, 0, y, 0.031)
    case = top(1, 0.88)
    case.box("Lens case", 0, 0, 0.062, 0.230, 0.070, "Plinth enamel", bevel=0.007)
    case.box("Lens case seam", 0, 0, 0.0635, 0.2315, 0.004, "Gasket", z=0.046, bevel=0)
    case.moved(z=0.070).grab("Lens case handle", (0, -0.045), (0, 0.045), off=0.022, r=0.005)
    driver = top(1, -0.62)
    rod("Driver grip", driver.at(0, -0.100, 0.024), driver.at(0, 0.000, 0.024), 0.015, "Livery", verts=10)
    rod("Driver shaft", driver.at(0, 0.000, 0.024), driver.at(0, 0.130, 0.024), 0.005, "Titanium", verts=8)
    for y in (-0.070, 0.085):
        clip(driver, 0, y, 0.036)


def overhead():
    """Two rails along the roof, over the edges of the way in, to pull yourself along by."""
    for i in (-1, 1):
        u = i * 0.42
        a, b = -0.70, 1.05
        tube("Overhead grab rail", [cab(u, a, cab_roof(a) - 0.002), cab(u, a, cab_roof(a) - 0.075), cab(u, b, cab_roof(b) - 0.075),
                                    cab(u, b, cab_roof(b) - 0.002)], 0.0125, "Livery", seg=8, bend=0.03)
        for d in (-0.12, 0.47):
            rod("Overhead rail post", cab(u, d, cab_roof(d) + 0.004), cab(u, d, cab_roof(d) - 0.075), 0.009, "Hull graphite", verts=8)


def cab_interior():
    lower_instruments()
    overhead_instruments()
    cab_cables()
    stowage()
    overhead()
    for seat in SEATS:
        repair_panels(seat)
        crew_seat(seat)


def crew_module():
    x, floor, aft, fore, half = CABIN
    pressure_shell()
    with part("Interior"):
        joint = PROFILES[-2][0]
        deck(x, aft + 0.17, joint, floor, half * 2 - 0.38)
        wing = PROFILES[-1][2] - 0.32
        # The study's cockpit deck stood 5.5 cm proud of the aisle; its top is level with it here.
        panel_mesh("Tapered cockpit deck", [(x - half + 0.19, joint, floor - 0.055), (x + half - 0.19, joint, floor - 0.055),
                                            (x + wing, fore - 0.10, floor - 0.055), (x - wing, fore - 0.10, floor - 0.055)],
                   "Deck", 0.11)
        for y in BULKHEADS:
            hatch(y, x, floor, half - 0.16)
        for side in (-1, 1):
            # The study spaced these evenly, which ran one through the aft bulkhead.
            for yy in HANDRAILS:
                xx = x + side * (half - 0.19)
                rod("Handrail", (xx, yy - 0.31, floor + 1.78), (xx, yy + 0.31, floor + 1.78), 0.033, "Livery")
                for dy in (-0.24, 0.24):
                    box("Handrail bracket", (0.09, 0.035, 0.035), (xx + side * 0.045, yy + dy, floor + 1.78),
                        "Hull graphite", bevel=0)
        for title, yy, side, modules in STATIONS:
            station(x + side * (half - 0.47), yy, floor, side, title, modules)
        before = set(bpy.data.objects.keys())
        cab_interior()
        _cab.update(set(bpy.data.objects.keys()) - before)
    cabin_details()


def cabin_details():
    x, floor, _, _, _ = CABIN
    roof = PROFILES[1][4]
    for side in (-1, 1):
        outer = x + side * 2.34
        paint = x + side * (PROFILES[1][2] + SHELL / 2 + 0.004)  # 4 mm off the skin
        rot = (pi / 2, 0, side * pi / 2)
        with part("Exterior"):
            # Panelled abrasion strips protect the pressure hull from cargo and berth guides.
            for a, b in [(-4.96, -1.11), (-1.07, 2.30), (2.34, 4.91)]:
                box("Pressure shell rub strip", (0.08, b - a, 0.32), (outer, (a + b) / 2, 0.24), "Hull graphite", bevel=0.05)
            label("Fleet registration", "EEV MERIDIAN", (paint, -0.33, 1.46), 0.23, rot, "Hull graphite")
            label("Cabin module", "CREW PRESSURE MODULE", (paint, -0.33, 1.10), 0.135, rot, "Hull graphite")
            box("Dock rescue marker", (0.048, 0.83, 0.32), (outer, -4.52, 1.86), "Livery", bevel=0.03)
            label("Crew rescue direction", "RESCUE ↑", (outer + side * 0.029, -4.52, 1.814), 0.128, rot, "Hull graphite")
        for number in ("01", "02"):
            with part("Numeral" + number):
                label("Tug fleet number", number, (paint, 2.02, 1.00), 0.87, rot, "Hull graphite")
        with part("Interior"):
            inner = x + side * 2.06
            for a, b in [(-6.86, -3.10), (-2.79, 2.20), (2.55, 5.13)]:
                # Its back is a centimetre inside the skin.
                box("Replaceable cabin side liner", (0.19, b - a, 1.63), (inner + side * 0.035, (a + b) / 2, floor + 1.17),
                    "Cabin liner", bevel=0.075)
                rod("Liner service conduit", (inner, a + 0.11, floor + 2.02),
                    (inner, b - 0.11, floor + 2.02), 0.042, "Hull graphite")
    with part("Exterior"):
        box("Roof docking hardpoint", (2.09, 2.08, 0.205), (x, -5.78, 3.0425), "Hull graphite", bevel=0.16)
        belly_hatch(x, -5.78, 3.19)
        outside = roof + SHELL / 2
        for side in (-1, 1):
            xx = x + side * 0.97
            # The study buried these in the roof plating; they sit on it here.
            bar("Cabin roof service raceway", (xx, -4.55, outside + 0.042), (xx, 4.69, outside + 0.042), 0.084, "Hull graphite")
            rod("Berth handrail", (xx, -6.43, 3.23), (xx, -5.21, 3.23), 0.038, "Livery")
            for yy in (-6.33, -5.31):
                rod("Berth handrail post", (xx, yy, 3.14), (xx, yy, 3.23), 0.03, "Livery", verts=8)
    with part("Interior"):
        ceiling = roof - SHELL / 2
        up = (0, -AFT_SLOPE, 1)  # square to the aft room's sloping ceiling
        ring("Interior docking hatch seal", 0.61, 0.047, (x, -5.78, ceiling_at(-5.78) - 0.016), up, "Gasket")
        cyl("Interior docking hatch", 0.58, 0.085, (x, -5.78, ceiling_at(-5.78) - 0.018), up, "Cabin liner", verts=16)
        # The study hung these 30 cm below the ceiling; they're mounted on it here.
        for yy in (-6.02, -4.49, -1.16, 1.13, 4.21):
            sloped = yy + 0.59 <= PROFILES[1][0]
            tilt = (atan(AFT_SLOPE), 0, 0) if sloped else None
            top = ceiling_at(yy) if sloped else ceiling
            for side in (-1, 1):
                xx = x + side * 1.46
                box("Ceiling light channel", (0.15, 1.18, 0.08), (xx, yy, top - 0.034), "Hull graphite", rot=tilt, bevel=0.037)
                box("Ceiling light diffuser", (0.064, 1.06, 0.022), (xx, yy, top - 0.085), "Hot", rot=tilt, bevel=0.0105)
        for a, b, room in [(-6.87, -3.12, "AIRLOCK"), (-2.77, 2.19, "SYSTEMS"), (2.58, 5.23, "FLIGHT")]:
            box(room + " replaceable aisle panel", (1.48, b - a, 0.020), (x, (a + b) / 2, floor + 0.011),
                "Woven footplate", bevel=0.026)
            label(room + " deck legend", room, (x, b - 0.50, floor + 0.024), 0.25, (0, 0, pi))
        for y, room in [(2.39, "SYSTEMS"), (-2.94, "AIRLOCK")]:
            box("Hatch label light", (0.77, 0.080, 0.095), (x, y + 0.16, floor + 2.34), "Hot", bevel=0.024)
            # The letters are 5.5 cm tall on the 9.5 cm light, and 4 mm below its middle: they're read from below.
            label(room + " doorway ID", room, (x, y + 0.204, floor + 2.3085), 0.08, (pi / 2, 0, pi), "Hull graphite")
            for side in (-1, 1):
                xx = x + side * 1.35
                box("Hatch service cover", (0.87, 0.046, 1.42), (xx, y + 0.12, floor + 1.17), "Plinth enamel", bevel=0.09)
                rod("Door pull", (xx, y + 0.175, floor + 1.07), (xx, y + 0.175, floor + 1.40), 0.036, "Hull graphite")
        box("Aft berth instruction plate", (0.96, 0.041, 0.37), (x, -7.2055, 1.59), "Hull graphite", bevel=0.054)
        label("Docking hatch direction", "DOCK  ↑", (x, -7.181, 1.54), 0.18, (pi / 2, 0, pi))
        for yy in (-6.54, -6.09):
            box("Suit service locker", (0.53, 0.39, 1.54), (x + 1.61, yy, floor + 0.77), "Plinth enamel", bevel=0.070)
            rod("Suit locker release", (x + 1.33, yy - 0.12, floor + 1.22), (x + 1.33, yy + 0.12, floor + 1.22),
                0.024, "Livery")


# --- The rest of the hull -------------------------------------------------------------


def flush_control_bank(a, b, z, side):
    left = Vector((a[0], a[1], z))
    right = Vector((b[0], b[1], z))
    along = (right - left).normalized()
    normal = along.cross(Vector((0, 0, 1))) * side
    pos = (left + right) * 0.5
    # Its back is 3 cm inside the points it's placed by, which are up to 7 mm off the hull.
    panel("Skin-mounted vernier bank", pos - normal * 0.007, normal, (0, 0, 1), (right - left).length, 0.31, 0.046, "Gasket")
    for dx in (-0.30, 0, 0.30):
        panel("Vernier outlet lip", pos + dx * along + normal * 0.021, normal, (0, 0, 1), 0.20, 0.087, 0.022, "Titanium")


def engine(x, y, z):
    lathe("Recessed vectoring nozzle", [(0, -0.48), (0.42, -0.48), (0.43, -0.30), (0.71, 0.18), (0.84, 0.35),
                                        (0.93, 0.35), (0.96, 0.21), (0.81, -0.31), (0.65, -0.52)],
          (x, y, z), (0, -1, 0), "Backing", seg=12)
    ring("Nozzle heat shield", 0.88, 0.08, (x, y - 0.34, z), (0, 1, 0), "Titanium")
    cyl("Nozzle throat", 0.39, 0.04, (x, y + 0.465, z), (0, 1, 0), "Gasket", verts=16)


def radiator(x, y, z, length, width):
    box("Radiator panel", (width, length, 0.115), (x, y, z), "Radiator ceramic", bevel=0.048)
    for i in range(6):
        xx = x + (i - 2.5) * width / 7
        box("Radiator channel", (0.034, length - 0.20, 0.026), (xx, y, z + 0.067), "Slate", bevel=0.012)


def optic(x, y, z):
    cyl("Cutting head collar", 0.37, 0.26, (x, y, z), (0, 1, 0), "Backing", verts=12, bevel=0.055)
    ring("Optics seal", 0.24, 0.05, (x, y + 0.155, z), (0, 1, 0), "Livery")
    cyl("Output glass", 0.21, 0.05, (x, y + 0.14, z), (0, 1, 0), "Slate", verts=24)


DRIVES = (-2.1, 2.1)  # x of the two main engines
DRIVE_Y, DRIVE_Z = -10.94, 0.14
NOZZLE_EXIT = 0.35  # aft of DRIVE_Y
LASER = (-4.53, 8.95, -0.51)


def hull():
    """The hull outside the crew module.

    Where a ceramic skin lies along a graphite one, the two are centimetres
    apart, or cross at 5° or more. Two skins any closer to flush show a
    ragged edge, or a strip of the wrong colour, where they meet.
    """
    with part("Exterior"):
        # The starboard side stays 4 cm inside the cargo deck spine's face.
        fairing("Port pressure hull chine", [
            (-10.6, -3.77, 2.26, -1.29, 0.45, 0.46), (-7.7, -4.65, 2.42, -1.58, -0.28, 0.44),
            (4.62, -4.56, 2.31, -1.57, -0.28, 0.43), (7.59, -4.55, 1.94, -1.35, -0.25, 0.34),
            (8.92, -4.48, 1.40, -1.13, -0.25, 0.30)], "Hull graphite")
        fairing("Common aft thrust frame", [
            (-11.01, 0, 3.13, -1.50, 1.28, 0.46), (-10.47, 0, 3.41, -1.60, 1.49, 0.51),
            (-8.92, 0.10, 3.50, -1.66, 1.33, 0.51)], "Hull graphite")
        fairing("Aft power and tank structure", [
            (-11.0, 1.92, 3.05, -1.62, 1.35, 0.6), (-8.28, 2.24, 3.54, -1.74, 2.46, 0.71),
            (-5.63, 2.17, 3.61, -1.73, 2.34, 0.60), (-3.70, 1.43, 2.22, -1.40, 1.03, 0.55)], "Hull graphite")
        # Inside the power and tank structure's port side at the front, and outside its starboard side amidships.
        fairing("Aft machinery fairing", [
            (-10.33, 2.015, 2.985, -0.73, 1.92, 0.55), (-8.26, 2.195, 3.645, -0.70, 2.55, 0.63),
            (-6.28, 2.21, 3.66, -0.57, 2.53, 0.61), (-4.28, 2.00, 2.93, -0.55, 1.98, 0.54),
            (-3.74, 1.60, 2.33, -0.54, 1.25, 0.46)], "Hull ceramic")
        # At its nose the load frame sits 7–10 cm inside the bumper's top and starboard side.
        fairing("Forward transverse load frame", clear_of_cabin([
            (3.92, 0.25, 3.66, -1.78, 0.16, 0.45), (4.75, 0.20, 3.75, -1.73, 0.47, 0.48),
            (6.14, 0.03, 3.44, -1.67, 0.55, 0.49), (7.21, -0.29, 2.75, -1.26, 0.49, 0.39),
            (7.83, -0.66, 2.08, -0.99, 0.30, 0.31)], into=0.01), "Hull graphite")
        fairing("Forward replaceable bumper", clear_of_cabin([
            (4.11, 0.28, 3.71, -0.69, 0.25, 0.38), (4.83, 0.19, 3.80, -0.72, 0.52, 0.44),
            (6.17, 0.03, 3.44, -0.65, 0.62, 0.47), (7.25, -0.28, 2.73, -0.51, 0.53, 0.36),
            (7.81, -0.61, 2.13, -0.44, 0.37, 0.29)]), "Hull ceramic")
        box("Fixed cargo deck", (4.98, 7.74, 0.28), (0, 0.14, -1.38), "Hull graphite", bevel=0.13)
        box("Port cargo deck spine", (0.36, 7.62, 0.65), (-2.38, 0.14, -0.98), "Hull ceramic", bevel=0.12)
        for x in (-1.88, 1.88):
            fairing("Cargo load stringer", [(-4.14, x, 0.34, -1.94, -1.39, 0.12),
                                            (1.34, x, 0.33, -1.96, -1.42, 0.11), (4.54, x, 0.35, -1.79, -1.39, 0.14)],
                    "Hull graphite")
        for y in (-3.41, -0.11, 3.48):
            box("Cargo deck bearing", (4.69, 0.35, 0.22), (0, y, -1.59), "Plinth enamel", bevel=0.092)
        for y, number in [(-1.70, "01"), (1.89, "02")]:
            box("Replaceable landing pad", (4.25, 3.18, 0.062), (0, y, -1.205), "Woven footplate", bevel=0.03)
            label("Stow position number", number, (0, y, -1.169), 0.38)
            for dy in (-1.33, 1.33):
                box("Fixed fore-aft chock", (1.23, 0.23, 0.20), (0, y + dy, -1.155), "Slate", bevel=0.05)
            for dy in (-0.70, 0.70):
                for x in (-2.16, 2.16):
                    box("Flush tie-down socket", (0.34, 0.34, 0.10), (x, y + dy, -1.18), "Titanium", bevel=0.042)
                    box("Tie-down socket inset", (0.13, 0.19, 0.028), (x, y + dy, -1.121), "Gasket", bevel=0.018)
        for y in (-3.62, 0.08, 3.88):
            box("Starboard approach marker", (0.19, 0.39, 0.052), (2.35, y, -1.215), "Livery", bevel=0.035)
        for y, z, normal in [(-3.76, 0.43, (0, 1, -0.42)), (3.94, -0.20, (0, -1, 0.22))]:
            for x in (0.69, 2.07):
                panel("Cargo floodlight frame", (x, y, z), normal, (0, 0, 1), 0.66, 0.245, 0.10, "Hull graphite")
                front = Vector((x, y, z)) + Vector(normal).normalized() * 0.061
                panel("Cargo floodlight window", front, normal, (0, 0, 1), 0.55, 0.12, 0.032, "Hot")
        label("Open cargo deck stencil", "CARGO DECK", (0, 3.61, -1.236), 0.19)
        flush_control_bank((5.797, -7.8), (5.797, -6.4), -1.03, 1)
        flush_control_bank((3.917, 4.915), (3.560, 5.975), -0.69, 1)
        flush_control_bank((-7.065, -7.28), (-7.049, -5.92), -0.93, -1)
        flush_control_bank((-6.899, 3.24), (-6.882, 4.52), -0.93, -1)
        for x in DRIVES:
            engine(x, DRIVE_Y, DRIVE_Z)
        box("Radiator mounting saddle", (3.56, 3.48, 0.18), (2.35, -7.19, 2.49), "Hull graphite", bevel=0.11)
        for x in (1.30, 2.35, 3.40):
            radiator(x, -7.19, 2.62, 3.22, 0.96)
        label("Drive service legend", "HOT EXHAUST", (0, -11.014, 0.33), 0.207, (pi / 2, 0, 0), "Hull ceramic")
        for sign in (-1, 1):
            box("Thrust frame caution plaque", (0.28, 0.047, 0.092), (sign * 0.88, -11.033, 0.68), "Safety yellow", bevel=0.021)
        optic(*LASER)


# --- Anchors ---------------------------------------------------------------------------


# The tug's cameras: where each lens is, and its turn from looking along the nose.
CAMERAS = (
    ("CamDock", (-0.60, 7.98, 0.05), (0, 0, 0)),
    ("CamHead", (LASER[0], LASER[1] + 0.20, LASER[2] + 0.42), (0, 0, 0)),
    # On the crew module's roof edge, looking down across the whole deck: the nose is to the picture's left.
    ("CamDeck", (-2.10, 0.10, 3.05), (radians(-59), 0, radians(-90))),
)


def cameras():
    """A housing behind each camera's lens."""
    with part("Exterior"):
        for name, at, turn in CAMERAS:
            turned = Matrix.Rotation(turn[2], 3, "Z") @ Matrix.Rotation(turn[0], 3, "X")
            place = lambda x, y, z: Vector(at) + turned @ Vector((x, y, z))
            box(name + " housing", (0.13, 0.20, 0.11), place(0, -0.125, 0), "Hull graphite", rot=turned, bevel=0.016)
            rod(name + " lens hood", place(0, -0.05, 0), place(0, -0.008, 0), 0.040, "Gasket", verts=12)
        x, y, z = CAMERAS[0][1]
        box("CamDock foot", (0.09, 0.16, 0.12), (x, y - 0.18, z - 0.02), "Hull graphite", bevel=0.012)
        x, y, z = CAMERAS[1][1]
        box("CamHead foot", (0.09, 0.14, 0.09), (x, y - 0.14, z - 0.075), "Hull graphite", bevel=0.012)
        x, y, z = CAMERAS[2][1]
        # An arm from the roof, out past its edge.
        solid("CamDeck foot", [(x + dx, y + dy, z + dz) for dy in (-0.06, 0.06) for dx, dz in ((-0.06, 0.015), (-0.06, 0.105), (-0.42, 0.105), (-0.74, 0.060), (-0.74, 0.005))],
              "Hull graphite", 0.012)
        box("CamDeck foot plate", (0.20, 0.22, 0.024), (x - 0.72, y, z + 0.027), "Hull graphite", bevel=0.006)


def anchors():
    x, floor, _, _, _ = CABIN
    eye = floor + EYE_HEIGHT
    points = {
        # Both drives' nozzle exits, and the point between them for anything that wants one.
        "Drive": (0, DRIVE_Y - NOZZLE_EXIT, DRIVE_Z),
        "DrivePort": (DRIVES[0], DRIVE_Y - NOZZLE_EXIT, DRIVE_Z),
        "DriveStarboard": (DRIVES[1], DRIVE_Y - NOZZLE_EXIT, DRIVE_Z),
        "Laser": (LASER[0], LASER[1] + 0.18, LASER[2]),
        "Dock": (x, -5.78, 3.33),
        "EyePilot": (x - 0.95, SEAT_Y, eye),
        "EyeCutter": (x + 0.95, SEAT_Y, eye),
        # Under the flat ceiling just aft of the seats, for the cockpit's cabin light.
        "CabinLight": (x, SEAT_Y - 1.0, PROFILES[2][4] - SHELL / 2 - 0.15),
        # The cargo deck: where a block comes aboard and its two stow positions.
        "Capture": (2.45, 0.14, -0.10),
        "StowAft": (0, -1.70, -0.18),
        "StowForward": (0, 1.89, -0.18),
    }
    # What the camera screens show: each looks along its glTF -Z.
    views = {name: (at, turn) for name, at, turn in CAMERAS}
    points |= {name: at for name, (at, _) in views.items()}
    group = bpy.data.collections["Anchors"]
    for name, loc in points.items():
        ob = bpy.data.objects.new(name, None)
        ob.empty_display_type = "PLAIN_AXES"
        ob.empty_display_size = 0.4
        ob.location = loc
        if name in views:
            ob.rotation_euler = views[name][1]
        group.objects.link(ob)


# --- Build, bake and export ------------------------------------------------------------


def clear():
    """Empty the open file: every object, collection and orphaned block."""
    scene = bpy.context.scene
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    for col in list(bpy.data.collections):
        bpy.data.collections.remove(col)
    for other in [s for s in bpy.data.scenes if s != scene]:
        bpy.data.scenes.remove(other)
    for blocks in (bpy.data.meshes, bpy.data.curves, bpy.data.materials, bpy.data.cameras, bpy.data.lights,
                   bpy.data.images, bpy.data.node_groups, bpy.data.texts):
        for block in list(blocks):
            blocks.remove(block)
    scene.name = "Tug"
    return scene


def build():
    scene = clear()
    scene.unit_settings.system = "METRIC"
    _controls.clear()
    _cab.clear()
    for name in (*PARTS, *HARNESSES.values(), *SEPARATE, "Anchors", "Cutters"):
        scene.collection.children.link(bpy.data.collections.new(name))
    hull()
    cameras()
    crew_module()
    anchors()
    return scene


def separate(name, mesh, group, origin, parent=None):
    """Adds `mesh` (in the model's frame) as an object with its origin at `origin`.

    `parent`, if any, has the same origin. Without one, the object is a direct
    child of the model's root, where ships.ts looks for what to hide at range.
    """
    mesh.transform(Matrix.Translation(-Vector(origin)))
    mesh.name = name
    ob = bpy.data.objects.new(name, mesh)
    if ob.name != name:  # Blender numbers a repeated name, which would break the client's lookup
        raise ValueError(f"Two parts are named {name!r}")
    bpy.data.collections[group].objects.link(ob)
    if parent:
        ob.parent = parent
    else:
        ob.location = origin
    return ob


def tidy(mesh):
    """Drops a mesh's zero-area triangles, and all but one of any with the same corners. The rest keep their shading.

    Bevelling a plate that's thinner than two bevels folds its edges flat, and
    the fill of a letter can have three points in a line.
    """
    mesh.calc_loop_triangles()
    co, normals = [v.co.copy() for v in mesh.vertices], [n.vector.copy() for n in mesh.corner_normals]
    seen, kept = set(), []
    for tri in mesh.loop_triangles:
        corners = [co[i] for i in tri.vertices]
        key = frozenset(tuple(round(c, 5) for c in v) for v in corners)
        if tri.area > cab_checks.NO_AREA and key not in seen:
            seen.add(key)
            kept.append(tri)
    if len(kept) == len(mesh.loop_triangles):
        return mesh
    clean = bpy.data.meshes.new(mesh.name)
    used = {v: k for k, v in enumerate(dict.fromkeys(i for tri in kept for i in tri.vertices))}
    clean.from_pydata([co[v] for v in used], [], [[used[i] for i in tri.vertices] for tri in kept])
    for mat in mesh.materials:
        clean.materials.append(mat)
    clean.polygons.foreach_set("material_index", [tri.material_index for tri in kept])
    clean.polygons.foreach_set("use_smooth", [True] * len(kept))
    clean.normals_split_custom_set([normals[i] for tri in kept for i in tri.loops])
    return clean


def bake():
    """Applies every modifier and transform, then joins each part's meshes per material.

    Displays and controls stay apart: see `screen` and `control`.
    """
    scene = bpy.context.scene
    graph = bpy.context.evaluated_depsgraph_get()

    def applied(ob):
        mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
        mesh.transform(ob.matrix_world)
        if ob.matrix_world.determinant() < 0:
            mesh.flip_normals()
        while mesh.uv_layers:  # lettering comes with its own; only the screens need any
            mesh.uv_layers.remove(mesh.uv_layers[0])
        return mesh

    for key, (name, pivot, motion, axis, travel, trim) in _controls.items():
        ob = separate(f"Control · {name}", applied(bpy.data.objects[key]), "Controls", pivot)
        ob["motion"] = motion
        ob["travel"] = travel
        # In the glTF's frame, like the exported geometry (adding 0 turns -0 into 0).
        ob["axis"] = [round(a, 6) + 0.0 for a in (axis.x, axis.z, -axis.y)]
        if trim:
            separate(f"Trim · {name}", applied(bpy.data.objects[trim]), "Controls", pivot, parent=ob)
        for source in filter(None, (key, trim)):
            bpy.data.objects.remove(bpy.data.objects[source], do_unlink=True)
    for name in (*PARTS, *HARNESSES.values()):
        group = bpy.data.collections[name]
        for ob in list(group.objects):
            mesh = applied(ob)
            baked = bpy.data.objects.new(ob.name, mesh)
            group.objects.link(baked)
            bpy.data.objects.remove(ob, do_unlink=True)
    cutters = bpy.data.collections["Cutters"]
    for ob in list(cutters.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    bpy.data.collections.remove(cutters)
    for name in (*PARTS, *HARNESSES.values()):
        group = bpy.data.collections[name]
        by_material = {}
        for ob in group.objects:
            by_material.setdefault("all" if name in HARNESSES.values() else ob.data.materials[0].name, []).append(ob)
        for mat, objects in sorted(by_material.items()):
            target = objects[0]
            if len(objects) > 1:
                with bpy.context.temp_override(active_object=target, selected_editable_objects=objects,
                                               selected_objects=objects, scene=scene):
                    bpy.ops.object.join()
            # Numerals and harnesses are one mesh each, named for the client; the rest by part and material.
            target.name = name if name.startswith(("Numeral", "Harness")) else f"{name} · {mat}"
            target.data = tidy(target.data)
            target.data.name = target.name
    for block in list(bpy.data.meshes) + list(bpy.data.curves):
        if block.users == 0:
            (bpy.data.meshes if isinstance(block, bpy.types.Mesh) else bpy.data.curves).remove(block)


def finished():
    """Every mesh that `bake` leaves."""
    return [ob for name in (*PARTS, *HARNESSES.values(), *SEPARATE) for ob in bpy.data.collections[name].objects]


def stats():
    tris = {}
    for name in (*PARTS, *HARNESSES.values(), *SEPARATE):
        tris[name] = sum(sum(len(p.vertices) - 2 for p in ob.data.polygons)
                         for ob in bpy.data.collections[name].objects)
    return tris


def export():
    GLB.parent.mkdir(parents=True, exist_ok=True)
    keep = [*finished(), *bpy.data.collections["Anchors"].objects]
    for ob in bpy.context.scene.objects:
        ob.select_set(ob in keep)
    bpy.ops.export_scene.gltf(
        filepath=str(GLB), export_format="GLB", use_selection=True, export_apply=True, export_yup=True,
        # Only the screens have texture coordinates to export, and only the controls have extras.
        export_texcoords=True, export_normals=True, export_tangents=False, export_materials="EXPORT",
        export_cameras=False, export_lights=False, export_extras=True, export_animations=False,
    )


def main(save=True):
    if not bpy.app.background:
        if bpy.data.is_dirty:
            raise RuntimeError("The open Blender file has unsaved changes; save or discard them first.")
        # Move the session onto the tug's file before emptying it, so the file
        # that was open is left untouched on disk.
        bpy.ops.wm.save_as_mainfile(filepath=str(BLEND))
    build()
    sizes = cab_checks.check(cab, SEATS, EYE_HEIGHT, _controls, _cab, HARNESSES, DOUBLE_SIDED)
    bake()
    for hidden in ("Numeral01", "Numeral02"):  # the client shows only one of the two, and both have the same 0
        cab_checks.check_triangles([ob for ob in finished() if ob.name != hidden])
    if save:
        bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
        export()
    return {**stats(), **sizes}


if __name__ == "__main__" and bpy.app.background:
    print(main())
