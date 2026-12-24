"""Build three Meridian concepts around the checked system reservations.

Blender -b --factory-startup --python-exit-code 1 --python build.py -- /tmp/meridian-layouts
Supply a scene name after the render folder to render only that scene.
"""

from contextlib import contextmanager
import json
from math import cos, pi, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "tug-layouts"))
import build as style
from build import geo

geo.PALETTE.update({
    "Jacket enamel": ("#dddcd2", .54, .1),
    "Jacket repair": ("#bcbdb4", .59, .13),
    "Tank insulation": ("#c1c9c8", .68, .12),
    "Panel charcoal": ("#30363a", .52, .35),
    "Panel ribs": ("#707d7f", .57, .38),
    "Cold face": ("#bdcbc9", .63, .22),
    "Cold alternate": ("#a5b4b4", .61, .19),
    "Hot manifold": ("#584940", .57, .44),
    "Hot face": ("#a85d41", .66, .50),
    "Hot alternate": ("#934c37", .61, .43),
    "Cold lights": ("#c9ebe9", .35, 0),
    "Warm task lights": ("#ffdeb0", .37, 0),
    "Bay floor": ("#4d5655", .77, .16),
    "Foil baffle": ("#ab8d66", .59, .48),
    "Foundry bumper tile": ("#d4d0c2", .65, .08),
    "Foundry wear tile": ("#aaa79e", .69, .12),
    "Livery ink": ("#243139", .66, .04),
    "Dock guide": ("#9bc9b0", .38, 0),
})

SPECS = {
    "Causeway": {
        "hab": 176, "ops": (12, 5, 0), "roll": 0, "engine": -149,
        "tanks": (13, -76, 13), "hot_angle": 41,
        "freight": (14, (119, 155), -49), "food_y": 191, "spares_y": (216, 233),
        "landers": (40, (125, 169, 213)), "eye": (1, .52, .63),
        "description": "Starboard quay on an axial spine. Flight traffic and cargo are serviced on separate decks.",
    },
    "Foundry": {
        "hab": 123, "ops": (0, -55, -32), "roll": 90, "engine": -149,
        "tanks": (39, -66, 16), "hot_angle": 64,
        "freight": (50, (81, 119), -9), "food_y": 155, "spares_y": (179, 179),
        "landers": (69, (82, 126, 170)), "eye": (1, .46, -.57),
        "description": "Ventral flight deck in a deep industrial keel. Broad shoulders carry the Titan landing equipment.",
    },
    "Trestle": {
        "hab": 107, "ops": (0, -55, 28), "roll": -90, "engine": -149,
        "tanks": (63, -37, 13), "hot_angle": 29,
        "freight": (63, (64, 100), 0), "food_y": 135, "spares_y": (162, 162),
        "landers": (85, (57, 101, 145)), "eye": (.45, .18, 1.42),
        "description": "Dorsal dock between two freestanding tank and cargo booms. Crosswise radiators bridge the aft rails.",
    },
}


def translation(x=0, y=0, z=0):
    return Matrix.Translation((x, y, z))


def rotation(angle, axis):
    return Matrix.Rotation(radians(angle), 4, axis)


@contextmanager
def paint(group, transform=None):
    previous = geo._collection
    existing = set(group.objects) if transform is not None else None
    geo._collection = group
    try:
        yield
    finally:
        if existing is not None:
            for obj in set(group.objects).difference(existing):
                obj.matrix_basis = transform @ obj.matrix_basis
        geo._collection = previous


def collection(parent, name):
    group = bpy.data.collections.new(name)
    parent.children.link(group)
    return group


def clone(group, source, transform, name=None, material=None):
    obj = source.copy()
    obj.parent = None
    obj.matrix_basis = transform @ source.matrix_basis
    obj.name = name or source.name
    obj["Source reservation"] = source.name
    group.objects.link(obj)
    if material:
        obj.data = source.data.copy()
        for slot in obj.material_slots:
            slot.link = "OBJECT"
            slot.material = geo.material(material)
    return obj


def move_to(source, xyz):
    return Matrix.Translation(Vector(xyz) - source.location)


def clone_group(group, objects, transform):
    return [clone(group, obj, transform) for obj in objects if obj.type != "EMPTY"]


def box(name, loc, dims, material, bevel=.16):
    return geo.box(name, dims, loc, material, bevel=bevel)


def hull(name, y0, y1, x, z, width, height, material, rake=3):
    """Chamfered shield and equipment enclosure with reinforced tapered ends."""
    half = width/2
    bottom, top = z-height/2, z+height/2
    chamfer = min(height, width)*.13
    inset = min(chamfer*.64, 3)
    return style.fairing(name, [
        (y0, x, half-inset, bottom+inset, top-inset, chamfer),
        (y0+rake, x, half, bottom, top, chamfer),
        (y1-rake, x, half, bottom, top, chamfer),
        (y1, x, half-inset, bottom+inset, top-inset, chamfer),
    ], material)


def armor_strip(name, y0, y1, t0, t1, radius, material, joggle=.55):
    """A curved plate with a recessed edge using the habitat axis as its datum."""
    outline = [(y0, t0+.028), (y0+joggle, t0), (y1-joggle, t0), (y1, t0+.028),
               (y1, t1-.028), (y1-joggle, t1), (y0+joggle, t1), (y0, t1-.028)]
    def point(y, theta):
        return radius*cos(theta), y, radius*sin(theta)
    # Intermediate points keep the two long circumferential cuts on the jacket.
    outline[4:4] = [(y1, t0+(t1-t0)*k/5) for k in range(1, 5)]
    outline.extend((y0, t1-(t1-t0)*k/5) for k in range(1, 5))
    return style.panel_mesh(name, [point(*p) for p in outline], material, thickness=.33, bevel=.1)


def identity(text, loc, size, normal, horizontal, material="Text"):
    normal = Vector(normal).normalized()
    along = Vector(horizontal).normalized()
    up = normal.cross(along)
    rot = Matrix((along, up, normal)).transposed().to_euler()
    style.label("Stencilled identification " + text, text, loc, size, rot, material)


def foundry_shield():
    hull("Forward Whipple standoff carrier", 78, 88.1, 0, 0, 82, 78, "Panel charcoal", 2.7)
    hull("Continuous sacrificial shield backing", 88.4, 92.2, 0, 0, 83.8, 77.4, "Jacket repair", 1.15)
    for x in (-27, 0, 27):
        for z in (-24, 0, 24):
            section = "Foundry wear tile" if (x, z) in {(-27, 0), (27, -24)} else "Foundry bumper tile"
            if x and z:
                sx, sz = x/abs(x), z/abs(z)
                outline = [(sx*a, sz*b) for a, b in
                           ((13.75, 12.25), (40.25, 12.25), (40.25, 27.5),
                            (32.7, 35.75), (13.75, 35.75))]
                geo.prism("Chamfered corner impact tile", outline, "y", 91.62, 93.5, section, .42)
            else:
                box("Replaceable forward impact tile", (x, 92.55, z), (26.5, 1.9, 23.5), section, .6)
            for offset in (-9.4, 9.4):
                box("Recessed bumper lifting lug", (x+offset, 93.39, z-6.5),
                    (2, .16, 1.05), "Panel charcoal", .12)
    identity("EEV MERIDIAN", (0, 93.54, 3), 3.25, (0, 1, 0), (-1, 0, 0), "Livery ink")


