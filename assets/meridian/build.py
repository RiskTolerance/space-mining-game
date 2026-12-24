"""The EEV Meridian: the game model, from the Foundry layout.

The user picked the Foundry layout (ventral flight deck, lander cradles on
broad armoured shoulders) from the Meridian layout studies; see
docs/design/meridian.md. Its geometry comes straight from that study's scene,
assets/concepts/meridian-layouts/meridian-layouts.blend (built by the build.py
beside it), made ready for the game:

- only the exterior is kept: the system reservations, the 1:1 Sidecar and
  Clamshell references and the crew figure are left out, though the docked
  Sidecars set the tug berths;
- the bevel modifiers are applied, labels become meshes, and materials become
  flat Principled colours (the study's bump noise is dropped);
- parts the study wound inside-out are turned outward, since the game culls
  back faces;
- parts the study leaves hanging in space are moved onto the hull or joined to
  it (`CORRECTIONS`, `repairs`), and a truss carries the drive (`drive_truss`);
- the ventral bay is fitted out for the crews docked in it (`bay`), and cradles
  measured off the game tug's belly hold the tugs (`cradles`);
- meshes are joined per material;
- the empties the client reads are added (the drive, the berths, cameras and
  places for bay lights), and the server's layout (berths, delivery zone,
  launch points) and the hull's distance field are written.

Blender frame: metres, nose +Y, up +Z, starboard +X, origin on the thrust axis
(the study's). The glTF exporter turns this into three.js's nose -Z, up +Y,
and the server's files are written in that game frame.

Headless (the distance field takes a minute or two):
    Blender -b --factory-startup --python assets/meridian/build.py
Writes assets/meridian/meridian.blend, client/public/models/meridian.glb,
server/src/game/meridian.json and server/src/game/meridian_hull.bin. Rebuild
all four together whenever the study or the tug's hull (assets/tug/tug.blend)
changes. Materials stay flat colours until the model is final (no texture pass).
"""

import json
import re
import struct
from math import ceil, cos, pi, radians, sin
from pathlib import Path
from statistics import median

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
SOURCE = REPO / "assets" / "concepts" / "meridian-layouts" / "meridian-layouts.blend"
TUG = REPO / "assets" / "tug" / "tug.blend"
BLEND = HERE / "meridian.blend"
GLB = REPO / "client" / "public" / "models" / "meridian.glb"
LAYOUT = REPO / "server" / "src" / "game" / "meridian.json"
HULL = REPO / "server" / "src" / "game" / "meridian_hull.bin"

# Blender's frame (nose +Y, up +Z) to the game's (nose -Z, up +Y).
TO_GAME = Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))

# The study's docked Sidecars are boxes round the tug's hull. The game tug's
# origin sits off that box's centre by this much (Blender frame; the server's
# HULL_BOX_CENTRE in the game frame), so each berth is shifted back by it.
TUG_BOX_CENTRE = Vector((-0.61, -1.22, 0.68))

# The flight deck's own frame, in which the bay is laid out like a hangar: x runs
# from its rear bulkhead out of its mouth, y across both berths (towards the
# ship's nose), z up from its deck. The study rolls the deck on its side, so
# this frame's x is the ship's down. Its origin is the study's `ops` point.
OPS = Matrix.Translation((0, -55, -32)) @ Matrix.Rotation(pi / 2, 4, "Y")
# The bay's inner faces in that frame.
DECK, CEILING, REAR, CHEEK, MOUTH = -6.0, 10.3, -7.105, 23.05, 24.0
LANES = (-11.0, 11.0)  # each berth's centreline, y: tug 1's, then tug 2's
# A tug leaves straight out of the mouth: nothing may stand closer than this to
# its hull on either side or above, from its berth to LAUNCH_RUN m out.
LAUNCH_CLEAR = 2.0
LAUNCH_RUN = 60.0

# The magnetic nozzle's exit, on the thrust axis (the study's make_drive: the
# engine station at y -149, the exit ring 71.5 m aft of it).
DRIVE = Vector((0, -220.5, 0))

# The delivery zone: a sphere centred under the ventral bay's mouth (which
# opens downward at z -56 between y -81 and -29) and reaching up past both
# berths. Tugs unload inside it and dock from it when recalled.
DOCK_CENTRE = Vector((4.0, -55.0, -80.0))
DOCK_RANGE = 45.0
# Where a tug launches: inside the zone, this far towards the belt (+X) from
# its centre and at this height, level with its berth, nose towards the belt.
LAUNCH_OUT = 30.0
LAUNCH_HEIGHT = -100.0

# The hull's signed distance field (server/src/game/meridian.rs reads it).
SPACING = 2.0  # m between samples
STEP = 0.05  # m per unit of the stored distance (an i8)
LIMIT = 127 * STEP  # distances saturate here, either side
MARGIN = LIMIT + 2 * SPACING  # beyond the hull on every side
# Samples nearer the hull than this form the band the outside's flood fill
# can't cross: half a cell's diagonal, so it can't leak through a surface.
BAND = 0.87 * SPACING
# The stored surface stands this far off the hull, so the thinnest parts (a
# radiator panel) still hold a layer of inside samples and read as solid
# slabs; and it's the gap a tug keeps from the hull.
OFFSET = 0.55 * SPACING


# --- Source -------------------------------------------------------------------------


def load_study():
    """Appends the Foundry scene from the study; returns it."""
    with bpy.data.libraries.load(str(SOURCE), link=False) as (_, dst):
        dst.scenes = ["Foundry"]
    return dst.scenes[0]


def collection_named(scene, prefix):
    return next(c for c in scene.collection.children if c.name.startswith(prefix))


def evaluated(study):
    """The study's exterior view, evaluated (modifiers, parenting and all): the
    build's own scene doesn't hold its objects."""
    view = next(v for v in study.view_layers if v.name == "Exterior")
    with bpy.context.temp_override(scene=study, view_layer=view):
        return bpy.context.evaluated_depsgraph_get()


def berths(study, graph):
    """The tug berths, tug 0 first: the study's docked Sidecars (lane 01 is aft)."""
    refs = collection_named(study, "Sidecar and Clamshell")
    docked = sorted(
        (ob for ob in refs.all_objects if "docked reference" in ob.name),
        key=lambda ob: ob.name,
    )
    poses = []
    for ob in docked:
        world = ob.evaluated_get(graph).matrix_world
        turn = world.to_3x3().normalized()
        origin = world.translation - turn @ TUG_BOX_CENTRE
        poses.append((origin, turn))
    assert len(poses) == 2, f"expected two docked Sidecars, found {len(poses)}"
    assert all(o.length > 10 for o, _ in poses), "the docked Sidecars weren't placed"
    return poses


# --- Corrections to the study's parts ---------------------------------------------------


def part_name(ob):
    """The study's name for a part, without Blender's copy number."""
    return re.sub(r"\.\d{3}$", "", ob.name)


def shift(x=0.0, y=0.0, z=0.0):
    offset = Vector((x, y, z))

    def move(mesh):
        mesh.transform(Matrix.Translation(offset))

    return move


def only_where(test, change):
    """`change`, for the copies of a part whose centre passes `test`."""

    def apply(mesh):
        if test(centre_of(mesh)):
            change(mesh)

    return apply


def centre_of(mesh):
    lo, hi = bounds(mesh.vertices)
    return (lo + hi) / 2


def bounds(verts):
    points = [v.co for v in verts]
    return (Vector([min(p[i] for p in points) for i in range(3)]),
            Vector([max(p[i] for p in points) for i in range(3)]))


def raise_top(height):
    """Lifts the upper half of a flat part by `height`, thickening it."""

    def lift(mesh):
        middle = centre_of(mesh).z
        for v in mesh.vertices:
            if v.co.z > middle:
                v.co.z += height

    return lift


