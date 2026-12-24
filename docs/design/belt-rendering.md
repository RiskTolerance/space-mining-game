# Belt rendering: how it's built and what we learned

Written 2026-11-19, after level 1's look (the mid belt at 2.7 AU) was settled. [visual-identity.md](visual-identity.md) says what the belt should look like. This doc covers how it's built, which constants set each level's look, and the mistakes we made getting there. Read it before changing the rocks, dust, sky or light, and before building another level's scene.

Most of the code is in `client/src/render/`. The minable field's layout comes from the server (`server/src/game/field.rs`).

## A level's look: the knobs

Every value below was tuned for level 1. Several are coupled: change one and its partner must follow.

| What                | Where                                                                   | Level 1                                                                                                   | Couples with / notes                                                                                                                                  |
| ------------------- | ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Sun direction       | `SUN_DIRECTION`, `backdrop.ts`                                          | (0.32, 0.4, 0.86): 23° above the belt, off to the side of the mothership-to-field axis                    | Rocks are half lit and shadows fall across the flight lanes. Straight down-sun points below the belt into empty space, so little dust shows there.    |
| Sun strength        | `SUN_INTENSITY`, `view.ts`                                              | 3.5                                                                                                       | Per stage from the table in visual-identity.md. Scale the glare's halo and veil (`GLARE`, `post.ts`) by the same factor.                              |
| Sun's size          | `SUN_RADIUS` (`backdrop.ts`) and `SUN_ANGULAR_RADIUS` (`post.ts`)       | 0.1° radius                                                                                               | Two constants for one fact: keep them equal. The disc shrinks as 1/r.                                                                                 |
| Galaxy              | `GALACTIC_POLE`, `GALACTIC_CENTRE`, `sky.ts`                            | tilted 33° to the belt, core up and left of the spawn view                                                | Keep the core well away from the sun and crossing the main view.                                                                                      |
| Planet's place      | `size`, `bearing` and `elevation` in `WORLDS`, `planet.ts`              | The ringed giant 48° across, its middle straight below the way to the belt and 30° below the belt's plane | The two views it has to serve, and the sun: see the planet section.                                                                                   |
| Planet's tone       | `albedo` and `flatness` in `WORLDS`, `planet.ts`                        | The giant's clouds 0.066–0.138, its rings up to 0.185; Ceres 0.041 and 0.8                                | The rocks' tone and `SUN_INTENSITY`: rocks have to stay readable in front of either world.                                                            |
| Fill                | `HemisphereLight` and `environmentIntensity`, `view.ts`                 | 0.12 and 0.3                                                                                              | Almost none, so a rock's shadow side reads near black. The environment keeps metal from going flat black.                                             |
| Belt centre         | `BELT_CENTRE`, `post.ts`                                                | (1500, 0)                                                                                                 | `createDistantBelt` and `planGiants` in `backdrop.ts` use the literal `1500`. Change all three.                                                       |
| Minable field       | `field.rs` on the server                                                | x from 420 m to about 3.5 km, z ±1200 m, y ±140 m; 2–3 landmarks                                          | Copied on the client: `MIN_DEPTH` in `gravel.ts`, the `FIELD` box in `outskirts.ts`.                                                                  |
| Distant belt        | `createDistantBelt`, `planGiants`, `backdrop.ts`                        | 1,400 rocks 5–33 km out, 60% bunched toward +X; 7 giants 1–3.6 km across                                  | Scenery: no collisions, no shadows.                                                                                                                   |
| Outskirts           | `outskirts.ts`                                                          | 14 clusters anywhere, 6 bigger ones behind the mothership; 392 rocks                                      | Must stay inside the dust box (`MAX_REACH`, `MAX_HEIGHT`), out of the field and 1.2 km from the mothership.                                           |
| Dust box            | `DUST_MIN`, `DUST_MAX`, `DUST_GRID`, `post.ts`                          | 13 × 1.8 × 13 km, 256 × 36 × 256 cells (about 50 m)                                                       | Must hold every rock's whole cloud. No more than 256 cells a side.                                                                                    |
| Dust look           | `DEFAULT_DUST`, `post.ts`                                               | see `DustSettings`; `ringHaze` 0.3                                                                        | `maxDistance` (1800) must equal `SHADOW_DISTANCE` in `view.ts`.                                                                                       |
| Dust per rock       | `setDustSources`, `DUST_FULL`, `DUST_CONTRAST`, `DustSource.shed`       | 1.2 and 1.4; outskirts shed 0.5                                                                           | Sets how dust follows rock density. A source with no `resource` gets the rubble-pile (landmark) formula, which spreads a little less for small rocks. |
| Dust colour         | `DUST_TINT`, `RUBBLE_*`, `HAZE_TINT`, and `dustColour` in the composite | ice −1, iron 1, platinum 0.35; haze 0.3                                                                   | A different stage's compositions (Saturn's rings are nearly all ice) change these.                                                                    |
| Shadows in the dust | `SHAFT_LENGTH` and `AMBIENT` in the march shader                        | 450 m and 0.12                                                                                            | An art choice; see the dust section.                                                                                                                  |
| Lookup warp         | `WARP`, `WARP_SCALE` in the march shader                                | 200 m over 2.6 km                                                                                         | Stops the starburst. Don't remove it.                                                                                                                 |

