"""Direction 2, STEPS: separate instruments at different depths, clamped to a frame you can see between them."""
from kit import *

M_D, M_W = 1.332, .632                    # Main's glass: 3 cm nearer than now
S_AT, S_D, S_W, S_TILT = .626, 1.432, .556, 14   # a side screen's glass: 11 cm behind Main and lower
SW, SH = .380, .324                       # 95%
RAIL_D = 1.545
BODY = [(1.60, .655), (2.06, .49), (2.33, .45), (2.42, .10), (2.44, .004), (1.76, .004), (1.72, .12), (1.63, .28), (1.60, .34)]
GAP = .392                                # a stanchion's line, from the seat's


def rails(d=RAIL_D, ends=1.765):
    """The frame every instrument is clamped to: two rails between end plates, and an upright at each gap."""
    for w in (.660, .415):
        rod("Lower band rail", cab(-ends, d, w), cab(ends, d, w), .0135, "Titanium", verts=12)
    for s0 in SEATS.values():
        for i in (-1, 1):
            u = s0 + i * GAP
            flat("Lower band stanchion", [cab(u, d + .022, .30), cab(u, d + .022, .700)], .030, .012, "Slate", (1, 0, 0))
            for w in (.660, .415):
                box("Lower band rail clamp", (.040, .040, .034), cab(u, d + .004, w), "Hull graphite", bevel=.004)
                cyl("Lower band rail clamp bolt", .007, .010, cab(u, d - .020, w), (0, 1, 0), "Slate", verts=6)
    for i in (-1, 1):
        flat("Lower band end plate", [cab(i * ends, d + .02, .30), cab(i * ends, d + .02, .670)], .07, .010, "Hull graphite", (0, 1, 0))


def main_unit(seat, hood_reach=.078):
    s0 = SEATS[seat]
    m = facing(s0, M_D, M_W, 0, 10)
    x0, x1, y0, y1 = housing(m, "Lower band Main", 0, 0, .66, .341, rim=(.016, .016, .010, .020), recess=.020, slope=(.3, .3, .3, .35), back=.150, shrink=.045,
                             cuts=(.012, .012, .024, .024))
    show(m, seat, "Main", 0, 0, .66, .341)
    hood(m, x0 + .010, x1 - .010, y1 - .0135, .020, hood_reach, 8.0, thick=.0085, taper=.022)
    # The chin: the four keys on a shelf of their own, standing proud under the glass.
    k0, k1 = x0 + .012, x1 - .012
    pts = [(y0 + .012, -.06), (y0 + .012, .012), (y0 - .002, .022), (y0 - .034, .045), (y0 - .050, .039), (y0 - .046, -.02)]
    solid("Lower band ledge chin", [m.at(x, q, v) for x in (k0, k1) for q, v in pts], "Hull graphite", .004)
    a, b = Vector((y0 - .002, .022)), Vector((y0 - .034, .045)); g = (b - a).normalized()
    shelf = Face(m.at(0, (a.x + b.x) / 2, (a.y + b.y) / 2), m.n * -g.x + m.y * g.y, m.y * -g.x - m.n * g.y)
    keys(shelf, seat, .60, .026)
    # The case is held by a latch each side; let both go and Main slides out on its cables.
    for side in (-1, 1):
        x = x1 if side > 0 else x0
        cheek = Face(m.at(x, 0, -.030), m.x * side, m.y)
        for y in (.085, -.085):
            latch(cheek, 0, y, turn=side * pi / 2, z=-.001, size=1.15)
        flat("Lower band Main bracket", [m.at(side * .30, 0, -.140), m.at(side * .30, -.010, -.215)], .060, .012, "Slate", m.y)
    # Cables leave the top of the case and drop to the plugs on the deck.
    for x in (-.20, .20):
        p = m.at(x, .120, -.135)
        plug(p + m.n * -.045, p + m.n * .01, .015)
        q = cab(s0 + x * .8, 1.70, .625)
        loom([p + m.n * -.045, p + m.n * -.10 + Vector((0, 0, .01)), q + Vector((0, 0, .06)), q], r=.0075, count=3, spread=(.017, 0, 0), bend=.05)
        cyl("Deck socket", .030, .016, q + Vector((0, 0, .008)), (0, -.33, .94), "Slate", verts=14)
    return m