# Study parts the game replaces with its own: see `repairs`, `bay` and `cradles`.
REPLACED = {
    "Nozzle field coil spine",  # buried in the nozzle's wall
    "Raw ice fill",  # hangs in the middle of its bunker
    "Underbody capture saddle", "Cradle stop flag",  # 0.8 m under the game tug's belly
    "Service lock jamb", "Pressure lock status strip", "Airlock emergency grab",
    "Stencilled identification AIRLOCK",
}

# Study parts moved into place, in the ship's Blender frame, by study name.
CORRECTIONS = {
    # The landers' sensor housings top out 1 cm below the shell: stand them proud.
    "Rendezvous sensor station": shift(z=0.6),
    "Rendezvous sensor pane": shift(z=0.6),
    # The landers hang 15 cm over their cradle rails.
    "Lander guide rail bearing face": raise_top(0.16),
    # The aftmost cross members end flush with the thrust rails' ends.
    "Thrust rail cross member": only_where(lambda c: c.y < -120, shift(y=0.4)),
    # These float 0.2 to 4 m clear of the hull behind them.
    "Fabrication service shutters": shift(x=-0.53),
    "Segregated tug gas feed": shift(x=-0.3, z=-8.6),
    "Transfer and coolant run": only_where(lambda c: c.z < -60, shift(z=12.6)),
    "Ventral service rail support": lambda mesh: shift(y=5 if centre_of(mesh).y < 100 else -4)(mesh),
    "Pressure isolation telemetry flag": only_where(lambda c: c.y > 170, shift(y=-3.6)),
    "Recessed approach guide light": shift(x=0.12, z=0.42),
    "Recessed apron identification plate": shift(z=0.28),
}

# Lettering stands this far off the surface behind it: close enough to read as
# paint, far enough not to flicker against the hull from a few hundred metres.
LETTERING_GAP = 0.03


def seat_lettering(labels, solid):
    """Moves each label mesh along its normal to LETTERING_GAP off what's behind
    it, by the middle of the gaps under its corners, with no corner sunk."""
    for mesh in labels:
        normal = sum((p.normal * p.area for p in mesh.polygons), Vector()).normalized()
        hits = (solid.ray_cast(v.co + normal * 0.01, -normal, 0.6) for v in mesh.vertices)
        gaps = [h[3] - 0.01 for h in hits if h[0] is not None]
        if gaps:
            move = max(LETTERING_GAP - median(gaps), 0.005 - min(gaps))
            mesh.transform(Matrix.Translation(normal * move))


# --- New parts ------------------------------------------------------------------------


class Kit:
    """Closed parts and lettering built here, gathered per material, laid out
    in the frame `pose` and baked into the ship's."""

    def __init__(self, pose=None):
        self.pose = pose or Matrix()
        self.parts = {}

    def _take(self, bm, mat):
        bm.normal_update()
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.transform(self.pose)
        mesh = bpy.data.meshes.new(mat)
        bm.to_mesh(mesh)
        bm.free()
        mesh.materials.append(bpy.data.materials[mat])
        self.parts.setdefault(mat, []).append(mesh)

    def box(self, centre, size, mat, bevel=0.0, turn=None):
        """A box `size` across its own axes, turned by the 3×3 `turn`."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
        if bevel:
            bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=1, affect="EDGES")
        place = Matrix.Translation(Vector(centre)) @ (turn.to_4x4() if turn else Matrix())
        bm.transform(place)
        self._take(bm, mat)

    def span(self, lo, hi, mat, bevel=0.0):
        """An axis-aligned box between two corners."""
        lo, hi = Vector(lo), Vector(hi)
        self.box((lo + hi) / 2, [abs(d) for d in hi - lo], mat, bevel)

    def bar(self, a, b, width, mat, height=None, up=(0, 0, 1), bevel=0.0):
        """A rectangular member from `a` to `b`, `height` tall towards `up`."""
        a, b = Vector(a), Vector(b)
        turn = frame(b - a, up)
        self.box((a + b) / 2, (width, (b - a).length, height or width), mat, bevel, turn)

    def pipe(self, points, radius, mat, sides=8):
        """A round pipe through `points`, mitred at its bends."""
        points = [Vector(p) for p in points]
        bm = bmesh.new()
        rings = []
        side = None
        for i, p in enumerate(points):
            before = (p - points[i - 1]).normalized() if i else None
            after = (points[i + 1] - p).normalized() if i + 1 < len(points) else None
            along = ((before or after) + (after or before)).normalized()
            seed = side or (Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((1, 0, 0)))
            side = (seed - along * seed.dot(along)).normalized()
            across = along.cross(side)
            stretch = 1 / max(along.dot(before or after), 0.5)
            rings.append([bm.verts.new(p + (side * cos(a) + across * sin(a)) * radius * (stretch if before and after else 1))
                          for a in (2 * pi * k / sides for k in range(sides))])
        for r, q in zip(rings, rings[1:]):
            for k in range(sides):
                bm.faces.new((r[k], r[(k + 1) % sides], q[(k + 1) % sides], q[k])).smooth = True
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        self._take(bm, mat)

    def drum(self, centre, axis, radius, length, mat, sides=16):
        half = Vector(axis).normalized() * length / 2
        self.pipe((Vector(centre) - half, Vector(centre) + half), radius, mat, sides)

    def prism(self, outline, lo, hi, mat):
        """A flat (x, y) outline between heights `lo` and `hi`."""
        bm = bmesh.new()
        low, high = ([bm.verts.new((x, y, z)) for x, y in outline] for z in (lo, hi))
        bm.faces.new(low[::-1])
        bm.faces.new(high)
        for i in range(len(outline)):
            j = (i + 1) % len(outline)
            bm.faces.new((low[i], low[j], high[j], high[i]))
        self._take(bm, mat)

    def label(self, text, at, size, normal, along, mat="Text"):
        """Lettering centred on `at`, facing `normal` and reading towards `along`."""
        curve = bpy.data.curves.new(text, "FONT")
        curve.body, curve.size, curve.resolution_u = text, size, 8 if size > 2 else 4 if size > 0.8 else 2
        curve.align_x, curve.align_y = "CENTER", "CENTER"
        ob = bpy.data.objects.new(text, curve)
        mesh = bpy.data.meshes.new_from_object(ob)
        bpy.data.objects.remove(ob)
        bpy.data.curves.remove(curve)
        normal, along = Vector(normal).normalized(), Vector(along).normalized()
        turn = Matrix((along, normal.cross(along), normal)).transposed().to_4x4()
        mesh.transform(self.pose @ Matrix.Translation(Vector(at)) @ turn)
        mesh.materials.clear()
        mesh.materials.append(bpy.data.materials[mat])
        self.parts.setdefault(mat, []).append(mesh)

    def meshes(self):
        return [mesh for part in self.parts.values() for mesh in part]


def frame(forward, up=(0, 0, 1)):
    """The rotation taking +Y to `forward` and +Z as near `up` as it goes. An
    empty turned by it looks along `forward` in three.js too, where the
    exporter makes Blender's +Y a node's -Z and Blender's +Z its +Y."""
    y = Vector(forward).normalized()
    x = y.cross(Vector(up))
    if x.length < 1e-3:
        x = y.cross(Vector((1, 0, 0)))
    x.normalize()
    return Matrix((x, y, x.cross(y))).transposed()


# --- Repairs --------------------------------------------------------------------------


