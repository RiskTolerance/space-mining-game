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

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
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
    "Windscreen": ("#2C657C", 0.13, 0.0),
    # Lit: lamp diffusers, screen and floor traces, and luminous lettering.
    "Hot": ("#FFD9A2", 0.38, 0.0),
    "Cool": ("#9DDFD8", 0.38, 0.0),
    "Text": ("#C5DCDA", 0.55, 0.0),
    # Painted lettering, in the hull's two colours.
    "Marking dark": ("#30373C", 0.5, 0.2),
    "Marking light": ("#E2DFD6", 0.44, 0.05),
}
EMISSION = {"Hot": 1.0, "Cool": 1.1, "Text": 0.32}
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


def panel_mesh(name, points, mat, thickness=0.08, bevel=0.025):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], [tuple(range(len(points)))])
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


# --- Screens and controls --------------------------------------------------------------

# What bake() needs to finish each display and control, by the object's name while building.
_screens = {}
_controls = {}


def screen(ob, seat, name, facing, up):
    """Exports the side of `ob` that looks along `facing` as `Screen · <seat> · <name>`.

    The rest of `ob` stays in the interior as the display's bezel. `up` points
    up the display as its viewer sees it: the texture coordinates' v axis.
    """
    _screens[ob.name] = (f"Screen · {seat} · {name}", Vector(facing).normalized(), Vector(up).normalized())


def control(ob, panel, name, pivot, motion, axis, trim=None):
    """Exports `ob` as `Control · <panel> · <name>`, with its origin at `pivot`.

    `motion` and `axis` tell the client how the control moves (glTF extras):
    - "press": a key that sinks against `axis`, which points out of the panel;
    - "toggle": a switch that tips about `axis`, which points to its viewer's
      right, so a positive turn tips the switch's outer end down;
    - "turn": a knob that turns about `axis`, which points out of the panel.
    `trim` is a second object that moves with the control, in another material.
    """
    for piece in filter(None, (ob, trim)):
        _part.objects.unlink(piece)
        bpy.data.collections["Controls"].objects.link(piece)
    _controls[ob.name] = (f"{panel} · {name}", Vector(pivot), motion, Vector(axis).normalized(), trim and trim.name)


# --- The crew module -----------------------------------------------------------------

# Crew module: centre x, deck height, aft and forward ends, half-width.
CABIN = (-4.58, -0.11, -7.15, 8.17, 2.12)
SEAT_Y = 6.12
# Above the deck: 0.87 m above the seat cushion, a tall seated crew member.
# From here the glass straight ahead runs from 19.0° above the horizon (the
# windscreen's top frame) to 21.0° below it (the console's coaming), so the
# crosshair sits near the window's middle. From the study's 1.51 m (0.93 m
# above its cushion) the window runs from 13.1° above to 30.9° below.
EYE_HEIGHT = 1.28
BULKHEADS = (2.39, -2.94)
# Pressure shell cross sections: y, centre x, half-width, floor, roof, chamfer.
PROFILES = [(-7.31, -4.58, 2.16, -0.32, 2.83, 0.38), (-5.32, -4.58, 2.25, -0.33, 3.00, 0.41),
            (5.25, -4.58, 2.25, -0.30, 3.00, 0.34), (8.42, -4.55, 1.74, -0.27, 1.94, 0.29)]
RAKE = 0.28
SHELL = 0.14  # pressure skin thickness
# Wall handrails, clear of the bulkheads and over the liners.
HANDRAILS = (-6.2, -3.6, -0.04, 3.04)
STATIONS = [("OPTICS", 4.04, 1, 4), ("BUS", 0.06, 1, 5), ("COOLANT", -1.26, -1, 4), ("PRESSURE", -5.51, -1, 3)]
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
                    bar("Canopy sill" if i in (2, 7) else "Glazing spar", a[i], b[i], 0.092,
                        "Cream" if i in (2, 7) else "Gasket")
    with part("Exterior"):
        panel_mesh("Aft pressure bulkhead", rings[0], "Ceramic", 0.17)
        # The cockpit has a split forward windscreen, and no opaque cap behind it.
        for i in (0, 1, 7):
            k = (i + 1) % 8
            panel_mesh("Lower windscreen", [front[i], front[k], (front[k][0], front[k][1] - 0.012, front[k][2] + 0.11),
                                            (front[i][0], front[i][1] - 0.012, front[i][2] + 0.11)], "Gasket", 0.05)
        for i in range(8):
            bar("Windscreen frame", front[i], front[(i + 1) % 8], 0.13, "Gasket")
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