def foundry_jacket_cladding():
    for y0, y1 in ((-67, -26), (-24, -3), (3, 38), (39.6, 68)):
        hull("Independent shoulder armor cowl", y0, y1, 0, 0, 79.2, 76.5, "Jacket enamel", 3)
        y = (y0+y1)/2
        for side in (-1, 1):
            box("Lower shoulder hatch strip", (side*39.62, y, -17),
                (.28, y1-y0-5.5, 3.4), "Jacket repair")
            for x in (18, 28):
                length = y1-y0-6.8
                box("Ventral jacket access cassette", (side*x, y, -38.51),
                    (5.6, length, .64), "Jacket repair", .23)
                for dy in (-length*.32, length*.32):
                    box("Jacket cassette keyed latch", (side*x, y+dy, -38.86),
                        (1.7, 1.05, .22), "Panel ribs", .08)
    for side in (-1, 1):
        for y in (-66, 65):
            p, q = (side*13, y, -38.8), (side*32, y, -38.8)
            geo.rod("Ventral service rail support", p, q, .31, "Panel ribs", verts=12)
    identity("EEV MERIDIAN", (0, 21, -38.37), 4.15, (0, 0, -1), (0, 1, 0), "Livery ink")
    identity("WATER JACKET", (0, -45, -38.37), 2.15, (0, 0, -1), (0, 1, 0), "Livery ink")


def make_habitat(group, centre, name):
    with paint(group, translation(y=centre)):
        geo.lathe("Static jacket and structure", [(34.0,-70.5),(34.4,-70.5),(35,-66),
                  (35,66),(34.4,70.5),(34,70.5),(34,-70.5)],
                  mat="Panel charcoal", seg=64)
        for end in (-1, 1):
            y = end*70.4
            for r, length, mat in [(33.9,1.4,"Panel charcoal"),(28,1.5,"Jacket repair"),(7.2,2.8,"Panel charcoal"),
                                   (4.2,3.2,"Backing")]:
                geo.cyl("Shielded hub end structure", r, length, (0,y,0), mat=mat, verts=48, bevel=.25)
        if name == "Foundry":
            # Continuous shoulder armor surrounds the same circular water jacket.
            hull("Double-width cast shield saddle",-69,69,0,0,75.8,72.5,"Panel charcoal",6)
            foundry_jacket_cladding()
        else:
            courses = ([(-68,-43),(-42.45,-17),(-16.45,-4),(4,17),(17.55,42),(42.55,68)]
                       if name=="Causeway" else [(-68,-34),(-33,-4),(4,37),(38,68)])
            plates = 16 if name=="Causeway" else 12
            for k, (lo, hi) in enumerate(courses):
                for j in range(plates):
                    a0 = j*2*pi/plates+.017
                    a1 = (j+1)*2*pi/plates-.017
                    mat = "Jacket repair" if (j+3*k)%17 == 3 else "Jacket enamel"
                    armor_strip("Replaceable jacket panel", lo, hi, a0, a1, 36.1, mat, 2.4)
        for y in (-67, -3.25, 3.25, 67):
            geo.ring("Jacket stiffener and inspection collar", 35.5, .60, (0,y,0),
                     (0,1,0), "Panel ribs", seg=64, minor=8)
        for j in range(20):
            a = j*pi/10
            ends = [(34.96*cos(a), y, 34.96*sin(a)) for y in (-2.45,2.45)]
            geo.rod("Static transfer collar seam", *ends, .13, "Panel ribs", verts=6)
        rail_x = 39.95 if name == "Foundry" else 35.9
        for side in (-1, 1):
            hull("Habitat inspection and utility rail", -60, 53, side*rail_x, 1.5, 2.4, 4, "Panel charcoal")
            identity("EEV MERIDIAN", (side*(rail_x+1.22),22,.35),2.25,(side,0,0),(0,side,0))
            for k, y in enumerate((-53,-33,-13,13,33,53)):
                box("Pressure isolation telemetry flag", (side*(rail_x+1.19),y,-.32), (.12,1.1,.26),
                    "Cold lights" if k in (0,5) else "Panel ribs", .04)
        if name=="Trestle":
            for side in (-1,1):
                hull("Tank boom load transfer over the water jacket", -69,49,side*23,28,
                     9,11.8,"Panel charcoal",7)
                for y in (-56,-24,14,42):
                    box("Load transfer pin cover",(side*23,y,34),(5.2,4.4,.85),"Panel ribs",.25)

        # A Whipple bumper set ahead of the water cells with an unoccupied stand-off.
        if name=="Foundry":
            foundry_shield()
        elif name=="Trestle":
            for y,w,h in ((83,76,76),(89,79.5,79.5)):
                outline=[(w/2*cos((j+.5)*pi/4),h/2*sin((j+.5)*pi/4)) for j in range(8)]
                geo.prism("Detached octagonal bumper bank",outline,"y",y,y+3,
                          "Jacket enamel" if y==89 else "Panel charcoal",.43)
        else:
            for yy, radii, mat in [(83,(36,35), "Panel charcoal"), (88,(37.8,36), "Jacket repair"),
                                    (91,(36,33),"Jacket enamel")]:
                geo.cyl("Sacrificial debris bumper plate", radii[0], 2.4, (0,yy,0),
                        r2=radii[1], mat=mat, verts=24, bevel=.32)
        for a in range(8):
            ang = a*pi/4
            p = Vector((31*cos(ang), 72, 31*sin(ang)))
            q = p.copy()
            q.y = 88
            style.bar("Whipple standoff spar", p, q, 2.15, "Panel ribs")
        if name!="Foundry":
            for a in (-.65,.65,2.49,3.79):
                box("Forward bumper service latch", (33*cos(a),92.35,33*sin(a)),
                    (1.5,.75,1.7), "Livery")
        hull("Optical and high-gain station", 64, 84, 0, 41.5, 14, 11, "Panel charcoal")
        dish = geo.lathe("Pointable high-gain reflector", [
            (.3,-3.1),(3,-2.8),(5,-1.7),(7.2,.3),(7.2,.65),(5,-1.25),
            (3,-2.34),(.3,-2.55),(.3,-3.1)], (0,78,50), (.24,.8,.56), "Jacket enamel", 48)
        dish["Function"] = "Forward high-gain reflector with a reserved sweep volume."
        geo.cyl("Optical navigation head", 1.5, 3.8, (4.5,84,44),
                axis=(0,1,0), mat="Panel ribs", verts=16)


