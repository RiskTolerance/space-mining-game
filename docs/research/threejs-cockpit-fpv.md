# First-person cockpit view in three.js

Scope: how to give each player a first-person view from inside their Prospector tug, and possibly a small cabin they can walk around in, in this client. This is a research note only. No project code was changed. Checked 2026-11-19 against **three.js 0.187.0** (the installed `client/node_modules/three`; the Context7 docs are for r186) and the project's **`WebGLRenderer` + `EffectComposer`** pipeline. The project doesn't use `WebGPURenderer`.

> **Update, later on 2026-11-19.** While this note was being written, bloom and the `EffectComposer` were removed from `view.ts`. It now calls `renderer.render(scene, camera)` directly, with ACES tone mapping. The two-pass cockpit gets simpler: set `renderer.autoClear = false`, then each frame `renderer.clear()`, render the world, `renderer.clearDepth()`, and render the cockpit scene with its own camera. This replaces the `RenderPass` setup in §3. The bloom-specific advice no longer applies: the bloom threshold for screens, the `RenderPass` ordering gotcha, and bypassing the composer for WebXR. The rest of the plan stands.

> **Update, later still.** Bloom is back as a player setting, in `PostProcess` itself rather than an `EffectComposer`: a five-level chain from quarter resolution, mixed in before tone mapping. The sun's wide glare is drawn analytically in the composite and dimmed by how much of the disc the depth buffer shows. Near-eye emissives (MFDs) will still need keeping dim, or they'll bloom.

> **Update, end of 2026-11-19.** `view.ts` no longer renders straight to the screen. `PostProcess` (`render/post.ts`) renders the world into a 4× MSAA HalfFloat target with a depth texture, ray-marches the belt dust against that depth and the sun's shadow map, then composites and tone-maps to the screen. Draw the cockpit into the same target after the dust march and before the composite, so the march never sees cockpit depth. The composite then needs a mask (stencil, or a flag in alpha) so it doesn't lay the haze over the cockpit too. Use `clearDepth()` between the world and cockpit passes, as above.

> **Crew update.** Tugs now carry two crew, a pilot and an engineer (see "Crew" in [README.md](README.md)). The multi-crew case in §6 is now the main case: each client renders the interior of the tug it's aboard, and the crewmate appears as an avatar in ship coordinates. The engineer needs a second station with clickable panels. A walkable cabin now has real co-op value, though seated stations should still come first. Advice that assumes one pilot no longer applies, notably "leaving the seat means nobody is flying it" and "walking adds no co-op value in Level 1".

> **Decision, 2026-11-19: first-person only.** The game has no third-person or chase camera, so the cockpit view replaces the chase camera instead of sitting alongside it. Two parts of this note no longer apply: the V toggle and chase-view switching in §1, and showing panels in a chase view. Two parts gain priority:
>
> - **Situational awareness** (see Risks) is now critical. It needs a wider canopy, the laser camera and hull camera feeds, and the helmet HUD from the first cockpit stage. The camera feeds and HUD move forward from stage 4.
> - **Stage 2 (client-side attitude prediction and smoothing)** is required, not optional.
>
> When a tug is stowed, the player stays in their seat, and the screens show the Meridian's external feeds. That includes watching the departure, which today uses a pulled-back cinematic camera.