def console(x, y, floor, title):
    tilt = 0.39
    pivot_y, pivot_z = y + 0.80, floor + 0.79
    rot = (tilt, 0, 0)

    def surface_at(dx, dy, height):
        return (x + dx, pivot_y + cos(tilt) * dy - sin(tilt) * height, pivot_z + sin(tilt) * dy + cos(tilt) * height)

    box(title + " console pedestal", (0.94, 0.32, 0.71), (x, y + 0.91, floor + 0.38), "Hull graphite", bevel=0.076)
    box(title + " instrument coaming", (1.28, 0.49, 0.126), surface_at(0, 0, 0), "Gasket", rot=rot, bevel=0.061)
    # Two displays each; the game will draw their readouts.
    out, up = (0, -sin(tilt), cos(tilt)), (0, cos(tilt), sin(tilt))
    for dx, name in [(-0.29, "Left"), (0.29, "Right")]:
        display = box(title + " display", (0.50, 0.32, 0.018), surface_at(dx, 0.023, 0.076), "Screen face", rot=rot,
                      bevel=0.012)
        screen(display, title.title(), name, out, up)
        for i in range(4):
            at = surface_at(dx + (i - 1.5) * 0.096, -0.169, 0.077)
            key = box("MFD softkey", (0.050, 0.025, 0.017), at, "Plinth enamel", rot=rot, bevel=0.005)
            control(key, title.title(), f"{name} softkey {i + 1}", at, "press", out)
    control_x = x + (0.49 if title == "PILOT" else -0.49)
    cyl(title + " hand controller", 0.053, 0.17, (control_x, y + 0.36, floor + 0.75), (0, 0, 1), "Hull graphite", verts=12)
    box(title + " hand controller grip", (0.12, 0.12, 0.061), (control_x, y + 0.36, floor + 0.84), "Gasket", bevel=0.024)


def seat(x, y, floor, title):
    box(title + " pedestal", (0.52, 0.54, 0.30), (x, y, floor + 0.15), "Backing", bevel=0.06)
    box(title + " cushion", (0.65, 0.67, 0.15), (x, y, floor + 0.34), "Slate", bevel=0.07)
    box(title + " seat back", (0.64, 0.13, 0.79), (x, y - 0.30, floor + 0.69), "Backing", bevel=0.07)
    box(title + " head rest", (0.32, 0.13, 0.27), (x, y - 0.31, floor + 1.21), "Slate", bevel=0.054)
    console(x, y, floor, title)