def make_spine(group, spec, name):
    aft, fore = spec["engine"]+6, spec["hab"]-67
    with paint(group):
        # Reserve central crew transfer while primary loads run through the outboard rails.
        hull("Central pressure and utilities passage", aft+10, fore+2, 0, 0, 8.8, 13, "Panel charcoal", 4)
        if name == "Causeway":
            rail_x, rail_z = 11.3, (-33,-24)
        elif name == "Foundry":
            rail_x, rail_z = 19.5, (3,17)
        else:
            rail_x, rail_z = 48, (-19,19)
        for side in (-1,1):
            for z in rail_z:
                start,end = ((side*rail_x,aft+18,z),(side*rail_x,fore-3,z))
                style.bar("Graphite longitudinal thrust rail", start, end,
                          4.8 if name == "Trestle" else 3.45, "Panel charcoal")
                style.bar("Rail external cap", (side*rail_x,aft+19,z+2), (side*rail_x,fore-4,z+2),
                          1.2, "Panel ribs")
            for i in range(4):
                y0 = aft+20+(fore-aft-26)*i/4
                y1 = aft+20+(fore-aft-26)*(i+1)/4
                style.bar("Diagonal torque brace", (side*rail_x,y0,rail_z[i%2]),
                          (side*rail_x,y1,rail_z[(i+1)%2]), 2.35, "Panel charcoal")
        for y in (aft+20, aft+66, fore-9):
            for z in rail_z:
                box("Thrust rail cross member", (0,y,z), (2*rail_x+4.8,4,3.3), "Panel charcoal")
        if name == "Trestle":
            for side in (-1,1):
                style.bar("Open truss diagonal into the habitat longeron", (side*rail_x,fore-6,rail_z[0]),
                          (side*22,fore+24,-20), 4.4, "Panel charcoal")
                style.bar("Open truss diagonal into the drive frame", (side*rail_x,aft+22,rail_z[0]),
                          (side*9,aft-9,-11), 4.25, "Panel charcoal")
        elif name == "Causeway":
            for y in (spec["hab"]-48,spec["hab"]-12,spec["hab"]+28,spec["hab"]+48):
                for x in (-15,15):
                    style.bar("Ventral cargo keel hanger", (x,y,-29), (x,y,-44), 3.7, "Panel charcoal")
        else:
            for y in (-74,-28,26):
                for x in (-28,28):
                    style.bar("Industrial keel transfer frame", (x,y,14), (x*.3,y,-20), 5.1, "Panel charcoal")


def cut_service_lock(command):
    cut = box("Service lock cut", (-11.55, 0, -4.66), (9.8, 2.72, 2.70), "Backing", 0)
    opening = command.modifiers.new("Clear crew passage", "BOOLEAN")
    opening.operation = "DIFFERENCE"
    opening.object = cut
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(command.evaluated_get(graph))
    command.modifiers.clear()
    command.data = mesh
    bpy.data.objects.remove(cut, do_unlink=True)


def foundry_service_deck(command):
    cut_service_lock(command)
    for side in (-1, 1):
        box("Rear pressure bulkhead wing", (-7.43, side*12.16, 1.7),
            (.65, 21.58, 16.2), "Backing", .10)
        box("Service lock jamb", (-6.97, side*1.49, -4.61),
            (.46, .33, 2.78), "Panel ribs", .09)
        geo.rod("Airlock emergency grab", (-6.71, side*1.49, -5.38),
                (-6.71, side*1.49, -4.64), .054, "Livery", verts=12)
        for x in (0, 7.5, 15.4):
            box("Flush crew aisle edge", (x, side*2.07, -5.994),
                (6, .075, .015), "Cold lights", .004)
        box("Outer crew path edge", (6.2, side*22.05, -5.994),
            (23, .08, .015), "Panel ribs", .004)
    box("Pressure lock header", (-7.42, 0, 3.21), (.65, 2.73, 12.07), "Backing", .12)
    box("Airlock sill", (-10.6, 0, -6.075), (7.36, 2.62, .20), "Bay floor", .035)
    box("Pressure lock status strip", (-6.92, 0, -3.11), (.08, 1.7, .13), "Dock guide", .025)
    identity("AIRLOCK", (-6.94, 0, -2.77), .45, (1, 0, 0), (0, 1, 0))
    identity("CREW AISLE", (1.3, 0, -5.977), .49, (0, 0, 1), (1, 0, 0))
    for lane, y in enumerate((-11, 11), 1):
        box("Recessed apron identification plate", (24.03, y, -8.28),
            (.35, 7.4, 2.75), "Backing", .26)
        identity(f"0{lane}", (24.24, y, -9.00), 1.8, (1, 0, 0), (0, 1, 0))
        for edge in (-1, 1):
            cy = y+edge*7.4
            for x in (3, 12, 20):
                box("Flush berth alignment inlay", (x, cy, -5.988),
                    (4.35, .13, .025), "Dock guide", .008)
        for x in (4.6, 13.6):
            box("Underbody capture saddle", (x, y, -5.72),
                (2.4, 7.2, .5), "Panel ribs", .18)
            for side in (-1, 1):
                box("Cradle stop flag", (x, y+side*3.49, -5.38),
                    (1.4, .45, .35), "Livery", .07)
        for edge in (-1, 1):
            cy = y+edge*7.7
            box("Recessed approach guide light", (24.3, cy, 10.49),
                (.44, .62, .31), "Dock guide", .08)
    for y in (-15, 15):
        box("Tug umbilical locker", (-6.94, y, -4.8), (.4, 2.45, 2.12), "Panel ribs", .24)
        box("Umbilical grapple stripe", (-6.71, y, -4.15), (.075, 2, .17), "Livery", .035)


def foundry_bag_gantry():
    for x in (27.7, 50.65):
        for y in (31.2, 56.6):
            box("Bag gantry fixed pedestal", (x, y, 7.83), (1.24, 2.1, 15.57),
                "Panel charcoal", .35)
            box("Pedestal attachment collar", (x, y, .21), (2.2, 3.05, .65),
                "Panel ribs", .12)
        box("Bag gantry travel rails", (x, 43.9, 15.59), (1.23, 28.5, 1.46),
            "Panel charcoal", .18)
        box("Gantry rack bearing surface", (x, 43.9, 16.36), (.45, 27.15, .15),
            "Panel ribs", .06)
    box("Bag bridge traveling girder", (39.175, 49.19, 16.4),
        (24.4, 1.8, 1.23), "Panel ribs", .24)
    for x in (33, 45):
        box("Longitudinal bag handover lifting trolley", (x, 49.19, 15.42),
            (1.95, 1.65, 1.02), "Panel charcoal", .19)
        box("Bag handover grab point", (x, 49.19, 14.79), (1.1, .98, .41), "Livery", .10)
    geo.rod("Lowered bag hoist lead", (33, 49.19, 14.66),
            (33, 49.19, 6.55), .095, "Panel ribs", verts=12)
    box("Engaged bag frame tackle", (33, 49.19, 6.36), (.43, .37, .46), "Livery", .085)
    for y in (44.1, 48.4):
        box("Ice hopper lift registration line", (39, y, -.236), (7.9, .11, .04),
            "Dock guide", .02)
    identity("ICE INTAKE", (39, 28.32, 5.68), 1.78, (0, -1, 0), (1, 0, 0))
    for y in (33.1, 36.95):
        for x in (30.7, 47.3):
            box("Hopper hood service tabs", (x, y, 8.42), (1.01, .71, .24), "Livery", .09)
    for x in (36.8, 41.2):
        a,b,c = ((x, 32.6, -6.5), (x, 38.7, -3.6), (x, 46.2, -3.6))
        geo.rod("Exposed ice melt transfer pipe", a, b, .62, "Panel ribs", verts=14)
        geo.rod("Exposed ice melt transfer pipe", b, c, .62, "Panel ribs", verts=14)
        geo.cyl("Lockable melt transfer coupling", .91, .53, b, mat="Foil baffle", verts=16)


