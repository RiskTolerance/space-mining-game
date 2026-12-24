"""Build Meridian's editable space reservations in metres.

Blender -b --factory-startup --python-exit-code 1 --python build.py -- /tmp/meridian-volumes
Omit the output folder to save the blend without rendering.
"""

import json
from math import cos, pi, sin
from pathlib import Path
import sys

import bpy
import bmesh
from mathutils import Vector

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent))
import blockout as geo

COLORS = {
    "Cabins": "#e1b56f", "Commons": "#e39362", "School": "#bba8dc",
    "Clinic": "#e1999a", "Garden": "#a5ca8a", "Life support": "#8ea9bf",
    "Circulation": "#c6d1d6", "Shield water": "#66a5c6", "Shield upgrade": "#42798d",
    "Tug services": "#e09864", "Drone services": "#80b6c0", "Ice handling": "#97c7dc",
    "Processing": "#65a596", "Gas stores": "#caaa7a", "Workshop": "#9b9aa9",
    "Titan freight": "#c5a36f", "Landers": "#df9e7d", "Rations": "#93ba92",
    "Reaction water": "#688fc5", "Low temperature": "#9cd3de", "High temperature": "#ef9a71",
    "Structures": "#7f8c9a", "Power": "#b599bf", "Drive": "#d29c7e",
    "Clearance": "#8bacba", "Parking": "#708896", "Refinery upgrade": "#4f776d",
    "Reserve": "#545f72", "Text": "#b7d0dd", "Reference": "#e7ddd0",
}
geo.PALETTE.update({name: (value, .75, 0) for name, value in COLORS.items()})

PEOPLE = 900
DRUM_LENGTH = 60
GALLERY = 4.2
JACKET_INNER = 27.5
JACKET_OUTER = 33.5
JACKET_LENGTH = 128
CAP_DEPTH = 6
LOCK_RADIUS = 3
STOCK_JACKET = 180_000
TANK_RADIUS = 9.5
TANK_LENGTH = 100

DISTRICTS = [
    ("Family cabins and hygiene", 36, "Cabins"),
    ("Dining, commons and exercise", 15, "Commons"),
    ("School and childcare", 8, "School"),
    ("Hospital, obstetrics and isolation", 5, "Clinic"),
    ("Supplemental crops and nursery", 14, "Garden"),
    ("Air, water and environmental plant", 8, "Life support"),
]


def measure(obj):
    coords = [obj.matrix_world @ Vector(point) for point in obj.bound_box]
    return tuple((min(v[i] for v in coords), max(v[i] for v in coords)) for i in range(3))


