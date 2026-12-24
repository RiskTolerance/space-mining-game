"""Measures the tug's cab against its contract, and fails the build where the cab breaks it.

build.py runs `check` before it joins each part's meshes, while every piece of
the cab still has a name of its own. docs/design/sidecar-tug.md gives the
contract: the layout's three rules, the named parts and the sizes.
"""

import re
from collections import defaultdict
from math import cos, pi, radians, sin, sqrt, tan

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

SEAT_SCREENS = {"Main": (0.66, 0.341), "Left": (0.40, 0.341), "Right": (0.40, 0.341), "Camera": (0.66, 0.295), "Lights": (0.66, 0.040)}
PANEL_SCREENS = {"Pilot": ("Jets", "Pressure", "Bus"), "Cutter": ("Optics", "Coolant", "Bus")}
SCREENS = {f"Screen · {seat} · {name}" for seat, panels in PANEL_SCREENS.items() for name in (*SEAT_SCREENS, *panels)}
CONTROLS = {
    *(f"Control · {seat} · Softkey {i}" for seat in PANEL_SCREENS for i in range(1, 5)),
    *(f"Control · Bus · Breaker {bus}{i}" for bus in "AB" for i in range(1, 6)),
    *(f"Control · Pressure · Valve {i}" for i in range(1, 4)),
    *(f"Control · Coolant · Pump {i}" for i in range(1, 3)),
}
# Which seat works each repair panel's controls.
OPERATOR = {"Bus · Breaker A": "Pilot", "Bus · Breaker B": "Cutter", "Pressure": "Pilot", "Coolant": "Cutter"}

FOV, ASPECT = radians(100), 16 / 9  # the game's camera
CLEAR_SHARE = {"Pilot": 0.58, "Cutter": 0.55}  # of the frame looking ahead
GLASS_ANGLE, GLASS_SLACK = 18.9, 0.5  # degrees of glass above and below straight ahead
AISLE, FRONT = 1.05, 1.0  # metres between the seats, and from a seat to the lower band
PANEL_RANGE = (1.0, 1.15)  # metres from a repair panel to its own seat's eye
SEAT_PIECES = ("Seat", "Strap slot", "Head rest", "Shoulder strap", "Lap belt", "Crotch strap", "Harness", "Armrest", "Controller", "Stick",
               "Translation", "Beam trigger")
COPLANAR = 0.0004  # surfaces closer than this flicker or tear
TOUCHING, WORKING_GAP = 0.0015, 0.0030  # metres between parts that count as joined, and round a control
# What a strap or a stowed thing may touch: its own holders. Everything else must stay clear of it.
HOLDERS = {
    "Shoulder strap": ("Strap slot", "Shoulder strap slider"), "Shoulder strap slider": ("Shoulder strap",),
    "Lap belt": ("Lap belt anchor", "Harness buckle", "Lap belt"), "Lap belt anchor": ("Lap belt", "Seat pan"), "Crotch strap": ("Strap slot", "Harness buckle", "Lap belt"),
    "Tablet": ("Tablet", "Sill cap"), "Lens case": ("Lens case", "Sill cap"),
    "Torch": ("Torch", "Spring clip"), "Driver": ("Driver", "Spring clip"),
}
# Details fixed to a face, which must stand on it with most of themselves in sight.
APPLIED = ("Fastener", "Panel guard rail foot", "Lens case handle foot", "Strap slot", "Lap belt anchor", "Roof junction box lid",
           "Softkey", "Spring clip", "Mask locker latch")
FOCUS_FILL = (0.90, 0.86)  # the share of the view's width and height a panel fills up close (`squareOn` in the client)
LETTERING = 0.030  # metres round each switch that a close view takes in too (`planeRound` in the client)
SWEEP = 8  # steps through each control's travel
KEY_WELLS = ("Softkey bed", "Lower band ledge")  # what a pressed key sinks into


