"""Three harvester-drone silhouettes for the concept round.

Brief (systems/harvesters.md): one of eight uncrewed drones from the Meridian.
It scoops ice that a tug's cutter has already broken loose from a face into a
15 t bag (30 m³ of loose ice), flies it to the refinery intake by the bay at
0.25 m/s, and hands the bag over. Loading takes about 30 minutes and unloading
about 15. Bumps harm neither the drone nor the bag. Players mostly see the drones
from a distance, as small craft with a work light.

Tick and Jelly work downward: -Z faces the ice. Horn works forward: +Y faces the ice.
"""

exec(open("/Users/isaac/Projects/Mine/space-sim/assets/concepts/blockout.py").read())

DRONES = ("Drone1_Tick", "Drone2_Jelly", "Drone3_Horn")


def tick():
    """Lands on the face on six legs, digs with a drum under its belly, fills the bag riding on its back."""
    use_collection(DRONES[0])
    hexagon = [(1.3 * math.cos(math.radians(30 + 60 * k)), 1.3 * math.sin(math.radians(30 + 60 * k))) for k in range(6)]
    prism("Body", hexagon, "z", -0.45, 0.45, "Panel", bevel=0.06)
    for k in range(6):
        a = math.radians(60 * k)
        c, s = math.cos(a), math.sin(a)
        hip, knee, foot = (1.1 * c, 1.1 * s, 0.0), (2.6 * c, 2.6 * s, 0.9), (3.5 * c, 3.5 * s, -1.72)
        rod(f"Thigh{k}", hip, knee, 0.17, "Dark")
        rod(f"Shin{k}", knee, foot, 0.14, "Dark")
        sphere(f"Knee{k}", 0.22, knee, "Dark", seg=12)
        cyl(f"Foot{k}", 0.24, 0.08, (foot[0], foot[1], -1.76), axis=(0, 0, 1), mat="Dark", verts=12)
    # The digger: a toothed drum on a short arm, feeding up through the body.
    strut("DiggerArm", (0, 0, -0.45), (0, 0, -0.95), 0.32, "Panel")
    cyl("Digger", 0.42, 1.2, (0, 0, -1.25), axis=(1, 0, 0), mat="Dark", verts=16)
    for k in range(6):
        a = 2 * math.pi * k / 6
        box(f"Tooth{k}", (1.1, 0.1, 0.12), (0, 0.47 * math.cos(a), -1.25 + 0.47 * math.sin(a)), "Dark", bevel=0)
    # The bag rides in a cradle ring on the body's back.
    for k in range(3):
        a = math.radians(90 + 120 * k)
        rod(f"CradlePost{k}", (1.0 * math.cos(a), 1.0 * math.sin(a), 0.45), (1.35 * math.cos(a), 1.35 * math.sin(a), 0.97), 0.06, "Panel")
    ring("Cradle", 1.35, 0.09, (0, 0, 0.97))
    sphere("Bag", 1.93, (0, 0, 2.35), "Bag", seg=40)
    ring("StrapA", 1.95, 0.05, (0, 0, 2.35), axis=(1, 0, 0))
    ring("StrapB", 1.95, 0.05, (0, 0, 2.35), axis=(0, 1, 0))
    for k in range(4):
        a = math.radians(45 + 90 * k)
        c, s = math.cos(a), math.sin(a)
        strut(f"RCSBoom{k}", (1.0 * c, 1.0 * s, 0), (2.2 * c, 2.2 * s, 0), 0.14, "Panel")
        rcs(f"RCS{k}", (2.2 * c, 2.2 * s, 0), (c, s, 0))
    # Work lights on two body corners, between the legs, aimed out and down at the face.
    for k, deg in enumerate((30, 210)):
        c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
        panel(f"Lamp{k}", (1.32 * c, 1.32 * s, -0.15), (c, s, -0.6), (0, 0, 1), 0.45, 0.25, 0.02, "Lamp")
    figure("Crew", (4.4, 0, -1.8))