def drive_truss(kit):
    """Carries the drive: the thrust rails' aft ends to pads on the shadow
    shield's flat face, tapering, in two bays braced both ways on all four
    faces, with the service trunk down its middle."""
    rails_end, middle, shield = -124.2, -137.0, -148.2
    # Each ring's corners, in order round the thrust axis. The rails run at
    # z 3 and 17; the shield's face is 12.8 m in radius about the axis.
    fore = [(-19.5, 3.0), (-19.5, 17.0), (19.5, 17.0), (19.5, 3.0)]
    aft = [(-9.0, -7.0), (-9.0, 7.0), (9.0, 7.0), (9.0, -7.0)]
    t = (rails_end - middle) / (rails_end - shield)
    mid = [(f[0] + (a[0] - f[0]) * t, f[1] + (a[1] - f[1]) * t) for f, a in zip(fore, aft)]
    rings = [[Vector((x, y, z)) for x, z in ring]
             for ring, y in ((fore, rails_end), (mid, middle), (aft, shield))]
    for near, far in zip(rings, rings[1:]):
        for i in range(4):
            j = (i + 1) % 4
            kit.bar(near[i], far[i], 1.7, "Panel charcoal")
            kit.bar(near[i], far[j], 0.8, "Panel ribs")
            kit.bar(near[j], far[i], 0.8, "Panel ribs")
    for i in range(4):
        j = (i + 1) % 4
        kit.bar(rings[1][i], rings[1][j], 1.2, "Panel charcoal")
        kit.box(rings[1][i], (2.3, 2.3, 2.3), "Panel ribs", 0.3)
        kit.box(rings[2][i], (3.2, 1.6, 3.2), "Panel ribs", 0.3)
    # The rails' ends are boxed in where the truss picks them up.
    for x, z in fore:
        kit.box((x, rails_end - 0.9, z), (4.3, 3.0, 4.3), "Panel ribs", 0.35)
    for x in (-19.5, 19.5):
        kit.bar((x, rails_end, 3), (x, rails_end, 17), 1.6, "Panel charcoal", up=(1, 0, 0))
    # The pressure and utilities passage ends 15 m short: its trunk and the
    # drive's coolant mains run on to the shield.
    kit.span((-1.9, -148.8, -1.9), (1.9, -131.5, 1.9), "Panel charcoal", 0.35)
    for x in (-2.7, 2.7):
        kit.pipe([(x, -131.5, -1.2), (x, -148.8, -1.2)], 0.48, "Panel ribs", 10)
        kit.pipe([(x, -131.5, 1.2), (x, -148.8, 1.2)], 0.34, "Foil baffle", 10)
    for side in (-1, 1):
        kit.bar((side * 3.0, -131.6, -4.8), (side * 9.0, -148.2, -7.0), 1.1, "Panel charcoal")


def repairs(kit):
    """Ties the study's loose parts to the ship."""
    charcoal, ribs = "Panel charcoal", "Panel ribs"
    # The power core stands 0.4 m behind the shield, and its two side
    # conversion units 1.9 m off it.
    kit.drum((0, -157.7, 0), (0, 1, 0), 8.6, 1.6, charcoal, 32)
    for side in (-1, 1):
        for y in (-164.5, -175.0):
            kit.span((side * 9.8, y - 1.3, -7.4), (side * 13.2, y + 1.3, -3.2), charcoal, 0.2)
        for z in (-6.6, -4.2):
            kit.pipe([(side * 9.8, -169.7, z), (side * 13.2, -169.7, z)], 0.5, ribs, 10)
    # The nozzle's field coils: spines standing on its outer wall, following
    # its two slopes (the study's profile: radius 12 at y -188, 14.5 at -197,
    # 17 at -212).
    for k in range(8):
        a = k * pi / 4
        out = Vector((cos(a), 0, sin(a)))
        points = [out * (r + 0.2) + Vector((0, y, 0)) for r, y in ((12.0, -188.2), (14.5, -197.0), (16.95, -211.7))]
        for p, q in zip(points, points[1:]):
            kit.bar(p, q, 0.92, ribs, up=out)
        kit.box(points[1], (1.3, 1.5, 1.2), charcoal, 0.15, frame((0, 1, 0), out))
    # The debris shield stands 0.3 m off its carrier: eight pads close it.
    for k in range(8):
        a = (k + 0.5) * pi / 4
        kit.box((30 * cos(a), 211.25, 30 * sin(a)), (3.4, 1.0, 3.4), ribs, 0.15)
    # Raw ice, filling the bunker (x -0.2..8 deep, y -26..-16, z -79..-63) to
    # below the hoist's travel.
    kit.span((-0.1, -26.05, -79.05), (3.2, -16.08, -62.95), "Ice", 0.3)
    for y, z, spin, tilt in ((-22.6, -65.6, 20, 9), (-18.9, -75.7, -31, -12), (-23.6, -75.2, 8, 14),
                             (-18.4, -67.1, 52, -8)):
        turn = Matrix.Rotation(radians(spin), 3, "X") @ Matrix.Rotation(radians(tilt), 3, "Y")
        kit.box((3.1, y, z), (2.2, 3.0, 4.0), "Ice", 0.18, turn)
    # Two keel frames hang free at their lower starboard ends: a floor beam
    # ties each pair across, into the deck to port.
    for y in (-28.0, 26.0):
        kit.bar((-9.5, y, -20.0), (9.5, y, -20.0), 3.4, charcoal, bevel=0.2)
    for side in (-1, 1):
        # The forward pair of keel frames runs past the lower thrust rails with
        # nothing at its upper ends: a strut ties each to the upper rail.
        kit.bar((side * 27.6, 26.0, 13.6), (side * 19.5, 26.0, 17.0), 3.0, charcoal, bevel=0.15)
        # Lander cradle rails with no cassette beside them reach the payload
        # bearer, the stores and the spares locker.
        kit.bar((side * 61.6, 136.1, -16.3), (side * 53.0, 136.1, -19.0), 1.2, charcoal)
        kit.bar((side * 61.6, 159.3, -16.2), (side * 56.0, 159.3, -15.6), 1.2, charcoal)
        kit.span((side * 60.9, 179.4, -16.6), (side * 62.2, 180.8, -13.0), charcoal, 0.1)
        kit.bar((side * 60.6, 170.0, -17.0), (side * 56.0, 170.0, -15.4), 2.2, charcoal)
    # Two of the radiator wings' booms end between the tanks: they run on to
    # the thrust rails, with their coolant pipes.
    for y in (-114.0, -12.0):
        for side, z, land in ((1, 0.92, 2.6), (-1, -5.24, 2.0)):
            kit.bar((side * 44.0, y, z), (side * 19.0, y, land), 2.0, charcoal)
            kit.pipe([(side * 44.0, y + 1, z + 1), (side * 19.0, y + 1, land + 1)], 0.44, ribs, 10)
    # The other two forward booms end 4 m ahead of a tank: an elbow takes each
    # into the tank's dome, with its coolant pipe.
    for side, z, tank in ((1, -19.6, -16.0), (-1, 15.3, 16.0)):
        kit.box((side * 43.2, -12.0, z), (2.5, 2.5, 2.5), charcoal, 0.15)
        kit.bar((side * 43.2, -12.0, z), (side * 39.0, -18.5, tank), 2.0, charcoal)
        kit.pipe([(side * 43.6, -11.0, z + 1), (side * 42.6, -11.2, z + 1.25), (side * 39.0, -18.0, tank + 1.3)],
                 0.44, ribs, 10)


# --- The bay --------------------------------------------------------------------------


