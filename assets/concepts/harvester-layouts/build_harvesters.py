"""Build three Meridian harvesters in metres, with each tool end toward +Y.

Blender --background --factory-startup --python-exit-code 1 --python build_harvesters.py -- /tmp/harvesters
Omit the output directory to save the editable scenes without rendering.
"""

from math import copysign, cos, pi, radians, sin, tan
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "tug-layouts"))
import build as style
from build import anchor, camera, fairing, geo, in_group, label, light, panel_mesh, radiator

geo.PALETTE.update({
    "Bag fabric": ("#D1C9B7", .84, .0),
    "Bag seam": ("#8D8C83", .81, .02),
    "Bag webbing": ("#616C6E", .79, .03),
    "Collector tread": ("#454D4D", .88, .05),
    "Work light": ("#FFF1D8", .27, .0),
    "Bucket steel": ("#687378", .69, .51),
})

PICKUP_FRAME = 1
TRANSFER_FRAME = 32
RETURN_FRAME = 64


def closed_mesh(name, vertices, faces, material, smooth=False):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    volume = bm.calc_volume()
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    geo._collection.objects.link(obj)
    obj.data.materials.append(geo.material(material))
    if smooth:
        for face in mesh.polygons:
            face.use_smooth = len(face.vertices) == 4
    return obj, volume


def cloth_bag(name, groups, centre, shape, rings, roundness, fold_axis, fold_sign):
    """Fit three different sewn profiles to the same enclosed 30 m³."""
    sides = 32
    raw = []
    for k, (z, girth) in enumerate(rings):
        for j in range(sides):
            angle = 2*pi*j/sides
            wave = 1 + .012*sin(4*angle+k*.83) + .006*cos(9*angle-k*.48)
            x = copysign(abs(cos(angle))**roundness, cos(angle))
            y = copysign(abs(sin(angle))**roundness, sin(angle))
            raw.append(Vector((x*girth*wave*shape[0]/2, y*girth*wave*shape[1]/2, z*shape[2])))
    faces = [tuple(reversed(range(sides)))]
    for row in range(len(rings)-1):
        for j in range(sides):
            a = row*sides+j
            b = row*sides+(j+1)%sides
            faces.append((a,b,b+sides,a+sides))
    faces.append(tuple(range(sides*(len(rings)-1),sides*len(rings))))
    with in_group(groups["Loaded bag"]):
        full, volume = closed_mesh(name+" · filled fabric",raw,faces,"Bag fabric",True)
        scale = (30/volume)**(1/3)
        origin = Vector(centre)
        for vertex in full.data.vertices:
            vertex.co = origin + vertex.co*scale
        # Two tension loops follow seams all the way over the bag.
        seam_stations = (4,12)
        for index in seam_stations:
            opposite = (sides-index) % sides
            ids = [k*sides+index for k in range(len(rings))]
            ids += [k*sides+opposite for k in reversed(range(len(rings)))]
            for a,b in zip(ids,ids[1:]+ids[:1]):
                p = origin+raw[a]*scale*1.016
                q = origin+raw[b]*scale*1.016
                geo.rod("Load webbing",p,q,.039,"Bag webbing",verts=8)
        for row in (1,len(rings)-2):
            for j in range(sides):
                p = origin+raw[row*sides+j]*scale*1.005
                q = origin+raw[row*sides+(j+1)%sides]*scale*1.005
                geo.rod("Fabric seam",p,q,.014,"Bag seam",verts=6)

    limit = fold_sign*max(fold_sign*p[fold_axis] for p in raw)*scale
    folded = []
    for index, p in enumerate(raw):
        q = p*scale
        q[fold_axis] = limit+(q[fold_axis]-limit)*.13+.022*sin(index*.91)
        folded.append(origin+q)
    with in_group(groups["Empty bag"]):
        closed_mesh(name+" · folded fabric",folded,faces,"Bag fabric",True)

    bm = bmesh.new()
    bm.from_mesh(full.data)
    actual = bm.calc_volume()
    bm.free()
    assert abs(actual-30) < .01, f"{name}: bag volume {actual:.3f} m³"
    print(f"{name}: {actual:.2f} m³ bag, loaded bounds {tuple(round(scale*n,2) for n in shape)} m")
    full["Filled volume (m³)"] = round(actual,2)


