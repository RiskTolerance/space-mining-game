"""Shared pieces for the cab's three depth directions, built on build.py's own helpers (module `tug`)."""
from math import cos, pi, radians, sin, tan
import bmesh, bpy
from mathutils import Matrix, Vector
import tug as t
from tug import Face, SEATS, cab, solid, tube, rod, cyl, lathe, soften, box, ring

EYE = t.EYE_HEIGHT


def facing(u, d, w, yaw=0.0, tilt=0.0):
    """A face at cab point (u, d, w), turned `yaw`° towards starboard (+) or port (-) and tipped up `tilt`°."""
    y, k = radians(yaw), radians(tilt)
    n = Vector((sin(y) * cos(k), -cos(y) * cos(k), sin(k)))
    return Face(cab(u, d, w), n, (0, 0, 1))


def fold(face, x, side, angle):
    """The face that hinges off `face` along its line x, turned `angle`° towards the crew; its origin is on the hinge."""
    a = radians(angle)
    return Face(face.at(x), face.n * cos(a) - face.x * side * sin(a), face.y)


def skin(name, loops, mat, cap=False, angle=30):
    """Quads between successive loops of points; `cap` closes the first loop."""
    bm = bmesh.new()
    rows = [[bm.verts.new(p) for p in loop] for loop in loops]
    for a, b in zip(rows, rows[1:]):
        for i in range(len(a)):
            j = (i + 1) % len(a)
            bm.faces.new((a[i], a[j], b[j], b[i]))
    if cap:
        bm.faces.new(rows[0][::-1])
    bmesh.ops.dissolve_degenerate(bm, dist=1e-6, edges=bm.edges)
    ob = t._object(name, bm, mat)
    t._autosmooth(ob, angle)
    return ob


def outline(face, x0, x1, y0, y1, z, cuts):
    """Eight points round a rectangle on `face`, its corners cut: bottom left, bottom right, top right, top left."""
    a, b, c, e = (max(k, 0.0004) for k in cuts)
    return [face.at(*p, z) for p in ((x0 + a, y0), (x1 - b, y0), (x1, y0 + b), (x1, y1 - c), (x1 - c, y1), (x0 + e, y1), (x0, y1 - e), (x0, y0 + a))]


def housing(face, name, x, y, w, h, rim=(.012,) * 4, recess=.014, slope=(.3,) * 4, back=.10, shrink=.02, cuts=(.012,) * 4, mat="Plinth enamel",
            well="Gasket", edge=.004):
    """An instrument's case round a `w` × `h` glass at x, y on `face` (the glass is at z = 0).

    `rim` is the lip's width and `slope` the reveal's lean, each (left, right, bottom, top). The lip stands `recess`
    in front of the glass, and the case runs `back` behind it, narrowing by `shrink`. Returns the lip's box (x0, x1, y0, y1).
    """
    l, r, b, u = (recess * s for s in slope)
    i0, i1, j0, j1 = x - w / 2, x + w / 2, y - h / 2, y + h / 2
    n0, n1, m0, m1 = i0 - l, i1 + r, j0 - b, j1 + u
    o0, o1, p0, p1 = n0 - rim[0], n1 + rim[1], m0 - rim[2], m1 + rim[3]
    small = (.003,) * 4
    e = edge
    loops = [outline(face, o0 + shrink, o1 - shrink, p0 + shrink, p1 - shrink, -back, cuts), outline(face, o0, o1, p0, p1, -back * .55, cuts),
             outline(face, o0, o1, p0, p1, recess - e, cuts), outline(face, o0 + e, o1 - e, p0 + e, p1 - e, recess, [max(0, c - e * .4) for c in cuts]),
             outline(face, n0, n1, m0, m1, recess, small)]
    skin(name + " case", loops, mat, cap=True)
    skin(name + " reveal", [outline(face, n0, n1, m0, m1, recess, small), outline(face, i0 - .0006, i1 + .0006, j0 - .0006, j1 + .0006, .0, (0,) * 4)], well)
    face.box(name + " glass bed", x, y, w + .0012, h + .0012, .002, well, z=-.002, bevel=0)
    return o0, o1, p0, p1


def show(face, seat, name, x, y, w, h):
    return t.screen(face, seat, name, x, y, w, h, .0012)