def station(x, y, floor, side, title, modules):
    rot = (pi / 2, 0, -side * pi / 2)
    face = x - side * 0.314
    box(title + " equipment rack", (0.58, 1.63, 1.73), (x, y, floor + 0.865), "Hull graphite", bevel=0.055)
    box(title + " exchange panel", (0.051, 1.42, 1.20), (face, y, floor + 0.924), "Plinth enamel", bevel=0.046)
    box(title + " ID plate", (0.049, 1.15, 0.19), (face - side * 0.029, y, floor + 1.55), "Hull ceramic", bevel=0.016)
    label(title + " face label", title, (face - side * 0.057, y, floor + 1.512), 0.115, rot, "Hull graphite")
    label(title + " top label", title, (x, y, floor + 1.744), 0.20, (0, 0, -side * pi / 2))
    panel_x = face - side * 0.042
    # Out of the panel, and to the right of someone facing it. Controls are numbered from their left.
    out, right = (-side, 0, 0), (0, -side, 0)

    if title == "OPTICS":
        for yy in (y - 0.42, y, y + 0.42):
            box("Optics cartridge bay", (0.10, 0.32, 0.55), (panel_x, yy, floor + 0.98), "Gasket", bevel=0.029)
            box("Slide release tab", (0.10, 0.21, 0.062), (panel_x - side * 0.073, yy, floor + 1.13),
                "Livery" if yy == y else "Slate", bevel=0.016)
    elif title == "BUS":
        for row, suffix in enumerate("AB"):
            z = floor + 0.80 + row * 0.28
            box("Bus " + suffix + " breaker recess", (0.10, 1.16, 0.21), (panel_x, y, z), "Gasket", bevel=0.022)
            for i in range(modules):
                yy = y - side * (i - 2) * 0.197
                toggle = box("Circuit breaker toggle", (0.07, 0.12, 0.094), (panel_x - side * 0.064, yy, z),
                             "Hull ceramic", bevel=0.016)
                # Hinged where the toggle meets the recess's face.
                control(toggle, "Bus", f"Breaker {suffix}{i + 1}", (panel_x - side * 0.05, yy, z), "toggle", right)
            label("Bus circuit ID", suffix, (panel_x - side * 0.062, y - 0.49, z - 0.034), 0.065, rot)
    elif title == "COOLANT":
        for i, yy in enumerate((y + side * 0.35, y - side * 0.35)):
            centre = (panel_x, yy, floor + 0.95)
            cap = cyl("Coolant pump service cap", 0.20, 0.126, centre, (1, 0, 0), "Titanium", verts=12, bevel=0.035)
            grip = ring("Pump isolation grip", 0.139, 0.026, (panel_x - side * 0.089, yy, floor + 0.95), (1, 0, 0),
                        "Livery", seg=20)
            control(cap, "Coolant", f"Pump {i + 1}", centre, "turn", out, trim=grip)
            rod("Pump return line", (panel_x, yy, floor + 0.72), (panel_x, yy, floor + 0.37), 0.053, "Slate")
    else:
        readout = box("Zone pressure readout", (0.064, 0.91, 0.25), (panel_x, y, floor + 1.17), "Screen face", bevel=0.021)
        screen(readout, "Aft", "Pressure", out, (0, 0, 1))
        for i in range(3):
            yy = y - side * (i - 1) * 0.38
            cyl("Isolation valve", 0.104, 0.08, (panel_x, yy, floor + 0.77), (1, 0, 0), "Gasket", verts=12)
            at = (panel_x - side * 0.071, yy, floor + 0.77)
            handle = box("Isolation valve handle", (0.069, 0.154, 0.045), at, "Safety yellow", bevel=0.014)
            control(handle, "Pressure", f"Valve {i + 1}", at, "turn", out)
    for dy in (-0.45, 0.45):
        box("Handrail bracket", (0.11, 0.035, 0.035), (face - side * 0.075, y + dy, floor + 0.51), "Hull graphite", bevel=0)
    rod(title + " maintenance handrail", (panel_x - side * 0.088, y - 0.59, floor + 0.51),
        (panel_x - side * 0.088, y + 0.59, floor + 0.51), 0.032, "Livery")


