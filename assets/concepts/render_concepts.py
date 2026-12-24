"""Concept-sheet renders: a hero view, the view from the pilot's seat, and
side, top and front orthographic views at one scale for every concept.

Run after building the concepts: exec(open(path).read()), then
render_concept(collection, prefix, seat=(eye, target)).
"""

exec(open("/Users/isaac/Projects/Mine/space-sim/assets/concepts/blockout.py").read())


def _hide_cab(collection, hidden):
    for ob in collection.objects:
        base = ob.name.split(".")[0]
        if base.startswith(("Cab", "Win_", "Crew_")):
            ob.hide_render = hidden


def render_concept(name, prefix, seat, side_scale=28, front_scale=18, hero_dir=(-0.78, 0.95, 0.5), hero_dist=30, hero_lens=40):
    """Write {prefix}-hero/-seat/-side/-top/-front.png for collection `name`.

    Pass the same hero_dist for every concept in a set so the hero row is at one scale.
    """
    stage()
    world = bpy.context.scene.world
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    # A little more fill than the belt's so shadowed forms still read on a sheet.
    bg.inputs["Color"].default_value = (0.045, 0.048, 0.055, 1)
    only([name])
    col = bpy.data.collections[name]
    lo, hi = bbox(col)
    ctr = (lo + hi) / 2
    aim_sun((-0.55, 0.62, 0.56))
    d = Vector(hero_dir).normalized()
    hero(f"{prefix}-hero.png", ctr + d * hero_dist, ctr, lens=hero_lens)
    eye, target = seat
    _hide_cab(col, True)
    aim_sun((0.45, 0.35, 0.82))
    hero(f"{prefix}-seat.png", eye, target, lens=16)
    _hide_cab(col, False)
    aim_sun((-0.55, 0.62, 0.56))
    ortho_views(prefix, side_scale, front_scale, centre=ctr)


def render_drone(name, prefix, side_scale=18, front_scale=11, hero_dir=(-0.75, 0.85, 0.45), hero_dist=17, far_dist=80):
    """Write {prefix}-hero/-far/-side/-top/-front.png; -far is the drone at working distance in belt light."""
    stage()
    world = bpy.context.scene.world
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.045, 0.048, 0.055, 1)
    only([name])
    col = bpy.data.collections[name]
    lo, hi = bbox(col)
    ctr = (lo + hi) / 2
    aim_sun((-0.55, 0.62, 0.56))
    d = Vector(hero_dir).normalized()
    hero(f"{prefix}-hero.png", ctr + d * hero_dist, ctr, lens=40)
    # At working distance: the belt's own fill, the sun off to one side, figure hidden.
    bg.inputs["Color"].default_value = (0.012, 0.013, 0.016, 1)
    for ob in col.objects:
        if ob.name.split(".")[0].startswith("Crew_"):
            ob.hide_render = True
    aim_sun((0.8, -0.2, 0.55))
    # 75 mm here, shown in a 900 px sheet column, is 2x the game camera (60° vertical FOV at 1080p).
    hero(f"{prefix}-far.png", ctr + Vector((-0.6, 0.75, 0.3)).normalized() * far_dist, ctr, lens=75)
    for ob in col.objects:
        ob.hide_render = False
    bg.inputs["Color"].default_value = (0.045, 0.048, 0.055, 1)
    aim_sun((-0.55, 0.62, 0.56))
    ortho_views(prefix, side_scale, front_scale, centre=ctr)