def hood(face, x0, x1, y, z, reach, rise, thick=.010, taper=.02, drop=0.0, mat="Hull graphite", lining="Gasket", cheeks=True):
    """A visor from the case's top edge at height y: out by `reach`, up by `rise`°, narrowing by `taper` a side."""
    a = radians(rise); out, up = reach * cos(a), reach * sin(a)
    def slab(name, lo, hi, m, k=0.0):
        solid(name, [face.at(p, q + s, z + v) for (p0, q, v) in ((0, y, -.030), (1, y + up, out)) for s in (lo, hi)
                     for p in ((x0 + p0 * taper + k, x1 - p0 * taper - k))], m, .0025)
    slab("Lower band hood", 0, thick, mat)
    slab("Lower band hood lining", -.002, .0005, lining, .004)
    if cheeks:
        for x, s in ((x0, 1), (x1, -1)):
            solid("Lower band hood cheek", [face.at(x + s * p + s * k, q, v) for k in (0, .005) for p, q, v in (
                (0, y + .002, z - .03), (0, y - .05, z - .002), (taper * .92, y + up * .92, z + out * .92), (0, y - .05, z - .03))], mat, .0015)


def knob(face, x, y, r=.013, turn=0.0, name="", mat="Hull graphite", z=0.0, ticks=5, high=.016, cap=.0072):
    """A knob with a pointer, its scale ticked round it and its name under it."""
    face.disc("Knob skirt", x, y, r * 1.25, .0025, "Gasket", z=z, seg=16)
    lathe("Knob", [(0, 0), (r, 0), (r * .94, high * .8), (r * .80, high), (0, high)], face.at(x, y, z + .0025), face.n, mat, seg=12)
    f = face.moved(x, y, z + .0025 + high, turn=-turn)
    f.box("Knob pointer", 0, r * .45, r * .22, r * .85, .0012, "Text", bevel=0)
    for i in range(ticks):
        a = radians(-120 + 240 * i / (ticks - 1))
        q = face.moved(x + sin(a) * r * 1.62, y + cos(a) * r * 1.62, z, turn=-a)
        q.box("Knob tick", 0, 0, .0016, r * .36, .0007, "Text", bevel=0)
    if name:
        face.text(name, x, y - r * 2.15, cap, z=z)


def thumb(face, x, y, r=.0085, z=0.0, mat="Hull graphite"):
    """A captive thumb screw: knurled, slotted, so a unit comes out without a tool."""
    face.disc("Thumb screw washer", x, y, r * 1.35, .0018, "Slate" if mat != "Slate" else "Gasket", z=z, seg=12)
    lathe("Thumb screw", [(0, 0), (r * .8, 0), (r * .8, .003), (r, .004), (r, .012), (r * .82, .0145), (0, .0145)], face.at(x, y, z + .0018), face.n, mat, seg=8)
    face.moved(x, y, z + .0163, turn=.6).box("Thumb screw slot", 0, 0, r * 1.3, .0024, .0006, "Ceramic", bevel=0)


def latch(face, x, y, turn=0.0, z=0.0, size=1.0):
    """An over-centre draw latch: its catch, its strap and the lever that a thumb flips."""
    f, k = face.moved(x, y, z, turn=turn), size
    f.box("Latch base", 0, -.012 * k, .024 * k, .030 * k, .004, "Hull graphite", bevel=.0015)
    f.box("Latch catch", 0, .027 * k, .022 * k, .010 * k, .010, "Hull graphite", bevel=.0015)
    for i in (-1, 1):
        rod("Latch strap", f.at(i * .008 * k, .026 * k, .009), f.at(i * .008 * k, -.010 * k, .009), .0018, "Titanium", verts=6)
    f.box("Latch lever", 0, -.011 * k, .019 * k, .036 * k, .004, "Titanium", z=.0085, bevel=.0015)
    f.box("Latch lever lip", 0, -.030 * k, .019 * k, .004, .008, "Titanium", z=.0085, bevel=.001)


def ring_mount(face, x, y, z=0.0, r=.016, mat="Titanium"):
    """A tie-down point: a D-ring in its keeper."""
    face.box("Tie-down plate", x, y + r * .9, r * 2.0, r * .9, .003, "Hull graphite", z=z, bevel=.001)
    face.box("Tie-down keeper", x, y + r * .9, r * .9, r * .55, .0095, "Hull graphite", z=z, bevel=.0015)
    tube("Tie-down ring", [face.at(x + p * r, y + q * r, z + .0065) for p, q in ((-.55, .9), (-.9, .3), (-.75, -.7), (0, -1.05), (.75, -.7), (.9, .3), (.55, .9), (-.55, .9))],
         .0024, mat, seg=6, bend=.01)


