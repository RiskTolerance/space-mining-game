"""Three tug silhouettes for the concept round.

Each is built at the origin in its own collection, nose +Y, the thrust axis
along Y through the loaded hold. Shared brief (mining-ships-and-flight.md,
core-loop.md §3): two forward seats over the tool end, a 150 kW beam director,
two arms, a hold of about 110 m³ on the thrust axis, about 50 m³ of hydrolox,
one 150 kN engine (or a symmetric pair), RCS on nose and tail outriggers,
radiators edge-on to the work face, a dorsal grapple fixture and docking port.
"""

exec(open("/Users/isaac/Projects/Mine/space-sim/assets/concepts/blockout.py").read())

TUGS = ("Tug1_Yoke", "Tug2_Hammerhead", "Tug3_Crab")


def yoke():
    """Forklift: two deep tines straddle the hold bay; tanks and engines in a heavy aft body; cab on the bridge."""
    use_collection(TUGS[0])
    for sx in (1, -1):
        # Tines: deep box girders, bay walls inside, nose chamfered underneath.
        tine = [(-1.0, -1.7), (8.2, -1.7), (9.4, -0.4), (9.4, 1.7), (-1.0, 1.7)]
        prism(f"Tine{sx:+d}", tine, "x", 2.3 * sx, 3.5 * sx, "Hull", bevel=0.1)
        span(f"Band{sx:+d}", (2.25 if sx > 0 else -3.55, 6.6, 1.68), (3.55 if sx > 0 else -2.25, 7.3, 1.76), "Accent", 0)
        # LH2 tanks outboard of the aft body, radiator fins on top of them.
        tank(f"LH2{sx:+d}", 1.05, 7.0, (4.65 * sx, -4.2, 0.0))
        for y in (-6.6, -4.2, -1.8):
            strut(f"TankStrap{sx:+d}{y}", (3.6 * sx, y, 0), (4.0 * sx, y, 0), 0.5, "Panel")
        panel(f"Radiator{sx:+d}", (4.65 * sx, -4.2, 2.25), (sx, 0, 0), (0, 0, 1), 6.2, 2.4)
        # Twin engines, symmetric about the hold.
        cyl(f"EngineMount{sx:+d}", 0.7, 0.4, (1.7 * sx, -7.7, 0), mat="Panel", verts=16)
        bell(f"Engine{sx:+d}", 0.34, 0.85, 1.9, (1.7 * sx, -7.9, 0))
        # Nose quads on outriggers, so their aft jets pass outboard of the tanks.
        strut(f"NoseBoom{sx:+d}", (3.5 * sx, 7.6, 0.3), (5.9 * sx, 7.6, 0.3), 0.22, "Panel")
        rcs(f"RCSNose{sx:+d}", (5.9 * sx, 7.6, 0.3), (sx, 0, 0))
        rcs(f"RCSTail{sx:+d}", (5.7 * sx, -6.5, 0), (sx, 0, 0))
        # Arms at the tine tips, reaching ahead of the bay mouth.
        arm(f"Arm{sx:+d}", [(2.9 * sx, 9.2, 1.4), (2.6 * sx, 11.4, 2.3), (1.5 * sx, 12.8, 0.8)], [0.22, 0.18])
    # Keel under the bay; aft body holds LOX, fuel cells and battery.
    span("Keel", (-2.3, -1.0, -1.7), (2.3, 8.2, -1.4), "Panel", 0.03)
    span("AftBody", (-3.6, -7.5, -1.9), (3.6, -1.0, 1.7), "Hull", 0.12)
    # A bridge across the tines lifts the cab, so the crew see over the tines to the face.
    span("Bridge", (-3.5, -3.6, 1.5), (3.5, -1.0, 2.9), "Hull", 0.1)
    cab = [(-3.0, 2.9), (-0.6, 2.9), (0.9, 3.7), (0.6, 5.1), (-0.6, 5.5), (-3.0, 5.5)]
    prism("Cab", cab, "x", -2.4, 2.4, "Hull", bevel=0.1)
    windows("Win_Chin", cab[1], cab[2], 2.1)
    windows("Win_Front", cab[2], cab[3], 2.1)
    windows("Win_Roof", cab[3], cab[4], 1.6)
    for sx in (1, -1):
        side_window(f"Win_Side{sx:+d}", 2.4 * sx, -0.7, 4.2, 1.2, 1.0)
    cyl("DockPort", 0.75, 0.45, (0, -1.7, 5.72), axis=(0, 0, 1), mat="Panel", verts=24)
    box("Grapple", (0.6, 0.5, 0.3), (0, -3.3, 3.05), "Dark", bevel=0.03)
    # Beam director on a mast at the starboard tine tip, above the arm; floods and lidar on the port one.
    cyl("LaserBase", 0.42, 0.35, (2.9, 8.4, 1.87), axis=(0, 0, 1), mat="Panel", verts=16)
    rod("LaserMast", (2.9, 8.4, 2.0), (2.9, 8.4, 3.1), 0.16, "Panel")
    sphere("LaserHead", 0.5, (2.9, 8.4, 3.45), "Panel", seg=24)
    cyl("LaserBarrel", 0.2, 0.9, (2.9, 8.95, 3.45), mat="Dark", verts=16)
    box("Floods", (1.2, 0.5, 0.5), (-2.9, 8.6, 1.95), "Dark", bevel=0.03)
    panel("FloodLamp", (-2.9, 8.86, 1.95), (0, 1, 0), (0, 0, 1), 1.0, 0.34, 0.02, "Lamp")
    ice_block("Block", (0, 4.6, -0.3))
    figure("Crew", (2.95, -2.3, 2.9))


