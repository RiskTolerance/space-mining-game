"""Build the three tug studies in metres with +Y forward and +Z up.

Blender --background --factory-startup --python-exit-code 1 --python build.py -- /tmp/render-folder
Omit the render folder to save the editable scenes without rendering.
"""

from contextlib import contextmanager
from math import cos, pi, sin
from pathlib import Path
import sys

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent))
import blockout as geo

geo.PALETTE.update({
    "Ceramic": ("#D6D6CB", 0.37, 0.18),
    "Cream": ("#F1EDE0", 0.43, 0.08),
    "Backing": ("#202B34", 0.46, 0.35),
    "Gasket": ("#101C24", 0.38, 0.1),
    "Deck": ("#4E666D", 0.78, 0.0),
    "Slate": ("#718891", 0.53, 0.32),
    "Livery": ("#EF5B27", 0.42, 0.13),
    "Titanium": ("#8D7459", 0.35, 0.67),
    "Windscreen": ("#2C657C", 0.13, 0.0),
    "Cool": ("#9DDFD8", 0.38, 0.0),
    "Hot": ("#FFD9A2", 0.38, 0.0),
    "Text": ("#C5DCDA", 0.55, 0.0),
    "Ice": ("#608491", 0.61, 0.0),
    "Hull ceramic": ("#E2DFD6", 0.44, 0.09),
    "Hull graphite": ("#30373C", 0.5, 0.35),
    "Radiator ceramic": ("#C9CCCA", 0.55, 0.08),
    "Woven footplate": ("#55636A", 0.76, 0.20),
    "Cabin liner": ("#B7B9B1", 0.64, 0.03),
    "Plinth enamel": ("#6B787C", 0.61, 0.22),
    "Screen face": ("#101C23", 0.32, 0.13),
    "Safety yellow": ("#FFC20F", 0.48, 0.05),
    "Ice cut": ("#83A6B1", 0.54, 0.0),
})


@contextmanager
def in_group(group):
    previous = geo._collection
    geo._collection = group
    try:
        yield
    finally:
        geo._collection = previous


def collection(scene, name):
    group = bpy.data.collections.new(name)
    scene.collection.children.link(group)
    return group


def panel_mesh(name, points, mat, thickness=0.08, bevel=0.025):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], [tuple(range(len(points)))])
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    geo._collection.objects.link(obj)
    obj.data.materials.append(geo.material(mat))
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
    x = centre
    c = chamfer
    return [(x - half + c, y, floor), (x + half - c, y, floor),
            (x + half, y, floor + c), (x + half, y, roof - c),
            (x + half - c, y, roof), (x - half + c, y, roof),
            (x - half, y, roof - c), (x - half, y, floor + c)]