def bay(kit):
    """Fits out the ventral bay, in the flight deck's frame (`OPS`): what a
    docked crew sees from their seats and a returning one from outside.
    Everything stands clear of both launch paths (`check_berths`)."""
    charcoal, ribs, lit, warm, guide = "Panel charcoal", "Panel ribs", "Cold lights", "Warm task lights", "Dock guide"
    # The seam between the two hoods is a real joint: a girder closes it, and
    # the bay's service spine hangs under it.
    kit.span((-9.0, -0.62, 10.9), (24.0, 0.62, 15.4), charcoal)
    kit.span((-8.0, -0.95, 9.55), (22.6, 0.95, 10.8), charcoal, 0.12)
    kit.span((-7.7, -23.1, 9.5), (-6.85, 23.1, 10.5), charcoal, 0.08)
    # three.js draws a shadow from the faces turned away from the sun, and the
    # game's shadow bias comes to about a metre, so the sun would leak through a
    # wall onto the ribs that stand on the wall's inner face. Slabs buried near
    # the walls' and hoods' outer faces cast the bay's shadow from further back.
    for side in (-1, 1):
        kit.span((-6.0, side * 24.75, -6.5), (23.0, side * 25.0, 10.2), charcoal)
        kit.span((-8.0, side * 4.5, 11.5), (23.4, side * 22.0, 15.0), charcoal)
        cheek(kit, side)
        for x in (2.0, 10.5, 19.0):
            kit.span((x - 0.28, side * 0.9, 9.6), (x + 0.28, side * 23.2, 10.4), ribs, 0.07)
        kit.span((-6.6, side * 0.99, 9.9), (22.0, side * 1.07, 10.0), lit)
    rear_bulkhead(kit)
    airlock(kit)
    for lane, y in enumerate(LANES, 1):
        for dy in (-5.0, 5.0):
            floodlight(kit, (19.0, y + dy, 9.0), (8.0, y, -5.0), 9.7)
        floodlight(kit, (2.0, y, 9.0), (9.0, y, -5.0), 9.7)
        overhead_arm(kit, -1 if lane == 1 else 1)
        runway(kit, lane, y)
        # Across the deck at the mouth: chevrons pointing out, and a lit sill.
        for x in (18.4, 19.8, 21.2):
            for side in (-1, 1):
                tip, wing = (x + 0.9, y), (x, y + side * 1.7)
                kit.prism([tip, wing, (wing[0] - 0.5, wing[1]), (tip[0] - 0.5, y)], DECK - 0.03, DECK + 0.025, guide)
        kit.span((22.55, y - 7.2, DECK - 0.03), (22.7, y + 7.2, DECK + 0.03), guide)
    guide_post(kit)


def cheek(kit, side):
    """One end wall, `side` -1 beside berth 1 and 1 beside berth 2: ribs,
    stringers, panels, conduit, the berth's number and an umbilical station."""
    charcoal, ribs, lit = "Panel charcoal", "Panel ribs", "Cold lights"

    def at(x, off, z):
        """A point `off` m in from the wall."""
        return (x, side * (CHEEK - off), z)

    rib_xs = (-1.5, 3.5, 8.5, 13.5, 20.6)
    for x in rib_xs:
        kit.span(at(x - 0.25, -0.1, DECK - 0.05), at(x + 0.25, 0.55, 10.35), ribs, 0.07)
        # Clamps for the conduit.
        kit.span(at(x - 0.12, 0.5, 6.4), at(x + 0.12, 0.98, 8.05), charcoal)
    for z in (-2.9, 5.9):
        kit.span(at(-7.1, -0.05, z - 0.18), at(21.7, 0.3, z + 0.18), charcoal, 0.05)
    for a, b in zip(rib_xs, rib_xs[1:]):
        kit.span(at(a + 0.45, -0.05, -5.6), at(b - 0.45, 0.13, -3.45), "Jacket repair", 0.04)
        for z in (-3.25, 5.55):
            kit.span(at(a + 0.35, -0.05, z), at(b - 0.35, 0.24, z + 0.1), lit)
    for z, radius, mat in ((6.7, 0.13, ribs), (7.15, 0.13, "Foil baffle"), (7.72, 0.2, ribs)):
        kit.pipe([at(-7.2, 0.75, z), at(20.4 - (z - 6.7) * 0.5, 0.75, z), at(20.8 - (z - 6.7) * 0.5, 0.75, z + 0.4),
                  at(20.8 - (z - 6.7) * 0.5, 0.75, 10.5)], radius, mat)
    # The berth's number, over a bar in the livery.
    lane = 1 if side < 0 else 2
    kit.span(at(14.6, -0.05, -2.3), at(19.5, 0.2, 3.3), charcoal, 0.05)
    kit.label(f"0{lane}", at(17.05, 0.225, 0.95), 3.4, (0, -side, 0), (side, 0, 0))
    kit.span(at(15.2, 0.15, -1.6), at(18.9, 0.24, -1.35), "Livery")
    # Propellant gas bottles, strapped to the wall's rear end.
    for x in (-5.9, -4.6, -3.3):
        kit.drum(at(x, 0.7, -3.9), (0, 0, 1), 0.52, 3.4, "Tank insulation", 12)
        kit.drum(at(x, 0.7, -2.05), (0, 0, 1), 0.16, 0.4, charcoal, 8)
    for z in (-5.0, -3.2):
        kit.span(at(-6.6, -0.05, z - 0.09), at(-2.6, 1.28, z + 0.09), charcoal)
    # The umbilical station: a cabinet fed from the conduit, and an arm folded
    # back beside the tug with its hoses hanging off it.
    kit.pipe([at(11.0, 0.75, 6.7), at(11.0, 0.75, 3.3)], 0.13, ribs)
    kit.span(at(10.0, -0.05, 0.7), at(12.0, 0.8, 3.4), "Jacket repair", 0.08)
    kit.span(at(10.25, 0.75, 2.75), at(11.75, 0.83, 2.87), "Dock guide")
    kit.label(f"UMBILICAL 0{lane}", at(11.0, 0.825, 2.35), 0.24, (0, -side, 0), (side, 0, 0), "Livery ink")
    arm(kit, [at(11.0, 1.05, 1.3), at(12.9, 2.1, 0.7), at(14.1, 2.7, -1.0)], at(10.6, 0.7, 0.9), (0, -side, 0))
    kit.span(at(10.6, 0.7, 0.9), at(11.4, 1.3, 1.6), charcoal, 0.06)


def arm(kit, joints, source, towards):
    """An umbilical arm through three `joints`, folded clear of the tug: links,
    drum joints, a coupling head facing `towards`, and two hoses from `source`."""
    shoulder, elbow, wrist = (Vector(j) for j in joints)
    towards = Vector(towards)
    kit.bar(shoulder, elbow, 0.3, "Panel ribs", bevel=0.04)
    kit.bar(elbow, wrist, 0.24, "Panel ribs", bevel=0.04)
    for joint, radius in ((shoulder, 0.32), (elbow, 0.27), (wrist, 0.22)):
        kit.drum(joint, (0, 0, 1), radius, radius * 1.9, "Panel charcoal", 12)
    head = wrist + towards * 0.3
    kit.drum(head, towards, 0.26, 0.42, "Livery", 12)
    kit.drum(head + towards * 0.22, towards, 0.19, 0.06, "Panel charcoal", 12)
    kit.drum(head + towards * 0.26, towards, 0.06, 0.06, "Dock guide", 8)
    for drop, off, radius, mat in ((0.75, 0.0, 0.09, "Livery"), (1.05, 0.18, 0.07, "Backing")):
        start = Vector(source) + Vector((off, 0, 0))
        points = []
        for k in range(7):
            t = k / 6
            points.append(start.lerp(wrist, t) - Vector((0, 0, drop * 4 * t * (1 - t))))
        kit.pipe(points, radius, mat, 6)


def overhead_arm(kit, side):
    """The umbilical arm that hangs from the service spine beside each tug's
    inboard flank, over the crew aisle."""
    top = Vector((11.0, side * 0.6, 9.6))
    kit.bar(top, (11.0, side * 0.8, 5.2), 0.34, "Panel ribs", up=(1, 0, 0), bevel=0.05)
    kit.span((10.4, side * 0.2, 9.1), (11.6, side * 1.0, 9.7), "Jacket repair", 0.08)
    arm(kit, [(11.0, side * 0.8, 5.2), (13.3, side * 1.1, 3.3), (15.2, side * 1.6, 1.5)], (11.0, side * 0.9, 7.6),
        (0, side, 0))
    kit.span((10.8, side * 0.65, 7.4), (11.35, side * 1.05, 7.9), "Panel charcoal", 0.04)