def make_ops(skins, craft, reserves, source, pose, name):
    groups = source.children
    for g in groups:
        target = craft if g.name.startswith("Existing craft") else reserves
        clone_group(target, list(g.objects), pose)
    with paint(skins, pose):
        # Geometry meets the bay envelope at its boundary.
        deck_z, deck_height = (-10.035, 7.93) if name == "Foundry" else (-10, 8)
        hull("Double berth machine deck", -26, 26, 7.6, deck_z, 32, deck_height, "Panel charcoal", 2.0)
        box("Flush cradle deck", (8,0,-6.18), (30,46,.36), "Bay floor")
        if name=="Foundry":
            for yy in (-13.2,13.2):
                hull("Ventral bay armored overframe",yy-12.8,yy+12.8,7.5,13.2,
                     34,5.8,"Jacket enamel",3.8)
        elif name=="Trestle":
            hull("Open dock overhead transfer girder",-26,26,-3.3,12.7,
                 7.8,5.0,"Panel charcoal",1.9)
            for yy in (-24.4,24.4):
                box("Dorsal apron guide rail",(8.6,yy,10.9),(30.7,1.4,1.5),"Jacket enamel",.32)
        else:
            hull("Hangar overbeam", -26, 26, 7.5, 12.55, 33, 4.7, "Jacket enamel", 2.1)
        for yy in (-24.3,24.3):
            hull("Hangar cheek and pressure barrier", yy-1.25, yy+1.25, 7.5, 1.9,
                 33, 23.0, "Panel charcoal", .9)
            box("Hangar cheek impact edge", (24,yy,1.6), (2.6,1.0,19), "Livery", .24)
        for yy in (-11,11):
            for dx in (-4.8,4.8):
                box("Berth clamp track", (8+dx,yy,-5.83), (.29,13,.27), "Livery", .04)
            if name!="Trestle":
                box("Clear door mouth task lights", (23.7,yy,10.35), (.25,9.7,.31), "Warm task lights", .04)
            box("Service aisle low edge lights", (16,yy,-5.94), (11.7,.23,.15), "Cold lights", .04)
            if name!="Foundry":
                identity("01" if yy < 0 else "02", (24.14,yy,-9.55), 1.48, (1,0,0), (0,1,0))
            for y in (yy-6.3,yy+6.3):
                style.bar("Cradle guide strip", (-6.7,y,-5.98), (22.4,y,-5.98), .18, "Foil baffle")
        if name!="Trestle":
            for yy in (-11,11):
                box("Dock control faces",(24.32,yy,12.66),(.4,6.3,.9),"Panel charcoal",.1)
        command = hull("Static command and workshops", -25, 25, -27.3, .4, 37.8, 24.4, "Jacket enamel", 3.7)
        if name=="Foundry":
            foundry_service_deck(command)
        else:
            box("Pressure backbone at the bay rear", (-7.4,0,1.7), (.65,45.5,16.2), "Backing", .14)
            for y in (-15,0,15):
                box("Airlock service plate", (-7.02,y,-.35), (.13,2.5,3.2), "Panel ribs", .18)
                box("Airlock floor light", (-6.94,y,-1.99), (.10,1.6,.19), "Warm task lights", .05)
        hull("Melt-and-filter plant cassette bank", 29, 57, 4.1, -7.7, 84.9, 14.0, "Panel charcoal", 3)
        for x in (-23,-9,6,22,37):
            box("Removable melt service cover", (x,29,-8.5), (11.4,1.3,8.1), "Jacket repair", .55)
        for row in range(3):
            for column in range(4):
                x,y = -3+8*column,32+row*10
                box("Clamshell parking plate", (x,y,-.94), (7.6,9.55,.9),
                    "Panel ribs" if row < 2 else "Panel charcoal")
                for dx in (-2.35,2.35):
                    box("Stow rail", (x+dx,y,-.44), (.18,8.3,.16), "Cold lights" if row < 2 else "Panel ribs", .035)
        for x in (33,45):
            box("Handover saddle", (x,53,-.75), (11,12,1.45), "Panel charcoal")
            for dx in (-3.2,3.2):
                box("Aft bag capture guide", (x+dx,49.4,-.07), (.26,15.8,.42), "Livery", .06)
        for x in (30.7,47.3):
            box("Raw ice bunker structural cheeks",(x,34,3.92),(.65,10,8.2),"Panel charcoal",.18)
        for y in (28.7,39.17):
            box("Raw ice bunker end bulkheads",(39,y,3.92),(17.15,.65,8.2),"Panel charcoal",.18)
        box("Ice receiving hopper floor",(39,34,-.37),(17.2,11,.73),"Panel charcoal",.2)
        box("Raw ice fill", (39,34,3.3), (9.5,5.6,1.1), "Ice", .42)
        for x in (31,47):
            box("Replaceable bunker edge", (x,34,8.06), (.55,10.4,.6), "Livery", .1)
        hull("Fabrication and clean stock enclosure", 55, 91.5, -9, -7.4, 72, 13.8, "Jacket enamel", 4)
        gas_x=-40
        for i in range(3):
            geo.tank("Segregated tug gas feed", 2.05, 12.5, (gas_x+4.3*(i-1),42,1.6),
                     mat="Jacket repair", dome=.64)
        for x in (-38,-11,15,37):
            p,q=(x,63,-.12),(x,77,-.12)
            geo.rod("Transfer and coolant run",p,q,.48,"Panel ribs",verts=12)
        for x in (-32,-8,18):
            for y in (74,79,84):
                box("Fabrication service shutters", (x,y,.15), (11,2.5,.30), "Panel charcoal", .2)
        if name=="Foundry":
            foundry_bag_gantry()


def foundry_lander(skins, pos, index):
    x,y,z = pos
    side = 1 if x > 0 else -1
    stage = collection(skins, f"Foundry lander {index+1:02}")
    with paint(stage):
        plinth = hull("Titan lander primary shell", -17.5, 17.5, 0, -1.64,
                      11.82, 9.33, "Jacket enamel", 5.2)
        plinth["Role"] = "Lander packaging mock-up for the cradle and lateral release study"
        hull("Dark segmented entry heat shield", -16, 16, 0, -5.28,
             11.46, 2.19, "Panel charcoal", 4.15)
        hull("Lander dorsal service module", -10.8, 9.9, 0, 2.42,
             4.85, 1.72, "Jacket repair", 2.2)
        hull("Rendezvous sensor station", 9.7, 14.45, .65, 2.06,
             5.1, 1.91, "Panel charcoal", 1.6)
        box("Rendezvous sensor pane", (1.05, 12, 3.066),
            (2.45, 1.58, .175), "Windscreen", .14)
        for edge in (-1,1):
            for yy in (-9.75, -2.3, 5.15):
                box("Replaceable lander blanket cartridge", (edge*3.35, yy, 3.07),
                    (1.38, 6.8, .18), "Jacket repair", .10)
            identity(f"T{index+1:02}", (edge*5.925, 1, -.42),
                     1.30, (edge, 0, 0), (0, edge, 0), "Livery ink")
            for yy in (-10.7, 10.1):
                box("Lander service grapple insert", (edge*5.91, yy, -1.22),
                    (.16, 1.96, .45), "Livery", .09)
    rig = bpy.data.objects.new(f"Lander {index+1:02} · lateral release axis", None)
    stage.objects.link(rig)
    rig.empty_display_type = "ARROWS"
    rig.empty_display_size = 2
    rig.location = pos
    for obj in stage.objects:
        if obj!=rig:
            obj.parent = rig

    with paint(skins, translation(x,y,z)):
        for yy in (-10.7,10.1):
            box("Fixed lander transverse rail", (side*.9, yy, -7.25),
                (18.2, 1.7, 1.20), "Panel charcoal", .18)
            box("Lander guide rail bearing face", (side*1.10, yy, -6.59),
                (15.18, .88, .14), "Panel ribs", .05)
            hull("Recessed cradle datum shoes", yy-.86, yy+.86,
                 -side*6.95, -5.98, 1.3, 1.33, "Backing", .27)
            box("Lander cradle lock witness", (-side*7.355, yy, -5.36),
                (.78, .96, .18), "Livery", .07)
        box("Lander cradle pressure services", (-side*7.45, -.25, -2.4),
            (1.1, 7, 3.6), "Panel charcoal", .2)
        box("Armored umbilical docking collar", (-side*6.77, -.25, -2.42),
            (.33, 2.45, 1.72), "Panel ribs", .16)
    return rig