def side_unit(seat, side):
    s0 = SEATS[seat]; name = "Left" if side < 0 else "Right"
    f = facing(s0 + side * S_AT, S_D, S_W, 0, S_TILT)
    x0, x1, y0, y1 = housing(f, f"Lower band {name}", 0, 0, SW, SH, rim=(.011,) * 4, recess=.010, slope=(.40,) * 4, back=.070, shrink=.0, cuts=(.010,) * 4, edge=.0025)
    show(f, seat, name, 0, 0, SW, SH)
    # Ears either side of the glass, screwed to the rails: lift the unit out by its orange bar.
    solid("Lower band drawer", [f.at(x, y, z) for x in (x0 + .02, x1 - .02) for y in (y0 + .03, y1 - .03) for z in (-.068, -.108)], "Backing", .004)
    inner = -side
    for y in (.105, -.105):
        ex = x0 - .0165 if inner < 0 else x1 + .0165
        f.box("Lower band ear", ex, y, .037, .046, .006, "Slate", z=-.012, bevel=.002)
        thumb(f, ex, y, z=-.006, r=.0085)
    # The bar: a hand hold across the foot of the unit, clear of its glass.
    chin = f.moved(0, y0 - .004, -.004)
    bar_ = [chin.at(-.150, 0, -.02), chin.at(-.150, -.030, .022), chin.at(.150, -.030, .022), chin.at(.150, 0, -.02)]
    tube("Lower band grab handle", bar_, .0105, "Livery", seg=8, bend=.028)
    for x in (-.150, .150):
        chin.box("Lower band grab handle foot", x, .002, .034, .024, .012, "Hull graphite", z=-.030, bevel=.003)
    return f, (x0, x1, y0, y1)


def gap_cables(seat):
    """What shows between the instruments: a loom down each upright, clipped, with a plug into the lower rail's box."""
    s0 = SEATS[seat]
    for i in (-1, 1):
        u = s0 + i * (GAP + .004)
        d = RAIL_D - .028
        loom([cab(u - i * .06, d + .055, .640), cab(u, d, .610), cab(u, d, .470), cab(u, d, .350), cab(u, d + .05, .315)], r=.0062, count=3, spread=(.0135, 0, 0), bend=.04)
        for w in (.560, .455):
            box("Lower band loom clip", (.050, .010, .014), cab(u, d - .004, w), "Slate", bevel=.002)


def middle():
    """Between the seats: the checklist board hangs off the top rail by two hooks, over the air outlet."""
    f = facing(0, 1.425, .612, 0, 18)
    f.box("Lower band board", 0, 0, .214, .284, .008, "Slate", z=-.010, bevel=.003)
    checklist_tall(f.moved(0, -.004, -.002))
    for i in (-1, 1):
        flat("Lower band board hook", [f.at(i * .070, .120, -.012), f.at(i * .070, .150, -.010), cab(i * .070, RAIL_D - .022, .690), cab(i * .070, RAIL_D + .018, .672)], .018, .004, "Titanium", (1, 0, 0), .001)
    duct = facing(0, 1.500, .395, 0, -4)
    duct.box("Lower band air box", 0, 0, .200, .110, .060, "Hull graphite", z=-.060, bevel=.006)
    duct.louvre("Windscreen air outlet", -.025, 0, .120, .070, 4, "Slate")
    knob(duct, .070, .008, .0095, turn=radians(30), name="AIR")


def lower_ends():
    for i in (-1, 1):
        g = t.side_glass
        solid("Band corner gusset", [cab(i * u, d, w) for u, d, w in ((g(1.16) - .02, 1.16, .352), (g(1.16) - .115, 1.16, .338), (1.795, 1.40, .37), (1.68, 1.40, .34),
                                                                    (1.785, 1.58, .37), (1.68, 1.58, .30))], "Hull graphite", .008)
        cup(facing(i * 1.768, 1.365, .412, 0, 0).moved(0, 0, 0), 0, 0, r=.032, stand=.004)
        solid("Cup clip post", [cab(i * u, d, w) for u in (1.756, 1.780) for d in (1.366, 1.378) for w in (.34, .428)], "Hull graphite", .003)


def lower_band():
    t.taper(t.profile("Lower band body", BODY, 1.79, "Backing", .010), lambda d: 1.80 - .22 * (d - 1.45))
    deck_outlets((1.80, .5925), (2.02, .5055), (-.95, .95))
    rails()
    for seat in SEATS:
        main_unit(seat)
        for side in (-1, 1):
            side_unit(seat, side)
        gap_cables(seat)
    middle()
    lower_ends()


# --- Above the glass -----------------------------------------------------------------------