> **Implemented, 2026-11-21: stages 0–2, on whitebox models.** `render/whitebox.ts` builds the tug, its cab and the Meridian in code (no glTF yet). `render/cockpit.ts` is the cab scene and seat camera; `render/post.ts` draws the cab into its own MSAA target and lays it over the world in the composite (after haze and bloom, before the sun's glare, and the cab's frames block the sun's disc). `game/look.ts` is the world-stabilised gaze with head clamps, `input/pointer.ts` the pointer lock, `game/attitude.ts` the attitude prediction (the server sends `turnRate` and `minThrustToTurn` in `Rules`), and `game/snapshots.ts` interpolates positions with Hermite curves and extrapolates up to 1.5 ticks. Horizontal FOV is fixed at 100° for now. Not done yet: the FOV and sensitivity settings, zoom, camera feeds, the helmet HUD, shake and the rest of stage 3.

## TL;DR

**Yes, this is straightforward in three.js.** It also fits the current architecture without server changes for the first version. Key decisions:

1. **The camera comes from a `Cockpit` empty in `prospector.glb`**, like `Drive`/`Laser`. The floating origin already puts your ship at the scene origin, so the eye sits within about 6 m of (0,0,0). Precision is excellent.
2. **Fix the control conflict first.** Today WASD thrust is _camera_-relative and the server turns the nose onto the thrust. If you bolt the camera to the nose, the ship chases its own camera. The cheapest fix keeps the current control feel: a **world-stabilised gaze**. The mouse moves your gaze in world space, clamped to what a strapped-in pilot can turn their head to. Thrust stays relative to the gaze, and the cockpit swings around you as the ship turns.
3. **Draw the cockpit in a second pass** (the "viewmodel" trick). The world renders first with its current near plane. Then a ship-local cockpit scene renders with its own camera (near 0.02 m), using `RenderPass.clear = false` and `clearDepth = true`. It works in every browser, doesn't touch the existing custom shaders, and the bloom pass still applies to both. Reversed-Z is the single-pass alternative, needed later for WebXR.
4. **Latency: predict the ship's attitude on the client.** The own ship is drawn about 100 ms in the past plus a round trip, so there's lag even on localhost. Orientation only matters for looks on the server (collisions use spheres, mining ignores facing). The client can run the same "turn toward the heading" rule locally with no lag. Full position prediction with reconciliation is optional and can come later.
5. **Diegetic screens are drawn by the game**, using `CanvasTexture` multi-function displays (MFDs) fed by the same `HudState` the Svelte HUD reads. An optional render-target camera feed shows the laser camera. Svelte keeps the screen-space HUD, recast as the helmet HUD. For minigames, a "focus" mode lets a Svelte panel take over, aligned to the 3D screen. That needs a small intents channel in `Ui`.
6. **A walkable interior is feasible but optional.** Simulate it in ship-local coordinates in the cockpit scene, with mag boots in zero g and three-mesh-bvh collision. Movement is client-authoritative. With one pilot per tug in Level 1, nobody else sees your interior, so the protocol only needs a `station` (seated/unseated) flag.

## Starting point (what matters in the current code)

- `view.ts`: one `Scene`, a `PerspectiveCamera(60, …, 1, 200_000)` driven by `OrbitControls` around a point 7 m above the ship, and `EffectComposer` → `RenderPass` → `UnrealBloomPass` → `OutputPass` into a 4× MSAA HalfFloat target. The floating origin offsets `world` by `-origin`, where `origin` is the own ship's interpolated position. `project()`, `aim()` and `cameraWorld()` assume the camera is unparented (`camera.position + origin`).
- `main.ts`: thrust is `movementAxes(keys).applyQuaternion(view.camera.quaternion)`, and the target is picked along `view.aim()`. Both run _before_ `controls.update()`, so markers use last frame's camera. That's invisible in chase view but would make markers lag the view during first-person head turns.
- `world.rs` `fly_ships`: velocity integrates the world-space thrust whichever way the ship faces. Orientation then slerps toward `look_rotation(heading)` at `TURN_RATE = 4/s`, where heading is the mining target, else the thrust. **Orientation isn't used by any server rule**, so it only affects how the ship looks.
- `snapshots.ts`: linear position lerp and orientation slerp between 30 Hz snapshots, 100 ms behind, with `t` clamped to [0, 1], so a late snapshot freezes and then jumps.
- `prospector.glb`: empties `Drive` (0, 0, 8.3) and `Laser` (0, −1.32, −8.73), one hull mesh, 5.5k triangles. **The `Glass` material is a narrow band**: x ±1.7 m, y 0.7–1.4 m, z −7.4…−5.2 (glTF frame). The canopy will probably need enlarging for a usable view out.

## 1. Cockpit camera

**Anchor.** Add a `Cockpit` empty at the pilot's eye, roughly (0, 1.0, −5) in glTF axes, just behind the glass, and a `Seat` empty if the seat isn't facing exactly −Z. `models.ts` currently stores anchors as positions only (`getWorldPosition`). Extend `prepare()` to keep the world quaternion too, and add `"Cockpit"` to `ANCHOR_NAMES`.

**Rig, not parenting.** Two coordinate frames, one pose chain:

- The **cockpit scene** is in ship-local coordinates and never moves. Its camera sits at `Cockpit` plus the head rotation, shake and g-lag offsets.
- The **world camera** is that same pose with the ship's orientation applied. The own ship is at the scene origin (floating origin), so no translation is needed.

```ts
// view.ts, once per frame in sync(), before markers/targeting read the camera.
// head: ship-local rotation of the pilot's head; S: own ship orientation (predicted, §2).
cockpitCamera.position.copy(cockpit.eye).add(feel.offset); // ship-local metres
cockpitCamera.quaternion.copy(cockpit.seat).multiply(head).multiply(feel.rotation);
camera.position.copy(cockpitCamera.position).applyQuaternion(S); // own ship is at the origin
camera.quaternion.copy(S).multiply(cockpitCamera.quaternion);
camera.updateMatrixWorld();
```

The world camera stays unparented, so `project()`, `cameraWorld()`, the starfield and sun (`position.copy(camera.position)`) and `Dust` keep working unchanged. Parenting the camera to the ship root would also work, but it would break those helpers, which read `camera.position` as scene coordinates.

**Gaze model.** Keep a world-space `gaze` quaternion driven by the mouse. Each frame, express it in the seat frame, clamp it, and write the clamp back so the mouse stops at the limit. Roll comes from the ship, because heads don't counter-roll:

```ts
local.copy(S).multiply(cockpit.seat).invert().multiply(gaze);
euler.setFromQuaternion(local, "YXZ");
euler.set(clamp(euler.x, -1.0, 1.2), clamp(euler.y, -2.3, 2.3), 0); // ≈ −57°…+69° pitch, ±130° yaw
head.setFromEuler(euler);
gaze.copy(S).multiply(cockpit.seat).multiply(head);
```

Thrust in `main.ts` uses the **gaze**, not `view.camera.quaternion`: shake and g-lag must never steer the ship or move the targeting. W burns toward where you look and the cockpit swings onto it. S still does the server's flip-and-burn, and the yaw clamp drags your view round to face retrograde, which is what a real pilot would see. A "mouse-flight" scheme is an alternative: the mouse steers an aim point, and free-look is on a held key. It needs an `aim` field in `Input` that the server prefers over thrust as the heading. Keep it as a playtest option, not the default.

**Mouse.** Write a small `input/pointer.ts` that uses `canvas.requestPointerLock({ unadjustedMovement: true })`, falls back to no options where that's rejected, and accumulates `movementX/Y`. Use it rather than `PointerLockControls`. That class rotates the camera directly in world space and clamps only pitch (`minPolarAngle`/`maxPolarAngle`), not yaw. Its `lock(unadjustedMovement)` is a useful reference. Pointer lock needs a click and is released by Esc, so `Ui` should show a "click to take the controls" prompt when it's unlocked.

**Switching.** Make **V** toggle chase and cockpit. Going in, dolly the chase camera to the eye over about 300 ms, then cut: hide the own hull and enable the cockpit pass. Coming out, set `OrbitControls` back behind the gaze at the remembered distance, re-enable it and run `controls.update()`. Docked and the departing/complete cinematics always force chase. `OrbitControls` is `enabled = false` in the cockpit.

**FOV.** `PerspectiveCamera.fov` is vertical. Store a horizontal FOV setting (default 100°, range 80–115°) and derive the vertical one from the aspect, capping horizontal at about 120° on ultrawide screens. At 16:9, 100° horizontal is about 70° vertical, against today's 60°. Hold **Z** to zoom to about 30° vertical for spotting rocks. Both cameras must share fov and aspect. On every FOV change, call `updateProjectionMatrix()` on both and `particles.setViewport()`.

## 2. Latency

The own ship's view of its input arrives after the input throttle (≤33 ms), RTT/2, the wait for the next tick (≤33 ms), RTT/2 and the 100 ms interpolation delay. **That's about RTT + 120–170 ms: noticeable even on localhost, and nauseating in first person if the view direction follows it.** Two things already help: the gaze is local, so mouse look has no lag at all, and the 30 Hz linear slerp steps are hidden.

Minimum viable fix, with no change to the protocol's semantics:

1. **Predict attitude.** Add `game/attitude.ts`, which ports `look_rotation` and the heading rule (cut rock, else thrust above 0.05, else hold) and slerps a local `predicted` quaternion at render rate with `1 - exp(-TURN_RATE·dt)`. Use it for the camera and for drawing your own ship. While docked, during cinematics, or when it's more than about 25° from the latest snapshot, slerp it toward the server's value. The two converge to the same heading, so divergence is brief. Move `TURN_RATE` into `Rules` rather than duplicating the constant.
2. **Smooth your own position.** Snapshots already carry velocity, so use cubic Hermite interpolation (position plus velocity) for the own ship instead of a lerp. Allow up to about 1.5 ticks of extrapolation when the buffer runs dry. In first person, every freeze and jump of the current clamp is a full-screen judder.
3. **Predict the feedback, not the physics.** Start the plume, rumble and shake on key-down locally, and let the server's motion catch up.

**Full motion prediction**, if docking or close mining feels mushy: add `seq` to `ClientMsg::Input` and `input_ack` to `PlayerState`. The client keeps an input ring buffer. On each snapshot it resets the own ship to that tick's raw state and replays the unacknowledged inputs in fixed 1/30 s steps, using a TypeScript port of `fly_ships` (accel, boost, laden penalty, drag, `push_out` against nearby rocks and the hull capsule). It then blends visual error out over about 150 ms (see Gambetta). Your ship is then drawn in the present and everyone else about 100 ms + RTT/2 behind, which is fine for co-op. It takes 3–5 days with golden tests shared with `world.rs`. A Rust→WASM build of the flight step would guarantee parity but isn't worth it yet.

## 3. Rendering the interior

**Depth.** Today the camera is near = 1 m, far = 200 km. Standard 24-bit depth resolution is roughly d²/(near·2²⁴). At near = 0.05 m that's about 3 mm at 50 m, 0.3 m at 500 m and 30 m at 5 km. That's borderline for the mothership's hull detail at a kilometre or two.

| Option                               | How                                                                                                                                        | Pros                                                                                                                                                             | Cons                                                                                                                                                           |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Two-pass viewmodel** (recommended) | World `RenderPass`, then cockpit `RenderPass` with `clear = false`, `clearDepth = true`; cockpit camera near 0.02 / far 50                 | Works everywhere. World near can stay at 1 m (or go up to 2 m in the cockpit). Rocks that clip the nose never poke into the cabin. Cockpit lighting is isolated. | The world is shaded under the cockpit (overdraw). No world-to-cockpit shadows. Not usable in WebXR, because near/far can't change within a frame there.        |
| **Reversed-Z**                       | `new WebGLRenderer({ reversedDepthBuffer: true })` plus a `DepthTexture(…, FloatType)` on the composer target (gives `DEPTH_COMPONENT32F`) | One scene and pass, near 0.05 m, near-uniform precision, early-Z kept. three.js flips the projection for `ShaderMaterial`s automatically.                        | Needs `EXT_clip_control`: about 95% of Chrome, 99% Safari, 68% Firefox (web3dsurvey). Construction-time only, so you need a fallback.                          |
| Logarithmic depth                    | `logarithmicDepthBuffer: true`                                                                                                             | Works everywhere                                                                                                                                                 | Writes `gl_FragDepth`, which disables early-Z. `glow.ts`, `particles.ts` and `Dust` are custom `ShaderMaterial`s and would each need the `logdepthbuf` chunks. |

```ts
const worldPass = new RenderPass(this.scene, this.camera);
const cockpitPass = new RenderPass(this.cockpit.scene, this.cockpit.camera);
cockpitPass.clear = false; // keep the world's colour
cockpitPass.clearDepth = true; // cockpit always in front of the world
this.composer.addPass(worldPass);
this.composer.addPass(cockpitPass); // must directly follow worldPass (see below)
this.composer.addPass(this.bloom);
this.composer.addPass(new OutputPass());
```

Gotcha, checked in the 0.187 source: `RenderPass.render` calls `renderer.clearDepth()` _before_ `setRenderTarget(readBuffer)`. It clears whatever target is bound, which is correct only when the previous pass rendered into the same `readBuffer` without swapping. The cockpit scene needs `background = null`. Set `cockpitPass.enabled` from the camera mode.

**Own hull.** In cockpit mode, hide your own ship's `body` clone in the world pass. Either set `visible = false` (`ShipRenderer.sync` needs the own `EntityId`) or put it on a layer the world camera disables. Keep the plume and beam: the beam is visible through the windows. Model the bits of nose you can see out of the window into the cockpit mesh.

**Bloom and tone mapping.** Both passes write linear HDR into the same target, so bloom and ACES tone mapping apply to the cockpit too. Keep MFD and indicator emissive below the bloom threshold (0.82), or near the eye they'll bloom across the screen. Let the sun through the window bloom: that's the good kind.

**Lighting.** The cockpit scene has its own lights:

- A `DirectionalLight` whose direction is `SUN_DIRECTION` rotated by the inverse ship orientation each frame, so sunlight sweeps across the cabin as the ship turns. Optionally it casts one small (1024²) shadow map through the window frames. Update it only when the attitude changes (`shadowMap.autoUpdate = false`).
- Low fill lights.
- Emissive screens.

Reuse the world's environment map with `scene.environmentRotation` set from the inverse ship rotation, so reflections match the world. Bake AO/light maps in Blender so the cockpit stays cheap.

**Canopy glass and visor.** Don't use `MeshPhysicalMaterial.transmission`. It renders an extra transmission pass, and in the two-pass setup it couldn't see the world anyway. Use a thin transparent `MeshStandardMaterial` (opacity about 0.05) with env reflections and a scratch/dirt roughness texture that catches sun glare. Do the helmet visor as a `ShaderPass` between bloom and `OutputPass`, with vignette, faint edge distortion, and grey-out at high g. Make it switchable.

## 4. Diegetic displays and interaction

**MFDs: the game draws them.** Add `render/mfd.ts`, which owns 2–3 `CanvasTexture`s (512×256 or 512×512) mapped onto `MFD_*` meshes from the interior model. It redraws on the existing 100 ms HUD cadence and sets `texture.needsUpdate = true` only when content changes. Feed it the same plain `HudState` that `main.ts` already builds for `ui.hud`. That makes `HudState` the single "ship computer" with two views of it: Svelte panels and cockpit screens. The Svelte rule holds because Svelte still never imports three.js, and the MFD code never touches Svelte. Use high contrast, 2× resolution and `anisotropy = renderer.capabilities.getMaxAnisotropy()` so the text stays legible at an angle.

**Camera feed.** A `LaserCam` empty on the emitter feeds a 256² `WebGLRenderTarget`, rendered every third or fourth frame before `composer.render()` with `renderer.setRenderTarget(rt); renderer.render(scene, feedCam); renderer.setRenderTarget(null)`. It's shown on the centre MFD. It's realistic, and it fixes the real problem that a cockpit view can't see the laser cutting below the nose. Exclude dust and particles with layers to keep it cheap.

**Alternatives considered:**

- **`CSS3DRenderer`.** Svelte could mount into the element a `CSS3DObject` wraps. But DOM always draws above the WebGL canvas: the punch-through trick needs an alpha canvas, which fights the opaque composer output. DOM also gets no bloom, lighting or visor, doesn't work in immersive WebXR, and the docs say it needs 100% browser zoom. Not for MFDs.
- **HTML-in-Canvas.** `texElementImage2D` would let Svelte DOM become a WebGL texture with correct occlusion, which is the ideal long-term answer. It's a Chrome-only origin trial (Chrome 148–150), so watch it but don't build on it.

**Interaction.** Use a centre reticle, which works under pointer lock and maps directly to WebXR controller rays later:

```ts
raycaster.setFromCamera(CENTRE /* Vector2(0, 0) */, cockpit.camera);
raycaster.layers.set(INTERACT_LAYER); // only Int_* meshes and MFD faces
const hit = raycaster.intersectObjects(cockpit.interactables, false)[0];
// hit.object.userData.id → "breaker_3"; hit.uv → canvas pixel for MFD soft keys
```

`Ui` gets a `cockpit` slice (mode, pointer locked, reticle hover label) so Svelte can draw the reticle and a prompt like "[F] Reset breaker". **Minigames**, coordinated with the maintenance-minigame research: on interact, ease the camera to a canned "focus pose" facing the panel squarely and release pointer lock. `main.ts` projects the panel's corners to an axis-aligned rect in `ui.focus`, and Svelte renders the minigame there as normal DOM with Tailwind. That needs one addition to the bridge: an **intents channel** such as `ui.intents.push({ kind: "interact", … })` or a callback that `main.ts` installs, because the UI is currently read-only. Outcomes that change the game go to the server as a `ClientMsg::Interact`. The 3D screen shows a simplified version when you're not focused.

## 5. Walkable interior ("their own playable area")

**Frame.** The cockpit scene is already ship-local, so the walkable interior lives there too. The player simulates in metres relative to the hull, so the ship's motion and the 30 Hz interpolation never jitter the walk. The world camera is still ship pose ∘ head pose.

**Gravity, realistically.** The tug accelerates at 3 g (9 g boosting), and that pushes everything toward the drive (+Z). Nobody walks around under that. A Level 1 tug has one crew, so **leaving the seat means nobody is flying it**: the server should zero thrust while unseated, and the ship coasts in zero g. So:

- Default to **mag boots**: walk on the tagged deck (−Y, ship-local) like a normal FPS walker, with a jump that becomes a slow float to the next surface.
- Under any residual acceleration, apply apparent gravity `-a_ship` in ship-local axes. That gives bumps on collisions now, and for future multi-crew ships it means falling aft when the pilot burns.
- Handhold push-off floating is a nice later mode, and natural in VR.

**Collision**, cheapest first:

1. **Hand-authored boxes and capsules** (`Collision_*` empties) with capsule-vs-AABB code. About 150 lines is enough for a 3 × 3 × 6 m cabin.
2. **three-mesh-bvh**: a capsule shapecast against a hidden collision mesh, as in its `characterMovement` example. Pure JS, synchronous, triangle-accurate.
3. **Rapier (`@dimforge/rapier3d-compat`)**: `world.createCharacterController(offset)`, `computeColliderMovement`, `setUp()` (handy to switch between mag-boot "down" and thrust "down"), autostep and snap-to-ground. It's a WASM download of a megabyte or so plus an async init. Worth it only if you want loose physics props, like a floating toolbox. It's Rust-native, so the server could share it if interiors ever become server-simulated.

**Authority.** Interior movement should be client-authoritative: this is co-op, so there's no cheating concern, and it avoids prediction work. Level 1 needs only `PlayerState.station: Seat | Cabin`. The server ignores thrust and laser input while you're in the `Cabin`. **Effort: 4–7 days of code plus interior art.** Most of the value of the maintenance minigames probably comes from a swivel seat that reaches 3–4 panels. Do that first, and only build walking if the minigames need stations out of reach.

## 6. Multiplayer

Each client renders only its own cockpit scene. Other players' tugs use the exterior model as today, still tagged by `Markers`. The only per-ship change is hiding your own hull. For future multi-crew ships:

- Avatars live in **ship-local** coordinates: `ClientMsg::Avatar { local_position, look }` at about 10–15 Hz, relayed in `PlayerState.avatar`.
- Interpolate avatars in the ship frame, separately from the ship's world interpolation, to avoid compounded jitter.
- Draw avatars in the interior scene of the ship _you_ are in, keyed by ship `EntityId`. Avatars in other ships are invisible, or shown as low-detail figures behind windows.
- Stations (pilot, laser operator, engineer) decide who owns which input.

## 7. Feel

- **Shake**: a trauma value (squared for amplitude, decaying over time) sampling the existing `Noise3`. Throttle sets a low rumble, boost adds a high-frequency buzz, and collisions add impulses. Detect collisions when the own ship's velocity changes more than thrust can explain. Shake applies to the render camera only, never to gaze, thrust or targeting.
- **G-force head lag**: a critically damped spring on the head offset, driven by ship-local acceleration (from predicted or Hermite velocity). Soft-clamp it to about 4 cm, because 9 g would otherwise throw the head across the cabin. Add a slight lean into turns and a +3° FOV kick on boost.
- **Screen**: grey-out and vignette when sustained over about 5 g, and laser flicker on cockpit surfaces through a light synced to the beam.
- **Sound**: only in-cockpit sound, since there's no sound in vacuum. Procedural Web Audio covers it: low-passed noise plus a 40–60 Hz drive rumble scaled by throttle, RCS thumps when the thrust vector changes, laser hum and crackle (hiss for ice, grind for metal), hold-filling clunks, gimbal whine scaled by turn rate, alarms (hold full, recall) and band-passed radio from the Meridian. Put the `AudioListener` on the cockpit camera, so `PositionalAudio` on panels localises alarms. Pointer lock's click provides the gesture `AudioContext` needs to start.

## 8. WebXR

Seated VR is a natural fit for a cockpit, because the frame is a comfort anchor. Treat it as 1–2 weeks of work, later. Constraints checked in the source:

- `WebXRManager.updateCamera` sets the camera's pose relative to `camera.parent` (the "dolly"), and near/far changes apply only on the _next_ frame. So the two-pass near/far trick is out, and XR needs one pass with reversed-Z, with the cockpit group parented under your ship's root.
- `EffectComposer` output doesn't reach the XR framebuffer (a black screen is the usual symptom), so post-processing has to be bypassed while presenting, and bloom is lost.
- `Raycaster.setFromXRController()` exists for controller rays.

Decide now, to keep the door open:

- Build the cockpit as a self-contained `Group` that can live in its own scene or under the ship root.
- Use the rig chain ship → seat → head, so the headset pose slots in as `head`.
- Gameplay reads a `gaze`/ray abstraction, never `camera.quaternion`.
- Show essential information in 3D (MFDs), not only in the DOM.
- Make interaction ray-based.
- Make every effect that moves the head (shake, g-lag, FOV kick) switchable, since VR must disable them.
- Keep the game readable without bloom.
- Model at true scale in metres.

## 9. Performance

- **Cockpit pass**: target 30k triangles or fewer and 40 draw calls or fewer, with merged static meshes, an atlas and baked lighting. That's small next to the asteroid field. **MFDs**: about 0.5 MB of texture upload per screen at 10 Hz, which is negligible. **Camera feed**: one low-res world render every 3–4 frames.
- **Fill rate is the real laptop cost.** DPR 2, with a 4× MSAA HalfFloat target and bloom, on a 2560×1600 MacBook screen is already heavy. The two-pass approach shades world pixels the cockpit then covers.
  - Done: the 3D view renders at most 1920 × 1080 pixels by default, whatever the screen (`DEFAULT_RENDER_PIXELS` in `render/view.ts`), so perf is measured against one target. Players can pick 720p, 1440p or Native in settings (Esc). At 1080p with 4× MSAA the chase view costs about 5 ms a frame on an M3 Pro. About 2.7 ms of that doesn't depend on resolution (draw calls and shadow maps). Native on a 16" MacBook Pro or a 4K monitor costs about 7.5 ms.
- Mitigations:
  - **dynamic resolution**: step the pixel ratio 2 → 1.5 → 1.25 when frame time is over 17 ms;
  - **stencil the windows**: draw the window shapes to stencil first, then have the world pass test them. The composer target needs `stencilBuffer: true`. Only about 30% of the screen is window, so this can more than pay for the cockpit;
  - shadow maps updated only on attitude change.
- **Reversed-Z** keeps early-Z. Log depth doesn't, so it's the slow option of the three.

## Recommended implementation plan

| Stage                             | What                                                                                                                                                                                                                                                                            | Files                                                                                                                                                                                                                                                                                                      | Effort                       |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------- |
| **0. Assets**                     | In `prospector.blend`, add `Cockpit` (and `Seat`) empties, enlarge `Glass`, and greybox an interior exported as `prospector-interior.glb`: shell, seat, console, `MFD_L/C/R` (0–1 UVs), `Int_*` interactables, `Collision_*`, `LaserCam` empty. Update the README models table. | `assets/`, `client/public/models/`                                                                                                                                                                                                                                                                         | 1 d greybox; 3–5 d final art |
| **1. Cockpit camera**             | Camera mode and V toggle; ship-local cockpit scene and camera; second `RenderPass`; hide own hull; gaze with head clamps; pointer lock; FOV setting; set the camera pose before targeting and markers; thrust from gaze. No server change.                                      | `render/view.ts`, new `render/cockpit.ts`, `render/ships.ts` (own id, hide body), `render/models.ts` (anchor rotation, interior load), new `input/pointer.ts`, `input/keyboard.ts` (V, Z, F), `main.ts`, `ui/state.svelte.ts` (`cockpit` slice), `App.svelte` and new `Reticle.svelte`, `HelpPanel.svelte` | 2–3 d                        |
| **2. Latency**                    | Predicted attitude; Hermite and short extrapolation for own ship; local plume, sound and shake on key-down; `turn_rate` in `Rules`.                                                                                                                                             | new `game/attitude.ts`, `game/snapshots.ts`, `server/src/protocol.rs` and `game/world.rs` (`Rules`), `bun run gen:protocol`                                                                                                                                                                                | 1–2 d                        |
| **3. Look and feel**              | Synced sun, `environmentRotation`, glass, visor `ShaderPass`, shake and g-lag, procedural cockpit audio.                                                                                                                                                                        | `render/cockpit.ts`, new `render/feel.ts`, new `audio/cockpit.ts`                                                                                                                                                                                                                                          | 3–4 d                        |
| **4. Displays and interaction**   | `CanvasTexture` MFDs from `HudState`; laser camera feed; reticle raycast; focus mode with Svelte panel and a `Ui` intents channel; `ClientMsg::Interact`, agreed with the minigame thread.                                                                                      | new `render/mfd.ts`, new `game/interact.ts`, `ui/state.svelte.ts`, new `ui/FocusPanel.svelte`, `protocol.rs`, `world.rs`                                                                                                                                                                                   | 3–5 d                        |
| **5. Walkable cabin** (optional)  | Unbuckle and sit; mag-boot walker (three-mesh-bvh via `bun add`); `PlayerState.station`, with thrust ignored when unseated.                                                                                                                                                     | new `game/interior.ts`, `render/cockpit.ts`, `protocol.rs`, `world.rs`                                                                                                                                                                                                                                     | 4–7 d plus art               |
| **6. Full prediction** (optional) | `Input.seq`, `PlayerState.input_ack`, TS port of `fly_ships` and `push_out`, replay, error smoothing, golden tests.                                                                                                                                                             | new `game/prediction.ts`, `main.ts`, `protocol.rs`, `world.rs`                                                                                                                                                                                                                                             | 3–5 d                        |
| **7. WebXR** (later)              | `xr.enabled`, VR button, reversed-Z single pass, bypass the composer, controller rays, comfort options.                                                                                                                                                                         | `render/view.ts`, `render/cockpit.ts`, new `input/xr.ts`                                                                                                                                                                                                                                                   | 1–2 wk                       |

Run `bun run check` at each stage. Stages 1 and 2 together give a playable cockpit in about a week.

## Risks and open questions

- **Control feel.** World-stabilised gaze plus flip-and-burn is untested. The flip drags your view to retrograde, which may disorient. Playtest it against mouse-flight early in Stage 1.
- **Situational awareness.** The current canopy band is narrow and the laser is below the nose. Mining and docking may get harder without the chase camera. The laser-camera MFD and the visor markers have to carry this, or players will just stay in chase view.
- **Motion sickness.** First-person ship rotation, shake and the 30 Hz snapshot cadence all hit harder in first person. Stage 2 isn't optional for a first-person mode that feels good. Keep shake and g-lag subtle and switchable.
- **`RenderPass.clearDepth` ordering.** Clearing depth depends on the bound target. A pass inserted between the world and cockpit passes would silently break the overlay.
- **Bloom on near-eye emissives.** MFDs need tuning or selective bloom.
- **The Svelte bridge becomes two-way** for minigames. Agree on the intents shape with the minigame thread so `Ui` stays the only boundary.
- **Reversed-Z** isn't universal (Firefox about 68%) and is construction-time only. If XR happens, there are two depth paths to maintain.
- **Pointer lock UX.** Esc is reserved by the browser. `unadjustedMovement` isn't supported everywhere, so a fallback is needed. Safari behaves differently.
- **Is walking worth it in Level 1?** One crew per tug means walking adds no co-op value until multi-crew ships exist. Recommendation: a swivel seat first.
- **Unverified.** The Rapier WASM size is a third-party estimate. The HTML-in-Canvas trial status beyond Chrome 150 wasn't confirmed. The web search budget ran out before the camera-shake talk link could be checked.

## Sources

**Context7, three.js r186** (`/mrdoob/three.js/r186`), checked against the installed 0.187.0 source:

- `WebGLRenderer` options: `logarithmicDepthBuffer` (uses `gl_FragDepth`, disables early-Z), `reversedDepthBuffer` (requires `EXT_clip_control`), `capabilities.reversedDepthBuffer`.
- `RenderPass` `.clear`, `.clearDepth`; `Renderer.clearDepth()`; `webgl_postprocessing_backgrounds` (`renderPass.clear = false`).
- `Layers`, `Object3D.layers`, `Raycaster.layers`.
- `WebXRManager.updateCamera`; source: `src/renderers/webxr/WebXRManager.js` (pose relative to `camera.parent`; near/far "won't apply until the next frame", #18320).
- `PointerLockControls.lock(unadjustedMovement)`, `pointerSpeed`; source: polar-angle clamp only.
- `CSS3DRenderer` limitations and the `css3d_mixed` example.
- `CanvasTexture` manual and examples; `webgl_rtt` (`setRenderTarget`); `WebGLRenderer.transmissionResolutionScale`; `Audio`/`AudioListener`.
- Installed source: `examples/jsm/postprocessing/RenderPass.js` (`clearDepth()` before `setRenderTarget`); `src/renderers/webgl/WebGLTextures.js` (`FloatType` depth → `DEPTH_COMPONENT32F`); `src/core/RenderTarget.js` (`depthTexture` option); `src/core/Raycaster.js` (`setFromXRController`); `src/scenes/Scene.js` (`environmentRotation`).

**Web:**

- EXT_clip_control support: https://web3dsurvey.com/webgl/extensions/EXT_clip_control
- `reverseDepthBuffer` → `reversedDepthBuffer` rename: https://discourse.threejs.org/t/reversedepthbuffer-works-instead-of-reverseddepthbuffer/90954
- Setting reversed depth at runtime: https://discourse.threejs.org/t/can-three-js-dynamically-set-reverseddepthbuffer-what-is-the-proper-way-to-do-it/90217
- Post-processing in WebXR: https://discourse.threejs.org/t/is-it-possible-to-use-threejs-postprocessing-in-web-vr/36333 and https://github.com/ecto/vcad/pull/174
- three-mesh-bvh: https://cdn.jsdelivr.net/npm/three-mesh-bvh@0.9.10/README.md, https://gkjohnson.github.io/three-mesh-bvh/example/bundle/characterMovement.html, https://gkjohnson.github.io/three-mesh-bvh/example/bundle/shapecast.html
- Rapier character controller: https://rapier.rs/docs/user_guides/javascript/character_controller/
- HTML-in-Canvas origin trial: https://developer.chrome.com/blog/html-in-canvas-origin-trial and https://github.com/WICG/html-in-canvas
- Client-side prediction and reconciliation (Gambetta): https://www.gabrielgambetta.com/client-side-prediction-server-reconciliation.html
- Camera-shake "trauma" model: Squirrel Eiserloh, "Math for Game Programmers: Juicing Your Cameras With Math", GDC 2016 (link not re-checked).
