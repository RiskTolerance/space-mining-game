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
  back faces, and a truss bridges the study's gap between the spine and the
  drive's shadow shield;
- meshes are joined per material;
- the empties the client reads are added, and the server's layout (berths,
  delivery zone, launch points) and the hull's distance field are written.

Blender frame: metres, nose +Y, up +Z, starboard +X, origin on the thrust axis
(the study's). The glTF exporter turns this into three.js's nose -Z, up +Y,
and the server's files are written in that game frame.

Headless (the distance field takes a minute or two):
    Blender -b --factory-startup --python assets/meridian/build.py
Writes assets/meridian/meridian.blend, client/public/models/meridian.glb,
server/src/game/meridian.json and server/src/game/meridian_hull.bin. Rebuild
all four together whenever the study changes. Materials stay flat colours
until the model is final (no texture pass).
"""

import json
import struct
from math import ceil, pi
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
SOURCE = REPO / "assets" / "concepts" / "meridian-layouts" / "meridian-layouts.blend"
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


def bake(study, scene, graph):
    """Copies the exterior into `scene` as world-space meshes, joined per material."""
    exterior = collection_named(study, "Exterior")
    sources = [ob for ob in exterior.all_objects if ob.type in {"MESH", "FONT"} and not ob.hide_render]
    flat_materials(sources)
    group = bpy.data.collections.new("Meridian")
    scene.collection.children.link(group)
    by_material = {}
    flipped = 0
    for ob in sources:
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
        for piece in split_by_material(mesh):
            baked = bpy.data.objects.new(ob.name, piece)
            group.objects.link(baked)
            by_material.setdefault(piece.materials[0].name, []).append(baked)
    for piece in drive_truss():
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
    return group, flipped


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
        volume = 0.0
        for f in part:
            a = f.verts[0].co
            for i in range(1, len(f.verts) - 1):
                volume += a.dot(f.verts[i].co.cross(f.verts[i + 1].co))
        if volume < 0:
            inverted.append(part)
    if inverted and not check:
        bmesh.ops.reverse_faces(bm, faces=[f for part in inverted for f in part])
        bm.to_mesh(mesh)
    bm.free()
    return len(inverted)


def drive_truss():
    """Four longerons, cross-braced, from the thrust frame's aft end to the
    drive's shadow shield: the study leaves the drive standing 15 m clear of
    the spine with nothing between (a gap for the study to close properly)."""
    frame_end, shield = -133.0, -148.6
    corners = [(x, z) for x in (-13.0, 13.0) for z in (-13.0, 13.0)]
    bars = [((x, frame_end, z), (x, shield, z)) for x, z in corners]
    for (x0, z0), (x1, z1) in zip(corners, corners[1:] + corners[:1]):
        if x0 == x1 or z0 == z1:
            bars.append(((x0, frame_end, z0), (x1, shield, z1)))
    mesh = bpy.data.meshes.new("Drive truss")
    bm = bmesh.new()
    for a, b in bars:
        strut(bm, Vector(a), Vector(b), 1.4)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(bpy.data.materials["Panel charcoal"])
    return [mesh]


def strut(bm, a, b, width):
    """A square bar of `width` from `a` to `b`, added to `bm`, wound outward."""
    axis = (b - a).normalized()
    side = axis.cross(Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((1, 0, 0))).normalized()
    up = side.cross(axis)
    h = width / 2
    ring = [side * sx * h + up * sy * h for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    verts = [bm.verts.new(a + r) for r in ring] + [bm.verts.new(b + r) for r in ring]
    faces = [verts[3::-1], verts[4:8]]
    faces += [[verts[i], verts[(i + 1) % 4], verts[4 + (i + 1) % 4], verts[4 + i]] for i in range(4)]
    for f in faces:
        bm.faces.new(f)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[-6:])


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


def anchors(scene, berth_poses):
    group = bpy.data.collections.new("Anchors")
    scene.collection.children.link(group)
    points = {"Drive": DRIVE, "Dock": DOCK_CENTRE}
    for i, (origin, _) in enumerate(berth_poses, 1):
        points[f"Berth0{i}"] = origin
    for name, loc in points.items():
        ob = bpy.data.objects.new(name, None)
        ob.empty_display_type = "PLAIN_AXES"
        ob.empty_display_size = 4
        ob.location = loc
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


def distance_field(objects):
    """Signed distance from a surface OFFSET off the hull, sampled on a grid
    in the game frame: positive outside, negative in enclosed spaces and in
    the offset round every part, saturating at ±LIMIT."""
    bm = bmesh.new()
    for ob in objects:
        bm.from_mesh(ob.data)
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
    group, flipped = bake(study, scene, graph)
    bpy.data.scenes.remove(study)
    bpy.data.orphans_purge(do_recursive=True)
    anchor_group = anchors(scene, berth_poses)

    for origin, _ in berth_poses:
        assert (origin - DOCK_CENTRE).length < DOCK_RANGE, f"the berth at {origin} is outside the delivery zone"

    meshes = list(group.objects)
    for ob in meshes:
        ob.data.calc_loop_triangles()
    q, lo, reach, field = distance_field(meshes)
    size = write_field(q, lo)
    LAYOUT.write_text(json.dumps(layout(berth_poses, reach), indent=2) + "\n")

    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(BLEND), compress=True)
    export(group, anchor_group)
    tris = stats(group)
    print(json.dumps({
        "turned outward": flipped,
        "triangles": sum(tris.values()),
        "meshes": len(tris),
        "field": {**field, "bytes": size, "grid": list(q.shape[::-1])},
        "reach": round(reach, 1),
    }, indent=2))


if __name__ == "__main__":
    main()