class Study:
    def __init__(self, title, origin):
        self.root = bpy.data.collections.new(title)
        self.anchor = bpy.data.objects.new("Move · " + title, None)
        self.root.objects.link(self.anchor)
        self.anchor.location = origin
        self.anchor.empty_display_size = 3

    def position(self, obj, centre):
        obj.parent = self.anchor
        obj.location = centre

    def group(self, title):
        group = bpy.data.collections.new(title)
        self.root.children.link(group)
        return group

    def mesh(self, group, name, vertices, faces, tint, basis=None):
        mesh = bpy.data.meshes.new(name)
        centre = Vector(tuple((min(v[i] for v in vertices) + max(v[i] for v in vertices)) / 2
                              for i in range(3)))
        mesh.from_pydata([Vector(v)-centre for v in vertices], [], faces)
        mesh.update()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        closed = bool(bm.faces) and all(edge.is_manifold for edge in bm.edges)
        volume = bm.calc_volume() if closed else None
        bm.to_mesh(mesh)
        bm.free()
        obj = bpy.data.objects.new(name, mesh)
        group.objects.link(obj)
        self.position(obj, centre)
        obj.data.materials.append(geo.material(tint))
        obj.color = geo.material(tint).diffuse_color
        if volume is not None:
            obj["Mesh volume (m³)"] = round(volume, 2)
        if basis:
            obj["Sizing basis"] = basis
        return obj

    def box(self, group, name, dims, centre, tint, basis):
        geo._collection = group
        obj = geo.box(name, dims, (0, 0, 0), tint, bevel=0)
        self.position(obj, centre)
        obj.color = geo.material(tint).diffuse_color
        obj["Reservation (m³)"] = round(dims[0] * dims[1] * dims[2], 2)
        obj["Dimensions (X, Y, Z metres)"] = dims
        obj["Sizing basis"] = basis
        return obj

    def wire(self, group, name, dims, centre, tint, basis, line=.085):
        geo._collection = group
        corners = [Vector((i * dims[0]/2, j * dims[1]/2, k * dims[2]/2))
                   for i in (-1, 1) for j in (-1, 1) for k in (-1, 1)]
        edge_guide = bpy.data.curves.new(name, "CURVE")
        edge_guide.dimensions = "3D"
        edge_guide.bevel_depth = line
        for a, start in enumerate(corners):
            for end in corners[a + 1:]:
                if sum(u != v for u, v in zip(start, end)) == 1:
                    segment = edge_guide.splines.new("POLY")
                    segment.points.add(1)
                    for point, coord in zip(segment.points, (start, end)):
                        point.co = (*coord, 1)
        obj = bpy.data.objects.new(name, edge_guide)
        group.objects.link(obj)
        self.position(obj, centre)
        edge_guide.materials.append(geo.material(tint))
        obj.color = geo.material(tint).diffuse_color
        obj["Dimensions (X, Y, Z metres)"] = dims
        obj["Clear space (m³)"] = round(dims[0] * dims[1] * dims[2], 2)
        obj["Sizing basis"] = basis
        return obj

    def sector(self, group, name, radii, ends, angles, tint, basis):
        inner, outer = radii
        start, finish = angles
        count = max(5, round(256 * (finish - start) / (2*pi)))
        vertices = []
        for k in range(count + 1):
            theta = start + (finish - start) * k / count
            vertices.extend((r*cos(theta), y, r*sin(theta))
                            for r, y in ((inner, ends[0]), (outer, ends[0]),
                                         (outer, ends[1]), (inner, ends[1])))
        faces = [(0, 1, 2, 3), tuple(4*count+i for i in (3, 2, 1, 0))]
        for k in range(count):
            for i in range(4):
                j = (i + 1) % 4
                faces.append((4*k+i, 4*(k+1)+i, 4*(k+1)+j, 4*k+j))
        obj = self.mesh(group, name, vertices, faces, tint, basis)
        obj["Analytic volume (m³)"] = (finish-start)/2 * (outer**2-inner**2) * (ends[1]-ends[0])
        return obj

    def cylinder(self, group, name, radius, length, centre, tint, basis):
        geo._collection = group
        obj = geo.cyl(name, radius, length, (0, 0, 0), mat=tint, verts=96)
        self.position(obj, centre)
        obj.color = geo.material(tint).diffuse_color
        obj["Analytic volume (m³)"] = pi * radius**2 * length
        obj["Sizing basis"] = basis
        return obj

    def catalogue_label(self, labels, position, title):
        data = bpy.data.curves.new(title, "FONT")
        data.body = title
        data.size = 5
        data.materials.append(geo.material("Text"))
        obj = bpy.data.objects.new(title, data)
        self.position(obj, position)
        obj.hide_select = True
        labels.objects.link(obj)


def craft_mesh(filename, scene_name, groups, frame, material_name):
    """Bake scale references with the source transforms and no source scene dependency."""
    with bpy.data.libraries.load(str(HERE.parent / filename), link=False) as (src, dst):
        dst.scenes = [scene_name]
    scene = dst.scenes[0]
    bpy.context.window.scene = scene
    scene.frame_set(frame)
    graph = bpy.context.evaluated_depsgraph_get()
    vertices = []
    polygons = []
    materials = []
    index_by_material = {}

    def material_index(mat):
        name = mat.name if mat else material_name
        if name not in index_by_material:
            index_by_material[name] = len(materials)
            materials.append(mat or geo.material(material_name))
        return index_by_material[name]

    face_materials = []
    for collection in scene.collection.children:
        if collection.name.split(".")[0] not in groups:
            continue
        for obj in collection.objects:
            if obj.type not in {"MESH", "FONT", "CURVE"}:
                continue
            evaluated = obj.evaluated_get(graph)
            evaluated_mesh = evaluated.to_mesh()
            polygons.extend(tuple(len(vertices) + i for i in face.vertices)
                            for face in evaluated_mesh.polygons)
            for face in evaluated_mesh.polygons:
                slots = obj.material_slots
                face_materials.append(material_index(
                    slots[face.material_index].material if face.material_index < len(slots) else None))
            vertices.extend(evaluated.matrix_world @ v.co for v in evaluated_mesh.vertices)
            evaluated.to_mesh_clear()
    assert vertices, f"No craft geometry loaded from {scene_name}"
    low = Vector(tuple(min(v[i] for v in vertices) for i in range(3)))
    high = Vector(tuple(max(v[i] for v in vertices) for i in range(3)))
    centre = (low + high) * .5
    mesh = bpy.data.meshes.new(scene_name + " source geometry")
    mesh.from_pydata([v - centre for v in vertices], [], polygons)
    mesh.update()
    for mat in materials:
        mesh.materials.append(mat)
    for face, index in zip(mesh.polygons, face_materials):
        face.material_index = index
    bpy.context.window.scene = bpy.data.scenes["Catalog"]
    bpy.data.scenes.remove(scene)
    return mesh, high - low