def hinge(face, x, y0, y1, z=0.0, r=.0055, leaves=5, mat="Hull graphite"):
    """A piano hinge along the line x of `face`."""
    step = (y1 - y0) / leaves
    for i in range(leaves):
        rod("Hinge knuckle", face.at(x, y0 + step * i + .0015, z), face.at(x, y0 + step * (i + 1) - .0015, z), r, mat if i % 2 else "Slate", verts=8)


def loom(points, r=.007, count=3, spread=(.013, 0, 0), mat="Gasket", bend=.03, name="Lower band loom"):
    """A few cables run together."""
    s = Vector(spread)
    for i in range(count):
        k = i - (count - 1) / 2
        tube(name, [Vector(p) + s * k for p in points], r * (1 - .12 * (i % 2)), mat, seg=6, bend=bend)


def plug(a, b, r=.012, mat="Titanium"):
    """A round cable connector between two points: a knurled shell and its collar."""
    a, b = Vector(a), Vector(b); m = a.lerp(b, .45)
    rod("Connector shell", a, m, r, mat, verts=10)
    rod("Connector boot", m, b, r * .72, "Gasket", verts=8)


def cup(face, x, y, r=.036, z=0.0, stand=.012, tall=.10):
    """A sprung ring that holds a drink bulb; the bulb is the crew's."""
    # The ring lies square to the face, its axis up the face.
    c = face.at(x, y, z + stand + r)
    face.box("Cup clip foot", x, y, .034, .040, stand, "Hull graphite", z=z, bevel=.002)
    arc = [c + face.x * (r * sin(a)) + face.n * (-r * cos(a)) for a in [radians(k) for k in range(-138, 139, 23)]]
    for k in (-.010, .010):
        tube("Cup clip", [p + face.y * k for p in arc], .0032, "Titanium", seg=6, bend=.004)
    for a in (arc[0], arc[-1]):
        rod("Cup clip end", a - face.y * .010, a + face.y * .010, .0045, "Hull graphite", verts=8)
    ring_ = lambda q, k: (c + face.y * q, face.x * k, face.n * k)
    t.loft("Drink bulb", [ring_(-.058, r * .55), ring_(-.054, r * .82), ring_(-.030, r * .86), ring_(.028, r * .86), ring_(.046, r * .72), ring_(.054, r * .34), ring_(.066, r * .30)],
           "Cream", seg=14)
    t.loft("Drink bulb spout", [ring_(.064, r * .36), ring_(.072, r * .36), ring_(.076, r * .16), ring_(.088, r * .14)], "Livery", seg=10)


def pull(face, a, b, off=.020, width=.018, mat="Livery", z=0.0):
    """A webbing pull tab between two points of a face."""
    a, b = Vector(a), Vector(b); m = (a + b) / 2
    pts = [face.at(*a, z + .002), face.at(*a.lerp(m, .35), z + off * .8), face.at(*m, z + off), face.at(*b.lerp(m, .35), z + off * .8), face.at(*b, z + .002)]
    across = face.n.cross(face.x * (b - a).x + face.y * (b - a).y).normalized()
    rings = [(p, across * width / 2, face.n * .0012) for p in pts]
    t.loft("Pull tab", rings, mat, seg=4, power=1e6)
    for p in (a, b):
        face.box("Pull tab stitch", *p, width * 1.1 if abs((b - a).y) > abs((b - a).x) else .008, .008 if abs((b - a).y) > abs((b - a).x) else width * 1.1, .0035, "Hull graphite", z=z, bevel=.001)


def checklist(card, z=0.0, k=1.0):
    """The crew's checklist card, `card` at its middle, `k` times full size."""
    card.box("Checklist card", 0, 0, .330 * k, .218 * k, .002, "Cream", z=z, bevel=0)
    card.box("Checklist clip", 0, .109 * k, .110, .020, .009, "Hull graphite", z=z + .002, bevel=.003)
    for x, title, lines in ((-.152, "DOCKING", ("LINE UP ON THE BERTH", "CLOSE SLOWLY", "LET THE CLAMPS HOLD")),
                            (.012, "CUTTING", ("SCAN THE FACE", "KEEP IN THE WINDOW", "CATCH THE BLOCK"))):
        card.text(title, x * k, .066 * k, .017 * k, "Marking dark", "LEFT", z + .002)
        for i, line in enumerate(lines):
            card.text(f"{i + 1}  {line}", x * k, (.030 - i * .030) * k, .0105 * k, "Marking dark", "LEFT", z + .002)