def make_payload(skins, reserves, source, spec, name):
    x, ys, z = spec["freight"]
    lx, lays = spec["landers"]
    pallet_positions = [(side*x,y,z) for y in ys for side in (-1,1)]
    store_positions = [(side*x,spec["food_y"],z) for side in (-1,1)]
    for obj, pos in zip(source.children[0].objects, pallet_positions+store_positions):
        clone(reserves, obj, move_to(obj,pos))
    for i, obj in enumerate(source.children[2].objects):
        xx = 0 if name == "Causeway" else (-1 if i == 0 else 1)*x
        xyz = (xx,spec["spares_y"][i],z)
        clone(reserves,obj,move_to(obj,xyz))
        with paint(skins):
            hull("Packed spare tug machine locker", xyz[1]-7.8, xyz[1]+7.8,
                 xx,z,27,9.5,"Panel charcoal",1.25)
    with paint(skins):
        for i, (px,py,pz) in enumerate(pallet_positions+store_positions):
            wide, high = (22.6,20.5) if i < 4 else (16.6,16.5)
            hull("Titan freight pressure cassette" if i < 4 else "Rations and cold stores",
                 py-16.4,py+16.4,px,pz,wide,high,"Jacket enamel",1.25)
            for offset in (-10,0,10):
                box("Demountable freight hatch", (px,py+offset,pz+high/2+.12),
                    (wide*.72,7,.31), "Jacket repair", .22)
            for yy in (-12.8,12.8):
                box("Freight cassette keyed grapples", (px,py+yy,pz+high/2+.35),
                    (5,.9,.57), "Livery", .12)

    lander_positions = [(side*lx,y,z) for y in lays for side in (-1,1)]
    lander_slots = list(source.children[1].objects)
    release = None
    for i, pos in enumerate(lander_positions):
        frame, lander = lander_slots[2*i:2*i+2]
        move = move_to(frame,pos)
        clone(reserves,frame,move)
        clone(reserves,lander,move)
        xx,y,zz = pos
        sign = 1 if xx>0 else -1
        if name == "Foundry":
            rig = foundry_lander(skins, pos, i)
            if i == 3:
                release = rig
        else:
            with paint(skins, translation(xx,y,zz)):
                # The nested mock-up stays inside the 12 x 35 x 10 lander massing.
                hull("Titan lander massing shell", -17.5,17.5,0,-1.5,11.9,9.9,"Jacket enamel",5.1)
                hull("Lander lower heat shield", -16,16,0,-5.75,11.8,1.9,"Panel charcoal",3.8)
                hull("Lander access spine", -12,10,0,2.7,4.4,1.25,"Panel ribs",2.3)
                hull("Lander rendezvous blister", 10,15,0,2.5,5.2,1.4,"Windscreen",1)
                for lateral in (-6.2,6.2):
                    box("Lander trough side rail", (lateral,0,-6.95), (.7,39,1.1), "Panel charcoal")
                    for yy in (-13,12):
                        box("Lander cradle latch", (lateral,yy,-4), (.82,1.35,1.2),"Livery",.14)
                box("Cradle connection inboard", (-sign*7.55,-4,-7.1), (1.1,21,1.6),"Panel charcoal")
        with paint(skins):
            edge = x + (10 if name != "Causeway" else 11)
            style.bar("External lander rack beam", (sign*edge,y,-.4+z-8),
                      (xx-sign*7.25,y,z-7.1),2.6,"Panel charcoal")
    with paint(skins):
        for side in (-1,1):
            keel_x = side*x
            box("Payload cassette longitudinal bearer", (keel_x,(ys[0]+spec["food_y"])/2,z-11.1),
                (9.5,spec["food_y"]-ys[0]+24,4.2),"Panel charcoal")
            if name != "Causeway":
                for y in (ys[0], ys[1], spec["food_y"]):
                    style.bar("Payload bearer root",
                              (side*31,y,z-5),(keel_x,y,z-11),4.2,"Panel charcoal")
    return release


def make_tanks(skins, reserves, source, spec, name):
    xx,y,zz = spec["tanks"]
    header_z = {"Causeway":0, "Foundry":26, "Trestle":-32}[name]
    for obj in source.children[0].objects:
        x = xx if obj.location.x > 0 else -xx
        z = zz if obj.location.z > 0 else -zz
        move = move_to(obj,(x,y,z))
        clone(reserves,obj,move)
        skin = clone(skins,obj,move,"Insulated reaction-water vessel","Tank insulation")
        for face in skin.data.polygons:
            face.use_smooth = True
        with paint(skins):
            for yy in (y-34,y+30):
                geo.ring("Dismountable tank restraint", 9.55, .37, (x,yy,z),
                         (0,1,0),"Panel ribs",seg=56,minor=8)
            sign = 1 if x>0 else -1
            identity("H2O", (x+sign*9.52,y+2,z), 2.05,
                     (sign,0,0),(0,sign,0))
            hull("Tank relief trench and trim feed", y-32,y+38,
                 x+sign*6.5,z+5.9,2.35,3.15,"Panel charcoal")
            for yy in (y-38,y+38):
                style.bar("Tank yoke to strongback", (x,yy,z), (x-sign*10,yy,z),
                          3.7, "Panel charcoal")
    for obj in source.children[1].objects:
        if obj.name.startswith("Tank headers"):
            clone(reserves,obj,translation(y=y,z=header_z))
        else:
            clone(reserves,obj,translation(y=y))
    with paint(skins):
        hull("Service corridor between tank pairs", y-54,y+58,
             0,0,12,13.5,"Panel charcoal")
        hull("Tank conditioning and valve service housing",y+49,y+57,
             0,header_z,25.5,21,"Panel charcoal",1.4)
        for side in (-1,1):
            for level in (-1,1):
                p = (0,y+51,header_z+level*zz*.38)
                q = (side*xx,y+44,level*zz)
                geo.rod("Insulated independent tank feed",p,q,1.12,"Panel ribs",verts=16)
        if name != "Causeway":
            for side in (-1,1):
                for level in (-1,1):
                    hull("Tank group graphite strongback",
                         y-51,y+54.5,side*(xx-11.8),level*zz,5.4,4.7,"Panel charcoal",5)


def cold_placements(name):
    if name == "Causeway":
        return [(translation(s*x,-65,-12) @ rotation(90,"Z"), -s)
                for s in (-1,1) for x in (56,101)]
    if name == "Foundry":
        return [(translation(s*83,-63,z) @ rotation(s*73,"Y") @ rotation(90,"Z"), s if z>0 else -s)
                for s in (-1,1) for z in (-23,15)]
    return [(translation(0,y,z),side)
            for y,z,side in ((-144,42,-1),(-112,42,1),(-138,-36,-1),(-106,-36,1))]