def place_craft(study, group, label, reference, location, clearance, rotation=0):
    mesh, dims = reference
    obj = bpy.data.objects.new(label, mesh)
    group.objects.link(obj)
    study.position(obj, location)
    obj.rotation_euler.z = rotation
    obj.color = geo.material("Reference").diffuse_color
    obj["Measured source dimensions (X, Y, Z metres)"] = tuple(round(x, 3) for x in dims)
    obj["Sizing basis"] = "Existing craft at 1:1 scale in its working configuration."
    bpy.context.view_layer.update()
    lengths = [b - a for a, b in measure(obj)]
    assert all(size < space for size, space in zip(lengths, clearance)), label
    return obj


def habitat(study):
    jacket = study.group("Main jacket · shown in cutaway")
    removed = study.group("Main jacket · cutaway pieces")
    upgrade = study.group("Future jacket capacity · normally hidden")
    drums = study.group("Two rotating neighborhoods · 450 people each")
    galleries = study.group("Cross galleries")
    near_gallery = study.group("Near gallery · hidden for section camera")
    fixed = study.group("Static hub, vault and transfers")
    details = study.group("Radial deck lines")
    water_parts = []
    for quadrant in range(4):
        angles = (quadrant*pi/2, (quadrant+1)*pi/2)
        water_parts.append(study.sector(
            removed if quadrant == 0 else jacket,
            f"Jacket sidewall {quadrant+1}", (JACKET_INNER, JACKET_OUTER),
            (-JACKET_LENGTH/2, JACKET_LENGTH/2), angles, "Shield water",
            "6 m of static water cells outside the two rotating drums."))
    for sign, end, group in [(-1, "Near", removed), (1, "Far", jacket)]:
        ys = sorted((sign*JACKET_LENGTH/2, sign*(JACKET_LENGTH/2 + CAP_DEPTH)))
        for half in range(2):
            water_parts.append(study.sector(
                group, f"{end} water endcap {half+1}", (LOCK_RADIUS, JACKET_OUTER),
                ys, (half*pi, (half+1)*pi), "Shield water",
                "6 m water cap with a 6 m diameter reservation for a shielded transfer lock."))
    jacket_volume = sum(obj["Analytic volume (m³)"] for obj in water_parts)
    for obj in water_parts:
        obj["Water at stock fill (t)"] = round(obj["Analytic volume (m³)"] * STOCK_JACKET / jacket_volume)
    for half in range(2):
        obj = study.sector(
            upgrade, f"Jacket growth reservation {half+1}", (33.5, 33.9),
            (-64, 64), (half*pi, (half+1)*pi), "Shield upgrade",
            "Campaign upgrade adds 10 kt water. Two ~5.4k m³ reservations around the sidewall.")
        obj["Water after upgrade (t)"] = 5000
    for label, y0 in (("A", -63), ("B", 3)):
        ys = (y0 + GALLERY, y0 + DRUM_LENGTH - GALLERY)
        angle = 0
        for description, share, color in DISTRICTS:
            arc = 2*pi*share / sum(part[1] for part in DISTRICTS)
            for floor, inner in enumerate((23, 20, 17, 14), 1):
                obj = study.sector(
                    drums, f"{label}{floor} {description}", (inner, inner+3),
                    ys, (angle, angle+arc), color,
                    f"{share}% of both drums' gross budget. 3 m radial deck pitch.")
                obj["Gravity at floor (g)"] = round((inner+3) * (5*2*pi/60)**2 / 9.81, 3)
            angle += arc
        for suffix, y in (("fore", y0), ("aft", y0 + DRUM_LENGTH - GALLERY)):
            group = near_gallery if label == "A" and suffix == "fore" else galleries
            for half in range(2):
                study.sector(group, f"{label} {suffix} cross gallery {half+1}", (14, 26),
                             (y, y+GALLERY), (half*pi, (half+1)*pi), "Circulation",
                             "Continuous 4.2 m axial gallery linking the rotating districts.")
        for r in (17, 20, 23):
            coords = [(r*cos(i*2*pi/160), ys[0]-.06, r*sin(i*2*pi/160)) for i in range(161)]
            path = bpy.data.curves.new(f"{label} · floor radius {r} m", "CURVE")
            path.dimensions = "3D"
            path.bevel_depth = .105
            path.materials.append(geo.material("Structures"))
            spline = path.splines.new("POLY")
            spline.points.add(len(coords) - 1)
            for p, coord in zip(spline.points, coords):
                p.co = (*coord, 1)
            obj = bpy.data.objects.new(path.name, path)
            details.objects.link(obj)
            study.position(obj, (0, 0, 0))
    study.cylinder(fixed, "Non-rotating axial passage and services", 2.8, 128, (0, 0, 0),
                   "Structures", "Through passage inside the hub, with service distribution.")
    study.sector(fixed, "Opposed bearings, lifts and rotary utilities", (2.8, 14),
                 (-3, 3), (0, pi), "Circulation",
                 "Central handoff between the static hub and both 5 rpm drums. Reserve radial movement and rotary joints.")
    study.sector(fixed, "Second radial access and egress", (2.8, 14),
                 (-3, 3), (pi, 2*pi), "Circulation",
                 "Continuous opposing transfer sector. Final lift and egress layout is open.")
    for sign in (-1, 1):
        study.cylinder(fixed, f"Shielded axial lock reservation {sign:+}", 3, 6, (0, sign*67, 0),
                       "Structures", "Reserve for the stepped transfer and radiation baffles. Streaming analysis is open.")
    study.box(fixed, "ARK · seed, gamete and embryo vault", (8, 12, 6), (7, -11, 1),
              "Power", "Static core inside the main jacket. Freezers, duplicate stores and service clearances.")
    study.box(fixed, "Solar storm shelter and casualty overflow", (8, 18, 8), (-7, 9, 1),
              "Clinic", "Supplemental refuge within the jacket. Full population remains inside the main shielded habitat.")
    assert 189_000 < jacket_volume < 190_000
    all_hab = sum(obj["Analytic volume (m³)"] for g in (drums, galleries, near_gallery) for obj in g.objects)
    assert abs(all_hab - pi * (26**2 - 14**2) * 120) < .01
    study.root["Rotating gross volume (m³)"] = round(all_hab)
    study.root["Design population"] = PEOPLE
    study.root["Planning berths including growth"] = round(PEOPLE * 1.10)
    study.root["Stock shield water (t)"] = STOCK_JACKET
    return removed, upgrade, near_gallery