class Piece:
    """One object's mesh with its modifiers applied, in the tug's frame."""

    def __init__(self, ob, graph):
        source = ob.evaluated_get(graph)
        mesh = source.to_mesh()
        mesh.calc_loop_triangles()
        co = np.empty(len(mesh.vertices) * 3)
        mesh.vertices.foreach_get("co", co)
        turn = np.array(ob.matrix_world)
        self.name, self.collection = ob.name, ob.users_collection[0].name
        self.v = co.reshape(-1, 3) @ turn[:3, :3].T + turn[:3, 3]
        self.t = np.array([t.vertices[:] for t in mesh.loop_triangles], int).reshape(-1, 3)
        source.to_mesh_clear()
        self.lo, self.hi = self.v.min(0), self.v.max(0)

    def tree(self, move=None):
        v = self.v if move is None else self.v @ np.array(move.to_3x3()).T + np.array(move.translation)
        return BVHTree.FromPolygons(v.tolist(), self.t.tolist(), all_triangles=True)

    def near(self, other, slack=0.0):
        return bool((self.lo - slack <= other.hi).all() and (other.lo - slack <= self.hi).all())


def joined(pieces):
    """One tree of many pieces, and which piece each of its triangles came from."""
    vertices, triangles, owner = [], [], []
    for k, p in enumerate(pieces):
        triangles.append(p.t + sum(map(len, vertices)))
        vertices.append(p.v)
        owner += [k] * len(p.t)
    return BVHTree.FromPolygons(np.concatenate(vertices).tolist(), np.concatenate(triangles).tolist(), all_triangles=True), owner


def clear_share(tree, eye, columns=320):
    """Share of the frame looking straight ahead that sees out."""
    t, rows, clear = tan(FOV / 2), round(columns / ASPECT), 0
    for j in range(rows):
        for i in range(columns):
            ray = Vector(((2 * (i + 0.5) / columns - 1) * t, 1, (1 - 2 * (j + 0.5) / rows) * t / ASPECT)).normalized()
            clear += tree.ray_cast(eye, ray)[0] is None
    return clear / (rows * columns)


def clear_angle(tree, eye, sign):
    """Degrees of glass above (+1) or below (-1) the crosshair."""
    angle = 0.0
    while angle < 60 and tree.ray_cast(eye, Vector((0, cos(radians(angle)), sign * sin(radians(angle)))))[0] is None:
        angle += 0.05
    return angle


def gap(a, b, most):
    """Metres between two pieces, up to `most`: 0 where they cross, infinity when they're further apart."""
    if a.tree().overlap(b.tree()):
        return 0.0
    least = float("inf")
    for one, other in ((a, b), (b, a)):
        tree = other.tree()
        for v in one.v[((one.v > other.lo - most) & (one.v < other.hi + most)).all(1)]:
            far = tree.find_nearest(Vector(v), most)[3]
            least = least if far is None else min(least, far)
    return least


def closed(piece):
    """Whether the piece's surface has no open edges, so that it has an inside."""
    _, same = np.unique(np.round(piece.v, 6), axis=0, return_inverse=True)
    corners = same.reshape(-1)[piece.t]
    sides = np.sort(np.concatenate([corners[:, [0, 1]], corners[:, [1, 2]], corners[:, [2, 0]]]), axis=1)
    return bool((np.unique(sides[sides[:, 0] != sides[:, 1]], axis=0, return_counts=True)[1] % 2 == 0).all())


def within(piece, spot):
    """Whether `spot` is inside `piece`, which a ray out of a closed surface crosses an odd number of times."""
    if not ((piece.v.min(0) <= spot) & (np.array(spot) <= piece.v.max(0))).all() or not closed(piece):
        return False
    tree, at, way, crossed = piece.tree(), Vector(spot), Vector((0.267, 0.535, 0.802)), 0
    while (hit := tree.ray_cast(at, way)[0]) is not None:
        at, crossed = hit + way * 1e-6, crossed + 1
    return crossed % 2 == 1


def close_view(ob, switches):
    """The client's close view of the screen `ob` with its `switches`: where the camera stands, and its right and up."""
    corners = [ob.matrix_world @ v.co for v in ob.data.vertices]
    right, up = (corners[1] - corners[0]).normalized(), (corners[3] - corners[0]).normalized()
    normal, middle = right.cross(up), sum(corners, Vector()) / 4
    basis = np.array([right, up, normal])
    taken = [np.array([basis @ np.array(c - middle) for c in corners])]
    for piece in switches:
        at = (piece.v - np.array(middle)) @ basis.T
        taken += [at - (LETTERING, LETTERING, 0), at + (LETTERING, LETTERING, 0)]
    lo, hi = np.concatenate(taken).min(0), np.concatenate(taken).max(0)
    half = tan(FOV / 2)
    far = max((hi - lo)[0] / (2 * half * FOCUS_FILL[0]), (hi - lo)[1] / (2 * half / ASPECT * FOCUS_FILL[1]))
    x, y = (lo + hi)[:2] / 2
    return middle + right * x + up * y + normal * (hi[2] + far), right, up