def hammerhead():
    """Wide crossbar at the nose carrying the arms, floods and nose RCS; slim body behind."""
    use_collection(TUGS[1])
    span("Hold", (-2.4, -2.0, -2.4), (2.4, 4.0, 2.4), "Hull", 0.14)
    panel("HoldMouth", (0, 4.03, -0.2), (0, 1, 0), (0, 0, 1), 4.0, 3.8, 0.05, "Dark")
    for y in (-0.2, 1.8):
        span(f"Rib{y}", (-2.52, y - 0.15, -2.52), (2.52, y + 0.15, 2.52), "Panel", 0.03)
    span("NoseBand", (-2.46, 3.3, -2.46), (2.46, 3.75, 2.46), "Accent", 0)
    cab = [(1.5, 2.4), (4.4, 2.4), (7.2, 3.7), (6.7, 4.6), (4.8, 5.2), (1.5, 5.2)]
    prism("Cab", cab, "x", -1.9, 1.9, "Hull", bevel=0.1)
    windows("Win_Chin", cab[1], cab[2], 1.6)
    windows("Win_Front", cab[2], cab[3], 1.6)
    windows("Win_Roof", cab[3], cab[4], 1.2)
    for sx in (1, -1):
        side_window(f"Win_Side{sx:+d}", 1.9 * sx, 5.4, 4.0, 1.2, 0.8)
    # The hammer: a beam on posts behind the cab, radiator blades behind it, tall pods at the ends.
    span("Hammer", (-7.0, 0.0, 3.3), (7.0, 1.4, 3.9), "Hull", 0.06)
    for sx in (1, -1):
        for x in (1.0, 2.1):
            strut(f"HammerPost{sx:+d}{x}", (x * sx, 0.7, 2.4), (x * sx, 0.7, 3.3), 0.3, "Panel")
        panel(f"RadBlade{sx:+d}", (4.3 * sx, -1.5, 3.6), (0, 0, 1), (0, 1, 0), 3.8, 3.0)
        span(f"Pod{sx:+d}", (6.2 * sx if sx > 0 else -7.6, -0.4, 2.3), (7.6 if sx > 0 else -6.2, 1.8, 4.8), "Hull", 0.1)
        panel(f"PodLamp{sx:+d}", (6.9 * sx, 1.83, 3.55), (0, 1, 0), (0, 0, 1), 1.0, 0.5, 0.02, "Lamp")
        rcs(f"RCSNose{sx:+d}", (7.6 * sx, 0.7, 3.55), (sx, 0, 0))
        arm(f"Arm{sx:+d}", [(6.9 * sx, 1.0, 2.3), (5.6 * sx, 6.4, 1.3), (1.95 * sx, 10.0, 0.2)], [0.24, 0.19])
        # LH2 tanks side by side behind the hold.
        tank(f"LH2{sx:+d}", 1.3, 4.8, (1.35 * sx, -4.6, 0))
        for sz in (1, -1):
            strut(f"Longeron{sx:+d}{sz:+d}", (2.2 * sx, -2.0, 2.2 * sz), (1.1 * sx, -9.5, 1.1 * sz), 0.2, "Panel")
        strut(f"TailBoom{sx:+d}", (0.9 * sx, -9.4, 0), (3.2 * sx, -8.8, 0), 0.22, "Panel")
        rcs(f"RCSTail{sx:+d}", (3.2 * sx, -8.8, 0), (sx, 0, 0))
    sphere("LOX", 1.5, (0, -8.0, 0), "Hull")
    cyl("ThrustPlate", 1.7, 0.3, (0, -9.6, 0), mat="Panel", verts=8)
    bell("Engine", 0.42, 1.0, 2.2, (0, -9.8, 0))
    # Beam director on the hold's lower lip, clear of a block in the mouth.
    cyl("LaserBase", 0.38, 0.4, (0, 4.2, -2.6), axis=(0, 0, 1), mat="Panel", verts=16)
    sphere("LaserHead", 0.48, (0, 4.5, -3.05), "Panel", seg=24)
    cyl("LaserBarrel", 0.19, 0.9, (0, 5.05, -3.05), mat="Dark", verts=16)
    cyl("DockPort", 0.75, 0.45, (0, 3.0, 5.42), axis=(0, 0, 1), mat="Panel", verts=24)
    box("Grapple", (0.7, 0.7, 0.3), (0, -1.3, 2.55), "Dark", bevel=0.03)
    ice_block("Block", (0, 10.2, 0))
    figure("Crew", (1.4, -0.8, 2.4))