def floodlight(kit, at, target, hung_from):
    """A floodlight at `at` aimed at `target`, on a yoke from height `hung_from`."""
    at = Vector(at)
    aim = (Vector(target) - at).normalized()
    turn = frame(aim)
    kit.box(at, (1.5, 0.5, 0.62), "Panel charcoal", 0.07, turn)
    kit.box(at + aim * 0.26, (1.28, 0.06, 0.42), "Warm task lights", 0.0, turn)
    for dx in (-0.82, 0.82):
        end = at + turn @ Vector((dx, 0, 0))
        kit.bar(end, (end.x, end.y, hung_from), 0.12, "Panel ribs", up=(1, 0, 0))


def rear_bulkhead(kit):
    """The wall behind both tugs: ribs, stringers, each berth's number for a
    tug coming in, and the bay's control room over the airlock."""
    charcoal, ribs, lit = "Panel charcoal", "Panel ribs", "Cold lights"
    x = REAR
    for side in (-1, 1):
        ys = [side * y for y in (3.5, 7.4, 14.6, 18.6, 22.85)]
        for y in ys:
            kit.span((x - 0.1, y - 0.24, DECK - 0.05), (x + 0.6, y + 0.24, 9.7), ribs, 0.07)
        for z in (-1.9, 6.3):
            kit.span((x - 0.05, side * 1.5, z - 0.18), (x + 0.32, side * 22.9, z + 0.18), charcoal, 0.05)
        for a, b in zip(ys, ys[1:]):
            kit.span((x - 0.02, a + side * 0.35, 5.95), (x + 0.26, b - side * 0.35, 6.06), lit)
        for z, radius, mat in ((7.15, 0.13, "Foil baffle"), (7.72, 0.2, ribs)):
            kit.pipe([(x + 0.78, side * 3.0, z), (x + 0.78, side * 22.9, z)], radius, mat)
        lane = 1 if side < 0 else 2
        kit.span((x - 0.05, side * 7.75, -1.55), (x + 0.2, side * 14.25, 5.5), charcoal, 0.05)
        kit.label(f"0{lane}", (x + 0.225, side * 11, 2.3), 5.0, (1, 0, 0), (0, 1, 0))
        kit.span((x + 0.15, side * 8.6, -1.1), (x + 0.24, side * 13.4, -0.8), "Livery")
        # Lockers along the deck.
        for y in (8.9, 10.4, 11.9):
            kit.span((x - 0.05, side * y, -5.95), (x + 0.75, side * (y + 1.38), -2.5), "Jacket repair", 0.06)
            kit.span((x + 0.7, side * (y + 0.25), -4.2), (x + 0.79, side * (y + 0.37), -3.4), "Livery")
    # The control room: a box with three dim panes looking over the bay.
    kit.span((x - 0.1, -3.1, 2.6), (x + 1.25, 3.1, 5.8), "Jacket repair", 0.14)
    kit.span((x + 1.15, -2.85, 3.25), (x + 1.29, 2.85, 5.2), charcoal, 0.04)
    for y in (-1.85, 0.0, 1.85):
        kit.span((x + 1.2, y - 0.8, 3.45), (x + 1.32, y + 0.8, 5.0), "Text")
    kit.label("BAY CONTROL", (x + 1.275, 0, 2.95), 0.34, (1, 0, 0), (0, 1, 0), "Livery ink")


def airlock(kit):
    """The crew's airlock at the end of the aisle: a lit doorway with its
    sliding outer door parked open and the inner door shut behind."""
    charcoal, ribs, warm = "Panel charcoal", "Panel ribs", "Warm task lights"
    x = REAR
    for side in (-1, 1):
        kit.span((x - 0.1, side * 1.34, DECK - 0.02), (x + 0.62, side * 1.9, -2.6), ribs, 0.06)
        kit.span((x + 0.1, side * 1.3, -5.7), (x + 0.3, side * 1.36, -3.35), warm)
        kit.pipe([(x + 0.6, side * 1.62, -5.2), (x + 0.82, side * 1.62, -5.1), (x + 0.82, side * 1.62, -4.0),
                  (x + 0.6, side * 1.62, -3.9)], 0.045, "Livery", 6)
    kit.span((x - 0.1, -1.95, -3.2), (x + 0.66, 1.95, -2.3), ribs, 0.06)
    kit.span((x + 0.1, -1.3, -3.26), (x + 0.3, 1.3, -3.19), warm)
    kit.label("AIRLOCK", (x + 0.685, 0, -2.83), 0.42, (1, 0, 0), (0, 1, 0))
    kit.span((x + 0.62, -0.85, -2.5), (x + 0.7, 0.85, -2.41), "Dock guide")
    # The outer door, slid along its rail past the frame.
    kit.span((x + 0.55, 1.7, -2.62), (x + 0.86, 4.95, -2.4), charcoal, 0.03)
    kit.span((x + 0.66, 2.05, -5.85), (x + 0.84, 4.75, -2.6), "Jacket repair", 0.05)
    kit.span((x + 0.8, 2.85, -4.15), (x + 0.87, 3.95, -3.45), "Windscreen", 0.02)
    for z in (-5.3, -4.75):
        kit.span((x + 0.8, 2.3, z - 0.07), (x + 0.88, 4.5, z + 0.07), charcoal)
    kit.span((x + 0.8, 2.1, -5.8), (x + 0.87, 2.24, -2.65), "Livery")
    # Inside: a ceiling light, and the inner door with its window lit.
    kit.span((-12.6, -0.22, -3.42), (-8.2, 0.22, -3.28), "Cold lights")
    kit.span((-14.25, -1.4, -6.05), (-13.95, 1.4, -3.25), "Jacket repair", 0.05)
    kit.span((-14.0, -0.5, -4.3), (-13.9, 0.5, -3.75), warm)
    for z in (-5.4, -4.75):
        kit.span((-14.0, -1.1, z - 0.07), (-13.88, 1.1, z + 0.07), charcoal)


def guide_post(kit):
    """The post between the two lanes at the mouth, with each berth's number
    on the face towards it and arrows for a tug coming in."""
    kit.span((21.7, -0.75, DECK - 0.05), (22.9, 0.75, -2.5), "Panel charcoal", 0.12)
    kit.span((21.6, -0.85, -2.6), (23.0, 0.85, -2.25), "Livery", 0.06)
    for side, lane in ((-1, 1), (1, 2)):
        kit.label(f"0{lane}", (22.3, side * 0.775, -3.35), 1.0, (0, side, 0), (-side, 0, 0))
        kit.span((21.95, side * 0.72, -4.25), (22.65, side * 0.79, -4.15), "Dock guide")
        for z in (-3.1, -3.9, -4.7):
            for dz in (-0.28, 0.28):
                kit.bar((22.93, side * 0.55, z), (22.93, side * 0.24, z + dz), 0.08, "Dock guide", height=0.1, up=(1, 0, 0))