def bag_release(x, y, z):
    """Keep the same exposed refinery grapple interface on each machine."""
    geo.box("Bag transfer latch base",(1.40,.54,.117),(x,y,z),"Hull graphite",bevel=.075)
    for side in (-1,1):
        xx = x+side*.48
        geo.box("Release handhold shoe",(.23,.34,.14),(xx,y,z+.10),"Livery",bevel=.06)
        geo.rod("Bag release handle",(xx,y-.13,z+.18),(xx,y+.13,z+.18),.041,"Livery")
    label("Bag transfer marking","BAG RELEASE",(x,y-.070,z+.066),.126,mat="Hull ceramic")


def nozzle(x, y, z):
    geo.lathe("Recessed maneuvering bell",[(.14,-.095),(.16,-.05),(.285,.15),(.32,.18),(.33,.16),
              (.31,-.04),(.23,-.115)],(x,y,z),(0,-1,0),"Hull graphite",seg=20)
    geo.ring("Bell rim",.315,.027,(x,y-.175,z),(0,1,0),"Titanium",seg=20)
    geo.cyl("Bell throat",.142,.027,(x,y+.086,z),(0,1,0),"Gasket",verts=16)


def light_strip(loc, direction, size):
    point = Vector(loc)
    normal = Vector(direction).normalized()
    geo.panel("Recessed work light frame",point,normal,(0,0,1),size,.184,.105,"Gasket")
    geo.panel("Work light lens",point+normal*.061,normal,(0,0,1),size-.085,.091,.031,"Work light")


def stencil(side, x, y, z):
    rot = (pi/2,0,side*pi/2)
    label("Fleet registration","EEV MERIDIAN",(x,y,z),.135,rot,"Hull graphite")
    label("Harvester identifier","H01",(x,y,z-.32),.355,rot,"Hull graphite")


def parent_at_origin(obj, anchor_obj):
    obj.parent = anchor_obj
    obj.matrix_parent_inverse = Matrix.Translation(-anchor_obj.location)


def skimmer(scene, groups):
    with in_group(groups["Structure"]):
        fairing("Collector chassis",[(-3.92,0,2.15,-.81,.66,.37),(-2.91,0,2.49,-.88,.58,.43),
                (.39,0,2.48,-.87,.49,.40),(1.35,0,2.41,-.88,.12,.28),
                (2.50,0,1.93,-.90,-.48,.18)],"Hull graphite")
        for sign in (-1,1):
            x = sign*2.21
            fairing("Armoured collector cheek",[(-3.44,x,.42,-.45,.86,.29),(-2.66,x,.57,-.45,.92,.34),
                    (.51,x,.58,-.56,.83,.33),(2.53,sign*2.05,.47,-.58,.34,.28),
                    (3.15,sign*1.80,.33,-.73,-.11,.24)],"Hull ceramic")
            nozzle(sign*1.61,-3.89,-.12)
            radiator(x,-.99,.939,2.54,.60,"Radiator ceramic")
            light_strip((sign*1.65,2.94,-.09),(0,1,-.47),.57)
            geo.box("Cushioned collar stop",(.18,2.85,.30),(sign*1.72,-.97,.53),"Plinth enamel",bevel=.055)
        stencil(1,2.804,-1.84,.515)
        stencil(-1,-2.804,-1.84,.515)
        bag_release(0,-3.50,.71)
        geo.box("Bag landing pad",(3.16,3.49,.094),(0,-1.13,.584),"Plinth enamel",bevel=.047)
        geo.box("Belt throat upper housing",(2.74,.32,.20),(0,1.05,.57),"Hull graphite",bevel=.075)
    with in_group(groups["Pickup"]):
        panel_mesh("Inclined belt bed",[(-1.75,3.88,-.79),(1.75,3.88,-.79),
                   (1.36,1.17,.28),(-1.36,1.17,.28)],"Collector tread",.16,.06)
        for i in range(7):
            t = i/7
            y = 3.74+(1.26-3.74)*t
            z = -.79+(3.88-y)*1.07/2.71+.099
            geo.box("Belt cleat",(3.33-.60*t,.105,.067),(0,y,z),"Plinth enamel",bevel=.023)
        geo.box("Replaceable pickup shoe",(3.72,.27,.18),(0,3.86,-.84),"Titanium",bevel=.065)
        for sign in (-1,1):
            geo.box("Shoe lift point",(.24,.29,.065),(sign*1.62,3.75,-.72),"Livery",bevel=.028)
            panel_mesh("Belt side guard",[(sign*1.79,3.83,-.84),(sign*1.37,1.10,.21),
                       (sign*1.43,1.10,.52),(sign*1.83,3.80,-.58)],"Hull graphite",.12,.038)
    centre = (0,-1.13,1.77)
    cloth_bag("Skimmer",groups,centre,(3.96,4.30,2.38),
              [(-.50,.78),(-.43,.90),(-.27,.98),(.10,1),(.29,.96),(.45,.84),(.50,.70)],.43,2,-1)
    anchor(scene,"Bag grapple",(0,-3.5,.96))
    anchor(scene,"Pickup datum",(0,3.98,-.82))


