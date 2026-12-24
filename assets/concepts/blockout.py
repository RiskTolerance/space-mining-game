"""Blockout helpers for the concept round: massing and silhouette only.

Run inside Blender (the Blender MCP): exec(open(path).read()).
Blender frame: nose +Y, up +Z, right +X. The thrust axis is the Y axis.
"""

import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector

REPO = "/Users/isaac/Projects/Mine/space-sim"
CONCEPTS = f"{REPO}/assets/concepts"
RENDERS = f"{REPO}/docs/design/concepts"


def srgb(h):
    """Hex sRGB to linear RGB."""
    h = h.lstrip("#")
    c = [int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


# Blockout palette: hull grey from the visual identity, near-black glass, a
# dark mechanism grey, safety orange for the nose band, and the props.
PALETTE = {
    "Hull": ("#8A8C88", 0.62, 0.0),
    "Panel": ("#6E716E", 0.55, 0.0),
    "Dark": ("#2E3134", 0.5, 0.0),
    "Glass": ("#07090B", 0.08, 0.0),
    "Accent": ("#D9531E", 0.5, 0.0),
    "Radiator": ("#C9CBC6", 0.35, 0.0),
    "Engine": ("#3A3733", 0.4, 0.6),
    "Ice": ("#B9C6CC", 0.75, 0.0),
    "Suit": ("#E6E2D8", 0.7, 0.0),
    "Bag": ("#D8CFB8", 0.85, 0.0),
    "Lamp": ("#FFE4CE", 0.4, 0.0),
}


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
    bsdf.inputs["Base Color"].default_value = (*srgb(hexc), 1)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    if name == "Lamp":
        bsdf.inputs["Emission Color"].default_value = (*srgb(hexc), 1)
        bsdf.inputs["Emission Strength"].default_value = 6.0
    m.diffuse_color = (*srgb(hexc), 1)
    return m


_collection = None


def use_collection(name):
    """Put new objects in a fresh collection called `name`."""
    global _collection
    old = bpy.data.collections.get(name)
    if old:
        for ob in list(old.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        bpy.data.collections.remove(old)
    _collection = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(_collection)
    return _collection


def _object(name, bm, mat, bevel=0.0, smooth=False):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
    ob = bpy.data.objects.new(name, me)
    (_collection or bpy.context.scene.collection).objects.link(ob)
    ob.data.materials.append(material(mat))
    if bevel > 0:
        mod = ob.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 1
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(40)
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


def box(name, size, loc, mat="Hull", rot=None, bevel=0.06):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    _place(bm, loc, rot)
    return _object(name, bm, mat, bevel)


def span(name, lo, hi, mat="Hull", bevel=0.06):
    """Axis-aligned box from corner `lo` to corner `hi`."""
    lo, hi = Vector(lo), Vector(hi)
    return box(name, hi - lo, (lo + hi) / 2, mat, bevel=bevel)


def _frame_to(axis):
    """Rotation taking +Z to `axis`."""
    return Vector((0, 0, 1)).rotation_difference(Vector(axis).normalized()).to_matrix()


def cyl(name, r, length, loc, axis=(0, 1, 0), mat="Hull", r2=None, verts=24, caps=True, bevel=0.0, smooth=True):
    """Cylinder (or cone frustum with `r2`) centred on `loc` along `axis`."""
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm, cap_ends=caps, cap_tris=False, segments=verts, radius1=r, radius2=r if r2 is None else r2, depth=length
    )
    _place(bm, loc, _frame_to(axis))
    ob = _object(name, bm, mat, bevel)
    if smooth:
        _autosmooth(ob)
    return ob


def rod(name, a, b, r, mat="Hull", verts=12):
    """Round member from point a to point b."""
    a, b = Vector(a), Vector(b)
    return cyl(name, r, (b - a).length, (a + b) / 2, axis=b - a, mat=mat, verts=verts)


def strut(name, a, b, w, mat="Hull", up=(0, 0, 1)):
    """Square member from point a to point b."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = Vector(up)
    if abs(d.dot(u)) > 0.95:
        u = Vector((1, 0, 0))
    x = d.cross(u).normalized()
    y = x.cross(d)
    rot = Matrix((x, y, d)).transposed()
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector((w, w, (b - a).length)), verts=bm.verts)
    _place(bm, (a + b) / 2, rot)
    return _object(name, bm, mat, 0.0)


def sphere(name, r, loc, mat="Hull", seg=32, scale=(1, 1, 1)):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=seg // 2, radius=r)
    bmesh.ops.scale(bm, vec=Vector(scale), verts=bm.verts)
    _place(bm, loc, None)
    return _object(name, bm, mat, 0.0, smooth=True)


def prism(name, outline, axis, lo, hi, mat="Hull", bevel=0.06):
    """Extrude a 2D outline between lo and hi along `axis` ('x', 'y' or 'z').

    Outline points are in the other two axes, in order: x → (y, z), y → (x, z), z → (x, y).
    """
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


def lathe(name, profile, loc=(0, 0, 0), axis=(0, 1, 0), mat="Hull", seg=32, smooth=True):
    """Revolve (r, t) points about `axis` through `loc`; t runs along the axis."""
    bm = bmesh.new()
    rings = []
    for r, t in profile:
        ring = []
        for i in range(seg):
            a = 2 * math.pi * i / seg
            ring.append(bm.verts.new((r * math.cos(a), r * math.sin(a), t)))
        rings.append(ring)
    for k in range(len(rings) - 1):
        for i in range(seg):
            j = (i + 1) % seg
            bm.faces.new((rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    _place(bm, loc, _frame_to(axis))
    ob = _object(name, bm, mat, 0.0)
    if smooth:
        _autosmooth(ob)
    return ob


def bell(name, throat, exit_r, length, loc, axis=(0, -1, 0), mat="Engine"):
    """Engine bell: throat at `loc`, flaring to `exit_r` over `length` along `axis`."""
    prof = []
    for i in range(9):
        t = i / 8
        prof.append((throat + (exit_r - throat) * (1 - (1 - t) ** 1.8), length * t))
    prof = [(throat * 1.25, -length * 0.35), (throat * 1.25, -length * 0.12)] + prof
    return lathe(name, prof, loc, axis, mat, seg=32)


def panel(name, centre, normal, up, w, h, t=0.08, mat="Radiator"):
    """Flat plate of size w × h, thickness t, facing `normal`."""
    n = Vector(normal).normalized()
    u = Vector(up).normalized()
    x = u.cross(n).normalized()
    u = n.cross(x)
    rot = Matrix((x, u, n)).transposed()
    return box(name, (w, h, t), centre, mat, rot=rot, bevel=0.0)


def _autosmooth(ob, angle=40):
    me = ob.data
    for p in me.polygons:
        p.use_smooth = True
    try:
        me.set_sharp_from_angle(angle=math.radians(angle))
    except Exception:
        pass


def figure(name, loc, facing=(0, 1, 0)):
    """A 1.8 m suited figure standing at loc (feet), for scale."""
    x, y, z = loc
    cyl(f"{name}_Legs", 0.17, 0.85, (x, y, z + 0.43), axis=(0, 0, 1), mat="Suit", verts=12)
    cyl(f"{name}_Torso", 0.26, 0.65, (x, y, z + 1.17), axis=(0, 0, 1), mat="Suit", verts=12)
    box(f"{name}_Pack", (0.44, 0.22, 0.55), (x - facing[0] * 0.3, y - facing[1] * 0.3, z + 1.2), "Panel", bevel=0.03)
    sphere(f"{name}_Helmet", 0.17, (x, y, z + 1.63), "Suit", seg=16)


def ice_block(name, loc, rot=None):
    """A stock 25 t ice block: 3.0 m (x) × 4.0 m (y) × 2.2 m (z)."""
    return box(name, (3.0, 4.0, 2.2), loc, "Ice", rot=rot, bevel=0.15)


def mirror_x(ob):
    """Copy an object mirrored across x = 0."""
    me = ob.data.copy()
    me.transform(Matrix.Scale(-1, 4, (1, 0, 0)))
    me.flip_normals()
    name = ob.name.replace("_R", "_L") if "_R" in ob.name else ob.name + "_L"
    copy = bpy.data.objects.new(name, me)
    for mod in ob.modifiers:
        new = copy.modifiers.new(mod.name, mod.type)
        for attr in ("width", "segments", "limit_method", "angle_limit", "harden_normals"):
            if hasattr(mod, attr):
                setattr(new, attr, getattr(mod, attr))
    for slot in ob.material_slots:
        copy.data.materials.clear()
        copy.data.materials.append(slot.material)
    ob.users_collection[0].objects.link(copy)
    return copy


def tank(name, r, length, loc, axis=(0, 1, 0), mat="Hull", dome=0.6):
    """Cylindrical tank with elliptical domes, `length` overall."""
    h = length / 2 - r * dome
    prof = []
    for i in range(7):
        a = -math.pi / 2 + (math.pi / 2) * i / 6
        prof.append((r * math.cos(a), -h + r * dome * math.sin(a)))
    for i in range(7):
        a = (math.pi / 2) * i / 6
        prof.append((r * math.cos(a), h + r * dome * math.sin(a)))
    return lathe(name, prof, loc, axis, mat)


def rcs(name, loc, out):
    """RCS quad: a block with jets pointing out, up, down, fore and aft."""
    out = Vector(out).normalized()
    c = Vector(loc) + out * 0.25
    box(name, (0.5, 0.5, 0.5), c, "Dark", bevel=0.04)
    dirs = [out] + [Vector(d) for d in ((0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (1, 0, 0), (-1, 0, 0))]
    k = 0
    for d in dirs:
        if k and (abs(d.dot(out)) > 0.9):
            continue
        cyl(f"{name}_Jet{k}", 0.07, 0.24, c + d * 0.36, axis=d, mat="Engine", r2=0.11, verts=10)
        k += 1
        if k == 5:
            break


def arm(name, pts, radii, grip=0.35):
    """Jointed arm through `pts`, with a gripper block at the end."""
    for i in range(len(pts) - 1):
        rod(f"{name}_Seg{i}", pts[i], pts[i + 1], radii[i], "Panel")
        sphere(f"{name}_Joint{i}", radii[i] * 1.4, pts[i], "Dark", seg=16)
    a, b = Vector(pts[-2]), Vector(pts[-1])
    d = (b - a).normalized()
    strut(f"{name}_Grip", b, b + d * grip, grip * 0.8, "Dark")


def windows(prefix, p0, p1, half, panes=2, margin=0.14, gap=0.14, x0=0.0):
    """Glass panes on a prism face running from (y, z) p0 to p1, across x in ±half.

    Prism outlines go counter-clockwise in (y, z), so the outward normal is (t_z, -t_y).
    """
    a, b = Vector((0, *p0)), Vector((0, *p1))
    t = b - a
    length = t.length
    t.normalize()
    n = Vector((0, t.z, -t.y))
    mid = (a + b) / 2 + n * 0.025
    pw = (2 * half - (panes - 1) * gap) / panes
    out = []
    for i in range(panes):
        x = x0 - half + pw / 2 + i * (pw + gap)
        out.append(panel(f"{prefix}{i}", (x, mid.y, mid.z), n, t, pw, length - 2 * margin, t=0.04, mat="Glass"))
    return out


def side_window(name, x, y, z, w, h):
    """A window on a flank at x (normal ±X)."""
    return panel(name, (x + math.copysign(0.025, x), y, z), (math.copysign(1, x), 0, 0), (0, 0, 1), w, h, 0.04, "Glass")


def bbox(collection):
    lo = Vector((1e9, 1e9, 1e9))
    hi = -lo
    for ob in collection.all_objects:
        if ob.type != "MESH":
            continue
        for c in ob.bound_box:
            w = ob.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    return lo, hi


def bubble(name, radii, loc, cut_point, cut_normal, seg=40, smooth=True):
    """Ellipsoid cab: Hull behind a cut plane, Glass in front of it (named {name}Glass)."""
    parts = []
    for suffix, mat, keep_front in (("", "Hull", False), ("Glass", "Glass", True)):
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=seg // 2, radius=1.0)
        bmesh.ops.scale(bm, vec=Vector(radii), verts=bm.verts)
        bmesh.ops.translate(bm, vec=Vector(loc), verts=bm.verts)
        n = Vector(cut_normal).normalized()
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        bmesh.ops.bisect_plane(
            bm, geom=geom, plane_co=Vector(cut_point), plane_no=n, clear_inner=keep_front, clear_outer=not keep_front
        )
        if keep_front:
            # Sit the glass a hair proud so it never fights the hull at the seam.
            for v in bm.verts:
                v.co = Vector(loc) + (v.co - Vector(loc)) * 1.004
        parts.append(_object(name + suffix, bm, mat, 0.0, smooth=smooth))
    return parts


def ring(name, R, r, loc, axis=(0, 0, 1), mat="Panel", seg=48, minor=10):
    """Torus of major radius R and tube radius r about `axis`."""
    prof = [(R + r * math.cos(2 * math.pi * i / minor), r * math.sin(2 * math.pi * i / minor)) for i in range(minor + 1)]
    return lathe(name, prof, loc, axis, mat, seg=seg)


# --- Scene and renders --------------------------------------------------------


def stage():
    """Belt light: one hard, small sun and almost no fill (belt-rendering.md)."""
    scene = bpy.context.scene
    for name in ("_Sun", "_Rim"):
        ob = bpy.data.objects.get(name)
        if ob:
            bpy.data.objects.remove(ob, do_unlink=True)
    sun = bpy.data.lights.new("_Sun", "SUN")
    sun.energy = 4.0
    sun.angle = math.radians(0.2)
    sun.color = (1.0, 0.953, 0.918)
    ob = bpy.data.objects.new("_Sun", sun)
    scene.collection.objects.link(ob)
    world = scene.world or bpy.data.worlds.new("World")
    scene.world = world
    try:
        world.use_nodes = True
    except Exception:
        pass
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.020, 0.022, 0.026, 1)
    bg.inputs["Strength"].default_value = 1.0
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Medium High Contrast"
    except TypeError:
        pass
    scene.eevee.taa_render_samples = 48
    return ob


def aim_sun(direction):
    """Point the sun so its light arrives from `direction` (toward the sun)."""
    sun = bpy.data.objects["_Sun"]
    d = Vector(direction).normalized()
    sun.rotation_euler = Vector((0, 0, 1)).rotation_difference(d).to_euler()


def camera(name="_Cam"):
    ob = bpy.data.objects.get(name)
    if not ob:
        ob = bpy.data.objects.new(name, bpy.data.cameras.new(name))
        bpy.context.scene.collection.objects.link(ob)
    bpy.context.scene.camera = ob
    return ob


def look(cam, eye, target, up=(0, 0, 1)):
    eye, target, up = Vector(eye), Vector(target), Vector(up)
    d = (target - eye).normalized()
    if abs(d.dot(up.normalized())) > 0.99:
        up = Vector((0, 1, 0))
    r = d.cross(up).normalized()
    u = r.cross(d)
    cam.matrix_world = Matrix((r, u, -d)).transposed().to_4x4()
    cam.location = eye


def only(collections):
    """Show just these collections in renders."""
    names = set(collections)
    for c in bpy.context.scene.collection.children:
        c.hide_render = c.name not in names
        c.hide_viewport = c.name not in names


def render(path, res):
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = res
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = path
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.render.render(write_still=True)
    return path


def ortho_views(prefix, scale_side, scale_front, centre=(0, 0, 0)):
    """Side (nose right), top (nose right) and front renders at fixed scales."""
    cam = camera()
    c = Vector(centre)
    cam.data.type = "ORTHO"
    cam.data.clip_end = 500
    out = []
    cam.data.ortho_scale = scale_side
    look(cam, c + Vector((60, 0, 0)), c)
    out.append(render(f"{prefix}-side.png", (1400, 560)))
    look(cam, c + Vector((0, 0, 60)), c, up=(-1, 0, 0))
    out.append(render(f"{prefix}-top.png", (1400, 840)))
    cam.data.ortho_scale = scale_front
    look(cam, c + Vector((0, 60, 0)), c)
    out.append(render(f"{prefix}-front.png", (840, 840)))
    return out


def hero(path, eye, target, lens=40, res=(1600, 1000)):
    cam = camera()
    cam.data.type = "PERSP"
    cam.data.lens = lens
    cam.data.clip_start = 0.05
    cam.data.clip_end = 2000
    look(cam, eye, target)
    return render(path, res)
