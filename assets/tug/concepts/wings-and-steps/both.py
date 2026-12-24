"""Direction 3, WINGS AND STEPS: the side screens swing in on arms, and every unit has its own depth and height."""
from kit import *
import steps

SW, SH = .372, .317                        # 93%
TURN = 30
HINGE = (.430, 1.428)                      # a wing's inner edge: from the seat's line, ahead of the eye
HIGH = {True: .646, False: .612}           # a wing's middle above the deck: outboard, inboard


def wing_face(s0, side, outboard):
    a = radians(TURN); k = SW / 2 + .016
    return facing(s0 + side * (HINGE[0] + k * cos(a)), HINGE[1] - k * sin(a), HIGH[outboard], -side * TURN, 14)


def wing(seat, side):
    s0 = SEATS[seat]; out = 1 if s0 > 0 else -1; outboard = side == out
    name = "Left" if side < 0 else "Right"
    f = wing_face(s0, side, outboard)
    rims = (.010, .032) if side > 0 else (.032, .010)
    x0, x1, y0, y1 = housing(f, f"Lower band {name}", 0, 0, SW, SH, rim=(*rims, .013, .013), recess=.013, slope=(.35,) * 4, back=.085, shrink=.030,
                             cuts=(.010, .032, .032, .010) if side > 0 else (.032, .010, .010, .032))
    show(f, seat, name, 0, 0, SW, SH)
    tip, root = (x1, x0) if side > 0 else (x0, x1)
    for y in (y1 - .052, y0 + .052):
        thumb(f, tip - side * .016, y, z=.013, r=.0078)
    # Its brow: a short lip along the top, so the sun stays off the glass.
    solid("Lower band wing brow", [f.at(x, y, z) for x in (x0 + .014, x1 - .014) for y, z in ((y1 - .010, .0), (y1 + .001, .0), (y1 + .0035, .036), (y1 - .003, .036))], "Hull graphite", .0025)
    # The arm: a post on two knuckles, held off the upright by a pair of links, with a lever that locks the swing.
    back = f.at(root + side * .030, 0, -.075)
    u, d, w = back.x - t.CABIN[0], back.y - t.SEAT_Y, back.z - t.CABIN[1]
    pu, pd = s0 + side * (steps.GAP + .010), steps.RAIL_D - .038
    rod("Lower band arm post", cab(pu, pd, w - .135), cab(pu, pd, w + .118), .0105, "Titanium", verts=12)
    for dw in (-.090, .078):
        cyl("Lower band arm knuckle", .0195, .034, cab(pu, pd, w + dw), (0, 0, 1), "Hull graphite", verts=16, bevel=.003)
        flat("Lower band arm link", [cab(pu, pd, w + dw), f.at(root + side * .055, dw, -.074)], .026, .012, "Slate", (0, 0, 1))
        flat("Lower band arm bracket", [cab(pu, pd, w + dw), cab(s0 + side * steps.GAP, steps.RAIL_D + .012, w + dw)], .026, .014, "Slate", (0, 0, 1))
    lever = cab(pu, pd, w - .012)
    cyl("Lower band arm lock", .0165, .022, lever, (0, 0, 1), "Slate", verts=14)
    flat("Lower band arm lever", [lever, lever + Vector((-side * .006, -.030, .004)), lever + Vector((-side * .010, -.052, -.012))], .014, .007, "Livery", (0, 0, 1), .002)
    # A stay from the wing's back to the rail keeps it from drumming.
    a, b = f.at(tip - side * .110, -.040, -.080), cab(s0 + side * .70, steps.RAIL_D, .660)
    rod("Lower band stay", a, b, .0070, "Titanium", verts=8); rod("Lower band stay sleeve", a, a.lerp(b, .55), .0105, "Hull graphite", verts=10)
    if outboard:
        end = Face(f.at(tip, 0, -.026), f.x * side, f.y)
        end.grab("Lower band grab handle", (0, -.112), (0, .112), off=.040, r=.0115)
    else:
        pull(f, (tip - side * .016, -.040), (tip - side * .016, .040), off=.013, width=.013, z=.013)
    # Under the glass: the dimmer, and the seat's name on the outboard wing.
    lip = f.moved(0, y0 - .013, .004)
    lip.box("Lower band wing lip", 0, 0, SW - .02, .030, .014, "Hull graphite", z=-.014, bevel=.003)
    knob(lip, side * .135, .000, .0095, turn=radians(40)); lip.text("DIM", side * .098, 0, .0085)
    if outboard:
        lip.text(seat.upper(), -side * .060, 0, .015)


def lectern():
    """Between the seats: the checklist on a narrow lectern of its own, in front of everything and lower than it."""
    half = .117
    a, b = Vector((1.118, .455)), Vector((1.300, .752))
    t.profile("Lower band lectern", [(1.150, .425), tuple(a), tuple(b), (1.330, .745), (1.350, .600), (1.250, .420)], half, "Plinth enamel", .008)
    t.profile("Lower band lectern neck", [(1.220, .470), (1.300, .600), (1.620, .560), (1.620, .330), (1.330, .400)], .062, "Hull graphite", .008)
    for w in (.660, .415):
        box("Lower band rail clamp", (.110, .042, .040), cab(0, steps.RAIL_D, w), "Hull graphite", bevel=.005)
    flat("Lower band lectern stay", [cab(0, 1.320, .690), cab(0, steps.RAIL_D, .664)], .050, .010, "Slate", (1, 0, 0))
    mid = (a + b) / 2; along = (b - a).normalized()
    top = Face(cab(0, *mid), (0, -along.y, along.x), (0, along.x, along.y))
    checklist_tall(top.moved(0, .024), z=.0002)
    top.louvre("Windscreen air outlet", 0, -.137, .150, .034, 3)
    for i in (-1, 1):
        top.screws((i * .108, .160), (i * .108, -.160), r=.004)
        side = Face(cab(i * half, 1.235, .560), (i, 0, 0), (0, 0, 1))
        ring_mount(side, 0, 0, r=.015)
        latch(side, i * .055, -.010, size=1.0)