def gantry(scene, groups):
    with in_group(groups["Structure"]):
        for side in (-1,1):
            x = side*2.88
            fairing("Portal side bus",[(-2.31,x,.50,-1.17,2.52,.32),(-1.66,x,.72,-1.49,2.92,.38),
                   (.98,x,.72,-1.42,2.82,.42),(1.77,x,.51,-1.28,2.17,.31)],"Hull graphite")
            fairing("Portal impact jacket",[(-1.91,x,.54,-.71,2.47,.32),(-1.42,x,.74,-.81,2.87,.39),
                   (.83,x,.74,-.74,2.76,.41),(1.82,x,.48,-.11,2.23,.28)],"Hull ceramic")
            geo.box("Face standoff skid",(.95,2.92,.23),(x,.11,-1.49),"Titanium",bevel=.095)
            geo.box("Standoff replaceable sole",(.64,2.50,.09),(x,.11,-1.645),"Collector tread",bevel=.036)
            nozzle(x,-2.33,1.84)
            light_strip((x,1.73,-.40),(0,1,-.83),.62)
            radiator(x,-.41,2.925,1.75,.57,"Radiator ceramic")
            stencil(side,x+side*.754,-.18,.64)
            geo.box("Sweep pivot mount",(.92,.46,.34),(side*2.47,1.52,-1.22),"Hull graphite",bevel=.099)
        fairing("Overhead carry beam",[(-1.56,0,2.85,2.51,2.94,.15),(-.95,0,2.94,2.60,3.09,.22),
                (-.19,0,2.88,2.61,3.06,.19)],"Hull ceramic")
        geo.box("Lower transfer frame",(4.91,.64,.33),(0,-.84,-1.27),"Hull graphite",bevel=.11)
        for side in (-1,1):
            geo.box("Bag stop",(.27,.67,.64),(side*1.62,-.86,-.97),"Plinth enamel",bevel=.075)
        bag_release(0,-.84,3.13)
        for x in (-1.31,1.31):
            geo.rod("Bag suspension stay",(x,-.84,2.61),(x,-.84,1.79),.066,"Bag webbing")
    with in_group(groups["Pickup"]):
        geo.box("Central receiving throat",(1.78,1.57,.34),(0,1.36,-1.33),"Hull graphite",bevel=.096)
        geo.box("Throat entry wear plate",(1.41,.71,.09),(0,2.09,-1.45),"Titanium",bevel=.045)
        for side in (-1,1):
            x = side*2.20
            geo.cyl("Sweep paddle carrier",.26,.21,(x,1.75,-1.37),(0,0,1),"Plinth enamel",verts=16)
            panel_mesh("Inward sweep paddle",[(x,1.67,-1.48),(side*1.50,2.49,-1.57),
                (side*.80,2.58,-1.56),(side*.68,2.23,-1.54),(side*1.42,2.09,-1.51)],
                "Titanium",.13,.055)
            geo.box("Paddle swept-edge marker",(.26,.085,.030),(side*1.09,2.43,-1.481),"Livery",bevel=.018)
    cloth_bag("Gantry",groups,(0,-.37,.35),(3.16,3.19,3.22),
              [(-.50,.78),(-.43,.88),(-.19,.99),(.13,1),(.31,.97),(.44,.86),(.50,.72)],.60,2,1)
    anchor(scene,"Bag grapple",(0,-.84,3.38))
    anchor(scene,"Pickup datum",(0,2.31,-1.49))