def keys(face, seat, wide=.66, high=.027, mat="Gasket"):
    """The four keys under Main, on `face` with its origin in the middle of their row."""
    face.box("Softkey bed", 0, 0, wide, high + .009, .0015, mat, bevel=0)
    for i in range(4):
        x = (i - 1.5) * wide / 4
        key = face.box("Softkey", x, 0, wide / 4 - .027, high, .0085, "Slate", z=.0015, bevel=.003)
        face.box("Softkey line", x, -high / 2 - .0027, .090, .0018, .0006, "Text", z=.0015, bevel=0)
        t.control(key, seat, f"Softkey {i + 1}", face.at(x, 0, .0015), "press", face.n, .005)


def locker(face, x, y, w=.330, h=.290, z=0.0, title=True):
    """An oxygen mask behind its drop-down lid: hinge along the top, a pull tab and two quarter-turn latches."""
    lid = face.moved(x, y, z)
    lid.box("Mask locker seal", 0, 0, w, h, .003, "Gasket", bevel=0)
    lid.box("Mask locker lid", 0, 0, w - .010, h - .010, .016, "Cabin liner", z=.003, bevel=.006)
    for i in (-1, 1):
        rod("Mask locker hinge", lid.at(i * w * .30 - .030, h / 2 - .003, .018), lid.at(i * w * .30 + .030, h / 2 - .003, .018), .006, "Titanium", verts=8)
        lid.disc("Mask locker latch", i * (w / 2 - .036), -h / 2 + .036, .014, .006, "Hull graphite", z=.019, seg=12)
        lid.box("Mask locker latch slot", i * (w / 2 - .036), -h / 2 + .036, .020, .0040, .0025, "Titanium", z=.025, bevel=0)
    lid.text("OXYGEN MASK", 0, h * .20, .026 * min(1, w / .33), "Marking dark", z=.019)
    lid.text("PULL DOWN", 0, -h * .20, .013, "Marking dark", z=.019)
    pull(lid, (-.050, -h / 2 + .036), (.050, -h / 2 + .036), off=.024, width=.022, z=.019)


# --- What every direction keeps ----------------------------------------------------------

def sill_cap(side):
    """build.py's sill cap, without the gusset that ran to the old band's end."""
    g = t.side_glass
    ends = ((-0.98, 0.40), (1.60, 0.329))
    section_ = lambda d, top: [(g(d) + 0.02, 0.09), (g(d), top), (g(d) - 0.07, top), (g(d) - 0.13, top - 0.05), (g(d) - 0.13, 0.17)]
    solid("Sill cap", [cab(side * u, d, w) for d, top in ends for u, w in section_(d, top)], "Plinth enamel", 0.008)


def footwell(dd=0.0, dw=0.0, light=None):
    """The cables and the light along the kick panel."""
    light = light or (1.385 + dd, 0.3765 + dw)
    end = 1.34 if dd > .1 else 1.62  # behind Main's edge, so no cable end shows under a raised wing
    for i in (-1, 1):
        for k in range(3):
            tube("Footwell cable", [cab(i * end, 1.475 + 0.022 * k + dd, 0.345 - 0.034 * k + dw), cab(i * 0.06, 1.475 + 0.022 * k + dd, 0.345 - 0.034 * k + dw)], 0.009, "Gasket")
        for u in (0.12, 0.62, 1.12, end - .04):
            box("Footwell cable clip", (0.026, 0.030, 0.110), cab(i * u, 1.494 + dd, 0.312 + dw), "Slate", rot=(-0.57, 0, 0), bevel=0)
        wide = .62 if dd > .1 else 1.10
        box("Footwell light", (wide, 0.022, 0.010), cab(i * (0.95 if dd > .1 else 0.90), *light), "Hot", rot=(-0.12, 0, 0), bevel=0)
        if dd > .1:  # a cover keeps the lamp out of the crew's eyes
            box("Footwell light cover", (.66, 0.006, 0.050), cab(i * 0.95, light[0] - .018, light[1] + .008), "Hull graphite", bevel=0)