def lower_band():
    t.taper(t.profile("Lower band body", steps.BODY, 1.79, "Backing", .010), lambda d: 1.80 - .22 * (d - 1.45))
    deck_outlets((1.80, .5925), (2.02, .5055), (-.95, .95))
    steps.rails()
    for seat in SEATS:
        steps.main_unit(seat, .088)
        for side in (-1, 1):
            wing(seat, side)
        steps.gap_cables(seat)
    lectern()
    for i in (-1, 1):
        g = t.side_glass
        solid("Band corner gusset", [cab(i * u, d, w) for u, d, w in ((g(1.16) - .02, 1.16, .352), (g(1.16) - .115, 1.16, .338), (1.795, 1.40, .37), (1.68, 1.40, .34),
                                                                    (1.785, 1.58, .37), (1.68, 1.58, .30))], "Hull graphite", .008)
        cup(facing(i * 1.768, 1.262, .432, 0, 0), 0, 0, r=.031, stand=.004)
        solid("Cup clip post", [cab(i * u, d, w) for u in (1.754, 1.782) for d in (1.263, 1.275) for w in (.33, .458)], "Hull graphite", .003)


def cheek(seat, side):
    """Beside the camera unit, on a bracket of its own: the seat's oxygen mask inboard, a reading lamp outboard."""
    s0 = SEATS[seat]; out = 1 if s0 > 0 else -1; outboard = side == out
    a = radians(32); wide, high = (.170, .235) if outboard else (.350, .300)
    x, d = .442, 1.425 if not outboard else 1.395
    w = 2.000 if outboard else 1.932
    f = facing(s0 + side * (x + wide / 2 * cos(a)), d - wide / 2 * sin(a), w, -side * 32, -12)
    skin("Upper band cheek", [outline(f, -wide / 2 + .02, wide / 2 - .02, -high / 2 + .02, high / 2 - .02, -.105, (.02,) * 4), outline(f, -wide / 2, wide / 2, -high / 2, high / 2, -.060, (.018,) * 4),
                              outline(f, -wide / 2, wide / 2, -high / 2, high / 2, -.004, (.018,) * 4), outline(f, -wide / 2 + .004, wide / 2 - .004, -high / 2 + .004, high / 2 - .004, 0, (.017,) * 4)],
         "Plinth enamel", cap=True)
    f.box("Upper band cheek face", 0, 0, wide - .009, high - .009, .001, "Plinth enamel", z=-.001, bevel=0)
    for k in (-.28, .28):
        p = f.at(k * wide, high / 2 - .030, -.075); u, dd = p.x - t.CABIN[0], p.y - t.SEAT_Y
        flat("Upper band cheek hanger", [p, cab(u, dd, t.cab_roof(dd) - .002)], .032, .010, "Slate", f.x)
        foot = Face(cab(u, dd, t.cab_roof(dd)), (0, -.3475, -.9377), (0, .9377, -.3475)); foot.box("Upper band hanger foot", 0, 0, .060, .060, .008, "Hull graphite", bevel=.002)
    if outboard:
        lathe("Reading lamp seat", [(0, 0), (.046, 0), (.046, .006), (.038, .012), (0, .012)], f.at(0, .035), f.n, "Hull graphite", seg=18)
        g = f.at(0, .035, .014); aim = (cab(s0, .45, .55) - g).normalized()
        lathe("Reading lamp", [(0, -.01), (.030, -.01), (.032, .022), (.030, .034), (.024, .034), (.022, .026), (0, .026)], g, aim, "Slate", seg=16)
        cyl("Reading lamp lens", .021, .002, g + aim * .028, aim, "Hot", verts=16)
        knob(f, 0, -.062, .013, turn=radians(-60), name="LAMP")
    else:
        locker(f, 0, 0, .318, .272)


def upper_band():
    for seat in SEATS:
        steps.pod(seat)
        for side in (-1, 1):
            cheek(seat, side)
    v = facing(0, 1.312, 1.905, 0, -11)
    steps.corner(v, .180, -.130, .150)
    v.plate("Upper band plate", [(-.195, -.115), (-.170, -.140), (.170, -.140), (.195, -.115), (.195, .165), (-.195, .165)], .016, "Plinth enamel", z=-.016, bevel=.004)
    v.louvre("Cabin air outlet", 0, .050, .290, .150, 9)
    v.box("Name plate", 0, -.078, .240, .056, .003, "Cream", bevel=.001)
    v.text("EEV MERIDIAN", 0, -.068, .019, "Marking dark", z=.003)
    v.text("MINING TUG", 0, -.094, .010, "Marking dark", z=.003)


def install(tug):
    tug.lower_band, tug.ledge, tug.upper_band = lower_band, lambda: None, upper_band
    tug.sill, tug.cab_cables = sill_cap, steps.cables