def clamshell(scene, groups):
    with in_group(groups["Structure"]):
        fairing("Vertical collector spine",[(-1.57,0,1.38,-1.92,2.25,.43),(-.91,0,1.90,-2.12,2.63,.59),
                (.52,0,1.94,-2.08,2.70,.55)],"Hull graphite")
        fairing("Lower throat support",[(.38,0,1.69,-2.10,-.47,.38),
                (1.35,0,1.54,-1.86,-.47,.34)],"Hull graphite")
        fairing("Fixed cowl transfer hood",[(-1.10,0,1.46,1.65,2.80,.27),(.63,0,1.99,1.27,2.98,.48),
                (1.42,0,1.91,.92,2.76,.50),(2.47,0,1.71,.88,2.30,.46),
                (3.09,0,1.45,.89,1.72,.29)],"Hull ceramic")
        fairing("Replaceable cowl lip",[(2.69,0,1.49,.72,1.09,.13),
                (3.14,0,1.47,.77,1.12,.115)],"Hull graphite")
        geo.box("Recessed chute back", (2.59,.08,1.45),(0,.53,.22),"Gasket",bevel=.13)
        panel_mesh("Stationary transfer sill",[(-1.15,.55,-.26),(1.15,.55,-.26),
                   (1.29,1.66,-.49),(-1.29,1.66,-.49)],"Bucket steel",.115,.044)
        for side in (-1,1):
            x = side*2.14
            cheek = fairing("Skid and abrasion shell",[(-3.55,side*2.22,.38,-1.94,-.22,.28),
                    (-2.65,side*2.25,.49,-2.03,.43,.37),(-.14,side*2.21,.53,-2.09,.50,.33),
                    (.58,side*2.02,.54,-2.03,.42,.32),(1.52,side*1.88,.39,-1.79,-.04,.30)],"Hull graphite")
            cheek.data.materials.append(geo.material("Hull ceramic"))
            for band in (1,2):
                for face in range(2,7):
                    cheek.data.polygons[1+band*8+face].material_index = 1
            geo.box("Chute cheek wall",(.27,.95,1.37),(side*1.43,1.00,.19),"Hull graphite",bevel=.092)
            nozzle(x,-3.58,-.89)
            stencil(side,side*2.754,-1.34,-.41)
            geo.box("Outboard hinge mount",(.38,.62,.56),(side*1.95,1.50,-.56),"Hull graphite",bevel=.085)
            geo.cyl("Scoop pivot bearing",.32,.19,(side*1.845,1.72,-.55),(1,0,0),
                    "Titanium",verts=24,bevel=.038)
            geo.cyl("Bearing service cover",.234,.075,(side*1.98,1.72,-.55),(1,0,0),
                    "Hull graphite",verts=16,bevel=.04)
            for angle in (pi/4,3*pi/4,5*pi/4,7*pi/4):
                bolt = (side*2.023,1.72+.158*cos(angle),-.55+.158*sin(angle))
                geo.cyl("Bearing cover fixing",.023,.025,bolt,(1,0,0),"Titanium",verts=8)
            geo.box("Face skid sole",(.55,2.60,.105),(x,-.94,-1.990),"Collector tread",bevel=.044)
            light_strip((side*.94,3.171,1.02),(0,1,-.36),.54)
        for x in (-.78,.78):
            radiator(x,.26,3.015,1.22,.86,"Radiator ceramic")
        geo.cyl("Pickup rangefinder bezel",.172,.115,(0,3.133,1.375),(0,1,0),"Hull graphite",verts=16,bevel=.03)
        geo.cyl("Pickup rangefinder face",.088,.023,(0,3.200,1.375),(0,1,0),"Windscreen",verts=16)
        geo.box("Bag throat gasket", (1.12,.211,1.10),(0,-1.60,.44),"Gasket",bevel=.095)
        for x in (-1.44,1.44):
            geo.box("Fixed handover guide",(.22,2.83,.24),(x,-2.795,-1.80),"Plinth enamel",bevel=.065)
            geo.box("Handover lock housing",(.29,.38,.37),(x,-1.77,-1.66),"Hull graphite",bevel=.082)
    pivot = anchor(scene,"Bucket pivot",(0,1.72,-.55))
    with in_group(groups["Pickup"]):
        for start,end in [((1.87,-1.23),(2.64,-1.75)),((2.64,-1.75),(3.94,-2.101))]:
            panel_mesh("Formed bucket liner",[(-1.54,*start),(1.54,*start),(1.54,*end),(-1.54,*end)],
                       "Bucket steel",.12,.038)
        for sign in (-1,1):
            x = sign*1.60
            panel_mesh("Bucket wall",[(x,1.87,-1.26),(x,2.64,-1.77),(x,3.96,-2.132),
                       (x,3.45,-1.73),(x,2.42,-1.10),(x,2.04,-.94)],"Hull graphite",.115,.044)
            geo.rod("Short pivot link",(sign*1.68,1.72,-.55),(sign*1.64,2.05,-1.12),.088,
                    "Titanium",verts=12)
        geo.box("Continuous replaceable wear edge",(3.31,.223,.126),(0,3.94,-2.090),
                "Titanium",bevel=.057)
        for x in (-1.28,-.64,0,.64,1.28):
            geo.cyl("Wear edge fastener",.044,.027,(x,3.908,-2.020),(0,0,1),"Hull graphite",verts=8)
        for xx in (-1.42,1.42):
            geo.box("Scoop corner marker",(.182,.17,.038),(xx,3.785,-2.000),"Livery",bevel=.024)
        for obj in groups["Pickup"].objects:
            parent_at_origin(obj,pivot)
    cloth_bag("Clamshell",groups,(0,-3.08,.32),(3.33,2.79,3.79),
              [(-.50,.59),(-.43,.78),(-.23,.91),(.05,1),(.29,.99),(.43,.82),(.50,.68)],.48,1,1)
    carrier = anchor(scene,"Detachable bag assembly",(0,-3.08,.32))
    with in_group(groups["Bag frame"]):
        for x in (-1.43,1.43):
            geo.box("Bag slide shoe",(.23,2.70,.18),(x,-3.03,-1.57),"Hull graphite",bevel=.057)
            points = [(x,-4.10,-1.61),(x,-4.29,-.78),(x,-4.32,1.27),
                      (x*.80,-4.23,2.05),(x*.58,-3.75,2.33)]
            for a,b in zip(points,points[1:]):
                geo.strut("Bag frame side rib",a,b,.116,"Hull graphite")
        geo.box("Aft bag crossmember",(2.97,.23,.22),(0,-4.19,-1.59),"Hull graphite",bevel=.073)
        geo.box("Transfer handle saddle",(2.18,.34,.16),(0,-3.78,2.302),"Hull graphite",bevel=.061)
        bag_release(0,-3.78,2.405)
        geo.box("Bag-side fill flange",(1.05,.163,1.02),(0,-1.766,.44),
                "Radiator ceramic",bevel=.089)
    for group in ("Loaded bag","Empty bag","Bag frame"):
        for obj in groups[group].objects:
            parent_at_origin(obj,carrier)
    grasp = anchor(scene,"Bag grapple",(0,-3.78,2.64))
    parent_at_origin(grasp,carrier)
    anchor(scene,"Pickup datum",(0,4.02,-2.09))
    return pivot,carrier