def radiator_surface(group, length, width, thickness, pose, hot):
    mat = "Hot manifold" if hot else "Panel ribs"
    face = "Hot face" if hot else "Cold face"
    alt = "Hot alternate" if hot else "Cold alternate"
    with paint(group, pose):
        # Continuous active area with a thin backing. The raised lines are fluid headers and segment joints.
        box("Radiator active footprint", (0,0,0), (length,width,thickness), face, .06)
        count = 5 if hot else 10
        for k in range(count):
            x = (k+.5)*length/count-length/2
            box("Radiator face cassette", (x,0,thickness/2+.035),
                (length/count-.35,width-.75,.105), alt if k%4 == 1 else face, .035)
        for edge in (-1,1):
            box("Radiator edge header", (0,edge*(width/2+.14),.04),
                (length+.75,1.15,thickness+.56), mat, .14)
        for i in range(1,count):
            x = i*length/count-length/2
            box("Radiator cross-header", (x,0,thickness/2+.12), (.26,width,.26), mat, .05)
        for x in (-length*.36,length*.36):
            box("Radiator deployment hinge", (x,-width/2-1,0),
                (5.2,2.1,1.8), "Panel charcoal", .32)
            box("Deployment service latch", (x,-width/2-1,.85),
                (1.30,.7,.23), "Livery", .08)


def make_radiators(skins, reserves, source, spec, name):
    cold = cold_placements(name)
    for obj, extension, (pose, outward) in zip(source.children[0].objects,source.children[2].objects,cold):
        clone(reserves,obj,pose @ Matrix.Translation(-obj.location))
        clone(reserves,extension,pose @ translation(y=outward*21) @ Matrix.Translation(-extension.location))
        radiator_surface(skins,160,26,.65,pose,False)
        with paint(skins):
            for span in (-51,51):
                p = pose @ Vector((span,-13.9,0))
                if name == "Causeway":
                    q = Vector((14 if p.x>0 else -14,p.y,-10))
                elif name == "Foundry":
                    q = Vector((43 if p.x>0 else -43,p.y,p.z*.54))
                else:
                    q = Vector((47 if p.x>0 else -47,p.y+10,17 if p.z>0 else -17))
                style.bar("Cold radiator hinge carrier",p,q,2.0,"Panel charcoal")
                geo.rod("Cold radiator root coolant pipe",p+Vector((0,1,1)),
                        q+Vector((0,1,1)),.44,"Panel ribs",verts=10)
    angle = spec["hot_angle"]
    angles = (angle,180-angle,180+angle,360-angle)
    for obj, a in zip(source.children[1].objects,angles):
        r = radians(a)
        pose = translation(35*cos(r),spec["engine"]-32,35*sin(r)) @ rotation(-a,"Y") @ rotation(90,"Z")
        clone(reserves,obj,pose @ Matrix.Translation(-obj.location))
        radiator_surface(skins,60,28,1.2,pose,True)
        with paint(skins):
            for dy in (-16,16):
                p = (21*cos(r),spec["engine"]-32+dy,21*sin(r))
                q = (10*cos(r),spec["engine"]-32+dy,10*sin(r))
                style.bar("Drive radiator inner carrier",p,q,2.3,"Hot manifold")
    thermal = source.children[3].objects[0]
    pos=(0,spec["engine"]+35,-9 if name == "Causeway" else 20)
    clone(reserves,thermal,move_to(thermal,pos))
    with paint(skins):
        hull("Thermal storage and coolant isolators",pos[1]-8.0,pos[1]+8.0,
             pos[0],pos[2],29,11.8,"Panel charcoal",2)


def make_drive(skins,reserves,source,spec):
    y=spec["engine"]
    drive = source.children[0]
    for obj in drive.objects:
        move = translation(y=y)
        if obj.name.startswith("Auxiliary"):
            index = int(obj.name.split("set ")[1])
            x,z = ((-18,-6),(18,-6),(0,14))[index-1]
            move = move_to(obj,(x,y-21,z))
        clone(reserves,obj,move)
    for obj in source.children[1].objects:
        if obj.name.startswith("Debris"):
            pos = (0,spec["hab"]+86,0)
        elif obj.name.startswith("High-gain"):
            pos = (0,spec["hab"]+79,51)
        else:
            pos = (0,spec["hab"]+75,41.3)
        clone(reserves,obj,move_to(obj,pos))
    with paint(skins,translation(y=y)):
        geo.lathe("Reactor shadow shield", [(0,-8.5),(16.2,-8.5),(19.75,-5.7),(19.8,-3),
                                           (12.8,.6),(0,.6)],mat="Panel charcoal",seg=48)
        geo.ring("Shield transfer flange", 19.2, .58, (0,-4.1,0),
                 (0,1,0),"Panel ribs",seg=48,minor=8)
        hull("Fusion power core", -33.5,-8.9,0,0,20.8,20.8,"Panel charcoal",3.5)
        for x,z in ((-18,-6),(18,-6),(0,14)):
            hull("Auxiliary conversion unit", -30.6,-10.9,x,z,11.4,13.1,"Jacket enamel",2.7)
        geo.lathe("Single axial magnetic nozzle", [(5,-32),(10.2,-34),(12,-39),(14.5,-48),
                  (17,-63),(17,-70.6),(14.7,-70.6),(13.6,-64),(9,-47),(6,-38),(5,-32)],
                  mat="Panel charcoal",seg=64)
        geo.ring("Main nozzle exit collector",16.25,.84,(0,-70.7,0),
                 (0,1,0),"Panel ribs",seg=64,minor=8)
        geo.ring("Recessed drive throat",7.9,.65,(0,-45.5,0),(0,1,0),"Hot face",seg=48,minor=8)
        for a in range(8):
            theta = a*pi/4
            p=(11*cos(theta),-40,11*sin(theta))
            q=(15.8*cos(theta),-64,15.8*sin(theta))
            style.bar("Nozzle field coil spine",p,q,.92,"Panel ribs")


def refer(obj):
    return obj.get("Source reservation","")