## Performance

- **Measure at the default settings:** 1080p, Subtle bloom, High lighting (CLAUDE.md). Level 1 costs about 5.8 ms a frame there on an M3 Pro.
- **About half the frame doesn't depend on resolution:** roughly 280 draw calls, 1.2M triangles (shadow passes included) and the shadow-map updates, about 2.7 ms. The 1080p cap made every screen cost about the same; past that, headroom comes from draw calls and shadows, not pixels.
- **Full-screen passes were the big costs,** not rock geometry (rocks, shadows and the distant belt were about 0.5 ms together). 4× MSAA on the HDR target cost about 2 ms at 1440p, so dense screens get 2×. The dust pass is capped at 640 px wide with 32 steps on High, and 400 px with 16 on Low.
- **What things cost** (1080p, M3 Pro): gravel 0.2 ms, landmarks 0.4 ms, sky, stars and glare together 0.2 ms, far relief about 0.15 ms net, the outskirts' rocks 0.2 ms, the larger dust box 0.25–0.45 ms. The planet costs under 0.1 ms: eleven copies of the planet drawn over each other cost about 0.25 ms more than one.
- **Startup:** rock shapes build in Web Workers (they used to hold the first frame for 0.55 s). The four-channel noise texture takes about 40 ms. Gathering the dust takes about 50 ms each time a field arrives. The planet's picture takes about 20 ms to plan and 75 ms of GPU work for Ceres (2 and 15 ms for the ringed giant); its shaders compile in the background, so the planet appears 0.1–0.2 s after the view starts.
- **How to measure:** GPU timer queries swung between 7 and 13 ms for the same frame. Instead, time a loop of forced renders between two `gl.readPixels` calls, and interleave A and B runs. Other apps (editors, antivirus) inflate absolute numbers, so compare runs taken together rather than quoting old figures. A hidden preview pane is throttled.
  - **Time whole frames, not single passes.** Read the pixels from the screen (`setRenderTarget(null)` first): read from an offscreen target, the call doesn't wait. Even then, a loop of one offscreen pass looked nearly free, because ANGLE put off the work until something sampled the result, and the next timing paid for it. To cost a pass, take the whole frame with and without it.
- **Every render pass costs something on a tiled GPU,** even an empty one: an extra full-screen target is cleared, stored and (multisampled) resolved. The cockpit's own 4× MSAA target cost about 3 ms at 1080p whatever its format or sample count, while the tug's meshes in it cost about 0.1 ms. The cab now draws straight onto the canvas after the composite, in the same pass, for about 0.3 ms; the canvas's own 4× MSAA measured as free.
- **Don't add three.js lights for something local.** Each light is evaluated by every lit material, rocks included: four spotlights at the Meridian's bay cost about 1 ms a frame out in the belt. The bay's lamps are a term in the Meridian's and the tugs' materials alone, and cost nothing measurable there ([meridian.md](meridian.md#the-bays-light)).
- **Don't sample a pass's output in the very next pass's vertex shader.** The composite's sun test read the cab's image that way and stalled the GPU for about 1.4 ms.

## Rocks

- **Distant rocks went smooth.** The surface bumps came in fixed sizes (1.6 m and 7 m, plus 38 m on landmarks), and a few hundred metres out they're a pixel wide and average away. The base shapes also had nothing between big lumps and fine grit. Forcing every rock to its detailed mesh changed nothing: the missing detail was in the surface, not the triangle count.
  - **Far relief:** the same detail texture at whatever tile size keeps a tile about 96 px across (`FAR_TILE_PIXELS`), blended between two power-of-two sizes. It fades in only as the fixed layers fade out, so close-up rocks look exactly as before.
  - **Chips:** 6–30 small fracture faces per asteroid shape, flaking off whatever sticks out, so outlines stay angular from afar.