def key_bucket_stroke(scene, pivot, samples):
    scene.frame_end = RETURN_FRAME
    poses = [(PICKUP_FRAME,0,"Pickup"),(TRANSFER_FRAME,80,"Transfer"),(RETURN_FRAME,38,"Return")]
    for frame, angle, name in poses:
        scene.timeline_markers.new(name,frame=frame)
        pivot.rotation_euler.x = radians(angle)
        pivot.keyframe_insert(data_path="rotation_euler",index=0,frame=frame)
    with in_group(samples):
        for i,(x,y,z,radius) in enumerate([
            (-.89,2.63,-1.53,.21),(-.48,2.43,-1.41,.22),(-.11,2.60,-1.49,.25),
            (.49,2.67,-1.55,.18),(.83,2.40,-1.41,.19),(.23,2.28,-1.40,.19),(.38,3.00,-1.66,.16)
        ]):
            chip = geo.sphere("Loose ice sample",radius,(x,y,z),"Ice cut",seg=8,
                              scale=(1.20,.73,.8+i*.04))
            parent_at_origin(chip,pivot)
    samples.hide_viewport = samples.hide_render = True
    scene.frame_set(RETURN_FRAME)


CONCEPTS = {
    "Skimmer": (skimmer,(.0,.0,.99),(13,17,8)),
    "Gantry": (gantry,(.0,.0,.60),(10,21,7)),
    "Clamshell": (clamshell,(.0,-.30,.43),(17,13,7)),
}