def runway(kit, lane, y):
    """The approach guides: two booms from the deck's front edge, under the
    tug's path, that carry the deck's alignment lines on out of the mouth as
    lights, joined at their tips by the berth's number, facing both ways."""
    charcoal, ribs, guide = "Panel charcoal", "Panel ribs", "Dock guide"
    root, tip, top = 23.2, 39.0, -7.2
    for side in (-1, 1):
        by = y + side * 7.4
        kit.bar((root, by, top - 0.35), (tip, by, top - 0.3), 0.42, charcoal, height=0.6, bevel=0.06)
        kit.bar((root, by, -11.4), (31.0, by, top - 0.45), 0.34, ribs, bevel=0.04)
        for k, x in enumerate((25.2, 27.6, 30.0, 32.4, 34.8, 37.2)):
            kit.span((x - 0.55, by - 0.13, top - 0.1), (x + 0.55, by + 0.13, top + 0.06), guide if k % 2 else "Cold lights")
        kit.span((tip - 0.35, by - 0.45, top - 0.8), (tip + 0.35, by + 0.45, top + 0.12), "Livery", 0.08)
        kit.span((tip - 0.18, by - 0.25, top + 0.08), (tip + 0.18, by + 0.25, top + 0.2), "Warm task lights")
    kit.bar((tip, y - 7.4, top - 0.35), (tip, y + 7.4, top - 0.35), 0.36, ribs, bevel=0.05)
    kit.bar((31.0, y - 7.4, top - 0.4), (31.0, y + 7.4, top - 0.4), 0.3, ribs, bevel=0.04)
    # The board hangs under the bar at the tips, which would cross its number
    # from one side or the other, and leans back at the crew leaving the berth.
    turn = Matrix.Rotation(radians(-24), 3, "Y")
    centre = Vector((tip, y, top - 0.5)) - turn @ Vector((0, 0, 0.95))
    kit.box(centre, (0.2, 4.2, 1.9), charcoal, 0.05, turn)
    for way in (-1, 1):
        normal = turn @ Vector((way, 0, 0))
        kit.label(f"0{lane}", centre + normal * 0.13, 1.7, normal, (0, way, 0))


# --- The tugs' cradles ----------------------------------------------------------------


# Where each cradle's pads meet the tug, in the tug's frame (nose +Y, starboard
# +X): the crew module's flat belly to port, and the load frame's or the aft
# housing's to starboard. Each is (y, ((x, width), ...)).
PADS = ((4.1, ((-4.6, 2.2), (0.1, 2.2))), (-6.6, ((-4.6, 2.2), (2.5, 2.4))))
PAD_LENGTH = 1.1
# The crew module's flat belly, just above the pads' tops: the tug's frame, z.
BELLY = -1.55


def load_tug():
    """The game tug's hull as one BVH and its corners, in the tug's own frame."""
    with bpy.data.libraries.load(str(TUG), link=False) as (src, dst):
        dst.objects = list(src.objects)
    bm = bmesh.new()
    for ob in dst.objects:
        if ob and ob.type == "MESH":
            mesh = ob.data.copy()
            mesh.transform(ob.matrix_basis)
            bm.from_mesh(mesh)
            bpy.data.meshes.remove(mesh)
    hull = BVHTree.FromBMesh(bm)
    lo, hi = bounds(bm.verts)
    bm.free()
    for ob in dst.objects:
        if ob:
            bpy.data.objects.remove(ob)
    return hull, lo, hi


def cradles(kit, berth_poses, tug):
    """Two cradles under each docked tug, their pads up against its belly. A
    pad is as tall as the lowest part of the belly that passes over it on the
    way out, so a tug leaves without scraping it."""
    hull, lo, _ = tug
    for origin, turn in berth_poses:
        # The tug's frame, in the flight deck's: nose out of the mouth, roof up.
        place = OPS.inverted() @ Matrix.Translation(origin) @ turn.to_4x4()
        for y, pads in PADS:
            ends = [place @ Vector((x, y, 0)) for x in (pads[0][0] - 1.6, pads[-1][0] + 1.7)]
            kit.span((ends[0].x - 0.85, ends[0].y, DECK - 0.05), (ends[0].x + 0.85, ends[1].y, DECK + 0.4),
                     "Panel charcoal", 0.1)
            for x, width in pads:
                heights = []
                for i in range(9):
                    py = y + PAD_LENGTH / 2
                    while py > lo.y:
                        hit = hull.ray_cast(Vector((x + (i / 8 - 0.5) * width, py, -20)), Vector((0, 0, 1)))
                        if hit[0] is not None:
                            heights.append(hit[0].z)
                        py -= 0.1
                top = place @ Vector((x, y, min(heights) - 0.004))
                kit.span((top.x - 0.45, top.y - 0.6, DECK + 0.3), (top.x + 0.45, top.y + 0.6, top.z - 0.2), "Panel ribs", 0.08)
                kit.span((top.x - PAD_LENGTH / 2, top.y - width / 2, top.z - 0.26),
                         (top.x + PAD_LENGTH / 2, top.y + width / 2, top.z), "Backing", 0.05)
                for side in (-1, 1):
                    kit.span((top.x - 0.3, top.y + side * (width / 2 - 0.02), top.z - 0.5),
                             (top.x + 0.3, top.y + side * (width / 2 + 0.12), top.z - 0.08), "Livery", 0.03)


def check_berths(objects, berth_poses, tug):
    """Fails the build unless each docked tug rests on its cradles, touches
    nothing as it sits or as it leaves straight out of the mouth, and has
    LAUNCH_CLEAR m free on either side and above all the way. Returns how far
    each tug sits off its cradles, m."""
    hull, lo, hi = tug
    gaps = []
    for i, (origin, turn) in enumerate(berth_poses, 1):
        # The hull round the bay, in this tug's frame.
        bm = bmesh.new()
        for ob in objects:
            bm.from_mesh(ob.data)
        bm.transform((Matrix.Translation(origin) @ turn.to_4x4()).inverted())
        far = [v for v in bm.verts if v.co.length > LAUNCH_RUN + 30]
        bmesh.ops.delete(bm, geom=far, context="VERTS")
        nearest = (hull.find_nearest(v.co, 1.0)[3] for v in bm.verts if v.co.length < 20)
        gaps.append(round(min(d for d in nearest if d is not None), 4))
        assert gaps[-1] < 0.02, f"tug {i} sits {gaps[-1]} m off its cradles"
        # The space the tug sweeps, widened, from the crew module's belly up.
        a = Vector((lo.x - LAUNCH_CLEAR, lo.y, BELLY))
        b = Vector((hi.x + LAUNCH_CLEAR, LAUNCH_RUN, hi.z + LAUNCH_CLEAR))
        corners = [Vector([(a, b)[k >> axis & 1][axis] for axis in range(3)]) for k in range(8)]
        sides = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
        swept = BVHTree.FromPolygons(corners, sides)
        bm.faces.ensure_lookup_table()
        inside = [v.co for v in bm.verts if all(a[k] < v.co[k] < b[k] for k in range(3))]
        inside += [bm.faces[f].calc_center_median() for f, _ in BVHTree.FromBMesh(bm).overlap(swept)]
        assert not inside, f"tug {i}'s way out isn't clear at {[tuple(round(c, 1) for c in p) for p in inside[:6]]}"
        for _ in range(int(hi.y - lo.y + 10)):
            assert not BVHTree.FromBMesh(bm).overlap(hull), f"tug {i} clips the hull in its berth or leaving it"
            bm.transform(Matrix.Translation((0, -1, 0)))
        bm.free()
    return gaps


# --- Bake -----------------------------------------------------------------------------


def flat_materials(objects):
    """Reduces each material to its Principled BSDF's own values: no bump noise."""
    seen = set()
    for ob in objects:
        for slot in ob.material_slots:
            m = slot.material
            if not m or m.name in seen:
                continue
            seen.add(m.name)
            nodes = m.node_tree.nodes
            keep = {n for n in nodes if n.type in {"BSDF_PRINCIPLED", "OUTPUT_MATERIAL"}}
            for n in list(nodes):
                if n not in keep:
                    nodes.remove(n)
            bsdf = next(n for n in keep if n.type == "BSDF_PRINCIPLED")
            output = next(n for n in keep if n.type == "OUTPUT_MATERIAL")
            for socket in bsdf.inputs:
                for link in list(socket.links):
                    m.node_tree.links.remove(link)
            # Some went through a mix shader, now gone: wire the BSDF straight in.
            if not output.inputs["Surface"].is_linked:
                m.node_tree.links.new(bsdf.outputs["BSDF"], output.inputs["Surface"])
            # Labels are flat sheets, seen from either side; everything else is closed.
            m.use_backface_culling = m.name != "Text"
            m.diffuse_color = (*bsdf.inputs["Base Color"].default_value[:3], 1)