def fairing(name, profiles, mat="Ceramic"):
    rings = [section(*profile) for profile in profiles]
    faces = [tuple(reversed(range(8)))]
    for j in range(len(rings) - 1):
        for i in range(8):
            k = (i + 1) % 8
            faces.append((8*j+i, 8*j+k, 8*(j+1)+k, 8*(j+1)+i))
    faces.append(tuple(range(8*(len(rings)-1), 8*len(rings))))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([p for ring in rings for p in ring], [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    geo._collection.objects.link(obj)
    obj.data.materials.append(geo.material(mat))
    edge = obj.modifiers.new("Edge radius", "BEVEL")
    edge.width = 0.075
    edge.segments = 3
    edge.harden_normals = True
    return obj


def bar(name, a, b, width, mat):
    return geo.strut(name, a, b, width, mat)


def emittance(name, strength):
    shader = next(n for n in geo.material(name).node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Emission Color"].default_value = shader.inputs["Base Color"].default_value
    shader.inputs["Emission Strength"].default_value = strength


def finish_material(name, grain, roughness_range, relief):
    material = geo.material(name)
    nodes = material.node_tree.nodes
    links = material.node_tree.links
    shader = next(node for node in nodes if node.type == "BSDF_PRINCIPLED")
    noise = nodes.new("ShaderNodeTexNoise")
    noise.location = (-560,100)
    noise.inputs["Scale"].default_value = grain
    noise.inputs["Detail"].default_value = 2.0
    coords = nodes.new("ShaderNodeNewGeometry")
    coords.location = (-790,100)
    links.new(coords.outputs["Position"], noise.inputs["Vector"])
    roughness = nodes.new("ShaderNodeMapRange")
    roughness.location = (-304,211)
    roughness.inputs["To Min"].default_value, roughness.inputs["To Max"].default_value = roughness_range
    links.new(noise.outputs["Fac"], roughness.inputs["Value"])
    links.new(roughness.outputs[0], shader.inputs["Roughness"])
    bump = nodes.new("ShaderNodeBump")
    bump.location = (-304,-89)
    bump.inputs["Distance"].default_value = relief
    bump.inputs["Strength"].default_value = .22
    links.new(noise.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], shader.inputs["Normal"])


def label(name, body, location, size=0.16, rotation=(0, 0, 0), mat="Text"):
    data = bpy.data.curves.new(name, "FONT")
    data.body = body
    data.align_x = "CENTER"
    data.size = size
    obj = bpy.data.objects.new(name, data)
    geo._collection.objects.link(obj)
    obj.location = location
    obj.rotation_euler = rotation
    obj.data.materials.append(geo.material(mat))
    return obj


def anchor(scene, name, loc, size=0.27):
    obj = bpy.data.objects.new(name, None)
    scene.collection.objects.link(obj)
    obj.location = loc
    obj.empty_display_type = "PLAIN_AXES"
    obj.empty_display_size = size
    obj.hide_set(True)
    return obj


def hatch(y, x, floor, half, mat="Backing"):
    gap = 0.79
    thickness = half - gap
    for side in [-1, 1]:
        zx = x + side * (gap + thickness/2)
        geo.box("Hatch jamb", (thickness, 0.22, 2.49), (zx, y, floor+1.245), mat, bevel=0.08)
        geo.box("Seal rail", (0.052, 0.23, 2.19), (x+side*gap, y-0.01, floor+1.1), "Livery", bevel=0.02)
    geo.box("Pressure hatch lintel", (1.62, 0.25, 0.31), (x, y, floor+2.32), mat, bevel=0.06)
    geo.box("Pressure hatch threshold", (1.6, 0.23, 0.055), (x, y, floor+0.045), "Slate", bevel=0.02)
    label("Pressure section", "PRESSURE SEAL", (x, y-0.129, floor+2.29), 0.12, (pi/2, 0, 0))


def station(x, y, floor, side, title, modules, upper=1.68):
    face = x - side * 0.29
    geo.box(title + " · enclosure", (0.56, 1.47, upper), (x, y, floor+upper/2), "Backing", bevel=0.06)
    geo.box(title + " · field panel", (0.05, 1.34, 0.83), (face, y, floor+1.03), "Slate", bevel=0.015)
    face -= side * 0.037
    geo.box(title + " · meter", (0.057, 0.77, 0.28), (face, y+0.14, floor+1.24), "Gasket", bevel=0.015)
    geo.box(title + " · meter trace", (0.019, 0.57, 0.034), (face-side*.033, y+0.14, floor+1.26), "Cool", bevel=0.005)
    for i in range(modules):
        geo.box(title + " · control", (0.09, 0.13, 0.14), (face, y-0.45+i*0.22, floor+0.9),
                "Hot" if i == 0 else "Ceramic", bevel=0.02)
    # Large deck-facing identifiers remain legible in the cutaway.
    label(title + " · station tag", title, (x, y, floor+upper+0.012), 0.19,
          (0, 0, pi/2 if side == -1 else -pi/2))
    geo.rod(title + " · grab rail", (face-side*.11, y-.64, floor+.61),
            (face-side*.11, y+.64, floor+.61), .032, "Livery")


def seat(x, y, floor, title, detailed=False):
    geo.box(title + " pedestal", (.52, .54, .47), (x, y, floor+.235), "Backing", bevel=.06)
    geo.box(title + " cushion", (.65, .67, .15), (x, y, floor+.51), "Slate", bevel=.07)
    geo.box(title + " seat back", (.64, .13, .79), (x, y-.30, floor+.86), "Backing", bevel=.07)
    geo.box(title + " head rest", (.32, .13, .27), (x, y-.31, floor+1.38), "Slate", bevel=.054)
    if detailed:
        sidecar_console(x,y,floor,title)
        return
    # Low coaming and a sloped screen preserve the near-field window.
    geo.box(title + " console base", (1.20, .27, .75), (x, y+.86, floor+.40), "Backing", bevel=.07)
    geo.box(title + " console bezel", (1.18, .40, .092), (x, y+.75, floor+.83), "Gasket",
            rot=(.38, 0, 0), bevel=.035)
    for dx in (-.32, .23):
        geo.box(title + " live surface", (.42, .26, .022), (x+dx, y+.748, floor+.89), "Slate",
                rot=(.38, 0, 0), bevel=.015)
        geo.box(title + " screen trace", (.31, .023, .012), (x+dx, y+.758, floor+.912), "Cool",
                bevel=.003)
    label(title + " console label", title, (x, y+.60, floor+.882), .084, (.38, 0, 0))


def pressure_shell(groups, profiles, rake, open_lower_deck, hull_material="Cream"):
    rings = [section(*p) for p in profiles]
    front = rings[-1]
    centre = (profiles[-1][3]+profiles[-1][4])*0.5
    front[:] = [(x, y+rake*(centre-z), z) for x, y, z in front]
    last = len(rings)-2
    for j, (a, b) in enumerate(zip(rings, rings[1:])):
        for i in range(8):
            if i == 0 and open_lower_deck:
                continue
            k = (i+1) % 8
            glazed = j == last and i in {2, 3, 5, 6}
            if glazed:
                group = groups["Glazing"]
            elif i in {2, 3, 4, 5, 6}:
                group = groups["Near wall"] if i in {2, 3} else groups["Roof"] if i in {4, 5} else groups["Shell"]
            else:
                group = groups["Shell"]
            material = "Windscreen" if glazed else "Backing" if i in {0, 1, 7} else hull_material
            with in_group(group):
                panel_mesh("Canopy side pane" if glazed else "Pressure skin", [a[i], a[k], b[k], b[i]],
                           material, thickness=.043 if glazed else .14, bevel=0 if glazed else .03)
        if j == last:
            with in_group(groups["Canopy frame"]):
                for i in (2, 3, 4, 5, 6, 7):
                    bar("Canopy sill" if i in (2, 7) else "Glazing spar", a[i], b[i], .092,
                        "Cream" if i in (2, 7) else "Gasket")
    back = rings[0]
    with in_group(groups["Shell"]):
        panel_mesh("Aft pressure bulkhead", back, "Ceramic", .17)
    # The cockpit has a split forward windscreen, and no opaque cap behind it.
    with in_group(groups["Glazing"]):
        for i in (0, 1, 7):
            k = (i+1) % 8
            panel_mesh("Lower windscreen", [front[i], front[k], (
                front[k][0], front[k][1]-.012, front[k][2]+.11),
                (front[i][0], front[i][1]-.012, front[i][2]+.11)], "Gasket", 0.05)
        panel_mesh("Forward windscreen", front, "Windscreen", .05, 0)
    with in_group(groups["Canopy frame"]):
        for i in range(8):
            bar("Windscreen frame", front[i], front[(i+1)%8], .13, "Gasket")
        bottom = Vector(front[0]).lerp(Vector(front[1]), .5)
        top = Vector(front[4]).lerp(Vector(front[5]), .5)
        bar("Windscreen centre mullion", bottom, top, .10, "Gasket")


def deck(x, y0, y1, floor, width, opening=None):
    if opening:
        # An open ladder well leaves a continuous port-side walking route.
        ox, oy, ow, ol = opening
        x0, x1 = x-width/2, x+width/2
        pieces = [(x0, ox-ow/2, y0, y1), (ox+ow/2, x1, y0, y1),
                  (ox-ow/2, ox+ow/2, y0, oy-ol/2), (ox-ow/2, ox+ow/2, oy+ol/2, y1)]
    else:
        pieces = [(x-width/2, x+width/2, y0, y1)]
    for left, right, aft, fore in pieces:
        geo.span("Non-slip deck", (left, aft, floor-.13), (right, fore, floor), "Deck", .025)
    for side in [-1, 1]:
        geo.box("Floor guide", (.031, y1-y0-.23, .007), (x+side*.65, (y0+y1)/2, floor+.009),
                "Cool", bevel=0)


def space(scene, g, spec):
    x, floor, aft, fore, half = spec["cabin"]
    detailed = spec.get("detailed",False)
    pressure_shell(g, spec["profiles"], spec["rake"], "opening" in spec,
                   "Hull ceramic" if detailed else "Cream")
    # Separate the physical rooms so the crew can isolate pressure faults.
    with in_group(g["Interior"]):
        joint = spec["profiles"][-2][0]
        deck(x, aft+.17, joint, floor, half*2-.38, spec.get("opening"))
        wing = spec["profiles"][-1][2]-.32
        panel_mesh("Tapered cockpit deck", [(x-half+.19,joint,floor),
                   (x+half-.19,joint,floor),(x+wing,fore-.10,floor),
                   (x-wing,fore-.10,floor)],"Deck",.11)
        for location in spec["bulkheads"]:
            hatch(location, x, floor, half-.16)
        for side in (-1, 1):
            for i in range(4):
                yy = aft+.95+i*(fore-aft-3)/4
                xx = x+side*(half-.19)
                geo.rod("Handrail", (xx, yy-.31, floor+1.78), (xx, yy+.31, floor+1.78), .033, "Livery")
        for title, yy, side, modules in spec["stations"]:
            build_station = sidecar_station if detailed else station
            build_station(x+side*(half-.47), yy, floor, side, title, modules)
        for side, title in [(-1, "PILOT"), (1, "CUTTER")]:
            seat(x+side*.95, spec["seat"], floor, title, detailed)
    with in_group(g["Cutaway guides"]):
        for i, (title, yy, _, _) in enumerate(spec["stations"], 1):
            geo.box(f"{title} · floor locator", (.23, .12, .013), (x, yy, floor+.025), "Livery", bevel=.012)
            label("Route marker", f"{i:02d}", (x, yy+.19, floor+.028), .21)
        geo.figure("Crew scale (1.8 m)", (x+.17, aft+1.05, floor+.02))
    for title, yy, side, _ in spec["stations"]:
        anchor(scene, title.title().replace(" ", "")+"Interact", (x+side*(half-.95), yy, floor+1.22))


def cabin_marking(name, profiles, side):
    y0, x, half, _, roof, chamfer = profiles[-3]
    y1 = profiles[-2][0]
    opening = x+side*(half+.018)
    y = y0+(y1-y0)*.60
    z = roof-chamfer-.36
    geo.box("Cabin registration plate", (.052,2.38,.41), (opening,y,z), "Backing", bevel=.06)
    label("Fleet registration", "EEV MERIDIAN", (opening+side*.031,y,z-.074), .17,
          (pi/2,0,side*pi/2))
    offset = opening+side*.035
    geo.box("Crew rescue locator", (.05,.34,.41), (offset,y-1.04,z), "Livery", bevel=.034)
    label(name+" hull identification", name.upper(), (opening+side*.036,y+.02,z-.52), .22,
          (pi/2,0,side*pi/2),"Backing")


def belly_hatch(x, y, z):
    geo.cyl("Meridian docking flange", .74, .14, (x, y, z), (0, 0, 1), "Backing", verts=12, bevel=.04)
    geo.ring("Dock alignment collar", .59, .046, (x, y, z+.086), mat="Livery", seg=24)
    geo.cyl("Dock pressure door", .49, .06, (x, y, z+.094), (0, 0, 1), "Ceramic", verts=12)


def integrated_thruster(x, y, z, side):
    # The inserts are on the skin, with no projecting pods or nozzle clusters.
    geo.prism("Recessed control bank", [(y-1.05,z-.28),(y+.98,z-.20),(y+1.05,z+.25),(y-.83,z+.28)],
              "x", x-.039, x+.039, "Gasket", bevel=.025)
    for offset in (-.52, .04, .60):
        geo.box("Bank throat lip", (.026,.34,.10), (x+side*.043,y+offset,z-.02), "Titanium", bevel=.019)


def engine(x, y, z):
    geo.lathe("Recessed vectoring nozzle", [(0,-.48),(.42,-.48),(.43,-.30),(.71,.18),(.84,.35),
                (.93,.35),(.96,.21),(.81,-.31),(.65,-.52)], (x,y,z), (0,-1,0), "Backing", seg=12)
    geo.ring("Nozzle heat shield", .88, .08, (x,y-.34,z), (0,1,0), "Titanium", seg=24)
    geo.cyl("Nozzle throat", .39, .04, (x,y+.465,z), (0,1,0), "Gasket", verts=16)


def radiator(x, y, z, length, width, material="Ceramic"):
    geo.box("Radiator panel", (width,length,.115), (x,y,z), material, bevel=.048)
    for i in range(6):
        xx = x + (i-2.5)*width/7
        geo.box("Radiator channel", (.034,length-.20,.026), (xx,y,z+.067), "Slate", bevel=.012)


def optic(x, y, z):
    geo.cyl("Cutting head collar", .37, .26, (x,y,z), (0,1,0), "Backing", verts=12, bevel=.055)
    geo.ring("Optics seal", .24, .05, (x,y+.155,z), (0,1,0), "Livery", seg=24)
    geo.cyl("Output glass", .21, .05, (x,y+.14,z), (0,1,0), "Slate", verts=24)


def rock(loc, angle=0):
    origin = Vector(loc)
    # Same stock test block on each craft, with chamfered and broken corners.
    rim = [(-1.48,-1.16),(-1.02,-1.95),(.94,-1.97),(1.46,-1.34),
           (1.51,1.31),(.74,1.96),(-.92,1.91),(-1.48,1.30)]
    points = []
    for layer, z in enumerate((-1.02,-.58,.68,1.07)):
        scales = (.87, 1.0, 1.0, .78)
        for i, (x, y) in enumerate(rim):
            u, v = x*scales[layer], y*scales[layer]
            points.append(origin+Vector((u*cos(angle)-v*sin(angle),u*sin(angle)+v*cos(angle),
                                         z+.10*sin(i*1.7+layer))))
    faces = [tuple(reversed(range(8))), tuple(range(24,32))]
    for j in range(3):
        for i in range(8):
            a, b, c, d = 8*j+i,8*j+(i+1)%8,8*(j+1)+(i+1)%8,8*(j+1)+i
            faces.extend([(a,b,c),(a,c,d)])
    mesh = bpy.data.meshes.new("Rough ice block")
    mesh.from_pydata(points, [], faces)
    mesh.update()
    obj = bpy.data.objects.new("Stock ice block · 25 t", mesh)
    geo._collection.objects.link(obj)
    obj.data.materials.append(geo.material("Ice"))
    return obj


def hold_down_band(block, y):
    half_width = .055
    vertices = [vert.co for vert in block.data.vertices]
    points = [(-2.16,-1.10),(2.16,-1.10)]
    # The taut upper profile follows the envelope across the strip's full width.
    for triangle in block.data.loop_triangles:
        face = [vertices[i] for i in triangle.vertices]
        for left,right in zip(face,face[1:]+face[:1]):
            a,b = sorted((left,right),key=lambda point: point.y)
            for plane in (y-half_width,y+half_width):
                if a.y < plane < b.y:
                    point = a.lerp(b,(plane-a.y)/(b.y-a.y))
                    points.append((point.x*1.022,point.z+.067))
    points += [(p.x*1.022,p.z+.067) for p in vertices if abs(p.y-y) <= half_width]

    profile = []
    for x, z in sorted(set(points)):
        while len(profile) >= 2:
            ax, az = profile[-2]
            bx, bz = profile[-1]
            if (bx-ax)*(z-bz) < (bz-az)*(x-bx):
                break
            profile.pop()
        profile.append((x,z))

    for (x0,z0), (x1,z1) in zip(profile,profile[1:]):
        panel_mesh("Secured hold-down band",[(x0,y-half_width,z0),(x1,y-half_width,z1),
                   (x1,y+half_width,z1),(x0,y+half_width,z0)],"Livery",.024,.008)
    x, z = max(profile,key=lambda point: point[1])
    geo.box("Band tensioner",(.22,.15,.066),(x,y,z+.031),"Cream",bevel=.024)


def slipway(scene, g):
    with in_group(g["Structure"]):
        fairing("Low uninterrupted keel", [
            (-11.8,0,2.95,-2.24,1.65,.62),(-9.0,0,3.54,-2.45,1.71,.71),
            (-6.5,0,3.33,-2.43,-.43,.39),(-1.58,0,3.23,-2.43,-.73,.31),
            (1.28,0,3.23,-1.48,-.78,.31),
            (8.8,0,2.44,-1.33,-.85,.22),(12.86,0,1.42,-1.06,-.80,.09)], "Ceramic")
        geo.box("Centreline cargo pallet", (5.24,8.21,.23),(0,-2.65,-.38),"Backing",bevel=.13)
        for side in (-1,1):
            x = side*2.98
            fairing("Pallet sill", [(-7.65,x,.49,-.66,.10,.18),(-5.65,x,.59,-.66,.22,.23),
                    (.7,x,.52,-.66,.13,.17),(2.3,x,.35,-.67,-.12,.13)], "Backing")
            geo.box("Cargo alignment stripe", (.19,7.35,.064),(side*2.60,-2.81,-.223),"Livery",bevel=.027)
            for y in (-5.78,-2.83,.22):
                geo.box("Linear cargo latch",(.54,.49,.32),(side*2.43,y,-.19),"Ceramic",bevel=.07)
            engine(side*1.52,-11.63,.94)
            radiator(side*2.57,-8.97,1.78,2.48,1.24)
            integrated_thruster(side*3.52,-8.7,.38,side)
            integrated_thruster(side*2.45,7.75,-.86,side)
        fairing("Centreline winch fairing",[(-8.9,0,1.52,-.05,1.74,.42),(-7.5,0,1.2,-.04,1.55,.38),
                                          (-6.72,0,.65,-.08,.75,.25)],"Backing")
        geo.cyl("Capture winch aperture",.28,.16,(0,-6.74,.61),(0,1,0),"Livery",verts=16)
        optic(0,12.68,-.54)
        label("Pallet boundary legend","PALLET  /  01",(0,1.09,-.252),.26)
    with in_group(g["Roof"]):
        belly_hatch(0,2.77,2.18)
    with in_group(g["Payload"]):
        rock((0,-1.65,1.50), pi/2)
        geo.rod("Retrieval tether", (0,-6.64,.61),(0,-3.13,1.07),.033,"Hot")
        geo.box("Rock anchor puck",(.35,.16,.34),(0,-3.13,1.07),"Livery",bevel=.08)
    with in_group(g["Tank envelopes"]):
        for x in (-1.86,1.86):
            geo.tank("Liquid hydrogen",.90,7.45,(x,-5.69,-1.42),mat="Slate")
        geo.tank("Liquid oxygen",.93,5.55,(0,-6.59,-1.42),mat="Titanium")
    anchor(scene,"Capture",(0,-6.64,.61))
    anchor(scene,"Drive",(0,-11.98,.94))
    anchor(scene,"Laser",(0,12.86,-.54))
    anchor(scene,"Dock",(0,2.77,2.32))


def sidecar_console(x, y, floor, title):
    tilt = .39
    pivot_y, pivot_z = y+.80, floor+.79
    rot = (tilt,0,0)

    def surface_at(dx, dy, height):
        return (x+dx,pivot_y+cos(tilt)*dy-sin(tilt)*height,
                pivot_z+sin(tilt)*dy+cos(tilt)*height)

    geo.box(title+" console pedestal",(.94,.32,.71),(x,y+.91,floor+.38),"Hull graphite",bevel=.076)
    geo.box(title+" instrument coaming",(1.28,.49,.126),surface_at(0,0,0),"Gasket",rot=rot,bevel=.061)
    channels = [("RELATIVE SPEED","0.12 m/s"),("APPROACH","13.0 m")] if title == "PILOT" else [
        ("DECK CAMERA","STOW 02"),("CUTTER RANGE","13.0 m")]
    for dx,(caption,number) in zip((-.29,.29),channels):
        geo.box(caption+" display",(.50,.32,.018),surface_at(dx,.023,.076),"Screen face",rot=rot,bevel=.012)
        label(caption+" legend",caption,surface_at(dx,.10,.092),.040,rot)
        label(caption+" readout",number,surface_at(dx,-.005,.092),.064,rot)
        for i in range(4):
            geo.box("MFD softkey",(.050,.025,.017),surface_at(dx+(i-1.5)*.096,-.169,.077),
                    "Plinth enamel",rot=rot,bevel=.005)
    control_x = x+(.49 if title == "PILOT" else -.49)
    geo.cyl(title+" hand controller",.053,.17,(control_x,y+.36,floor+.75),(0,0,1),"Hull graphite",verts=12)
    geo.box(title+" hand controller grip",(.12,.12,.061),(control_x,y+.36,floor+.84),"Gasket",bevel=.024)


def sidecar_station(x, y, floor, side, title, modules):
    rot = (pi/2,0,-side*pi/2)
    face = x-side*.314
    geo.box(title+" equipment rack",(.58,1.63,1.73),(x,y,floor+.865),"Hull graphite",bevel=.055)
    geo.box(title+" exchange panel",(.051,1.42,1.20),(face,y,floor+.924),"Plinth enamel",bevel=.046)
    geo.box(title+" ID plate",(.049,1.15,.19),(face-side*.029,y,floor+1.55),"Hull ceramic",bevel=.016)
    label(title+" face label",title,(face-side*.057,y,floor+1.512),.115,rot,"Hull graphite")
    label(title+" top label",title,(x,y,floor+1.744),.20,(0,0,-side*pi/2))
    panel = face-side*.042

    if title == "OPTICS":
        for yy in (y-.42,y,y+.42):
            geo.box("Optics cartridge bay",(.10,.32,.55),(panel,yy,floor+.98),"Gasket",bevel=.029)
            geo.box("Slide release tab",(.10,.21,.062),(panel-side*.073,yy,floor+1.13),
                    "Livery" if yy == y else "Slate",bevel=.016)
    elif title == "BUS":
        for row, suffix in enumerate("AB"):
            z = floor+.80+row*.28
            geo.box("Bus "+suffix+" breaker recess",(.10,1.16,.21),(panel,y,z),"Gasket",bevel=.022)
            for i in range(modules):
                geo.box("Circuit breaker toggle",(.07,.12,.094),(panel-side*.064,y+(i-2)*.197,z),
                        "Hull ceramic",bevel=.016)
            label("Bus circuit ID",suffix,(panel-side*.062,y-.49,z-.034),.065,rot)
    elif title == "COOLANT":
        for yy in (y-.35,y+.35):
            geo.cyl("Coolant pump service cap",.20,.126,(panel,yy,floor+.95),(1,0,0),"Titanium",
                    verts=12,bevel=.035)
            geo.ring("Pump isolation grip",.139,.026,(panel-side*.089,yy,floor+.95),(1,0,0),"Livery",
                     seg=20)
            geo.rod("Pump return line",(panel,yy,floor+.72),(panel,yy,floor+.37),.053,"Slate")
    else:
        geo.box("Zone pressure readout",(.064,.91,.25),(panel,y,floor+1.17),"Screen face",bevel=.021)
        label("Cabin pressure indicator","CABIN  72 kPa",(panel-side*.037,y,floor+1.14),.081,rot)
        for yy in (y-.38,y,y+.38):
            geo.cyl("Isolation valve",.104,.08,(panel,yy,floor+.77),(1,0,0),"Gasket",verts=12)
            geo.box("Isolation valve handle",(.069,.154,.045),(panel-side*.071,yy,floor+.77),
                    "Safety yellow",bevel=.014)
    geo.rod(title+" maintenance handrail",(panel-side*.088,y-.59,floor+.51),
            (panel-side*.088,y+.59,floor+.51),.032,"Livery")


def sidecar_cabin_details(g, spec):
    x,floor,_,_,_ = spec["cabin"]
    for side, group in [(-1,"Shell"),(1,"Near wall")]:
        outer = x+side*2.34
        rot = (pi/2,0,side*pi/2)
        with in_group(g[group]):
            # Paneled abrasion strips protect the pressure hull from cargo and berth guides.
            for a,b in [(-4.96,-1.11),(-1.07,2.30),(2.34,4.91)]:
                geo.box("Pressure shell rub strip",(.08,b-a,.32),(outer,(a+b)/2,.24),
                        "Hull graphite",bevel=.05)
            label("Tug fleet number","01",(outer+side*.015,2.02,1.00),.87,rot,"Hull graphite")
            label("Fleet registration","EEV MERIDIAN",(outer+side*.014,-.33,1.46),.23,rot,"Hull graphite")
            label("Cabin module","CREW PRESSURE MODULE",(outer+side*.014,-.33,1.10),.135,rot,"Hull graphite")
            geo.box("Dock rescue marker",(.048,.83,.32),(outer,-4.52,1.86),"Livery",bevel=.03)
            label("Crew rescue direction","RESCUE ↑",(outer+side*.029,-4.52,1.814),.128,rot,"Hull graphite")
            inner = x+side*2.06
            for a,b in [(-6.86,-3.10),(-2.79,2.20),(2.55,5.13)]:
                geo.box("Replaceable cabin side liner",(.12,b-a,1.63),(inner,(a+b)/2,floor+1.17),
                        "Cabin liner",bevel=.075)
                geo.rod("Liner service conduit",(inner-side*.087,a+.11,floor+2.02),
                        (inner-side*.087,b-.11,floor+2.02),.042,"Hull graphite")
    with in_group(g["Roof"]):
        geo.box("Roof docking hardpoint", (2.09,2.08,.17), (x,-5.78,3.06), "Hull graphite", bevel=.16)
        belly_hatch(x,-5.78,3.19)
        geo.ring("Interior docking hatch seal",.61,.047,(x,-5.78,2.914),mat="Gasket",seg=24)
        geo.cyl("Interior docking hatch",.58,.085,(x,-5.78,2.912),(0,0,1),"Cabin liner",verts=16)
        for side in (-1,1):
            xx = x+side*.97
            bar("Cabin roof service raceway",(xx,-4.55,3.024),(xx,4.69,3.024),.084,"Hull graphite")
            geo.rod("Berth handrail",(xx,-6.43,3.23),(xx,-5.21,3.23),.038,"Livery")
        for yy in (-6.02,-4.49,-1.16,1.13,4.21):
            for side in (-1,1):
                xx = x+side*1.46
                geo.box("Ceiling light channel",(.15,1.18,.08),(xx,yy,2.59),"Hull graphite",bevel=.037)
                geo.box("Ceiling light diffuser",(.064,1.06,.022),(xx,yy,2.539),"Hot",bevel=.013)
    with in_group(g["Interior"]):
        for a,b,room in [(-6.87,-3.12,"AIRLOCK"),(-2.77,2.19,"SYSTEMS"),(2.58,5.23,"FLIGHT")]:
            geo.box(room+" replaceable aisle panel",(1.48,b-a,.020),(x,(a+b)/2,floor+.011),
                    "Woven footplate",bevel=.026)
            label(room+" deck legend",room,(x,b-.50,floor+.024),.25,(0,0,pi))
        for y, room in [(2.39,"SYSTEMS"),(-2.94,"AIRLOCK")]:
            geo.box("Hatch label light",(.77,.080,.095),(x,y+.16,floor+2.34),"Hot",bevel=.024)
            label(room+" doorway ID",room,(x,y+.207,floor+2.311),.11,(pi/2,0,pi),"Hull graphite")
            for side in (-1,1):
                xx = x+side*1.35
                geo.box("Hatch service cover",(.87,.046,1.42),(xx,y+.12,floor+1.17),
                        "Plinth enamel",bevel=.09)
                geo.rod("Door pull",(xx,y+.175,floor+1.07),(xx,y+.175,floor+1.40),.036,"Hull graphite")
        geo.box("Aft berth instruction plate",(.96,.041,.37),(x,-7.192,1.59),"Hull graphite",bevel=.054)
        label("Docking hatch direction","DOCK  ↑",(x,-7.165,1.54),.18,(pi/2,0,pi))
        for yy in (-6.54,-6.09):
            geo.box("Suit service locker",(.53,.39,1.54),(x+1.61,yy,floor+.77),"Plinth enamel",bevel=.070)
            geo.rod("Suit locker release",(x+1.31,yy-.12,floor+1.22),(x+1.31,yy+.12,floor+1.22),
                    .024,"Livery")


def flush_control_bank(a, b, z, side):
    left = Vector((a[0],a[1],z))
    right = Vector((b[0],b[1],z))
    along = (right-left).normalized()
    normal = along.cross(Vector((0,0,1)))*side
    pos = (left+right)*.5
    width = (right-left).length
    geo.panel("Skin-mounted vernier bank",pos,normal,(0,0,1),width,.31,.032,"Gasket")
    for dx in (-.30,0,.30):
        geo.panel("Vernier outlet lip",pos+dx*along+normal*.021,normal,(0,0,1),
                  .20,.087,.022,"Titanium")


def sidecar(scene, g):
    with in_group(g["Structure"]):
        fairing("Port pressure hull chine", [
            (-10.6,-3.77,2.26,-1.29,.45,.46),(-7.7,-4.60,2.47,-1.58,-.28,.44),
            (4.62,-4.56,2.31,-1.57,-.28,.43),(7.59,-4.55,1.94,-1.35,-.25,.34),
            (8.92,-4.48,1.40,-1.13,-.25,.30)],"Hull graphite")
        fairing("Common aft thrust frame", [
            (-11.01,0,3.13,-1.50,1.28,.46),(-10.47,0,3.41,-1.60,1.49,.51),
            (-8.92,.10,3.50,-1.66,1.33,.51)],"Hull graphite")
        fairing("Aft power and tank structure", [
            (-11.0,1.92,3.05,-1.62,1.35,.6),(-8.28,2.24,3.54,-1.74,2.46,.71),
            (-5.63,2.17,3.61,-1.73,2.34,.60),(-3.70,1.43,2.22,-1.40,1.03,.55)],"Hull graphite")
        fairing("Aft machinery fairing", [
            (-10.33,2.06,3.03,-.73,1.92,.55),(-8.26,2.17,3.62,-.70,2.55,.63),
            (-6.28,2.21,3.66,-.57,2.53,.61),(-4.28,1.97,2.96,-.55,1.98,.54),
            (-3.74,1.57,2.36,-.54,1.25,.46)],"Hull ceramic")
        fairing("Forward transverse load frame", [
            (3.92,.25,3.66,-1.78,.16,.45),(4.75,.20,3.75,-1.73,.47,.48),
            (6.14,.03,3.44,-1.67,.55,.49),(7.21,-.29,2.75,-1.26,.49,.39),
            (7.83,-.61,2.13,-.99,.36,.31)],"Hull graphite")
        fairing("Forward replaceable bumper", [
            (4.11,.28,3.71,-.69,.25,.38),(4.83,.19,3.80,-.72,.52,.44),
            (6.17,.03,3.44,-.65,.62,.47),(7.25,-.28,2.73,-.51,.53,.36),
            (7.81,-.61,2.13,-.44,.37,.29)],"Hull ceramic")
        geo.box("Fixed cargo deck", (4.98,7.74,.28),(0,.14,-1.38),"Hull graphite",bevel=.13)
        geo.box("Port cargo deck spine", (.36,7.62,.65),(-2.38,.14,-.98),"Hull ceramic",bevel=.12)
        for x in (-1.88,1.88):
            fairing("Cargo load stringer",[(-4.14,x,.34,-1.94,-1.39,.12),
                    (1.34,x,.33,-1.96,-1.42,.11),(4.54,x,.35,-1.79,-1.39,.14)],"Hull graphite")
        for y in (-3.41,-.11,3.48):
            geo.box("Cargo deck bearing", (4.69,.35,.22),(0,y,-1.59),"Plinth enamel",bevel=.092)
        for y, number in [(-1.70,"01"),(1.89,"02")]:
            geo.box("Replaceable landing pad", (4.25,3.18,.062),(0,y,-1.205),"Woven footplate",bevel=.03)
            label("Stow position number", number,(0,y,-1.169),.38)
            for dy in (-1.33,1.33):
                geo.box("Fixed fore-aft chock", (1.23,.23,.20),(0,y+dy,-1.155),"Slate",bevel=.05)
            for dy in (-.70,.70):
                for x in (-2.16,2.16):
                    geo.box("Flush tie-down socket",(.34,.34,.10),(x,y+dy,-1.18),"Titanium",bevel=.042)
                    geo.box("Tie-down socket inset",(.13,.19,.028),(x,y+dy,-1.121),"Gasket",bevel=.018)
        for y in (-3.62,.08,3.88):
            geo.box("Starboard approach marker",(.19,.39,.052),(2.35,y,-1.215),"Livery",bevel=.035)
        for y, z, normal in [(-3.76,.43,(0,1,-.42)),(3.94,-.20,(0,-1,.22))]:
            for x in (.69,2.07):
                geo.panel("Cargo floodlight frame",(x,y,z),normal,(0,0,1),.66,.245,.10,"Hull graphite")
                front = Vector((x,y,z))+Vector(normal).normalized()*.061
                geo.panel("Cargo floodlight window",front,normal,(0,0,1),.55,.12,.032,"Hot")
        label("Open cargo deck stencil","CARGO DECK",(0,3.61,-1.232),.19)
        flush_control_bank((5.797,-7.8),(5.797,-6.4),-1.03,1)
        flush_control_bank((3.903,4.91),(3.546,5.97),-.69,1)
        flush_control_bank((-7.065,-7.28),(-7.049,-5.92),-.93,-1)
        flush_control_bank((-6.884,3.24),(-6.867,4.52),-.93,-1)
        for x in (-2.1,2.1):
            engine(x,-10.94,.14)
        geo.box("Radiator mounting saddle", (3.56,3.48,.18),(2.35,-7.19,2.49),
                "Hull graphite",bevel=.11)
        for x in (1.30,2.35,3.40):
            radiator(x,-7.19,2.62,3.22,.96,"Radiator ceramic")
        label("Drive service legend","HOT EXHAUST",(0,-11.022,.33),.207,(pi/2,0,0),"Hull ceramic")
        for sign in (-1,1):
            geo.box("Thrust frame caution plaque",(.28,.047,.092),(sign*.88,-11.043,.68),
                    "Safety yellow",bevel=.021)
        optic(-4.53,8.54,-.51)
    with in_group(g["Payload"]):
        block = rock((0,-1.70,-.18),pi/2)
        block.data.materials[0] = geo.material("Ice cut")
        for y in (-2.40,-1.00):
            hold_down_band(block,y)
    with in_group(g["Tank envelopes"]):
        for x in (.12,2.57):
            geo.tank("Liquid hydrogen",1.05,5.7,(x,-7.52,.32),mat="Slate")
        geo.tank("Liquid oxygen",.90,5.90,(.31,5.48,-.39),axis=(1,0,0),mat="Titanium")
    anchor(scene,"Capture",(2.45,.14,-.10))
    anchor(scene,"CargoAft",(0,-1.70,-.18))
    anchor(scene,"CargoForward",(0,1.89,-.18))
    anchor(scene,"Drive",(0,-11.29,.14))
    anchor(scene,"Laser",(-4.53,8.72,-.51))
    anchor(scene,"Dock",(-4.58,-5.78,3.33))


def keel(scene, g):
    with in_group(g["Structure"]):
        for side in (-1,1):
            x = side*4.46
            fairing("Swept drive sponson", [
                (-10.05,side*4.21,1.19,-2.93,.82,.55),(-7.46,side*4.59,1.48,-3.14,1.34,.69),
                (-3.0,x,1.64,-3.42,1.02,.67),(-.65,side*3.89,1.30,-3.07,1.16,.66),
                (2.25,side*2.93,.73,-2.47,.81,.57)],"Ceramic")
            fairing("Sponson chine", [(-9.1,x,1.23,-3.02,-2.42,.25),(-3.22,x,1.56,-3.49,-2.49,.33),
                                    (.77,side*3.5,.91,-2.67,-2.07,.25)],"Backing")
            engine(side*4.21,-9.96,-1.37)
            radiator(side*4.68,-5.18,1.224,3.78,1.55)
            integrated_thruster(side*5.98,-6.7,-.70,side)
            integrated_thruster(side*5.82,-2.6,-.57,side)
        fairing("Transverse load frame", [
            (-5.04,0,3.38,-.13,.98,.46),(-2.64,0,5.52,-.51,.98,.58),
            (.7,0,4.73,-.54,.98,.52),(2.46,0,3.23,-.61,.94,.54)],"Backing")
        # The pads dock directly to anchor shoes. The cargo stays outside.
        for y in (-4.76,-.64):
            for x in (-1.45,1.45):
                geo.cyl("Recessed cargo coupling", .45,.32,(x,y,-.34),(0,0,1),"Livery",verts=12,bevel=.045)
                geo.cyl("Coupling socket", .262,.061,(x,y,-.51),(0,0,1),"Gasket",verts=12,bevel=.015)
        optic(0,8.82,.62)
    with in_group(g["Roof"]):
        belly_hatch(0,-3.98,4.10)
    lower_floor = -1.72
    with in_group(g["Shell"]):
        fairing("Ventral forward pressure blister", [
            (1.62,0,2.02,-1.90,-1.60,.10),(2.36,0,2.51,-2.01,-1.51,.21),
            (5.87,0,2.52,-1.98,-1.50,.23),(7.58,0,1.91,-1.92,-1.56,.11)],"Backing")
        geo.box("Forward lower room port liner",(.13,4.87,2.63),(-2.15,4.45,-.36),"Slate",bevel=.09)
        geo.box("Lower forward bulkhead",(4.30,.14,2.78),(0,7.10,-.34),"Backing",bevel=.07)
        geo.box("Lower aft bulkhead",(4.30,.14,2.78),(0,1.96,-.34),"Backing",bevel=.07)
    with in_group(g["Near wall"]):
        geo.box("Forward lower room starboard liner",(.13,4.87,2.63),(2.15,4.45,-.36),"Slate",bevel=.09)
    with in_group(g["Interior"]):
        deck(0,2.04,7.06,lower_floor,4.18)
        station(-1.71,5.88,lower_floor,-1,"PRESSURE",5)
        station(1.71,5.92,lower_floor,1,"CLAMPS",4)
        for x in (.91,1.83):
            geo.rod("Ladder rail",(x,4.55,lower_floor+.11),(x,4.55,1.92),.045,"Livery")
        for i in range(11):
            z = lower_floor+.22+i*.285
            geo.rod("Ladder rung",(.91,4.55,z),(1.83,4.55,z),.036,"Slate")
        hatch(5.01,0,lower_floor,2.10)
    with in_group(g["Cutaway guides"]):
        label("Lower deck station number","04",(-.75,5.55,lower_floor+.024),.27)
        geo.figure("Lower deck crew scale",(-.27,4.33,lower_floor+.02))
    with in_group(g["Payload"]):
        rock((0,-2.60,-1.68))
        geo.box("Detachable mating shoe",(.86,1.30,.224),(0,-2.58,-.62),"Livery",bevel=.10)
        geo.box("Central capture plate",(1.24,1.60,.20),(0,-2.58,-.40),"Backing",bevel=.12)
    with in_group(g["Tank envelopes"]):
        for x in (-4.46,4.46):
            geo.tank("Liquid hydrogen",1.02,5.95,(x,-5.36,-.44),mat="Slate")
        geo.tank("Liquid oxygen",.71,9.21,(0,.24,.235),axis=(1,0,0),mat="Titanium")
    anchor(scene,"PressureInteract",(-1.16,5.88,lower_floor+1.23))
    anchor(scene,"Capture",(0,-2.58,-.51))
    anchor(scene,"Drive",(0,-10.33,-1.37))
    anchor(scene,"Laser",(0,9.01,.62))
    anchor(scene,"Dock",(0,-3.98,4.24))


SPECS = {
    "Slipway": {
        "shape":slipway, "cabin":(0,-.69,1.87,12.04,2.34), "seat":9.85, "bulkheads":[5.18],
        "profiles":[(1.79,0,2.09,-.85,1.84,.28),(2.58,0,2.36,-.88,2.18,.28),
                    (9.05,0,2.36,-.88,2.18,.28),(12.10,0,1.67,-.76,1.54,.36)],
        "rake":.49,
        "stations":[("OPTICS",8.32,1,4),("BUS",6.72,-1,4),("COOLANT",3.44,-1,4),("PRESSURE",2.76,1,3)],
        "hero":((27,17,21),(0,-.5,.0)), "cut":((17,2,28),(0,5.42,.12),17.5),
        "capture_camera": ((0,1.60,1.94),(0,-3.84,.76)),
    },
    "Sidecar": {
        "shape":sidecar, "detailed":True, "cabin":(-4.58,-.11,-7.15,8.17,2.12),
        "seat":6.12, "bulkheads":[2.39,-2.94],
        "profiles":[(-7.31,-4.58,2.16,-.32,2.83,.38),(-5.32,-4.58,2.25,-.33,3.00,.41),
                    (5.25,-4.58,2.25,-.30,3.00,.34),(8.42,-4.55,1.74,-.27,1.94,.29)],
        "rake":.28,
        "stations":[("OPTICS",4.04,1,4),("BUS",.06,1,5),("COOLANT",-1.26,-1,4),("PRESSURE",-5.51,-1,3)],
        "hero":((29,20,26),(-.7,-.8,.0)), "cut":((9,-1,35),(-3.06,.57,.24),19.8),
        "capture_camera": ((2.24,-3.72,1.28),(0,.14,-.48)),
    },
    "Keel": {
        "shape":keel, "cabin":(0,1.12,-5.12,8.35,2.56), "seat":6.11, "bulkheads":[.52],
        "profiles":[(-5.27,0,2.33,.87,3.89,.32),(-4.08,0,2.57,.94,4.10,.39),
                    (5.43,0,2.57,.94,4.10,.36),(8.69,0,2.17,.91,3.32,.47)],
        "rake":-.29,
        "opening":(1.34,3.91,1.28,1.67),
        "stations":[("OPTICS",4.61,-1,4),("BUS",2.19,-1,5),("COOLANT",-3.48,-1,4)],
        "hero":((25,9,-21),(0,-.5,.3)), "cut":((26,4,24),(.36,2,.28),17.5),
        "capture_camera": ((1.78,.27,-.62),(0,-3.1,-1.83)),
    },
}


def light(scene, name, kind, loc, target, energy, colour, size=1.0):
    data = bpy.data.lights.new(name, kind)
    data.energy = energy
    data.color = colour
    if kind == "AREA":
        data.shape = "DISK"
        data.size = size
    elif kind == "SUN":
        data.angle = .009
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    geo.look(obj, loc, target)
    return obj


def camera(scene, name, eye, target, lens=42, ortho=None):
    data = bpy.data.cameras.new(name)
    data.lens = lens
    data.clip_start = .04
    data.clip_end = 500
    if ortho:
        data.type = "ORTHO"
        data.ortho_scale = ortho
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    geo.look(obj, eye, target)
    return obj


def sightline(scene, cam, target, glass):
    """Verify the centre line to a work marker with the cab and console present."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    direction = (Vector(target)-cam.location).normalized()
    pos = cam.location
    distance = (Vector(target)-pos).length
    for _ in range(12):
        hit, at, _, _, obj, _ = scene.ray_cast(depsgraph, pos, direction, distance=distance)
        if not hit:
            return True
        if obj.name not in glass.objects:
            print(f"Blocked at {obj.name}, {tuple(round(v, 2) for v in at)}")
            return False
        pos = at + direction*.004
        distance = (Vector(target)-pos).length
    return False


def check_service_aisle(scene, x, floor):
    graph = bpy.context.evaluated_depsgraph_get()
    for offset in (-.55,0,.55):
        for height in (.38,1.72):
            start = Vector((x+offset,5.29,floor+height))
            hit, _, _, _, obj, _ = scene.ray_cast(graph,start,Vector((0,-1,0)),distance=11.86)
            assert not hit, f"Service aisle obstructed by {obj.name if obj else 'unknown geometry'}"
    print("Clear service aisle from cockpit to aft pressure station")


def build(name, spec, preview_dir):
    scene = bpy.data.scenes.new(name)
    bpy.context.window.scene = scene
    scene.unit_settings.system = "METRIC"
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 22
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 7
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.world = bpy.data.worlds.new(name + " studio")
    scene.world.use_nodes = True
    world = next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND")
    world.inputs["Color"].default_value = (.21,.26,.35,1)
    world.inputs["Strength"].default_value = .39
    g = {key: collection(scene,key) for key in ["Structure","Shell","Near wall","Roof","Glazing","Canopy frame",
                            "Interior","Payload","Tank envelopes","Cutaway guides","Sightline test","Side approach test"]}
    spec["shape"](scene,g)
    space(scene,g,spec)
    if name == "Sidecar":
        sidecar_cabin_details(g,spec)
    else:
        for side, group in [(-1,"Shell"),(1,"Near wall")]:
            with in_group(g[group]):
                cabin_marking(name,spec["profiles"],side)
    x,floor,aft,fore,_ = spec["cabin"]
    sun = light(scene,"Hard key","SUN",(14,9,18),(0,0,-.6),2.65,(1,.94,.87))
    studio = [
        light(scene,"Soft studio bounce","AREA",(-14,5,-7),(0,0,.5),4900,(.50,.69,1),17),
        light(scene,"Studio edge","AREA",(-6,-12,8),(0,0,0),4800,(.66,.83,1),10),
    ]
    for y in (aft+1, (aft+fore)/2, fore-3.8):
        light(scene,"Cabin practical","AREA",(x,y,floor+2.32),(x,y,floor),85,(.72,.91,1),1.25)
    light(scene,"Console wash","AREA",(x,spec["seat"]-.63,floor+2.03),(x,spec["seat"]+.9,floor+.7),
          45,(.88,.96,1),1.15)
    if name == "Keel":
        light(scene,"Lower deck practical","AREA",(0,4.3,.71),(0,4.4,-1.6),100,(.72,.91,1),1.3)
    main = camera(scene,"Exterior",*spec["hero"],ortho=28)
    cut = camera(scene,"Cutaway",spec["cut"][0],spec["cut"][1],ortho=spec["cut"][2])
    camera(scene,"Cargo camera",*spec["capture_camera"],lens=16)
    test_y = spec["seat"] + 13
    view_target = (x,test_y,floor+.53)
    eye_z = floor+1.51
    aim = (x,test_y,floor-1.53)
    pilot = camera(scene,"Pilot eye",(x-.95,spec["seat"],eye_z),aim,lens=16)
    cutter = camera(scene,"Cutter eye",(x+.95,spec["seat"],eye_z),aim,lens=16)
    with in_group(g["Sightline test"]):
        rock((x,test_y,floor+.53),.24)
        backdrop = rock((0,0,0),.17)
        backdrop.name = "Nearby belt fragment · scale cue"
        backdrop.location = (x+16,test_y+23,floor-8)
        backdrop.scale = (6.4,5.8,6.1)
        backdrop.data.materials[0] = geo.material("Slate")
    if name == "Sidecar":
        side_target = (6.60,4.82,1.62)
        side_approach = camera(scene,"Cutter side intercept",cutter.location,side_target,lens=17)
        stern = camera(scene,"Aft quarter",(24,-24,15),(-.8,-1.8,.13),ortho=25)
        service = camera(scene,"Maintenance aisle",(x+.07,5.18,floor+1.61),(x-.08,-4.5,floor+1.13),lens=17)
        with in_group(g["Side approach test"]):
            rock(side_target,.24)
    # Ignore the work marker itself during the centre ray test.
    for group in ("Sightline test","Side approach test","Cutaway guides","Tank envelopes"):
        g[group].hide_viewport = True
        g[group].hide_render = True
    bpy.context.view_layer.update()
    for cam in [pilot,cutter]:
        assert sightline(scene,cam,view_target,g["Glazing"]), f"{name}: {cam.name} has an obstructed centre"
        print(f"Sightline clear: {name} from {cam.name}")
    if name == "Sidecar":
        check_service_aisle(scene,x,floor)
        for dy,dz in [(0,0),(-1.65,-.56),(1.65,-.56),(-1.65,.56),(1.65,.56)]:
            approach_point = (side_target[0],side_target[1]+dy,side_target[2]+dz)
            assert sightline(scene,side_approach,approach_point,g["Glazing"]), "Sidecar intercept sightline blocked"
        print("Sightline clear: Sidecar from cutter through starboard glazing")
    if preview_dir:
        def render(cam, suffix, size):
            scene.camera = cam
            geo.render(str(preview_dir / f"{name.lower()}-{suffix}.png"),size)
        hero_size = (1440,900) if name == "Sidecar" else (1120,700)
        render(main,"exterior",hero_size)
        if name == "Sidecar":
            render(stern,"aft",(1120,700))
            render(service,"aisle",(1012,625))
        cut_groups = ["Roof","Near wall","Glazing","Canopy frame"]
        for key in cut_groups:
            g[key].hide_render = True
        g["Cutaway guides"].hide_render = False
        render(cut,"cutaway",(1320,850) if name == "Sidecar" else (1120,720))
        for key in cut_groups:
            g[key].hide_render = False
        g["Cutaway guides"].hide_render = True
        g["Sightline test"].hide_render = False
        geo.look(sun,(-5,-13,15),(0,0,0))
        if name == "Sidecar":
            for fixture in studio:
                fixture.hide_render = True
        for cam, key in [(pilot,"pilot"),(cutter,"cutter")]:
            render(cam,key,(784,460))
        g["Sightline test"].hide_render = True
        if name == "Sidecar":
            g["Side approach test"].hide_render = False
            render(side_approach,"intercept",(784,460))
            g["Side approach test"].hide_render = True
            for fixture in studio:
                fixture.hide_render = False
        geo.look(sun,(14,9,18),(0,0,-.6))
    scene.camera = main
    scene.render.resolution_x, scene.render.resolution_y = 1120, 700
    scene.render.filepath = "//"
    return scene


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    initial = bpy.context.scene
    args = sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    preview_dir = Path(args[0]).resolve() if args else None
    render_only = args[1] if len(args) > 1 else None
    if render_only and render_only not in SPECS:
        raise ValueError(f"Unknown concept: {render_only}")
    for mat, strength in [("Cool",1.1),("Hot",1.0),("Text",.32)]:
        emittance(mat,strength)
    for mat, grain, spread, relief in [
        ("Hull ceramic",42,(.36,.56),.003),
        ("Hull graphite",56,(.43,.65),.004),
        ("Woven footplate",87,(.55,.87),.006),
        ("Ice cut",14,(.34,.64),.026),
    ]:
        finish_material(mat,grain,spread,relief)
    glass = geo.material("Windscreen")
    graph = glass.node_tree
    surface = next(n for n in graph.nodes if n.type == "OUTPUT_MATERIAL").inputs["Surface"]
    base = next(n for n in graph.nodes if n.type == "BSDF_PRINCIPLED")
    base.inputs["Metallic"].default_value = .40
    clear = graph.nodes.new("ShaderNodeBsdfTransparent")
    clear.inputs[0].default_value = (.86,.92,.95,1)
    mix = graph.nodes.new("ShaderNodeMixShader")
    mix.inputs[0].default_value = .95
    graph.links.new(base.outputs["BSDF"],mix.inputs[1])
    graph.links.new(clear.outputs[0],mix.inputs[2])
    graph.links.new(mix.outputs[0],surface)
    for name,spec in SPECS.items():
        build(name,spec,preview_dir if not render_only or render_only == name else None)
    bpy.context.window.scene = bpy.data.scenes["Sidecar"]
    bpy.data.scenes.remove(initial)
    bpy.data.texts.new("About these studies").write(
        "Slipway, Sidecar and Keel are separate scenes. Each has a pilot eye, cutter eye, "
        "cargo camera and cutaway camera.\n\n"
        "For a cutaway, hide Roof, Near wall, Glazing and Canopy frame, then show Cutaway guides. "
        "Tank envelopes and the seat sightline targets are hidden by default.\n\n"
        "Sidecar has a fixed open deck with two named stow positions. "
        "Its block shows the secured pose with hold-down bands. The Maintenance aisle camera "
        "faces aft from the flight compartment through both pressure hatches.\n\n"
        "Geometry is in metres with +Y forward and +Z up. The other blocks show capture poses. "
        "Cargo motion and crew traversal are represented by static geometry.\n"
    )
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            area.spaces.active.shading.type = "MATERIAL" if not bpy.app.background else "SOLID"
            area.spaces.active.shading.color_type = "MATERIAL"
            area.spaces.active.region_3d.view_perspective = "CAMERA"
            area.spaces.active.clip_end = 500
            area.spaces.active.overlay.show_overlays = False
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE/"tug-layouts.blend"),compress=True)


if __name__ == "__main__":
    main()