- **Uniformity was the most frequent complaint.** Vary shape, size and tone at every scale:
  - **Asteroids:** 6 archetypes and 18 shapes. Each rock also gets ±25% brightness, a warm or cool cast and shifted patches.
  - **Landmarks:** 4 archetypes after real asteroids (Ryugu and Bennu, Itokawa, Eros, Lutetia), with a coarser texture scale and broad light and dark patches.
  - **Size range, across:** gravel 0.5–5 m, asteroids 14–64 m, landmarks 150–900 m and distant giants 1–3.6 km.
- **Add new random features after the existing random draws,** or on their own seeded stream. Existing shapes and layouts then stay put. Chips, landmarks (salted stream) and the outskirts' extra clusters behind the mothership all work this way.
- **Instanced rocks need normals taken through the instance transform,** or their relief lights wrongly.
- **Keep scenery from intersecting:** belt rocks poking through a giant showed as a mottled camouflage patch. Gravel and belt rocks now keep clear of every landmark's and giant's full extent.
- **Collisions:** a landmark's drawn surface is the server's collision surface plus detail within a few percent. Asteroids used to collide as spheres, and drawn, their surface sits at a median 0.7 of that radius, under 0.38 on a tenth of their sides and 0.24 at the thinnest. So tugs stopped metres short of most faces, and cuts and freed blocks sat out in empty space. Now the server collides against the shapes as drawn: `bun run gen:rock-shapes` samples each of the 18 asteroid shapes from `rock-geometry.ts` on a 32 × 32 cube map (`server/src/game/rock_shapes.bin`, within 0.5% of the mesh for 95% of directions), and the server picks each rock's shape and sends it. Change a shape and regenerate the table; `bun run check` and the pre-commit hook fail if it's stale.
- **Skip texture reads that can't show:** layers smaller than a few pixels, and triplanar planes under 3% weight. That paid back most of the far relief's cost.

## Light, sun and sky

- **Set the exposure by measuring, not by eye.** The rule is that sunlit C-type rock reads about sRGB 63 (`#3F3E3B`) and white hull stays just short of clipping. At intensity 6, lit rock measured 95–110 and hull 236, about 1.4 stops too bright. 3.5 puts rock at 64–75. Check pixel values in a capture.
- **Sunlight per stage** is in the visual-identity table: physically 1/r², suggested (1/r²)^0.35 so each leg reads a little dimmer while rocks stay readable.
- **The sun's disc is tiny and very bright** (radiance 20,000 where a sunlit white rock is 1). When the disc would shrink under about a pixel, it's drawn larger and dimmer with the same total light.
- **Glare is analytic,** computed in the composite pass: a tight core, a halo a few degrees wide and a faint veil. It's scaled by how much of the disc is visible, worked out once a frame in a one-texel pass: a 5 × 5 grid of depth taps across the disc, the dust in front, and whether the eye is in the cab's own sun shadow (its frames block the sun; its glass casts no shadow). A sprite halo got cut off sharply by every silhouette. No lens flares: they're camera artefacts, not what the eye sees.
  - **The cab adds its own glare.** It draws after the composite, so its materials add the same glare before their tone mapping (`addGlare`, `post.ts`). A window frame across the sun's halo shows the halo over it.
- **Bloom** is a five-level blur chain from quarter resolution with no threshold and a small mix (0.02 on Subtle), so only very bright light visibly spreads.
- **Sky:**
  - **Milky Way:** a procedural band on a sky sphere that follows the camera. It covers about a sixth of the sky, so some views don't show it, as in a real sky. It's dimmer than a dark-adapted eye would see, so it never competes with the sunlit field.
  - **Stars:** about 12,500, with brightness following N(>flux) ∝ flux^−1.5 and slightly desaturated blackbody colours. Their size is set in pixels at 1080p and scaled with render height.
  - **Draw order:** the galaxy draws after the other opaque objects, so rocks in front save its pixels. Then come the stars (`renderOrder` −2), the planet (−1), which covers the stars behind it, and everything else transparent (0).