def exterior_parts(study, graph):
    """The study's exterior as (name, world-space mesh, whether it's
    lettering), corrected; and how many parts had to be turned outward."""
    exterior = collection_named(study, "Exterior")
    sources = [ob for ob in exterior.all_objects if ob.type in {"MESH", "FONT"} and not ob.hide_render]
    flat_materials(sources)
    parts, flipped, seen = [], 0, set()
    for ob in sources:
        name = part_name(ob)
        seen.add(name)
        if name in REPLACED:
            continue
        evaluated = ob.evaluated_get(graph)
        mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True, depsgraph=graph)
        # The study paints copied parts per object, over their mesh's own
        # materials: take what each slot shows.
        slots = [slot.material for slot in ob.material_slots]
        if slots:
            mesh.materials.clear()
            for m in slots:
                mesh.materials.append(m)
        mesh.transform(evaluated.matrix_world)
        if evaluated.matrix_world.determinant() < 0:
            mesh.flip_normals()
        flipped += outward(mesh)
        if name in CORRECTIONS:
            CORRECTIONS[name](mesh)
        parts.append((name, mesh, ob.type == "FONT"))
    missing = (REPLACED | set(CORRECTIONS)) - seen
    assert not missing, f"the study no longer has {sorted(missing)}"
    return parts, flipped


def bake(study, scene, graph, berth_poses, tug):
    """The game's Meridian in `scene`: the study's corrected exterior and the
    build's own parts, joined per material. Also returns what the server
    collides against, as one BVH: all of it but the tugs' cradles, which a
    docked tug touches."""
    parts, flipped = exterior_parts(study, graph)
    solid = bvh_of(mesh for _, mesh, lettering in parts if not lettering)
    seat_lettering([mesh for _, mesh, lettering in parts if lettering], solid)
    structure, deck, holding = Kit(), Kit(OPS), Kit(OPS)
    drive_truss(structure)
    repairs(structure)
    bay(deck)
    cradles(holding, berth_poses, tug)
    meshes = [mesh for _, mesh, _ in parts] + structure.meshes() + deck.meshes()
    collider = bmesh.new()
    for mesh in meshes:
        collider.from_mesh(mesh)

    group = bpy.data.collections.new("Meridian")
    scene.collection.children.link(group)
    by_material = {}
    for mesh in meshes + holding.meshes():
        for piece in split_by_material(mesh):
            baked = bpy.data.objects.new(piece.name, piece)
            group.objects.link(baked)
            by_material.setdefault(piece.materials[0].name, []).append(baked)
    for mat, objects in sorted(by_material.items()):
        target = objects[0]
        if len(objects) > 1:
            with bpy.context.temp_override(
                active_object=target, selected_editable_objects=objects, selected_objects=objects, scene=scene
            ):
                bpy.ops.object.join()
        target.name = f"Meridian · {mat}"
        target.data.name = target.name
    inverted = sum(outward(ob.data, check=True) for ob in group.objects)
    assert inverted == 0, f"{inverted} closed parts still face inward"
    return group, collider, flipped


def bvh_of(meshes):
    bm = bmesh.new()
    for mesh in meshes:
        bm.from_mesh(mesh)
    tree = BVHTree.FromBMesh(bm)
    bm.free()
    return tree


def outward(mesh, check=False):
    """Turns each closed part of `mesh` that's wound inside-out (negative
    signed volume) the right way out, and returns how many there were. Open
    sheets (labels, decals) are left as they are. With `check`, only counts."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    seen = set()
    inverted = []
    for start in bm.faces:
        if start in seen:
            continue
        part, stack = [], [start]
        seen.add(start)
        while stack:
            face = stack.pop()
            part.append(face)
            for edge in face.edges:
                for other in edge.link_faces:
                    if other not in seen:
                        seen.add(other)
                        stack.append(other)
        if any(len(e.link_faces) != 2 for f in part for e in f.edges):
            continue
        # Measured from the part itself: from the ship's origin, rounding
        # drowns the volume of a small part.
        volume, near = 0.0, part[0].verts[0].co
        for f in part:
            a = f.verts[0].co - near
            for i in range(1, len(f.verts) - 1):
                volume += a.dot((f.verts[i].co - near).cross(f.verts[i + 1].co - near))
        if volume < 0:
            inverted.append(part)
    if inverted and not check:
        bmesh.ops.reverse_faces(bm, faces=[f for part in inverted for f in part])
        bm.to_mesh(mesh)
    bm.free()
    return len(inverted)


def split_by_material(mesh):
    """`mesh` as one mesh per material it uses (the same mesh when it uses one)."""
    used = sorted({p.material_index for p in mesh.polygons})
    if len(used) <= 1:
        index = used[0] if used else 0
        mat = mesh.materials[index] if len(mesh.materials) > index else None
        mesh.materials.clear()
        mesh.materials.append(mat)
        for p in mesh.polygons:
            p.material_index = 0
        return [mesh]
    pieces = []
    for index in used:
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index != index], context="FACES")
        for f in bm.faces:
            f.material_index = 0
        piece = bpy.data.meshes.new(f"{mesh.name} · {index}")
        bm.to_mesh(piece)
        bm.free()
        piece.materials.append(mesh.materials[index])
        pieces.append(piece)
    bpy.data.meshes.remove(mesh)
    return pieces


# --- Anchors and the server's layout --------------------------------------------------


def to_game(v):
    return [round(x, 4) for x in TO_GAME @ Vector(v)]


def turn_to_game(turn):
    """A Blender-frame rotation, for a body whose own frame is Blender's too, as a
    game-frame quaternion [x, y, z, w] for a body in the game's frame."""
    q = (TO_GAME @ turn @ TO_GAME.inverted()).to_quaternion().normalized()
    return [round(q.x, 6), round(q.y, 6), round(q.z, 6), round(q.w, 6)]


# Cameras for the client to look through, by name: (eye, what it looks at, up),
# in the flight deck's frame for the bay's two and the ship's for the others.
DECK_CAMERAS = {
    # High in the bay's rear corner beside berth 1, over both tugs and out of the mouth.
    "CamBay": ((-5.0, -20.6, 8.4), (13.0, 1.5, -4.0), (0, 0, 1)),
    # Under the hoods' lip on the centreline, down the approach guides.
    "CamMouth": ((17.6, 0.0, 8.6), (38.0, 0.0, -7.5), (0, 0, 1)),
}
SHIP_CAMERAS = {
    # Off the starboard quarter on the sunny side, into the nozzle, with the
    # whole ship beyond; the plume runs past to port.
    "CamStern": ((70.0, -300.0, 50.0), (-6.0, -190.0, 0.0), (0, 0, 1)),
    # Under the starboard side, up into the bay's mouth and forward along the keel.
    "CamKeel": ((46.0, -118.0, -104.0), (0.0, -42.0, -52.0), (0, 0, 1)),
}
# Where real lights would go in the bay, most useful first: (place, target), in
# the flight deck's frame. The first two light a berth each from over its tug's
# bow, the third the airlock and the aisle, the fourth the approach guides.
BAY_LIGHTS = (
    ((18.4, LANES[0], 8.3), (9.0, LANES[0], -5.0)),
    ((18.4, LANES[1], 8.3), (9.0, LANES[1], -5.0)),
    ((1.5, 0.0, 8.6), (-5.5, 0.0, -5.0)),
    ((24.8, 0.0, 9.0), (36.0, 0.0, -7.5)),
)