def operations(study, tug, drone):
    bay = study.group("Two active tugs · hangar and handling")
    paths = study.group("Service access and approach clearances")
    core = study.group("Static command and tug workshops")
    stow = study.group("Clamshell rack · eight stock, four growth")
    cold = study.group("Drone handovers and ice bunker")
    plant = study.group("Melt, filter, electrolyse and recover volatiles")
    stores = study.group("Dirty ore, fabrication and repair stores")
    craft = study.group("Existing craft at 1:1 scale")
    for i, y in enumerate((-11, 11), 1):
        study.box(bay, f"Tug cradle and umbilical {i}", (30, 18, 2), (8, y, -7), "Tug services",
                  "Fixed stow, fuel/air/power/cooling and open Sidecar cargo deck access.")
        clearance = (30, 18, 12)
        study.wire(paths, f"Active berth {i} clear envelope", clearance, (8, y, 0), "Tug services",
                   "30 m travel, 18 m clear door width and 12 m clear door height.")
        place_craft(study, craft, f"Sidecar {i} · docked reference", tug, (8, y, -2), clearance, -pi/2)
    study.wire(paths, "Shared hangar overhead crane clearance", (30, 46, 4), (8, 0, 8), "Tug services",
               "4 m above the berth envelopes for tool and block handling. Crane form open.")
    study.wire(paths, "Starboard final approach and recovery reservation", (34, 46, 16), (40, 0, 2),
               "Clearance", "Final straight-in zero-speed approach only, external keep-clear beyond each door.")
    for i, y in enumerate((-21.5, 0, 21.5)):
        study.wire(paths, f"Clear hangar service aisle {i+1}", (30, 4 if i == 1 else 3, 12),
                   (8, y, 0), "Circulation", "Crew passage, servicing the offset cabin side of each tug.")
    study.box(bay, "Tug cargo transfer and staging deck", (30, 46, 4), (8, 0, -10), "Tug services",
              "Under-berth service deck. Allow two full 60 t tug loads and movable cargo tooling.")
    for name, dims, loc, color, basis in [
        ("Bridge and dock control", (16, 14, 20), (-15, -17, 0), "Circulation", "Station space, operators and sheltered windows."),
        ("Crew airlocks, change and decontamination", (16, 14, 20), (-15, -3, 0), "Circulation", "Isolate cargo handling from crew pressure spaces."),
        ("Operations, communications and static duty decks", (16, 20, 20), (-15, 14, 0), "Life support", "Decks perpendicular to thrust. Duty stations, backup air and short-stay berths."),
        ("Tug workshop, electronics and component repair", (21, 27, 16), (-33.5, -10.5, -1), "Workshop", "Dock turnaround, optics benches, parts cleaning and storage."),
        ("Triage and ready crew facilities", (21, 15, 16), (-33.5, 10.5, -1), "Clinic", "Nearest to returned tug crews. Inpatient care lives in the rotating habitat."),
    ]:
        study.box(core, name, dims, loc, color, basis)
    for row in range(3):
        for column in range(4):
            x, y = -3 + 8*column, 32 + row*10
            basis = "Reserve 8 × 10 × 7 m per drone with overhead launch and service access."
            study.box(stow, f"{'Stock' if row < 2 else 'Growth'} rack {4*row+column+1:02}", (7.6, 9.6, 1),
                      (x, y, -.5), "Drone services" if row < 2 else "Reserve", basis)
            study.wire(stow, f"Drone parking cell {4*row+column+1:02}", (8, 10, 7),
                       (x, y, 3.5), "Drone services" if row < 2 else "Reserve", basis, .035)
            if row < 2 and (row, column) != (1, 3):
                place_craft(study, craft, f"Clamshell {4*row+column+1:02} · parked reference", drone,
                            (x, y, 3.5), (8, 10, 7))
    for x, n in ((33, 1), (45, 2)):
        study.box(cold, f"Drone handover saddle {n}", (11, 12, 1), (x, 53, -.5), "Drone services",
                  "Two parallel 15 t bag positions. Drone backs over the transfer guide.")
        study.wire(cold, f"Docked drone clearance {n}", (11, 12, 8), (x, 53, 4), "Drone services",
                   "Working clearance above the fixed saddle.")
        study.wire(cold, f"Aft bag pull and lift lane {n}", (7, 7.5, 7), (x, 43, 3.5), "Ice handling",
                   "Receive the slide-off bag behind Clamshell, with clearance to lift it to the bunker.")
    place_craft(study, craft, "Clamshell 08 · loaded at handover", drone, (33, 53, 4), (11, 12, 8))
    study.box(cold, "150 t raw ice · working fill", (10, 6, 5), (39, 34, 2.5), "Ice handling",
              "300 m³ at 0.50 t/m³ loose bulk density. About five hours at stock throughput.")
    study.wire(cold, "Bunker walls, isolation and access", (16, 10, 8), (39, 34, 4), "Ice handling",
               "150 t active inventory plus side access and freeboard.")
    for i, x in enumerate((37, 21, 5)):
        study.box(plant, f"Melter train {i+1} · {'stock' if i==0 else 'refinery upgrade'}", (16, 22, 10),
                  (x, 43, -6), "Processing" if i == 0 else "Refinery upgrade",
                  "5 MW melter bay with service space for about 0.7 kt/day per train.")
    for name, dims, loc, color, reason in [
        ("Filtration, clean-water surge and transfer pumps", (14, 22, 10), (-10, 43, -6), "Processing", "Melt-to-tank transfer and independent jacket top-up."),
        ("Electrolysis, compression and tug cryogenic feeds", (17, 22, 10), (-25.5, 43, -6), "Processing", "Dedicated hydrogen and oxygen stream for tug refuel and life support."),
        ("Separated oxygen, hydrogen and nitrogen banks", (14, 14, 12), (-40, 42, 0), "Gas stores", "Bank segregation and boil-off processing to be resolved."),
        ("Volatiles still and ammonia recovery", (16, 14, 10), (-5, 63, -6), "Refinery upgrade", "Reserved process envelope for later stages."),
        ("Ore receiving, assay and inert feed storage", (21, 16, 10), (13.5, 65, -6), "Workshop", "Storage and handling for roughly 900 t nickel-iron and 240 t PGM ore."),
        ("Enclosed metal and carbonyl plant", (21, 16, 10), (-31, 65, -6), "Workshop", "Separate hazardous process volume and isolation from crew spaces."),
        ("Fabrication and repair stock", (25, 16, 10), (-8, 82, -6), "Workshop", "Hull panels, radiator spares, machining and material staging."),
    ]:
        study.box(plant if color != "Workshop" else stores, name, dims, loc, color, reason)
    study.root["Actual craft dimensions"] = (
        f"Sidecar {tug[1].y:.2f} × {tug[1].x:.2f} × {tug[1].z:.2f} m. "
        f"Clamshell {drone[1].y:.2f} × {drone[1].x:.2f} × {drone[1].z:.2f} m.")
    return paths