def build_concept(name, make, target, eye, output):
    scene = bpy.data.scenes.new(name)
    bpy.context.window.scene = scene
    scene.unit_settings.system = "METRIC"
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 28
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.world = bpy.data.worlds.new(name+" environment")
    scene.world.use_nodes = True
    background = next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs["Color"].default_value = (.19,.22,.27,1)
    background.inputs["Strength"].default_value = .43
    compartments = ("Structure","Pickup","Loaded bag","Empty bag")
    if name == "Clamshell":
        compartments += ("Bag frame","Pickup samples")
    groups = {group:style.collection(scene,group) for group in compartments}
    rig = make(scene,groups)
    sun = light(scene,"Hard sun","SUN",(11,6,15),(0,0,0),2.65,(1,.94,.87))
    sun.data.angle = radians(.2)
    fill = [
        light(scene,"Cool edge","AREA",(-7,-7,5),(0,0,1),625,(.67,.80,1),7),
        light(scene,"Pickup bounce","AREA",(4,5,-2),(0,0,-.85),370,(.60,.75,1),5),
    ]
    hero = camera(scene,"Loaded three-quarter",eye,target,ortho=10.8)
    side = camera(scene,"Empty pickup pose",(19,5,3.2),target,ortho=10.8)
    distance = camera(scene,"80 m in belt light",Vector(target)+Vector((.54,.80,.24)).normalized()*80,
                      target,lens=24/(2*tan(radians(30))))
    distance.data.sensor_fit = "VERTICAL"
    distance.data.sensor_height = 24
    if rig:
        pivot, carrier = rig
        stroke = camera(scene,"Bucket stroke",(16,8,4.3),(0,-.34,.37),ortho=10.9)
        handover = camera(scene,"Rear bag handover",(16,-16,7),(0,-.8,.26),ortho=10.2)
        key_bucket_stroke(scene,pivot,groups["Pickup samples"])

    def contents(is_loaded):
        groups["Loaded bag"].hide_viewport = groups["Loaded bag"].hide_render = not is_loaded
        groups["Empty bag"].hide_viewport = groups["Empty bag"].hide_render = is_loaded

    def render(cam, suffix, size):
        scene.camera = cam
        geo.render(str(output/f"{name.lower()}-{suffix}.png"),size)

    contents(True)
    if output:
        render(hero,"loaded",(1440,904) if rig else (1050,660))
        contents(False)
        if rig:
            scene.frame_set(PICKUP_FRAME)
        render(side,"empty",(1050,590))
        if rig:
            groups["Pickup samples"].hide_render = False
            render(stroke,"pickup",(1040,650))
            scene.frame_set(TRANSFER_FRAME)
            render(stroke,"transfer",(1040,650))
            groups["Pickup samples"].hide_render = True
            scene.frame_set(RETURN_FRAME)
        contents(True)
        if rig:
            carrier.location.y -= .89
            render(handover,"handover",(1120,760))
            carrier.location.y += .89
        for lamp in fill:
            lamp.hide_render = True
        geo.look(sun,(9,-7,13),(0,0,0))
        background.inputs["Strength"].default_value = .096
        render(distance,"80m",(960,540))
        for lamp in fill:
            lamp.hide_render = False
        geo.look(sun,(11,6,15),(0,0,0))
        background.inputs["Strength"].default_value = .43
    scene.camera = hero
    scene.render.resolution_x,scene.render.resolution_y = 1050,660
    scene.render.filepath = "//"


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    initial = bpy.context.scene
    args = sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    output = Path(args[0]).resolve() if args else None
    selected = args[1] if len(args) > 1 else None
    if selected and selected not in CONCEPTS:
        raise ValueError(f"Unknown concept: {selected}")
    style.emittance("Work light",5)
    style.finish_material("Hull ceramic",42,(.36,.56),.003)
    style.finish_material("Hull graphite",56,(.43,.65),.004)
    style.finish_material("Bag fabric",81,(.69,.90),.009)
    style.finish_material("Bucket steel",40,(.55,.79),.004)
    for name,(make,target,eye) in CONCEPTS.items():
        build_concept(name,make,target,eye,output if not selected or name == selected else None)
    bpy.context.window.scene = bpy.data.scenes["Clamshell"]
    bpy.data.scenes.remove(initial)
    bpy.data.texts.new("Harvester studies").write(
        "Skimmer, Gantry and Clamshell study three ways to collect ice loosened by a tug. "
        "Each has a 30 m³ filled bag and a folded empty pose. The pickup heads are concept geometry.\n\n"
        "The 80 m camera uses the game's 60 degree vertical field of view. "
        "The comparison sheet switches off the studio lights for that view.\n\n"
        "To inspect an empty pose, show Empty bag and hide Loaded bag.\n\n"
        "Clamshell opens at the Return marker. Scrub the marked timeline to inspect how the "
        "single bucket pivot moves. Pickup samples are optional markers for the stills.\n\n"
        "The Detachable bag assembly controls the bag and its frame. From the Rear bag handover "
        "camera, move that assembly along -Y to see it slide clear of the fixed guides.\n"
    )
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.region_3d.view_perspective = "CAMERA"
            view.overlay.show_overlays = False
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE/"meridian-harvesters.blend"),compress=True)


if __name__ == "__main__":
    main()