def belly_hatch(x, y, z):
    cyl("Meridian docking flange", 0.74, 0.14, (x, y, z), (0, 0, 1), "Backing", verts=12, bevel=0.04)
    ring("Dock alignment collar", 0.59, 0.046, (x, y, z + 0.086), (0, 0, 1), "Livery")
    cyl("Dock pressure door", 0.49, 0.06, (x, y, z + 0.094), (0, 0, 1), "Ceramic", verts=12)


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
        for side, title in [(-1, "PILOT"), (1, "CUTTER")]:
            seat(x + side * 0.95, SEAT_Y, floor, title)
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
                box("Replaceable cabin side liner", (0.12, b - a, 1.63), (inner, (a + b) / 2, floor + 1.17),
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
                box("Ceiling light channel", (0.15, 1.18, 0.08), (xx, yy, top - 0.045), "Hull graphite", rot=tilt, bevel=0.037)
                box("Ceiling light diffuser", (0.064, 1.06, 0.022), (xx, yy, top - 0.096), "Hot", rot=tilt, bevel=0.013)
        for a, b, room in [(-6.87, -3.12, "AIRLOCK"), (-2.77, 2.19, "SYSTEMS"), (2.58, 5.23, "FLIGHT")]:
            box(room + " replaceable aisle panel", (1.48, b - a, 0.020), (x, (a + b) / 2, floor + 0.011),
                "Woven footplate", bevel=0.026)
            label(room + " deck legend", room, (x, b - 0.50, floor + 0.024), 0.25, (0, 0, pi))
        for y, room in [(2.39, "SYSTEMS"), (-2.94, "AIRLOCK")]:
            box("Hatch label light", (0.77, 0.080, 0.095), (x, y + 0.16, floor + 2.34), "Hot", bevel=0.024)
            # The letters are 5.5 cm tall on the 9.5 cm light, and 4 mm below its middle: they're read from below.
            label(room + " doorway ID", room, (x, y + 0.207, floor + 2.3085), 0.08, (pi / 2, 0, pi), "Hull graphite")
            for side in (-1, 1):
                xx = x + side * 1.35
                box("Hatch service cover", (0.87, 0.046, 1.42), (xx, y + 0.12, floor + 1.17), "Plinth enamel", bevel=0.09)
                rod("Door pull", (xx, y + 0.175, floor + 1.07), (xx, y + 0.175, floor + 1.40), 0.036, "Hull graphite")
        box("Aft berth instruction plate", (0.96, 0.041, 0.37), (x, -7.2025, 1.59), "Hull graphite", bevel=0.054)
        label("Docking hatch direction", "DOCK  ↑", (x, -7.178, 1.54), 0.18, (pi / 2, 0, pi))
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
    panel("Skin-mounted vernier bank", pos, normal, (0, 0, 1), (right - left).length, 0.31, 0.032, "Gasket")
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
        label("Open cargo deck stencil", "CARGO DECK", (0, 3.61, -1.232), 0.19)
        flush_control_bank((5.797, -7.8), (5.797, -6.4), -1.03, 1)
        flush_control_bank((3.917, 4.915), (3.560, 5.975), -0.69, 1)
        flush_control_bank((-7.065, -7.28), (-7.049, -5.92), -0.93, -1)
        flush_control_bank((-6.899, 3.24), (-6.882, 4.52), -0.93, -1)
        for x in DRIVES:
            engine(x, DRIVE_Y, DRIVE_Z)
        box("Radiator mounting saddle", (3.56, 3.48, 0.18), (2.35, -7.19, 2.49), "Hull graphite", bevel=0.11)
        for x in (1.30, 2.35, 3.40):
            radiator(x, -7.19, 2.62, 3.22, 0.96)
        label("Drive service legend", "HOT EXHAUST", (0, -11.022, 0.33), 0.207, (pi / 2, 0, 0), "Hull ceramic")
        for sign in (-1, 1):
            box("Thrust frame caution plaque", (0.28, 0.047, 0.092), (sign * 0.88, -11.033, 0.68), "Safety yellow", bevel=0.021)
        optic(*LASER)


# --- Anchors ---------------------------------------------------------------------------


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
    group = bpy.data.collections["Anchors"]
    for name, loc in points.items():
        ob = bpy.data.objects.new(name, None)
        ob.empty_display_type = "PLAIN_AXES"
        ob.empty_display_size = 0.4
        ob.location = loc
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
    _screens.clear()
    _controls.clear()
    for name in (*PARTS, *SEPARATE, "Anchors", "Cutters"):
        scene.collection.children.link(bpy.data.collections.new(name))
    hull()
    crew_module()
    anchors()
    return scene


def cut_screen(mesh, facing, up):
    """Moves the side of `mesh` that looks along `facing` into a mesh of its own.

    The new mesh has texture coordinates from 0 to 1 across it as its viewer
    sees it: u to the right, v along `up`.
    """
    side = max(mesh.polygons, key=lambda p: p.normal.dot(facing) * p.area)
    corners = [mesh.vertices[i].co.copy() for i in side.vertices]
    face = bpy.data.meshes.new("Screen")
    face.from_pydata(corners, [], [tuple(range(len(corners)))])
    face.materials.append(mesh.materials[0])
    face.uv_layers.new(name="UVMap")
    for i, direction in enumerate((up.cross(facing), up)):
        along = [c.dot(direction) for c in corners]
        for loop, a in zip(face.uv_layers[0].data, along):
            loop.uv[i] = (a - min(along)) / (max(along) - min(along))
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[bm.faces[side.index]], context="FACES_ONLY")
    bm.to_mesh(mesh)
    bm.free()
    return face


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