def payload(study):
    racks = study.group("Titan freight and rations")
    landers = study.group("Titan lander allocations")
    spares = study.group("Spare tug stow")
    for i, title in enumerate(("Surface housing and utilities", "ISRU and heavy tools",
                               "Farms, seeds and power kit", "Colony starting reserves")):
        study.box(racks, title, (20, 30, 18), (-24+22*(i%2), -12+32*(i//2), 0), "Titan freight",
                  "10,800 m³ per rack. Four at 0.55 t/m³ packaged and 76% stow yield about 18 kt.")
    for i, y in enumerate((-12, 20), 1):
        study.box(racks, f"Packaged food store {i}", (14, 30, 14), (17, y, -2), "Rations",
                  "Two stores total 11,760 m³ gross. At 70% stow and 0.55 t/m³, about 4.53 kt.")
    for i in range(6):
        x, y = 38+18*(i%3), -18+42*(i//3)
        study.wire(landers, f"Titan lander handling cell {i+1}", (16, 40, 15), (x, y, 0), "Landers",
                   "Placeholder for a separately designed lander with handling access.")
        study.box(landers, f"Titan lander massing {i+1}", (12, 35, 10), (x, y, -1.5), "Landers",
                  "Planning envelope only. Number of flights, payload and landing-system mass remain open.")
    for i, y in enumerate((48, 63), 1):
        study.wire(spares, f"Spare tug frame {i} · packed reservation", (25, 14, 8), (-10, y, -4),
                   "Tug services", "Two campaign spare tugs packed for maintenance and replacement.")
    study.root["Food packed provision (t)"] = 11_760*.70*.55
    study.root["Colony packed freight estimate (t)"] = 43_200*.76*.55


def tanks(study):
    group = study.group("Four independent reaction-water tanks")
    support = study.group("Reaction tank access and distribution")
    r, length = TANK_RADIUS, TANK_LENGTH
    hemispheres = 16
    n = 96
    mid = length/2-r
    for x in (-13, 13):
        for z in (-13, 13):
            rings = [(r*cos(theta), sign*(mid+r*sin(theta)))
                     for sign, steps in ((-1, reversed(range(hemispheres))),
                                         (1, range(hemispheres)))
                     for step in steps
                     for theta in (step*pi/(2*hemispheres),)]
            coords = [(x+rho*cos(i*2*pi/n), y, z+rho*sin(i*2*pi/n))
                      for rho, y in rings for i in range(n)]
            coords.extend(((x, -length/2, z), (x, length/2, z)))
            faces = [(k*n+i, k*n+(i+1)%n, (k+1)*n+(i+1)%n, (k+1)*n+i)
                     for k in range(len(rings)-1) for i in range(n)]
            end = (len(rings)-1)*n
            faces.extend((len(coords)-2, (i+1)%n, i) for i in range(n))
            faces.extend((len(coords)-1, end+i, end+(i+1)%n) for i in range(n))
            obj = study.mesh(group, f"Reaction water tank {x:+}/{z:+}", coords, faces, "Reaction water",
                             "Gross tank envelope. Allow 5% free volume and 1 t/m³ for liquid water.")
            obj["Dimensions (X, Y, Z metres)"] = (2*r, length, 2*r)
            obj["Water at 95% fill (t)"] = .95*pi*r*r*(length-2*r+4*r/3)
            assert abs(obj["Mesh volume (m³)"] * .95 / obj["Water at 95% fill (t)"] - 1) < .002
    study.wire(support, "Central valve and inspection corridor", (6, 100, 6), (0, 0, 0), "Clearance",
               "Balanced feed pairs around this corridor. Final longitudinal centre of mass depends on assembly.")
    study.box(support, "Tank headers, conditioning and pump access", (24, 6, 20), (0, 53, 0),
              "Structures", "Separate burn water, clean utility water and jacket loan connections.")
    study.root["Reaction water capacity (t)"] = sum(obj["Water at 95% fill (t)"] for obj in group.objects)


def heat(study):
    cold = study.group("350 K radiator panels")
    hot = study.group("1500 K drive radiator panels")
    growth = study.group("Radiator growth clearance · +10 MW")
    folded = study.group("Thermal storage and fluid transfer")
    for i in range(4):
        x, y = -83 + 166*(i%2), -22 + 29*(i//2)
        obj = study.box(cold, f"Hotel wing {i+1}", (160, 26, .65), (x, y, 0), "Low temperature",
                        "Four two-sided 26 × 160 m panels for 20 MW at 350 K with 20% derating.")
        obj["Planform area (m²)"] = 160*26
        study.wire(growth, f"Hotel wing growth {i+1}", (150, 14, .65), (x, y - 21 if i < 2 else y + 21, 0),
                   "Low temperature", "Reserve 14 × 150 m per wing for up to 10 MW extra low-temperature rejection.")
        x, y = -33 + 66*(i%2), 50 + 31*(i//2)
        obj = study.box(hot, f"Drive panel {i+1}", (60, 28, 1.2), (x, y, 0), "High temperature",
                        "Four 60 × 28 m panels at 1500 K for 2.5 GW rejected at 20% derating.")
        obj["Planform area (m²)"] = 60*28
    study.box(folded, "Coolant and belt-operations thermal storage", (27, 14, 10), (116, 49, 0),
              "Structures", "Provisional equipment reservation. Thermal storage duration and folded-wing duty cycle remain open.")
    sigma = 5.670374419e-8
    for title, group, temperature, required in (("Hotel", cold, 350, 20e6), ("Drive", hot, 1500, 2.5e9)):
        area = sum(obj["Planform area (m²)"] for obj in group.objects)
        power = 2 * .9 * .8 * sigma * temperature**4 * area
        assert power > required
        study.root[f"{title} rejection at design temperature (MW)"] = power / 1e6


def drive(study):
    group = study.group("Drive, power and crew separation")
    protection = study.group("Forward debris and navigation reservations")
    study.cylinder(group, "Magnetic nozzle and thrust frame reservation", 14, 35, (0, -51.5, 0),
                   "Drive", "Speculative water-fed fusion drive. Heat and thrust specifications remain open.")
    study.cylinder(group, "Main fusion package reservation", 9, 24, (0, -20, 0), "Power",
                   "Provisional 20–50 GW jet power package with service clearance.")
    study.cylinder(group, "Reactor shadow shield reservation", 15, 7, (0, -4.5, 0), "Structures",
                   "Reserve for directional shielding. Crew and radiator sightlines must be checked after arrangement.")
    study.wire(group, "Crew separation study allowance", (12, 120, 12), (0, 59, 0), "Clearance",
               "Provisional 120 m axial separation, with structure and services to route. No shielding performance implied.")
    study.wire(group, "Plume keep-clear · near field", (40, 45, 40), (0, -92, 0), "Clearance",
               "Near-zone reminder. Full exclusion cone depends on nozzle and mission analysis.")
    for i, x in enumerate((-20, -31, -42), 1):
        study.box(group, f"Auxiliary fission and conversion set {i}", (10, 16, 12), (x, -22, -3), "Power",
                  "Three provisional ~10 MWe packages for hotel baseload, expanded coolant loops and redundancy.")
    study.cylinder(protection, "Debris bumper and Whipple spacing envelope", 35, 12, (55, 20, 0),
                   "Structures", "Test diameter spans the 67 m shielded habitat. Standoff and absorber stack are provisional.")
    study.wire(protection, "High-gain and optical sweep reservation", (22, 22, 22), (55, -4, 0),
               "Clearance", "Keep line of sight and antenna sweep clear in the eventual integrated ship.")
    study.box(protection, "Comms, metrology and navigation service room", (12, 13, 9), (55, -4, 0),
              "Life support", "Radio, optical links, forward tracking and service access.")


def scene(name, groups, hidden=()):
    result = bpy.data.scenes.new(name)
    bpy.context.window.scene = result
    result.unit_settings.system = "METRIC"
    result.unit_settings.length_unit = "METERS"
    result.render.engine = "CYCLES"
    result.cycles.samples = 20
    result.cycles.use_denoising = True
    result.render.film_transparent = True
    result.view_settings.view_transform = "AgX"
    result.world = bpy.data.worlds.new(name + " studio")
    result.world.use_nodes = True
    background = next(node for node in result.world.node_tree.nodes if node.type == "BACKGROUND")
    background.inputs["Color"].default_value = (.66, .77, .85, 1)
    background.inputs["Strength"].default_value = .48
    for group in groups:
        result.collection.children.link(group)

    def reveal(layer):
        for child in layer.children:
            child.exclude = child.collection in hidden
            reveal(child)

    reveal(result.view_layers[0].layer_collection)
    data = bpy.data.lights.new(name + " key", "SUN")
    data.energy = 2.3
    data.angle = .09
    light = bpy.data.objects.new(data.name, data)
    result.collection.objects.link(light)
    light.rotation_euler = Vector((.25, .75, -1)).to_track_quat("-Z", "Y").to_euler()
    return result


def camera_for(view, direction, size, name):
    bpy.context.window.scene = view
    bpy.context.view_layer.update()
    points = [obj.matrix_world @ Vector(v)
              for obj in bpy.context.view_layer.objects
              if obj.type not in {"LIGHT", "CAMERA", "EMPTY"} for v in obj.bound_box]
    eye = Vector(direction).normalized()
    reference_up = Vector((0, 1, 0)) if view.name.startswith("01") else Vector((0, 0, 1))
    right = reference_up.cross(eye).normalized()
    up = eye.cross(right)
    bounds = [(min(p.dot(axis) for p in points), max(p.dot(axis) for p in points)) for axis in (right, up, eye)]
    centre = sum((axis*(low+high)/2 for axis, (low, high) in zip((right, up, eye), bounds)), Vector())
    w, h = (high-low for low, high in bounds[:2])
    aspect = size[0] / size[1]
    width = max(w, h*aspect)*1.105
    cam = geo.camera(name)
    geo.look(cam, centre + eye*700, centre, reference_up)
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = width
    cam.data.clip_end = 2200
    view.camera = cam
    view.render.resolution_x, view.render.resolution_y = size
    view.render.resolution_percentage = 100
    return cam, width


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    temp = bpy.context.scene
    temp.name = "Catalog"
    tug = craft_mesh("tug-layouts/tug-layouts.blend", "Sidecar",
                     {"Structure", "Shell", "Roof", "Near wall", "Glazing", "Canopy frame", "Payload"}, 1,
                     "Reference")
    drone = craft_mesh("harvester-layouts/meridian-harvesters.blend", "Clamshell",
                       {"Structure", "Pickup", "Loaded bag", "Bag frame"}, 64, "Reference")
    print("Sidecar source X/Y/Z m:", tuple(round(n, 3) for n in tug[1]))
    print("Clamshell source X/Y/Z m:", tuple(round(n, 3) for n in drone[1]))
    specifications = {
        "habitat": ("Habitat and shielding", (-219, 70, 0), (.37, -.68, .86), (1130, 680)),
        "operations": ("Hangar and refinery", (-111, 48, 0), (.36, -.57, 1.25), (1370, 780)),
        "payload": ("Rations and Titan payload", (32, 67, 0), (.34, -.50, 1.25), (1200, 700)),
        "tanks": ("Reaction water", (194, 79, 0), (.86, -.53, .88), (1200, 700)),
        "heat": ("Heat rejection", (-109, -131, 0), (0, -.59, 1.2), (1200, 700)),
        "drive": ("Power, drive and stand-off", (154, -72, 0), (1, -.1, 1.15), (1200, 700)),
    }
    studies = {key: Study(name, pos) for key, (name, pos, _, _) in specifications.items()}
    for study in studies.values():
        temp.collection.children.link(study.root)
    removed, jacket_growth, near_gallery = habitat(studies["habitat"])
    operations(studies["operations"], tug, drone)
    payload(studies["payload"])
    tanks(studies["tanks"])
    heat(studies["heat"])
    drive(studies["drive"])
    labels = bpy.data.collections.new("Catalogue captions")
    for key, position, label in [
        ("habitat", (-35, 84, 0), "HABITAT + SHIELD"),
        ("operations", (-45, 106, 0), "HANGAR + REFINERY"),
        ("payload", (-36, 87, 0), "RATIONS + TITAN PAYLOAD"),
        ("tanks", (-24, 75, 0), "REACTION WATER"),
        ("heat", (-162, 91, 0), "HEAT REJECTION"),
        ("drive", (-48, 65, 0), "POWER + DRIVE"),
    ]:
        studies[key].catalogue_label(labels, position, label)
    sheets = {}
    catalog = scene("01  System volumes", [s.root for s in studies.values()] + [labels], (removed, jacket_growth))
    catalog["Read first"] = "Open the embedded Sizing notes text. All objects are in metres."
    catalog["Placement"] = "Volume catalogue. Coordinates are for comparison and subsystem inspection."
    bpy.data.scenes.remove(temp)
    sheets["catalog"] = (catalog, (.34, -.43, 1.25), (1580, 1020))
    for i, (key, (name, _, direction, size)) in enumerate(specifications.items(), 2):
        hiding = (removed, jacket_growth, near_gallery) if key == "habitat" else ()
        view = scene(f"{i:02}  {name}", [studies[key].root], hiding)
        sheets[key] = (view, direction, size)
    section = scene("08  Habitat radial section", [studies["habitat"].root], (removed, jacket_growth, near_gallery))
    sheets["section"] = (section, (0, -1, 0), (680, 680))

    directory = Path(sys.argv[sys.argv.index("--")+1]) if "--" in sys.argv and len(sys.argv) > sys.argv.index("--")+1 else None
    bpy.data.texts.new("Sizing notes").write((HERE / "sizing-notes.txt").read_text())
    scales = {}
    for key, (view, direction, size) in sheets.items():
        cam, width = camera_for(view, direction, size, view.name + " camera")
        scales[key] = {"horizontal_metres": width, "width_px": size[0], "height_px": size[1]}
        if directory:
            geo.render(str(directory / f"{key}.png"), size)
    bpy.context.window.scene = catalog
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type != "VIEW_3D":
                continue
            space = area.spaces.active
            space.clip_end = 4000
            space.overlay.show_overlays = False
            space.shading.color_type = "MATERIAL"
            space.shading.show_cavity = True
            space.shading.cavity_type = "BOTH"
            space.region_3d.view_perspective = "CAMERA"

    bpy.data.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE / "meridian-volumes.blend"), compress=True)
    if directory:
        (directory / "scales.json").write_text(json.dumps(scales, indent=2))


if __name__ == "__main__":
    main()