def audit(scene, view_layer, craft, ops, reserves, spec):
    """Check installed capacity and the tug approach through each concept's actual exterior."""
    assert len([obj for obj in reserves.all_objects if refer(obj).startswith("Reaction water tank ")]) == 4
    expected = {
        "Water at 95% fill (t)": 100_917.33,
        "Water at stock fill (t)": 180_000,
    }
    for key, value in expected.items():
        assert abs(sum(obj.get(key,0) for obj in reserves.all_objects)-value) < 5, key
    for prefix, area in (("Hotel wing ",16_640),("Drive panel ",6_720)):
        assert sum(obj.get("Planform area (m²)",0) for obj in reserves.all_objects
                   if refer(obj).startswith(prefix)) == area
    assert len([obj for obj in reserves.all_objects if refer(obj).startswith("Titan lander massing")]) == 6
    assert len([obj for obj in reserves.all_objects if refer(obj).startswith("Drone parking cell")]) == 12
    assert len(craft.objects) == 10
    assert (spec["hab"]-70)-(spec["engine"]-1) >= 120
    craft_layer = view_layer.layer_collection.children[craft.name]
    craft_layer.exclude = True
    view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    rays = 0
    for berth in (-11,11):
        for lateral in (-7.4,-3.5,0,3.5,7.4):
            for z in (-4.95,-.85,4.7,8.4):
                start = ops @ Vector((56.5,berth+lateral,z))
                direction = ops.to_3x3() @ Vector((-1,0,0))
                hit, *rest = scene.ray_cast(graph,start,direction,distance=62.2)
                assert not hit, f"{scene.name} bay obstruction at {berth}/{lateral}/{z}: {rest[3].name}"
                rays += 1
    for cell in range(12):
        x, y = -3 + 8*(cell%4), 32 + 10*(cell//4)
        for dx in (-2,2):
            start = ops @ Vector((x+dx,y,6.9))
            direction = ops.to_3x3() @ Vector((0,0,1))
            hit, *rest = scene.ray_cast(graph,start,direction,distance=24)
            assert not hit, f"{scene.name} parking cell {cell+1} lift obstruction: {rest[3].name}"
    craft_layer.exclude = False
    view_layer.update()
    print(f"{scene.name}: checked stock capacities, {rays} hangar rays and 24 drone lift rays")


def span_of(objects):
    points = [obj.matrix_world @ Vector(v) for obj in objects
              if obj.type in {"MESH","FONT","CURVE"} for v in obj.bound_box]
    return [(min(v[i] for v in points),max(v[i] for v in points)) for i in range(3)]


def mesh_tree(obj, graph):
    evaluated = obj.evaluated_get(graph)
    mesh = evaluated.to_mesh()
    vertices = [evaluated.matrix_world @ vertex.co for vertex in mesh.vertices]
    faces = [tuple(face.vertices) for face in mesh.polygons]
    evaluated.to_mesh_clear()
    return BVHTree.FromPolygons(vertices, faces)


def check_foundry_bag_route(exterior, ops):
    # The half extents include Clamshell's measured fabric, frame and grapple.
    half = (1.75, 1.47, 2.18)
    points = [(33, 43.9, 3.97), (33, 43.9, 11.05), (39, 43.9, 11.05),
              (39, 33.4, 11.05), (39, 33.4, 6.51)]
    inv = ops.inverted()
    for start, end in zip(points, points[1:]):
        swept = [(min(a,b)-r, max(a,b)+r) for a,b,r in zip(start,end,half)]
        for obj in exterior.all_objects:
            if obj.type != "MESH":
                continue
            corners = [inv @ obj.matrix_world @ Vector(p) for p in obj.bound_box]
            bounds = [(min(p[i] for p in corners),max(p[i] for p in corners)) for i in range(3)]
            assert not all(min(hi,b) > max(lo,a)+.01 for (lo,hi),(a,b) in zip(bounds,swept)), (
                f"Foundry bag transfer from {start} to {end} blocked by {obj.name}"
            )


def foundry_clearances(scene, exterior, ops, lander):
    graph = bpy.context.evaluated_depsgraph_get()
    direction = ops.to_3x3() @ Vector((-1, 0, 0))
    for y in (-1.1, 0, 1.1):
        for z in (-5.79, -4.92, -3.68):
            start = ops @ Vector((21.5, y, z))
            hit, _, _, _, obj, _ = scene.ray_cast(graph, start, direction, distance=36)
            assert not hit, f"Airlock path at {y}/{z} blocked by {obj.name}"
    check_foundry_bag_route(exterior,ops)

    movers = [obj for obj in lander.children if obj.type == "MESH"]
    scene.frame_set(1)
    first = span_of(movers)
    scene.frame_set(72)
    last = span_of(movers)
    swept = [(min(a,c),max(b,d)) for (a,b),(c,d) in zip(first,last)]
    assert abs(last[0][0] - first[0][0] - 24.0) < .01
    scene.frame_set(1)
    graph = bpy.context.evaluated_depsgraph_get()
    candidates = {}
    for obj in exterior.all_objects:
        if obj.type != "MESH" or obj in movers:
            continue
        if all(min(high,b) > max(low,a) for (low,high),(a,b) in zip(span_of((obj,)),swept)):
            candidates[obj.name] = mesh_tree(obj, graph)
    for frame in range(1,73):
        scene.frame_set(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        for obj in movers:
            moving = mesh_tree(obj, graph)
            for label, fixed in candidates.items():
                assert not moving.overlap(fixed), f"Lander release contacts {label} at frame {frame}"
    scene.frame_set(1)
    print("Foundry: airlock route, bag lift envelope and 72 frames of the 24 m lander release are clear")


def foundry_details(scene, pose, lander, exterior):
    scene.frame_end = 72
    scene.timeline_markers.new("Lander latched", frame=1)
    scene.timeline_markers.new("Lander 24 m clear", frame=72)
    rest = lander.location.copy()
    for frame, offset in ((1,0),(72,24)):
        lander.location = rest + Vector((offset,0,0))
        lander.keyframe_insert("location", frame=frame, group="Lateral lander release")
    scene.frame_set(1)
    foundry_clearances(scene, exterior, pose, lander)

    people = collection(scene.collection, "Crew scale reference")
    with paint(people, pose):
        geo.figure("1.8 m EVA crew member", (1.85, 2.84, -6.0), (1, 0, 0))
    for y in (-11, 11):
        for x in (3, 18.6):
            light = style.light(scene, "Ventral flight-deck task bank", "AREA",
                                pose @ Vector((x,y,9.3)),pose @ Vector((x,y,-4.6)),
                                5200,(.99,.88,.73),6.6)
            light.data.shape = "RECTANGLE"
            light.data.size_y = 2.5
    for label,p,q,power,size in (
        ("Airlock inner light",(-13,0,-3.5),(-7,0,-5.1),195,1.35),
        ("Crew aisle pool",(.8,0,4.0),(-2,0,-5.8),2000,3.1),
        ("Ice intake task bank",(48.8,44.4,15.8),(36,47,3),3900,4.1),
    ):
        style.light(scene,label,"AREA",pose @ Vector(p),pose @ Vector(q),power,(.94,.9,.78),size)
    cameras = {}
    up = pose.to_3x3() @ Vector((0,0,1))
    for key, label, eye, at, lens, ortho, size in (
        ("aisle","Standing eye · crew aisle",(20.65,-.4,-4.29),(-7.6,0,-4.64),18,None,(1120,720)),
        ("intake","Clamshell bag handover",(70.0,11.7,27.3),(39.4,43.9,7.1),42,41,(1120,720)),
    ):
        p, q = pose @ Vector(eye), pose @ Vector(at)
        cam = style.camera(scene,label,p,q,lens=lens,ortho=ortho)
        geo.look(cam,p,q,up)
        cameras[key] = cam, size
    cam = style.camera(scene,"Lander 04 · starboard release",(161,202,50),(66,129,-5),ortho=98)
    cameras["lander"] = cam,(1280,850)
    return cameras


def studio(scene,name):
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.length_unit = "METERS"
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 30
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.world = bpy.data.worlds.new(name + " ambient")
    scene.world.use_nodes = True
    bg = next(node for node in scene.world.node_tree.nodes if node.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (.47,.60,.70,1)
    bg.inputs["Strength"].default_value = .48
    z = -165 if name=="Foundry" else 228
    sun = style.light(scene,"Hard belt sun","SUN",(193,86,z),(0,0,0),2.9,(1,.93,.84))
    sun.data.angle = radians(.23)


def scene_from_study(name,spec,kit,output):
    scene = bpy.data.scenes.new(name)
    bpy.context.window.scene = scene
    scene["Design option"] = spec["description"]
    scene["Source"] = "Meridian system volumes. Blender +Y forward. Scale 1 unit = 1 metre."
    scene["Scope"] = ("Arrangement and exterior concept. Radiator view factors, deployment, trim, "
                      "Titan landing hardware and radiation performance remain open.")
    exterior = collection(scene.collection,"Exterior")
    reservations = collection(scene.collection,"System reservations")
    references = collection(scene.collection,"Sidecar and Clamshell · 1 to 1")
    groups = {key:collection(exterior,key) for key in
              ("Habitat cladding","Thrust frame","Flight deck","Titan payload shells","Tank rig","Radiators","Power and drive")}
    budgets = {key:collection(reservations,key+" volumes") for key in kit}
    move_hab = translation(y=spec["hab"])
    for g in kit["Habitat"].children:
        # Leave the two rear cap halves and camera-side quarter in a separate cutaway collection.
        target = budgets["Habitat"]
        if g.name.startswith(("Main jacket · cutaway","Future jacket capacity","Near gallery")):
            target = collection(budgets["Habitat"],g.name)
            target.hide_render = True
        clone_group(target,list(g.objects),move_hab)
    pose = translation(*spec["ops"]) @ rotation(spec["roll"],"Y")
    make_habitat(groups["Habitat cladding"],spec["hab"],name)
    make_spine(groups["Thrust frame"],spec,name)
    make_ops(groups["Flight deck"],references,budgets["Operations"],kit["Operations"],pose,name)
    lander = make_payload(groups["Titan payload shells"],budgets["Payload"],kit["Payload"],spec,name)
    make_tanks(groups["Tank rig"],budgets["Water"],kit["Water"],spec,name)
    make_radiators(groups["Radiators"],budgets["Heat"],kit["Heat"],spec,name)
    make_drive(groups["Power and drive"],budgets["Drive"],kit["Drive"],spec)
    studio(scene,name)

    exterior_view = scene.view_layers[0]
    exterior_view.name = "Exterior"
    exterior_view.layer_collection.children[reservations.name].exclude = True
    for subgroup in budgets["Habitat"].children:
        subgroup.hide_render = False
    system_view = scene.view_layers.new("System fit")
    system_view.layer_collection.children[exterior.name].exclude = True
    for sub in budgets["Habitat"].children:
        system_view.layer_collection.children[reservations.name].children[budgets["Habitat"].name].children[sub.name].exclude = True
    exterior_view.update()
    audit(scene,exterior_view,references,pose,reservations,spec)
    detail_cameras = foundry_details(scene,pose,lander,exterior) if lander else {}
    if lander:
        system_view.layer_collection.children["Crew scale reference"].exclude = True
    bounds = span_of(exterior.all_objects)
    dims = [b-a for a,b in bounds]
    scene["Envelope (length, width, height in m)"] = (round(dims[1],1),round(dims[0],1),round(dims[2],1))
    scene["Centreline habitat to shadow shield gap (m)"] = spec["hab"]-70-(spec["engine"]-1)
    print(f"{scene.name}: {scene['Envelope (length, width, height in m)'][:]} metre concept envelope")
    target = Vector((0,(bounds[1][0]+bounds[1][1])*.5,(bounds[2][0]+bounds[2][1])*.25))
    eye = Vector(spec["eye"]).normalized()
    overview = style.camera(scene,"Exterior · shared scale",target+eye*780,target,ortho=505)
    fit_target = target + Vector((0,-12,0))
    fit = style.camera(scene,"System arrangements · shared scale",fit_target+eye*780,fit_target,ortho=554)
    profile = style.camera(scene,"Profile · shared scale",target+Vector((800,0,0)),target,ortho=530)
    bay_target = pose @ Vector((9,16,1))
    bay_eye = pose @ Vector((139,-34,45))
    detail = style.camera(scene,"Working bay",bay_eye,bay_target,ortho=125)
    # Keep the local deck down in the frame when the whole hangar is rolled.
    geo.look(detail,bay_eye,bay_target,pose.to_3x3() @ Vector((0,0,1)))
    for cam in (overview,fit,profile,detail):
        cam.data.clip_end = 2500
    scene.camera = overview

    if output:
        system_view.use = False
        geo.render(str(output/f"{name.lower()}-exterior.png"),(1680,1078) if lander else (1440,924))
        scene.camera = detail
        geo.render(str(output/f"{name.lower()}-bay.png"),(1250,818) if lander else (1000,655))
        for key,(cam,size) in detail_cameras.items():
            scene.frame_set(72 if key=="lander" else 1)
            scene.camera = cam
            geo.render(str(output/f"foundry-{key}.png"),size)
        scene.frame_set(1)
        system_view.use = True
        exterior_view.use = False
        scene.camera = fit
        geo.render(str(output/f"{name.lower()}-systems.png"),(1080,690))
        exterior_view.use = True
        system_view.use = False
    scene.camera = overview
    scene.render.filepath = "//"
    scene.render.resolution_x, scene.render.resolution_y = 1440,924
    system_view.use = False
    return scene


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    initial = bpy.context.scene
    with bpy.data.libraries.load(str(HERE.parent/"meridian-volumes/meridian-volumes.blend")) as (_, dst):
        dst.scenes = ["01  System volumes"]
    source = dst.scenes[0]
    kit = {label:source.collection.children[original] for label, original in (
        ("Habitat","Habitat and shielding"),("Operations","Hangar and refinery"),("Payload","Rations and Titan payload"),
        ("Water","Reaction water"),("Heat","Heat rejection"),("Drive","Power, drive and stand-off"))}
    for material in ("Jacket enamel","Jacket repair","Tank insulation","Cold face","Panel charcoal"):
        style.finish_material(material,1.42,(.41,.65),.018)
    for material,strength in (("Cold lights",1.1),("Warm task lights",2.8),("Hot face",.17),
                              ("Hot alternate",.14),("Dock guide",2.1)):
        style.emittance(material,strength)
    args = sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    directory = Path(args[0]) if args else None
    only = args[1] if len(args)>1 else None
    scenes = {}
    for name,spec in SPECS.items():
        scenes[name] = scene_from_study(name,spec,kit,directory if only in (None,name) else None)
    if directory:
        (directory/"dimensions.json").write_text(json.dumps(
            {name:list(scene["Envelope (length, width, height in m)"]) for name,scene in scenes.items()},indent=2))
    bpy.context.window.scene = scenes["Foundry"]
    for scene in (initial,source):
        bpy.data.scenes.remove(scene)
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type=="VIEW_3D":
                space=area.spaces.active
                space.clip_end=2500
                space.overlay.show_overlays=False
                space.shading.color_type="MATERIAL"
                space.shading.show_cavity=True
                space.shading.cavity_type="BOTH"
                space.region_3d.view_perspective="CAMERA"
    bpy.data.texts.new("Read me · Meridian concept layouts").write(
        "Opens on Foundry, refined around its ventral flight deck and external lander cradles. "
        "The Foundry timeline shows the 24 m starboard release of Lander 04. "
        "Switch scenes to compare the earlier Causeway and Trestle concepts. "
        "Choose the System fit view layer for the arranged reservations from meridian-volumes.blend. "
        "That layer opens with a partial jacket cutaway. The omitted jacket sectors are available in the Outliner. "
        "Named cameras include Exterior, Profile, System arrangements and Working bay. "
        "Both installed radiator planforms and the full set of reserves are present in all three layouts. "
        "Each approach was ray checked against its built exterior. Centre of mass, radiator deployment, "
        "thermal and radiation performance need a follow-up once an arrangement is selected. "
        "The landing craft are placeholders within their allocated cradles. Geometry is in concept form."
    )
    bpy.data.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE/"meridian-layouts.blend"),compress=True)


if __name__=="__main__":
    main()