def anchors(scene, berth_poses):
    """The empties the client reads. Each looks along its own +Y with +Z up,
    which the exporter turns into three.js's -Z and +Y."""
    group = bpy.data.collections.new("Anchors")
    scene.collection.children.link(group)
    still = Matrix.Identity(3)
    points = {"Drive": (DRIVE, still), "Dock": (DOCK_CENTRE, still)}
    for i, (origin, turn) in enumerate(berth_poses, 1):
        points[f"Berth0{i}"] = (origin, turn)
    for name, (eye, at, up) in SHIP_CAMERAS.items():
        points[name] = (Vector(eye), frame(Vector(at) - Vector(eye), up))
    deck = OPS.to_3x3()
    for name, (eye, at, up) in DECK_CAMERAS.items():
        points[name] = (OPS @ Vector(eye), deck @ frame(Vector(at) - Vector(eye), up))
    for i, (place, target) in enumerate(BAY_LIGHTS, 1):
        points[f"BayLight0{i}"] = (OPS @ Vector(place), deck @ frame(Vector(target) - Vector(place)))
    for name, (loc, turn) in points.items():
        ob = bpy.data.objects.new(name, None)
        ob.empty_display_type = "ARROWS"
        ob.empty_display_size = 4
        ob.matrix_world = Matrix.Translation(loc) @ turn.to_4x4()
        group.objects.link(ob)
    return group


def layout(berth_poses, reach):
    # Nose towards the belt (+X in either frame): a quarter turn about up.
    belt = Quaternion((0, 1, 0), -pi / 2)
    launch = []
    for origin, _ in berth_poses:
        at = Vector((DOCK_CENTRE.x + LAUNCH_OUT, origin.y, LAUNCH_HEIGHT))
        launch.append({"position": to_game(at), "orientation": [belt.x, belt.y, belt.z, belt.w]})
    return {
        "_source": "assets/meridian/build.py: regenerate with the model, never by hand.",
        "berths": [{"position": to_game(o), "orientation": turn_to_game(t)} for o, t in berth_poses],
        "dock": {"centre": to_game(DOCK_CENTRE), "range": DOCK_RANGE},
        "launch": launch,
        "drive": to_game(DRIVE),
        "reach": round(reach, 2),
    }


# --- The hull's distance field --------------------------------------------------------


def distance_field(bm):
    """Signed distance from a surface OFFSET off the hull `bm`, sampled on a
    grid in the game frame: positive outside, negative in enclosed spaces and
    in the offset round every part, saturating at ±LIMIT. Frees `bm`."""
    bvh = BVHTree.FromBMesh(bm)
    points = [TO_GAME @ v.co for v in bm.verts]
    lo = Vector([min(p[i] for p in points) - MARGIN for i in range(3)])
    hi = Vector([max(p[i] for p in points) + MARGIN for i in range(3)])
    reach = max(p.length for p in points)
    bm.free()
    nx, ny, nz = (ceil((hi[i] - lo[i]) / SPACING) + 1 for i in range(3))
    to_blender = TO_GAME.inverted()
    dist = np.full((nz, ny, nx), np.inf, dtype=np.float32)
    p = Vector()
    for k in range(nz):
        for j in range(ny):
            for i in range(nx):
                p.x, p.y, p.z = lo.x + i * SPACING, lo.y + j * SPACING, lo.z + k * SPACING
                hit = bvh.find_nearest(to_blender @ p, LIMIT + SPACING)
                if hit[0] is not None:
                    dist[k, j, i] = hit[3]

    band = dist < BAND
    outside = np.zeros_like(band)
    for face in (np.s_[0], np.s_[-1]):
        outside[face, :, :] = True
        outside[:, face, :] = True
        outside[:, :, face] = True
    outside &= ~band
    frontier = outside.copy()
    while frontier.any():
        grow = np.zeros_like(frontier)
        for axis in range(3):
            grow |= np.roll(frontier, 1, axis) | np.roll(frontier, -1, axis)
        grow &= ~band & ~outside
        outside |= grow
        frontier = grow
    deep = ~outside & ~band
    # A band sample is inside if it touches enclosed space and no open space.
    touches_deep = dilate(deep)
    touches_out = dilate(outside)
    inside = deep | (band & touches_deep & ~touches_out)

    signed = np.where(np.isinf(dist), LIMIT + OFFSET, dist)
    signed = np.where(inside, -signed, signed) - OFFSET
    q = np.clip(np.round(signed / STEP), -127, 127).astype(np.int8)
    return q, lo, reach, {
        "samples": int(q.size),
        "enclosed": int(inside.sum()),
        "band": int(band.sum()),
    }


def dilate(mask):
    out = mask.copy()
    for dz in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dx or dy or dz:
                    out |= np.roll(mask, (dz, dy, dx), (0, 1, 2))
    return out


def write_field(q, lo):
    """Run-length encodes the field: (i8 value, u8 count) pairs, x fastest."""
    nz, ny, nx = q.shape
    flat = q.ravel()
    starts = np.concatenate(([0], np.flatnonzero(np.diff(flat)) + 1))
    ends = np.concatenate((starts[1:], [flat.size]))
    pairs = bytearray()
    for s, e in zip(starts, ends):
        value = int(flat[s]) & 0xFF
        run = int(e - s)
        while run > 0:
            take = min(run, 255)
            pairs += bytes((value, take))
            run -= take
    header = b"MRHL" + bytes((1, 0, 0, 0)) + struct.pack("<HHHH", nx, ny, nz, 0)
    header += struct.pack("<fffff", lo.x, lo.y, lo.z, SPACING, STEP)
    HULL.write_bytes(header + bytes(pairs))
    return len(header) + len(pairs)


# --- Build ----------------------------------------------------------------------------


def stats(group):
    return {ob.name: len(ob.data.loop_triangles) for ob in group.objects if ob.type == "MESH"}


def export(group, anchor_group):
    GLB.parent.mkdir(parents=True, exist_ok=True)
    keep = set(group.objects) | set(anchor_group.objects)
    for ob in bpy.context.scene.objects:
        ob.select_set(ob in keep)
    bpy.ops.export_scene.gltf(
        filepath=str(GLB), export_format="GLB", use_selection=True, export_apply=True, export_yup=True,
        export_texcoords=False, export_normals=True, export_tangents=False, export_materials="EXPORT",
        export_cameras=False, export_lights=False, export_extras=False, export_animations=False,
    )


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = "Meridian"
    scene.unit_settings.system = "METRIC"
    study = load_study()
    graph = evaluated(study)
    berth_poses = berths(study, graph)
    tug = load_tug()
    group, collider, flipped = bake(study, scene, graph, berth_poses, tug)
    bpy.data.scenes.remove(study)
    bpy.data.orphans_purge(do_recursive=True)
    anchor_group = anchors(scene, berth_poses)

    for origin, _ in berth_poses:
        assert (origin - DOCK_CENTRE).length < DOCK_RANGE, f"the berth at {origin} is outside the delivery zone"

    meshes = list(group.objects)
    resting = check_berths(meshes, berth_poses, tug)
    for ob in meshes:
        ob.data.calc_loop_triangles()
    q, lo, reach, field = distance_field(collider)
    size = write_field(q, lo)
    LAYOUT.write_text(json.dumps(layout(berth_poses, reach), indent=2) + "\n")

    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
    export(group, anchor_group)
    tris = stats(group)
    print(json.dumps({
        "turned outward": flipped,
        "tugs off their cradles": resting,
        "triangles": sum(tris.values()),
        "meshes": len(tris),
        "field": {**field, "bytes": size, "grid": list(q.shape[::-1])},
        "reach": round(reach, 1),
    }, indent=2))


if __name__ == "__main__":
    main()