- **Colour only where physics puts it.** Belt dust grains are larger than light's wavelength, so light passing through barely changes colour. What tints is the light the dust scatters, which takes on the dust's own colour. Two details keep it right:
  - **Volume tint:** the dust volume stores tint multiplied by density, so filtering between voxels weighs each one's colour by how much dust it holds.
  - **March output:** the march writes light × tint, so the blur and upsample average colour by brightness.

## The planet

`planet.ts` describes each world and hangs one in the sky; `planet-bake.ts` draws the world's picture. `DEFAULT_WORLD` is `ringedGiant`, a giant after Saturn, which the user picked over Ceres (2026-12-24). Adding `?world=ceres` or `?world=none` to the page's address shows Ceres or an empty sky instead.

**How the planet is drawn:** a planet far enough away never changes: the player always sees the same face under the same sun, with no parallax. So the planet is lit once, as the game loads, into a 2048-texel half-float picture. Each frame lays that picture on a quad 60 km out that follows the camera.

- **Ceres:** hills from noise, then about 10,000 craters stamped on as height, then one pass that works out slopes, marches toward the sun for shadows and lights the ground.
- **The ringed giant:** one pass traces rays at a flattened ball and a flat ring, with each shading the other.
- **Reflections:** hulls and windows reflect a plain ball lit from the same side (`Planet.reflection`). The ball changes no pixel by more than about 2 levels of 255, and the planet adds no other light to the scene.

**What sets the planet's look, and what goes with each part:**

- **Place:** a world has to work in two views. A tug leaves the Meridian's bay nose down (looking along −Y), then its pilot pitches up to the belt (+X). The ringed giant's near ring edge crosses the windscreen on launch, the giant and its rings fill the middle of the turn, and at the end the belt's rocks drift across the rings, with the giant's edge just below them. At 80° across, Ceres comes into the top of the windscreen on launch, fills the middle of the turn, and ends with the belt's rocks skimming its horizon. A 60° Ceres, with no rings to reach further, could do only one of the two. The cab's windows decide this: the windscreen shows about 19° above the nose and 20° below, so judge a new place from the seat.
- **The reticle:** the planet's edge stays about 6° below the point straight out along +X, so the planet isn't behind the reticle when a pilot faces the belt.
- **The rings' lean:** `roll` and `opening` have to leave the sun on the side of the rings the player sees, because only the rings' lit face is drawn right: the sun's direction and the giant's axis, both taken toward the viewer's side, must point less than 90° apart. The giant leans right (`roll` −46°), toward the sun. Leaning the giant left lifts the rings behind the big rocks on the right, but puts the sun behind the rings.
- **The rings' reach:** the giant's rings end 2.33 radii out. At 50° across, the viewer is 2.37 radii from the giant's middle; any larger, and the rings would pass behind the viewer.
- **The sun:** the planet's angle to `SUN_DIRECTION` sets how much of the planet is lit. Moving either one moves the terminator. `SUN_INTENSITY` and `SUN_COLOR` are baked into the picture as the game loads.
- **Keep the planet clear of the sun.** The planet writes no depth, so the sun's disc and glare would shine through it.
- **Haze:** with no depth of its own, the planet counts as sky for the dust pass, and the belt's whole haze hangs in front. That tints the part of the planet near the belt, as it should.
- **Detail:** 2048 texels give Ceres about 1.9 texels per pixel at 1080p. A larger world needs a larger picture. `smallest` in `planCraters` keeps every crater at least a few texels wide, which stops fine craters from shimmering.

**What went wrong, in the order we hit it:**

| Symptom                                                       | Cause                                                                                             | Fix                                                                                                          |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| Small craters stood up as pillars inside big ones             | Each stamp set the ground to its own height                                                       | Craters add to the ground, and older craters inside a bigger, younger one are dropped first (`planCraters`). |
| Craters looked like bottle caps                               | Rims shaped by sines, with regular steps on the walls                                             | Noise shapes the rims, and the steps are faint.                                                              |
| Ceres was as bright as the rocks, so they got lost against it | One albedo for both                                                                               | A darker, more neutral albedo. Lit ground reads about sRGB 50–60, and the rocks' lit faces about 75–110.     |
| A star shape in the middle of craters                         | Noise by bearing, where every bearing meets                                                       | The noise fades out toward a crater's middle.                                                                |
| Black, ragged patches in craters under a high sun             | The shadow march looked up the ground where the ray's point is seen, not straight below the point | Look up `toDisc(normalize(q))`.                                                                              |
| 70–120 ms of planning on the main thread                      | Every crater checked against every bigger one, for 22,000 craters                                 | Fewer, slightly larger craters, and a cheaper check.                                                         |