def bake():
    """Applies every modifier and transform, then joins each part's meshes per material.

    Displays' faces and controls stay apart: see `screen` and `control`.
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

    for key, (name, pivot, motion, axis, trim) in _controls.items():
        ob = separate(f"Control · {name}", applied(bpy.data.objects[key]), "Controls", pivot)
        ob["motion"] = motion
        # In the glTF's frame, like the exported geometry (adding 0 turns -0 into 0).
        ob["axis"] = [round(a, 6) + 0.0 for a in (axis.x, axis.z, -axis.y)]
        if trim:
            separate(f"Trim · {name}", applied(bpy.data.objects[trim]), "Controls", pivot, parent=ob)
        for source in filter(None, (key, trim)):
            bpy.data.objects.remove(bpy.data.objects[source], do_unlink=True)
    for name in PARTS:
        group = bpy.data.collections[name]
        for ob in list(group.objects):
            mesh = applied(ob)
            if ob.name in _screens:
                title, facing, up = _screens[ob.name]
                face = cut_screen(mesh, facing, up)
                centre = sum((v.co for v in face.vertices), Vector()) / len(face.vertices)
                separate(title, face, "Screens", centre)
            baked = bpy.data.objects.new(ob.name, mesh)
            group.objects.link(baked)
            bpy.data.objects.remove(ob, do_unlink=True)
    cutters = bpy.data.collections["Cutters"]
    for ob in list(cutters.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    bpy.data.collections.remove(cutters)
    for name in PARTS:
        group = bpy.data.collections[name]
        by_material = {}
        for ob in group.objects:
            by_material.setdefault(ob.data.materials[0].name, []).append(ob)
        for mat, objects in sorted(by_material.items()):
            target = objects[0]
            if len(objects) > 1:
                with bpy.context.temp_override(active_object=target, selected_editable_objects=objects,
                                               selected_objects=objects, scene=scene):
                    bpy.ops.object.join()
            # Numerals are one mesh each, named for the client; the rest by part and material.
            target.name = name if name.startswith("Numeral") else f"{name} · {mat}"
            target.data.name = target.name
    for block in list(bpy.data.meshes) + list(bpy.data.curves):
        if block.users == 0:
            (bpy.data.meshes if isinstance(block, bpy.types.Mesh) else bpy.data.curves).remove(block)


def stats():
    tris = {}
    for name in (*PARTS, *SEPARATE):
        tris[name] = sum(sum(len(p.vertices) - 2 for p in ob.data.polygons)
                         for ob in bpy.data.collections[name].objects)
    return tris


def export():
    GLB.parent.mkdir(parents=True, exist_ok=True)
    keep = [ob for name in (*PARTS, *SEPARATE, "Anchors") for ob in bpy.data.collections[name].objects]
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
    bake()
    if save:
        bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
        export()
    return stats()


if __name__ == "__main__" and bpy.app.background:
    print(main())