def pod(seat, reach=0.0):
    """The camera screen as a unit of its own, hung from the roof on a yoke."""
    s0 = SEATS[seat]; out = 1 if s0 > 0 else -1
    f = t.band(1, s0)
    rim = (.014, .052) if out > 0 else (.052, .014)
    x0, x1, y0, y1 = housing(f, "Upper band Camera", 0, -.0035, .66, .345, rim=(*rim, .011, .014), recess=.016, slope=(.3,) * 4, back=.120, shrink=.030, cuts=(.016,) * 4)
    show(f, seat, "Camera", 0, -.0285, .66, .295); show(f, seat, "Lights", 0, .149, .66, .040)
    f.box("Lights divider", 0, .124, .66, .0085, .0024, "Gasket", bevel=0)
    # The wide rim outboard: which camera, and how bright.
    kx = (x1 if out > 0 else x0) - out * .027
    knob(f, kx, .075, .0115, turn=radians(-60), name="VIEW", z=.016); knob(f, kx, -.045, .0115, turn=radians(45), name="DIM", z=.016)
    # The yoke: two arms from a plate on the roof to a friction knob each side.
    roof = lambda d: t.cab_roof(d)
    py, pz = .015, -.050
    for side in (-1, 1):
        x = x1 if side > 0 else x0
        cheek = Face(f.at(x, py, pz), f.x * side, f.y)
        p = cheek.at(0, 0, .012)
        u = p.x - t.CABIN[0]; d = p.y - t.SEAT_Y; w = p.z - t.CABIN[1]
        flat("Upper band yoke arm", [cab(u, d, w - .022), cab(u, d, w + .13), cab(u, d + .035, roof(d + .035) - .004)], .044, .011, "Slate", (0, 1, 0))
        cyl("Upper band yoke boss", .026, .010, cheek.at(0, 0, .003), cheek.n, "Titanium", verts=16)
        gimbal(cheek, 0, 0, .023, z=.0175, turn=radians(20 * side))
        plate = Face(cab(u - side * .012, d + .045, roof(d + .045)), (0, -.3475, -.9377), (0, .9377, -.3475))
        plate.box("Upper band yoke foot", 0, 0, .090, .110, .010, "Hull graphite", bevel=.003)
        plate.screws(*((i * .032, j * .040) for i in (-1, 1) for j in (-1, 1)), r=.007, z=.010)
    # Its cables, up and over into the roof.
    for x in (-.16, .16):
        a = f.at(x, y1 - .020, -.085)
        plug(a, a + Vector((0, .006, .045)), .014)
        r = cab(s0 + x * 1.25, 1.20, roof(1.20) - .006)
        loom([a + Vector((0, .006, .040)), a + Vector((0, .004, .075)), r + Vector((0, .06, -.035)), r + Vector((0, 0, -.004))], r=.0068, count=3, spread=(.015, 0, 0), bend=.045, name="Upper band loom")
        sock = Face(cab(s0 + x * 1.25, 1.20, roof(1.20)), (0, -.3475, -.9377), (0, .9377, -.3475))
        sock.box("Roof socket", 0, 0, .070, .046, .014, "Slate", bevel=.003)
    # A pull tab under the inboard corner tips the unit towards you.
    return f, (x0, x1, y0, y1)


def corner(f, half, low, high, back=.036):
    """The dark box that closes the roof's corner behind an overhead panel on `f`."""
    TOP = f.at(0, high, -back).y - t.SEAT_Y
    solid("Upper band body", [f.at(x, y, -back) for x in (-half, half) for y in (low, high)]
          + [cab(x, d, w) for x in (-half, half) for d, w in ((1.62, 1.862), (1.90, 1.945), (1.90, t.cab_roof(1.90) + .02), (TOP, t.cab_roof(TOP) + .02))], "Hull graphite", .008)


def lockers():
    """The oxygen masks and the cabin's air, set back into the corner of the roof between the two units."""
    f = facing(0, 1.505, 1.985, 0, -12)
    corner(f, .530, -.150, .158)
    for i in (-1, 1):
        f.box("Upper band plate", i * .335, 0, .378, .322, .020, "Plinth enamel", z=-.020, bevel=.004)
        locker(f, i * .335, 0, .330, .280)
    f.box("Upper band plate", 0, 0, .284, .322, .012, "Plinth enamel", z=-.030, bevel=.004)
    f.louvre("Cabin air outlet", 0, .050, .220, .150, 9, z=-.018)
    f.box("Name plate", 0, -.095, .240, .058, .003, "Cream", z=-.018, bevel=.001)
    f.text("EEV MERIDIAN", 0, -.085, .019, "Marking dark", z=-.015)
    f.text("MINING TUG", 0, -.111, .010, "Marking dark", z=-.015)


def upper_band():
    for seat in SEATS:
        pod(seat)
    lockers()


def cables():
    footwell(.145, -.100, (1.718, .085))
    roof_cables(lambda i, k: [cab(i * (1.392 + k), 1.90, t.cab_roof(1.90) - .012), cab(i * (1.375 + k), 1.60, t.cab_roof(1.60) - .012)], 1.30)


def install(tug):
    tug.lower_band, tug.ledge, tug.upper_band = lower_band, lambda: None, upper_band
    tug.sill, tug.cab_cables = sill_cap, cables