def in_frame(view, spot):
    """Whether the camera of a `close_view` has `spot` in its picture."""
    eye, right, up = view
    deep, half = (eye - spot).dot(right.cross(up)), tan(FOV / 2)
    return deep > 0 and abs((spot - eye).dot(right)) < deep * half and abs((spot - eye).dot(up)) < deep * half / ASPECT


def spread(count):
    """`count` directions, evenly spread over the whole sphere."""
    for k in range(count):
        z, a = 1 - (2 * k + 1) / count, k * pi * (3 - sqrt(5))
        yield Vector((cos(a) * sqrt(1 - z * z), sin(a) * sqrt(1 - z * z), z))


def moved(motion, pivot, axis, amount):
    """Where a control's motion takes it: `amount` of its travel's metres or radians."""
    if motion == "press":
        return Matrix.Translation(-axis * amount)
    return Matrix.Translation(pivot) @ Matrix.Rotation(amount, 4, axis) @ Matrix.Translation(-pivot)


def check(cab, seats, eye_height, controls, cab_names, harnesses, two_sided):
    """Returns the cab's measurements, or raises with every broken rule.

    `cab(u, d, w)` places cab coordinates, `controls` is build.py's table of
    controls, `cab_names` are the objects the cab is made of, `harnesses` names
    each seat's harness, and `two_sided` the materials drawn from both sides.
    """
    graph = bpy.context.evaluated_depsgraph_get()
    faults, sizes = [], {}
    pieces = [Piece(ob, graph) for name in ("Exterior", "Glass", "Interior", *harnesses.values(), "Screens", "Controls")
              for ob in bpy.data.collections[name].objects]
    pieces = [p for p in pieces if len(p.t)]
    by_name = {p.name: p for p in pieces}
    eyes = {seat: cab(s0, 0, eye_height) for seat, s0 in seats.items()}
    base = np.array(cab(0, 0, 0))

    # Every named part, once.
    screens = {p.name for p in pieces if p.collection == "Screens"}
    titles = [f"Control · {row[0]}" for row in controls.values()]
    for kind, found, wanted in (("screen", screens, SCREENS), ("control", set(titles), CONTROLS)):
        faults += [f"no {kind} {name!r}" for name in sorted(wanted - found)]
        faults += [f"unexpected {kind} {name!r}" for name in sorted(found - wanted)]
    faults += [f"{name!r} is there twice" for name in sorted({t for t in titles if titles.count(t) > 1})]

    # What each seat sees.
    solid = [p for p in pieces if p.collection != "Glass"]
    view, owner = joined(solid)
    for seat, eye in eyes.items():
        share = clear_share(view, eye)
        above, below = clear_angle(view, eye, 1), clear_angle(view, eye, -1)
        sizes[f"{seat} frame clear"] = round(share, 4)
        sizes[f"{seat} glass above, below"] = (round(above, 2), round(below, 2))
        if share < CLEAR_SHARE[seat]:
            faults.append(f"only {share:.1%} of the {seat}'s frame is clear")
        for side, angle in (("above", above), ("below", below)):
            if abs(angle - GLASS_ANGLE) > GLASS_SLACK:
                faults.append(f"the {seat}'s glass runs {angle:.1f}° {side} the crosshair")

    # The screens: size, place, facing, and nothing in front of them.
    for name in sorted(screens & SCREENS):
        _, seat, short = name.split(" · ")
        ob, eye, piece = bpy.data.objects[name], eyes[seat], by_name[name]
        corners = [ob.matrix_world @ v.co for v in ob.data.vertices]
        uv = [tuple(loop.uv) for loop in ob.data.uv_layers[0].data]
        if uv != [(0, 0), (1, 0), (1, 1), (0, 1)]:
            faults.append(f"{name!r} has the wrong texture coordinates")
        right, up = corners[1] - corners[0], corners[3] - corners[0]
        normal, centre = right.cross(up).normalized(), sum(corners, Vector()) / 4
        if normal.dot(eye - centre) <= 0:
            faults.append(f"{name!r} faces away from its seat")
        if short in SEAT_SCREENS:
            wide, high = SEAT_SCREENS[short]
            if abs(right.length - wide) > 0.002 or abs(up.length - high) > 0.006:
                faults.append(f"{name!r} is {right.length:.3f} × {up.length:.3f} m")
            if short in ("Main", "Camera", "Lights") and abs(centre.x - eye.x) > 0.001:
                faults.append(f"{name!r} isn't centred on its seat's crosshair")
        else:
            sizes[f"{name} from the eye"] = round((centre - eye).length, 3)
            if not PANEL_RANGE[0] <= (centre - eye).length <= PANEL_RANGE[1]:
                faults.append(f"{name!r} is {(centre - eye).length:.2f} m from its seat's eye")
        for i in range(9):
            for j in range(5):
                spot = corners[0] + right * (0.03 + 0.94 * i / 8) + up * (0.04 + 0.92 * j / 4)
                hit = view.ray_cast(eye, (spot - eye).normalized())
                if hit[0] is None or solid[owner[hit[2]]] is not piece:
                    what = "nothing" if hit[0] is None else solid[owner[hit[2]]].name
                    faults.append(f"the {seat} sees {what!r} in front of {name!r} at {i / 8:.2f}, {j / 4:.2f}")

    # The repair panels' controls: in reach and in sight of whoever works them.
    for key, (title, pivot, *_, trim) in controls.items():
        seat = next((who for start, who in OPERATOR.items() if title.startswith(start)), None)
        if not seat:
            continue
        eye, own = eyes[seat], {key, trim}
        reach = (pivot - eye).length
        sizes[f"Control · {title} from the eye"] = round(reach, 3)
        if not PANEL_RANGE[0] - 0.05 <= reach <= PANEL_RANGE[1]:
            faults.append(f"{title!r} is {reach:.2f} m from its seat's eye")
        seen = faced = 0
        for name in filter(None, own):
            p = by_name[name]
            for a, b, c in p.v[p.t]:
                middle, n = Vector((a + b + c) / 3), Vector(np.cross(b - a, c - a))
                if n.dot(eye - middle) > 0:
                    hit = view.ray_cast(eye, (middle - eye).normalized())
                    faced += n.length
                    seen += n.length * (hit[0] is not None and solid[owner[hit[2]]].name in own)
        if seen < 0.7 * faced:
            faults.append(f"the {seat} sees only {seen / faced:.0%} of {title!r}")

    # The way in: between the seats, in front of them, and the floor round them.
    cab_pieces = [p for p in pieces if p.name in cab_names]
    seat_pieces = [p for p in cab_pieces if p.name.startswith(SEAT_PIECES)]
    rest = [p for p in cab_pieces if not p.name.startswith(SEAT_PIECES)]
    inboard = min(np.abs(p.v[:, 0] - base[0]).min() for p in seat_pieces)
    sizes["Aisle"] = round(2 * inboard, 3)
    if 2 * inboard < AISLE:
        faults.append(f"the aisle between the seats is {2 * inboard:.2f} m")
    for seat, s0 in seats.items():
        x = base[0] + s0
        pads = [p for p in seat_pieces if p.name.startswith(("Seat pan", "Seat cushion", "Seat bolster")) and abs(p.v[:, 0] - x).max() < 0.4]
        near = [p.v[np.abs(p.v[:, 0] - x) < 0.4] for p in rest if p.name.startswith(("Lower band", "Softkey", "Footwell"))]
        # Knees and boots pass below 0.75 m; a long part's own vertices are at its ends, so its nearest d counts everywhere.
        near += [p.v for p in rest if p.name.startswith("Lower band")]
        front = min(v[:, 1].min() for v in near if len(v)) - max(p.hi[1] for p in pads)
        sizes[f"{seat} seat to lower band"] = round(front, 3)
        if front < FRONT:
            faults.append(f"the lower band is {front:.2f} m from the {seat}'s seat")
    standing = [p for p in pieces if p.collection not in ("Exterior", "Glass") and p.hi[2] > base[2] + 0.05]
    floor, floor_owner = joined(standing)
    strips = {"between the seats": (-AISLE / 2, AISLE / 2, -0.95, 1.20), "behind the seats": (-1.80, 1.80, -0.95, -0.46),
              "beside the pilot's seat": (-1.60, -1.42, -0.46, 1.10), "beside the cutter's seat": (1.42, 1.60, -0.46, 1.10)}
    for where, (u0, u1, d0, d1) in strips.items():
        for i in range(round((u1 - u0) / 0.03) + 1):
            for j in range(round((d1 - d0) / 0.03) + 1):
                spot = cab(u0 + (u1 - u0) * i / round((u1 - u0) / 0.03), d0 + (d1 - d0) * j / round((d1 - d0) / 0.03), 0.02)
                hit = floor.ray_cast(spot, Vector((0, 0, 1)), 1.80 if where == "between the seats" else 0.45)
                if hit[0] is not None:
                    faults.append(f"{standing[floor_owner[hit[2]]].name!r} stands on the floor {where}")
                    break
            else:
                continue
            break

    # Nothing through the glass, outside the pressure shell, or into a seat.
    shell = [p for p in pieces if p.name.startswith(("Canopy side pane", "Forward windscreen", "Pressure skin")) and p.hi[1] > base[1] + 1.8]
    for p in shell:
        a, b, c = (p.v[p.t[:, i]] for i in range(3))
        n = np.cross(b - a, c - a)
        long = np.linalg.norm(n, axis=1)
        middle = p.v.mean(0)
        inside = np.array(cab(0, 0.3, 1.2))
        for k in np.flatnonzero(long > 0.1 * long.sum()):  # its two broad faces, not its edges
            unit = n[k] / long[k]
            # Its outer face: it looks away from the cab, and the pane's middle is behind it.
            if unit @ (inside - a[k]) > 0 or unit @ (middle - a[k]) > -0.002:
                continue
            for q in cab_pieces:
                out = ((q.v - a[k]) @ unit).max()
                if out > 0.001:
                    faults.append(f"{q.name!r} reaches {out * 1000:.0f} mm outside {p.name!r}")
    glass = [p for p in pieces if p.collection == "Glass"]
    for a in glass:
        for b in cab_pieces:
            if a.near(b) and a.tree().overlap(b.tree()):
                faults.append(f"{b.name!r} cuts the glass {a.name!r}")
    for a in seat_pieces:
        for b in rest:
            if a.near(b) and a.tree().overlap(b.tree()):
                faults.append(f"{b.name!r} runs into {a.name!r}")

    # Controls, through all their travel, against the cab and against each other.
    poses = {}
    for key, (title, pivot, motion, axis, travel, trim) in controls.items():
        moves = [moved(motion, pivot, axis, travel * k / SWEEP) for k in range(SWEEP + 1)]
        poses[key] = [(name, move, by_name[name].tree(move)) for name in filter(None, (key, trim)) for move in moves]
    moving = {name for rows in poses.values() for name, *_ in rows}
    still = [p for p in pieces if p.name not in moving]
    for key, rows in poses.items():
        middle, size = controls[key][1], 0.09
        around = [p for p in still if (p.lo < np.array(middle) + size).all() and (p.hi > np.array(middle) - size).all()]
        trees = [(p, p.tree()) for p in around]
        hit = {p.name for _, _, tree in rows for p, other in trees if tree.overlap(other)}
        faults += [f"{controls[key][0]!r} runs into {name!r}" for name in sorted(hit)
                   if not (controls[key][2] == "press" and name.startswith(KEY_WELLS))]
        for other, others in poses.items():
            if other > key and (controls[other][1] - middle).length < 0.2 and any(a.overlap(b) for *_, a in rows for *_, b in others):
                faults.append(f"{controls[key][0]!r} runs into {controls[other][0]!r}")

    # A closed breaker or an open valve hides its flags from both seats and from the repair views, square on each
    # of the panels' screens. Tripped or shut, it shows them to its own seat.
    close_views = {}
    for seat in seats:
        for name in PANEL_SCREENS[seat]:
            switches = [by_name[key] for key, (title, *_) in controls.items()
                        if title.startswith(name) and any(title.startswith(start) and who == seat for start, who in OPERATOR.items())]
            close_views[f"Screen · {seat} · {name}"] = close_view(bpy.data.objects[f"Screen · {seat} · {name}"], switches)
    flags = [p for p in pieces if p.name.startswith(("Breaker off flag", "Valve flag")) and not p.name.startswith("Valve flag mount")]
    for key, (title, pivot, motion, axis, travel, _) in controls.items():
        kind = next((k for part, k in ((" · Breaker ", "Breaker off flag"), (" · Valve ", "Valve flag")) if part in title), None)
        if not kind:
            continue
        seat = next(who for start, who in OPERATOR.items() if title.startswith(start))
        own = [p for p in flags if p.name.startswith(kind) and (Vector(p.v.mean(0)) - pivot).length < 0.035]
        if len(own) != (1 if kind.startswith("Breaker") else 2):
            faults.append(f"{title!r} has {len(own)} flags")
        views = {f"the {who}'s seat": (eye, None) for who, eye in eyes.items()}
        for name in PANEL_SCREENS[seat]:
            view = close_views[f"Screen · {seat} · {name}"]
            views[f"the {name} repair view"] = (view[0], view)
        others, _ = joined([p for p in pieces if p.name != key and p not in own and p.collection in ("Interior", "Controls")
                            and not p.name.startswith("Label OFF")])
        for state, amount, seen_from in (("at rest", 0.0, views), ("tripped or shut", travel, {f"the {seat}'s seat": (eyes[seat], None)})):
            lever = by_name[key].tree(moved(motion, pivot, axis, amount))
            for where, (eye, view) in seen_from.items():
                shown = count = 0
                for flag in own:
                    sides = [(a, b, c, Vector(np.cross(b - a, c - a))) for a, b, c in flag.v[flag.t]]
                    broad = max(n.length for *_, n in sides) / 2
                    for a, b, c, n in sides:
                        if n.length < broad or n.dot(eye - Vector(a)) <= 0:  # its edges and its back
                            continue
                        for i, j in ((i / 10, j / 10) for i in range(11) for j in range(11 - i)):
                            spot = Vector(a + (b - a) * (0.02 + 0.94 * i) + (c - a) * (0.02 + 0.94 * j))
                            ray, reach = (eye - spot).normalized(), (eye - spot).length
                            start = spot + ray * 0.0002
                            if view and not in_frame(view, spot):  # a neighbouring panel's view may not reach this far
                                continue
                            count += 1
                            shown += lever.ray_cast(start, ray, reach)[0] is None and others.ray_cast(start, ray, reach)[0] is None
                share = shown / max(count, 1)
                if state == "at rest" and share > 0.0:
                    faults.append(f"{title!r} shows {share:.0%} of its flag at rest from {where}")
                elif state != "at rest" and share < 0.9:
                    faults.append(f"{title!r} shows only {share:.0%} of its flag, {state}, from {where}")

    # Every part of the cab is joined to something that's joined to the tug.
    own = [p for p in pieces if p.name in cab_names or p.name.startswith("Cam")]
    lo, hi = np.array([p.lo for p in pieces]), np.array([p.hi for p in pieces])
    index = {p.name: k for k, p in enumerate(pieces)}
    joints = defaultdict(set)
    for p in own:
        for k in np.flatnonzero((p.lo - WORKING_GAP <= hi).all(1) & (lo <= p.hi + WORKING_GAP).all(1)):
            q = pieces[k]
            slack = WORKING_GAP if "Controls" in (p.collection, q.collection) else TOUCHING
            if q is not p and index[p.name] not in joints[k] and gap(p, q, slack) <= slack:
                joints[k].add(index[p.name])
                joints[index[p.name]].add(k)
    loose = {index[p.name] for p in own}
    held = {k for k in range(len(pieces)) if k not in loose}
    front = list(held)
    while front:
        front = [k for k in {k for j in front for k in joints[j]} if k not in held]
        held.update(front)
    faults += [f"{pieces[k].name!r} floats: nothing joins it to the tug" for k in sorted(loose - held)]

    # A cable's ends are out of sight in whatever it runs to.
    for p in own:
        if not re.search(r" cable(\.\d+)?$", p.name):
            continue
        along = p.v @ np.linalg.svd(p.v - p.v.mean(0), full_matrices=False)[2][0]
        for end in (p.v[along < along.min() + 0.002].mean(0), p.v[along > along.max() - 0.002].mean(0)):
            if not any(within(q, end) for q in pieces if q is not p and (q.lo <= end).all() and (end <= q.hi).all()):
                faults.append(f"{p.name!r} ends in the open at {np.round(end - np.array(cab(0, 0, 0)), 2)}")

    # Straps and stowed things touch only what holds them, and small details stand clear of their surroundings.
    for p in own:
        holder = next((HOLDERS[start] for start in sorted(HOLDERS, key=len, reverse=True) if p.name.startswith(start)), None)
        for k in np.flatnonzero((p.lo <= hi).all(1) & (lo <= p.hi).all(1)):
            q = pieces[k]
            if holder and q is not p and not q.name.startswith(holder) and p.tree().overlap(q.tree()):
                faults.append(f"{p.name!r} cuts into {q.name!r}")
            if p.name.startswith("Fastener") and "bezel" in q.name and p.tree().overlap(q.tree()):
                faults.append(f"{p.name!r} is under {q.name!r}")
        if p.name.startswith(APPLIED):
            around, _ = joined([pieces[k] for k in np.flatnonzero((p.lo <= hi).all(1) & (lo <= p.hi).all(1)) if pieces[k] is not p] or [p])
            tris = p.v[p.t]
            normal = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
            size = np.linalg.norm(normal, axis=1)
            shut = sum(a for middle, n, a in zip(tris.mean(1), normal, size) if a > 0
                       and around.ray_cast(Vector(middle + n / a * 1e-5), Vector(n / a), 0.004)[0] is not None)
            if shut > 0.65 * size.sum():
                faults.append(f"{p.name!r} is {shut / size.sum():.0%} buried")

    # From either seat, every surface shows its front.
    view, owner = joined(pieces)
    coat = {p.name: bpy.data.objects[p.name].data.materials[0].name for p in own}
    for seat, eye in eyes.items():
        for ray in spread(60000):
            _, normal, face, _ = view.ray_cast(eye, ray)
            if face is not None and normal.dot(ray) > 0:
                name = pieces[owner[face]].name
                if name in coat and coat[name] not in two_sided:
                    faults.append(f"the {seat} sees the back of {name!r}")

    # No two surfaces in the same plane.
    inside = [p for p in pieces if p.collection not in ("Exterior", "Glass")]
    tree, owner = joined(inside)
    normals = np.concatenate([np.cross(p.v[p.t[:, 1]] - p.v[p.t[:, 0]], p.v[p.t[:, 2]] - p.v[p.t[:, 0]]) for p in inside])
    area = np.linalg.norm(normals, axis=1) / 2
    normals /= np.maximum(2 * area, 1e-15)[:, None]
    corners = np.concatenate([p.v[p.t] for p in inside])
    rng, pairs = np.random.default_rng(1), {}
    for i in np.flatnonzero(area > 1e-6):
        piece = inside[owner[i]]
        if piece.name not in cab_names:
            continue
        count = int(min(60, max(4, area[i] / 0.02**2)))
        share = rng.random((count, 2))
        fold = share.sum(1) > 1
        share[fold] = 1 - share[fold]
        spots = corners[i, 0] + share[:, :1] * (corners[i, 1] - corners[i, 0]) + share[:, 1:] * (corners[i, 2] - corners[i, 0])
        for spot in spots:
            for _, _, j, _ in tree.find_nearest_range(Vector(spot), COPLANAR):
                if owner[j] != owner[i] and area[j] > 1e-6 and normals[i] @ normals[j] > 0.9995:
                    pair = tuple(sorted((piece.name, inside[owner[j]].name)))
                    pairs[pair] = pairs.get(pair, 0) + area[i] / count
    faults += [f"{a!r} and {b!r} share a plane over {size * 1e4:.1f} cm²" for (a, b), size in sorted(pairs.items()) if size > 2e-6]

    if faults:
        raise SystemExit("The tug's cab breaks its contract:\n  " + "\n  ".join(dict.fromkeys(faults)))
    return sizes