## Dust

**How it works:** one ray march per pixel of a small target (at most 640 px wide):

1. **Shadowed steps:** 32 jittered steps, growing with distance, out to 1.8 km (the shadows' reach). Each step reads the sun's shadow map.
2. **Far steps:** 14 log-spaced, unjittered steps out to 45 km, with no shadows.
3. **Blur:** a 3 × 3 depth-aware blur smooths the jitter.
4. **Upsample:** a depth-aware upsample in the composite keeps rock edges crisp.

The dust is the sum of two parts:

- **Rock clouds:** a 3D texture gathered on the CPU from every rock (`setDustSources`), broken into clumps by noise.
- **Belt-wide haze:** analytic. It thickens away from the belt's centre, breaks into km-scale clouds, and streams along the ring.

What went wrong, in the order we hit it:

| Symptom                                           | Cause                                                                                                                                        | Fix                                                                                                                                                |
| ------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| Shafts disappeared in an even haze                | Over 2.6 km of haze, a 40 m shadow doesn't register                                                                                          | Gather dust around the rocks.                                                                                                                      |
| A seam where the haze stopped; crisp distant belt | Dust existed only in a box round the field, and the march stopped at 1.5 km                                                                  | A thin belt-wide haze, carried past the march by the far steps.                                                                                    |
| Diagonal hatching in the haze                     | The march's per-pixel jitter, magnified by the small target                                                                                  | The depth-aware blur.                                                                                                                              |
| The haze looked like a uniform band               | One smooth density                                                                                                                           | Clouds at two scales with real gaps, streams along the ring, thicker where the distant belt bunches.                                               |
| Only one area looked cinematic                    | Shedding grew with size, so landmarks dominated; clouds only drawn within 1.5 km; scattering so forward that it was 7× dimmer across the sun | Every asteroid sheds; clouds reach further; a less forward-peaked phase function.                                                                  |
| Then the dust was too thick and even              | Linear shedding                                                                                                                              | Clouds add up and saturate softly where rocks crowd, then a contrast curve: (1 − e^(−shed/1.2))^1.4. Now about half the rock layer is clear.       |
| A grid of little squares in the horizon ring      | Jitter on far steps kilometres long                                                                                                          | No jitter on the far steps; sample each at its geometric middle.                                                                                   |
| No dust looking away from the sun                 | Scattering only forward                                                                                                                      | A backward lobe (the opposition effect, the zodiacal light's gegenschein).                                                                         |
| Starburst (took three rounds; see below)          | Grid-aligned data seen along a grid axis                                                                                                     | A km-scale warp of the lookups.                                                                                                                    |
| Every rock's shadow ran for kilometres            | Physically right: at 2.7 AU a rock's umbra runs about 570 times its radius                                                                   | An art choice: shadows fade out 450 m behind the rock (`SHAFT_LENGTH`). Cheap, because stepping toward the sun stays on the same shadow-map texel. |
| A cloud ended in a flat face                      | Clouds reached the box's top and bottom, which faded over 5% of the box's height (60 m)                                                      | Box tall enough for every cloud, a 150 m fade on every face, source heights bounded. Check that the grid's face layers hold about zero density.    |
| Cloud lookups cost 1.2 ms                         | Lookups far outside the field                                                                                                                | Skip them outside the box.                                                                                                                         |

**The starburst, in detail.** Soft streaks fanned out across the dust from a point. Two wrong fixes came first:

1. **Shadow sampling noise.** Stretching the shadowed march with the same step count made steps longer than rocks' shadows. That was real noise and worth fixing, but not the cause.
2. **Shadow wakes.** The user reported it looked exactly the same.

The user outlined the wedges on a screenshot, which showed they met near the horizon, not at the sun. Switching the dust's shadows off left them in place. A high-pass of the dust buffer (log luminance minus an 8 px blur, amplified about 900×) then showed fine streaks all meeting at the vanishing point of the world's Z axis.

- **Cause:** the clump noise tiles every 170 m and 640 m, and the rock clouds sit in a voxel grid. A line of sight near a grid axis crosses the same column of cells again and again, and each column draws a streak along that axis. In perspective, all the streaks meet at the axis' vanishing point.
- **Fix:** offset every rock-cloud lookup by a slow warp from three extra noise channels: up to 200 m, varying over 2.6 km. Faster or stronger warps folded the noise into fingerprint-like bands. Rotating the noise only moves the vanishing point somewhere else.
- **Telling streaks apart by where they meet:**
  - **At the sun's position on screen:** shadows.
  - **At a world axis' vanishing point:** tiling noise or a voxel grid.
  - **At the screen centre:** something computed in view space.
- **When a fix changes nothing,** the hypothesis is wrong. Switch parts off one at a time (shadows, jitter, clumps, the volume) before tuning anything.

**Dust box limits:**

- **Texture size:** WebGL 2 only promises 3D textures up to 256 a side.
- **Cell size:** about 50 m cells are fine, because no rock's cloud spreads less than about 80 m (σ). Keep σ at least about 1.5 cells, and keep the warp, which also hides the grid.
- **Margin:** at 2.5σ a cloud is down to about 1% density. Size the box so every source has that margin plus the 150 m fade on every face.

## Composing a level's surroundings

- **Players look back.** Looking out from spawn was fine early on. Looking back toward the mothership showed the field ending, crisp distant rocks against black, and no dust. The belt has to continue all the way round, with the same dust and light everywhere.
- **The outskirts fill the gap** between the field and the distant belt: clusters of scenery rock in their own dust, tinted by composition. Like the distant belt they have no collisions, so keep them at least 1.2 km from where ships work.
- **Even spacing reads as a pattern.** 26 clusters at regular angles lined up along the horizon. Now they're placed at random with a minimum gap (1.3 km), at distances from 2.8 to 5.2 km, with varied sizes.
- **Put more where there's nothing else to see.** The side players fly toward has the field. Behind the mothership, the outskirts are all there is, so 6 bigger clusters sit there. Add such passes after the existing ones, so the rest of the layout stays put.
- **The horizon ring is kilometres of haze seen edge-on,** so it goes opaque easily. Once nearer things carry the interest, keep it faint (`ringHaze` 0.3).
- **Big things give scale:** landmarks in the field, giants in the distant belt and gravel around the rocks. Without them everything reads as one size.

## Working method

- **Reproduce the user's exact view.** Screenshots and the user's annotations found causes that guessing didn't. The user's screenshots can be pulled back out of a session's transcript (`.jsonl`) if they've scrolled away.
- **Capture harness** (temporary, never committed):
  - **Hook:** a line in `main.ts` exposing the view: `(window as unknown as { __view: View }).__view = view; // TEMP`.
  - **Receiver:** a tiny Bun server on 127.0.0.1 that saves POSTed PNGs.
  - **Resolution:** emulate a 1280 × 720 viewport, then dispatch a `resize` event so the view renders 1920 × 1080.
  - **Camera:** set it, call `view.post.render(...)` and copy the canvas in the same task. Across an `await`, the game loop takes the camera back.
  - **Faint artefacts:** contrast-stretch the capture or high-pass the dust buffer (read it with `readRenderTargetPixels`).
  - **Comparisons:** stack before/after crops taken from the same camera.
- **Isolate with temporary defines** on the march material (`m.defines.NO_SHADOW = ''; m.needsUpdate = true`), guarded by `#ifdef` in the shader. Remove them before committing.
- **Check numbers, not impressions:**
  - pixel values against the reference palette
  - density in the dust grid's face layers
  - rocks per sector of the ring
  - frame time against the default-settings baseline

## Checklist for a new level's scene

1. **Sun:** direction for the composition you want, intensity and glare from the per-stage table, and the disc size in both constants.
2. **Sky:** the galaxy's orientation, so the core is in view and away from the sun.
3. **Planet:** which world, if any, and where: judge the place from the pilot's seat, on launch and facing the belt.
4. **Layout:** the field from the server, then the client copies (`gravel.ts`, `outskirts.ts`, `BELT_CENTRE` and the `1500` literals in `backdrop.ts`).
5. **Surroundings:** outskirts all round, more where players won't fly; landmarks and giants for scale.
6. **Dust box:** covers the field and outskirts with margin, at most 256 cells a side. After gathering, check the face layers hold about zero density.
7. **Colour:** dust tints for the stage's compositions and the haze tint.
8. **Look from:** toward the sun, away from it along the belt, back past the mothership, along each world axis (the starburst check) and all round the horizon.
9. **Measure** at the default settings against about 5.8 ms.