def jelly():
    """The bag is the body: a stiffened sack on a hoop, mouth down. A rake sweeps loose ice in, then the hoop cinches."""
    use_collection(DRONES[1])
    # 30 m³: the sack's profile, scaled from a 43 m³ first pass.
    prof = [(r * 0.884, z * 0.884) for r, z in [(1.8, 0.0), (2.1, 0.7), (2.2, 1.6), (2.0, 2.6), (1.45, 3.3), (0.65, 3.72), (0.0, 3.82)]]
    hoop = prof[0][0]
    top = prof[-1][1]
    ring("Hoop", hoop, 0.16, (0, 0, 0))
    lathe("Bag", prof, (0, 0, 0), (0, 0, 1), "Bag", seg=48)
    # Battens from the hoop to the crown keep the sack's shape; the crown holds the avionics and battery.
    for k in range(6):
        a = 2 * math.pi * k / 6
        c, s = math.cos(a), math.sin(a)
        pts = [((r + 0.05) * c, (r + 0.05) * s, z) for r, z in prof[:-1]] + [(0.3 * c, 0.3 * s, top + 0.04)]
        for i in range(len(pts) - 1):
            rod(f"Batten{k}_{i}", pts[i], pts[i + 1], 0.045, "Panel", verts=8)
    cyl("Crown", 0.55, 0.4, (0, 0, top + 0.13), axis=(0, 0, 1), mat="Panel", verts=16)
    rod("Antenna", (0.2, 0, top + 0.33), (0.2, 0, top + 1.1), 0.025, "Dark", verts=6)
    # The rake: a slow rotor across the mouth.
    cyl("RakeHub", 0.28, 0.3, (0, 0, -0.1), axis=(0, 0, 1), mat="Dark", verts=16)
    for k in range(3):
        a = 2 * math.pi * k / 3
        strut(f"Rake{k}", (0, 0, -0.12), ((hoop - 0.15) * math.cos(a), (hoop - 0.15) * math.sin(a), -0.12), 0.1, "Dark")
    # Thruster pods on the hoop, each with a work light pointing down; three short standoff feet.
    for k in range(4):
        a = math.radians(45 + 90 * k)
        c, s = math.cos(a), math.sin(a)
        strut(f"RCSBoom{k}", (hoop * c, hoop * s, 0), ((hoop + 0.7) * c, (hoop + 0.7) * s, 0), 0.14, "Panel")
        rcs(f"RCS{k}", ((hoop + 0.7) * c, (hoop + 0.7) * s, 0), (c, s, 0))
        # Work light on the boom, aimed out and 45° down so it shows from the side.
        panel(f"Lamp{k}", ((hoop + 0.35) * c, (hoop + 0.35) * s, -0.13), (c, s, -1), (0, 0, 1), 0.3, 0.22, 0.02, "Lamp")
    for k in range(3):
        a = math.radians(60 + 120 * k)
        c, s = math.cos(a), math.sin(a)
        rod(f"Foot{k}", (hoop * c, hoop * s, -0.12), ((hoop + 0.15) * c, (hoop + 0.15) * s, -0.35), 0.05, "Dark", verts=8)
        cyl(f"Pad{k}", 0.16, 0.06, ((hoop + 0.15) * c, (hoop + 0.15) * s, -0.38), axis=(0, 0, 1), mat="Dark", verts=10)
    figure("Crew", (3.2, 0, -0.41))


def horn():
    """A flying auger: a wide intake horn with a cutter head, a slim neck, and a long sock bag trailing behind."""
    use_collection(DRONES[2])
    lathe("Horn", [(0.45, 0.0), (0.58, 0.6), (0.92, 1.2), (1.35, 1.7)], (0, 0, 0), (0, 1, 0), "Panel", seg=32)
    ring("Lip", 1.35, 0.08, (0, 1.7, 0), axis=(0, 1, 0), mat="Dark")
    cyl("CutterHead", 0.5, 0.25, (0, 0.4, 0), axis=(0, 1, 0), mat="Dark", verts=16)
    for k in range(3):
        a = 2 * math.pi * k / 3
        box(f"Tooth{k}", (0.1, 0.35, 0.5), (0.3 * math.cos(a), 0.6, 0.3 * math.sin(a)), "Dark", bevel=0)
    cyl("Neck", 0.42, 1.4, (0, -0.7, 0), axis=(0, 1, 0), mat="Panel", verts=20)
    box("Bus", (1.5, 1.5, 1.5), (0, -2.15, 0), "Panel", bevel=0.08)
    for k in range(4):
        a = math.radians(90 * k)
        c, s = math.cos(a), math.sin(a)
        strut(f"Outrigger{k}", (0.7 * c, -2.15, 0.7 * s), (1.9 * c, -2.15, 1.9 * s), 0.14, "Panel")
        rcs(f"RCS{k}", (1.9 * c, -2.15, 1.9 * s), (c, 0, s))
    rod("LampMast", (0.0, -1.7, 0.75), (0.0, -0.9, 1.95), 0.07, "Panel", verts=8)
    box("LampHead", (0.4, 0.25, 0.25), (0.0, -0.8, 2.0), "Dark", bevel=0.02)
    panel("Lamp", (0.0, -0.66, 1.96), (0, 0.96, -0.28), (0, 0.28, 0.96), 0.32, 0.18, 0.02, "Lamp")
    cyl("BagCollar", 1.25, 0.5, (0, -3.15, 0), mat="Panel", verts=24)
    tank("Bag", 1.6, 4.65, (0, -5.24, 0), axis=(0, 1, 0), mat="Bag", dome=0.8)
    for y in (-4.4, -5.24, -6.1):
        ring(f"Hoop{y}", 1.63, 0.05, (0, y, 0), axis=(0, 1, 0))
    figure("Crew", (2.9, -0.8, -1.6))


def build_all():
    tick()
    jelly()
    horn()
    stage()
    print({c: len(bpy.data.collections[c].objects) for c in DRONES})