def crab():
    """Squat drum hold with a low cab on its brow and four claws that hug a block to the mouth."""
    use_collection(TUGS[2])
    cyl("Hold", 2.9, 6.0, (0, 1.5, 0), mat="Hull", verts=32)
    cyl("Collar", 3.15, 0.5, (0, 4.5, 0), mat="Panel", verts=32)
    cyl("Mouth", 2.55, 0.06, (0, 4.77, 0), mat="Dark", verts=32)
    cyl("NoseBand", 2.93, 0.35, (0, 3.7, 0), mat="Accent", verts=32)
    cyl("Aft", 1.4, 4.5, (0, -3.75, 0), mat="Panel", r2=2.9, verts=8)
    # A faceted visor cab, forward and high enough to see the lower claws and the block.
    bubble("Cab", (2.2, 2.3, 1.45), (0, 4.7, 3.9), (0, 5.1, 3.9), (0, 0.8, -0.6), seg=12, smooth=False)
    # Four claws from the collar; tips close on the block's long edges.
    for sx in (1, -1):
        for sz in (1, -1):
            s = (2.12 * sx, 4.6, 2.12 * sz)
            e = (3.9 * sx, 7.6, 3.7 * sz)
            w = (2.25 * sx, 10.6, 1.75 * sz)
            t = (1.6 * sx, 9.7, 1.18 * sz)
            arm(f"Claw{sx:+d}{sz:+d}", [s, e, w, t], [0.42, 0.34, 0.24], grip=0.45)
        # LH2 spheres at the hips; carapace radiators over the back.
        for sz in (1, -1):
            sphere(f"LH2{sx:+d}{sz:+d}", 1.3, (2.2 * sx, -3.8, 2.2 * sz), "Hull")
        n = (0.423 * sx, 0, 0.906)
        panel(f"Carapace{sx:+d}", (1.65 * sx, -2.6, 4.0), n, (0, 1, 0), 3.2, 6.0)
        strut(f"NoseBoom{sx:+d}", (3.1 * sx, 4.5, 0), (4.2 * sx, 4.5, 0), 0.22, "Panel")
        rcs(f"RCSNose{sx:+d}", (4.2 * sx, 4.5, 0), (sx, 0, 0))
        strut(f"TailBoom{sx:+d}", (1.2 * sx, -5.6, 0), (3.6 * sx, -5.6, 0), 0.22, "Panel")
        rcs(f"RCSTail{sx:+d}", (3.6 * sx, -5.6, 0), (sx, 0, 0))
    strut("Spine", (0, -5.6, 4.55), (0, 0.6, 4.55), 0.3, "Panel")
    for y in (-4.5, -1.0):
        strut(f"Post{y}", (0, y, 2.5 if y > -1.6 else 1.9), (0, y, 4.55), 0.22, "Panel")
    cyl("ThrustPlate", 1.5, 0.3, (0, -6.1, 0), mat="Panel", verts=8)
    bell("Engine", 0.42, 1.0, 2.2, (0, -6.3, 0))
    # Beam director on the lower lip, firing under a held block.
    cyl("LaserBase", 0.4, 0.45, (0, 4.6, -3.1), axis=(0, 0, 1), mat="Panel", verts=16)
    sphere("LaserHead", 0.48, (0, 4.85, -3.55), "Panel", seg=24)
    cyl("LaserBarrel", 0.19, 0.9, (0, 5.4, -3.55), mat="Dark", verts=16)
    for sx in (1, -1):
        panel(f"Lamp{sx:+d}", (2.85 * sx, 4.77, 0.9), (0, 1, 0), (0, 0, 1), 0.3, 0.5, 0.02, "Lamp")
    cyl("DockPort", 0.75, 0.45, (0, 4.2, 5.4), axis=(0, 0, 1), mat="Panel", verts=24)
    box("Grapple", (0.7, 0.7, 0.3), (0, -1.0, 4.85), "Dark", bevel=0.03)
    ice_block("Block", (0, 9.7, 0))
    figure("Crew", (0.0, 0.9, 2.9))


def build_all():
    yoke()
    hammerhead()
    crab()
    stage()
    print({c: len(bpy.data.collections[c].objects) for c in TUGS})