def roof_cables(start, over=1.24):
    """The three cables along each side of the roof, from `start`(i, k) at the upper units."""
    for i in (-1, 1):
        for k, r in ((0.0, 0.010), (0.026, 0.008), (0.048, 0.008)):
            u = i * (1.350 + k)
            tube("Roof cable", [*start(i, k), cab(u, over, t.cab_roof(over) - r - 0.004), cab(u, -0.70, t.cab_roof(-0.70) - r - 0.004)], r, "Gasket", bend=0.05)
        for d in (1.05, 0.45, -0.15):
            face = Face(cab(i * 1.376, d, t.cab_roof(d)), (0, -0.3475, -0.9377), (0, 0.9377, -0.3475))
            face.box("Roof cable clip", 0, 0, 0.100, 0.022, 0.026, "Slate", bevel=0.004)


def deck_outlets(a, b, spots, wide=.46):
    """Slots along the windscreen's foot that keep the glass clear, on the dark deck behind the screens, (d, w) a to b."""
    a, b = Vector(a), Vector(b); along = (b - a).normalized(); mid = a.lerp(b, .5)
    f = Face(cab(0, *mid), (0, -along.y, along.x), (0, along.x, along.y))
    for u in spots:
        f.box("Deck outlet plate", u, 0, wide + .06, .16, .005, "Plinth enamel", bevel=.002)
        f.louvre("Windscreen air outlet", u, .012, wide, .085, 5, "Hull graphite", z=.005)
        f.screws(*((u + i * (wide / 2 + .018), j * .066) for i in (-1, 1) for j in (-1, 1)), z=.005)


def gimbal(face, x, y, r=.024, z=0.0, turn=0.0):
    """A big friction knob: loosen it, tilt the unit, tighten it. Its pointer reads against the ticks behind it."""
    face.disc("Yoke washer", x, y, r * 1.45, .004, "Titanium", z=z, seg=20)
    pts = 10
    ring_ = [(r * (1.0 if i % 2 else .84) * cos(pi * i / pts), r * (1.0 if i % 2 else .84) * sin(pi * i / pts)) for i in range(2 * pts)]
    face.moved(x, y, z + .004).plate("Yoke knob", ring_, .020, "Hull graphite", bevel=.002)
    f = face.moved(x, y, z + .024, turn=turn)
    f.disc("Yoke knob cap", 0, 0, r * .40, .003, "Slate", seg=14)
    f.box("Yoke pointer", 0, r * .66, r * .16, r * .42, .0016, "Text", bevel=0)


def flat(name, points, wide, thick, mat, across, bevel=.002):
    """A bent flat bar: `wide` along `across` and `thick` the other way, through `points`."""
    points = [Vector(p) for p in points]; across = Vector(across).normalized()
    for a, b in zip(points, points[1:]):
        d = (b - a).normalized(); n = d.cross(across).normalized()
        ex = d * thick * .5
        solid(name, [q + across * i * wide / 2 + n * j * thick / 2 for q in (a - ex, b + ex) for i in (-1, 1) for j in (-1, 1)], mat, bevel)


def checklist_tall(card, z=0.0):
    """The checklist as an upright card, 0.200 × 0.262 m: docking over cutting."""
    card.box("Checklist card", 0, 0, .200, .262, .002, "Cream", z=z, bevel=0)
    card.box("Checklist clip", 0, .130, .090, .020, .009, "Hull graphite", z=z + .002, bevel=.003)
    for y, title, lines in ((.092, "DOCKING", ("LINE UP ON THE BERTH", "CLOSE SLOWLY", "LET THE CLAMPS HOLD")),
                            (-.030, "CUTTING", ("SCAN THE FACE", "KEEP IN THE WINDOW", "CATCH THE BLOCK"))):
        card.text(title, -.086, y, .017, "Marking dark", "LEFT", z + .002)
        for i, line in enumerate(lines):
            card.text(f"{i + 1}  {line}", -.086, y - .032 - i * .0235, .0108, "Marking dark", "LEFT", z + .002)
    card.box("Checklist rule", 0, -.008, .172, .0015, .0005, "Marking dark", z=z + .002, bevel=0)
