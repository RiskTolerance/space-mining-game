# Visual identity

Decided 2026-11-19. This is the short form. The full system is published as the **Meridian Visual Identity** design system: https://claude.ai/artifact/7TXjg1GCqizSE7Yg8zPxDo (private until shared).

- **Contents:** tokens for colour, type, spacing, radii, strokes and shadows, a brand book in three sections (README, Livery and wear, Screens), eight component cards and a cover.
- **Grounding:** the real-world sources are in [visual-references.md](../research/visual-references.md).

## Decided

| Question | Answer                      | In practice                                                                                                                                                              |
| -------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Mood     | **Aerospace that wears in** | Precise and clean at departure. By stage 5 the ship is patched, dusty, part Earth-built and part aboard-made.                                                            |
| Screens  | **Stylised sci-fi**         | Layered, animated, cinematic, but always on a real surface (helmet visor, cockpit MFD, placard, hull) and never holographic.                                             |
| Accent   | **Safety orange**           | Hull: what you grab, rescue or must not hit. Screens: what is yours or in progress. Never decoration, never a status.                                                    |
| Builder  | **International agency**    | Member-state flags, English labels with a second line in each module's builder language, an agency insignia and a mission patch. The agency's name is still open, below. |

## The rules in brief

**Two themes, one set of names.** `screen` (dark) is for MFDs, the helmet HUD and menus; `placard` (light) is for printed labels and the hull.

**Quiet and dark.** A healthy tug's screens are white and grey. Colour appears only for meaning:

| Token     | Screen hex                                          | Meaning                                                 |
| --------- | --------------------------------------------------- | ------------------------------------------------------- |
| `accent`  | `#ff7a2e`                                           | yours, or in progress                                   |
| `nominal` | `#5fe0b4`                                           | in range, docked, met                                   |
| `caution` | `#ffd34d`                                           | act soon; always with ◆ and the word                    |
| `warning` | `#d42a36`                                           | act now; a filled block with white text, never red text |
| `crew`    | `#9eb0ff`                                           | the other tug's world marker only                       |
| resources | ice `#9fd6ff`, nickel-iron `#b39a74`, PGM `#d9cffc` | always with a name or glyph                             |

Neutrals are `ground` `#080b0e`, `panel` `#0e1419`, `ink` `#e3edf1`, `ink-dim` `#9aabb5`, `ink-faint` `#71848f` and `line-strong` `#5b6f7c`. Every text pair passes 4.5:1 in both themes.

**Paint and materials.**

- Livery: `livery-orange` `#ff5a12`, `livery-hazard` `#ffc20f` and `livery-ink` `#141618`.
- Hull base colours: `mat-hull-white` `#e2dfd6` → `mat-hull-worn` `#cfc6b1`, `mat-mli-gold` `#c4943a`, `mat-graphite` `#2b3036`, `mat-printed` `#5e5953`, `mat-regolith` `#6e6152` and `mat-stain` `#8e8371`.

**Type.** All three faces are open-licence:

| Face                       | Use                                                        |
| -------------------------- | ---------------------------------------------------------- |
| B612                       | screen text; drawn by Airbus and ENAC for cockpit displays |
| B612 Bold                  | every number                                               |
| Sofia Sans Extra Condensed | markings, titles and placards                              |

Every digit of B612 is equally wide (0.65 em, as wide as B612 Mono's), so a number holds still while its digits change. Only B612 Mono's point is wider, which leaves a gap in a number such as 18.0, so the cab does without B612 Mono.

Screen text is at least 0.4° of visual angle at the eye, doubled for a game screen. No Eurostile-style faces.

**Shape and line.**

- Screens are square, with corners cut at 45°. Only physical things are rounded.
- Vectors use four weights: 1, 1.5, 2 and 3 px.

**Wear.** Wear is mostly roughness, dust, contamination halos, cracked foil and patches. There's no rust and little fading.

- The final game will use PBR materials. The `mat-` tokens are their base colours (albedo); roughness, normal and mask maps carry the wear. The flat wear specimens in the design system (the hull marking and placard cards) are placeholders until those materials exist.

- Upgrades bought with surplus are built aboard in `mat-printed` and stay visibly unpainted.
- Each tug carries its numeral (01, 02) on one shared fleet livery: white with orange bands.

**Labels.** There are four categories, each with its own look:

| Category          | Look                                       |
| ----------------- | ------------------------------------------ |
| Identification    | white plate                                |
| Caution           | yellow                                     |
| Emergency stop    | a red button on a yellow plate (ISO 13850) |
| Rescue and egress | orange                                     |

Placard wording follows Simplified Technical English.

**Light.** How the belt's light, dust, rocks and sky are built, the constants that set each level's look, and the mistakes to avoid are in [belt-rendering.md](belt-rendering.md).

- One hard sun, with fill only from hardware (floods, spotlights) and bounce. Its strength is set so ships and rocks share one exposure: sunlit C-type rock reads about `#3F3E3B` and white hull stays just short of clipping (intensity 3.5 at the mid belt; it was 6, about 1.4 stops too bright).
- Sunlight per stage. Physically it falls as 1/r², 17× from the inner belt to Saturn's rings. A camera at fixed exposure would see all of that; an adapted eye would hardly notice, since even 1.4 klx is far above indoor light. The game should split the difference: light scaled by (1/r²)^0.35, so each leg out reads a little dimmer and the stars and galaxy grow relatively stronger, while rocks stay readable. The sun's disc shrinks as 1/r.

  | Stage          | AU   | Of Earth's light | Illuminance | Sun's disc | Fixed exposure | Suggested |
  | -------------- | ---- | ---------------- | ----------- | ---------- | -------------- | --------- |
  | 1 Inner belt   | 2.3  | 19%              | 24 klx      | 0.23°      | 4.8            | 3.9       |
  | 2 Mid belt     | 2.7  | 14%              | 17 klx      | 0.20°      | 3.5            | 3.5       |
  | 3 Outer belt   | 3.1  | 10%              | 13 klx      | 0.17°      | 2.7            | 3.2       |
  | 4 Hildas       | 4.0  | 6.3%             | 7.8 klx     | 0.13°      | 1.6            | 2.7       |
  | 5 Trojans      | 5.2  | 3.7%             | 4.6 klx     | 0.10°      | 0.94           | 2.2       |
  | 6 Saturn rings | 9.55 | 1.1%             | 1.4 klx     | 0.06°      | 0.28           | 1.45      |

  The last two columns are the sun's light intensity in `view.ts`. Scale the glare's halo and veil (`GLARE` in `render/post.ts`) by the same factor as the light.

- Colour, subtly, and only where physics puts it (user, 2026-11-19). Dust glows the colour of what it's made of: rusty tan around nickel-iron and silicate rock, near-neutral grey around carbonaceous rubble, white with a cool cast around ice. The belt-wide haze is a touch redder than sunlight, like the zodiacal light. Dust grains are mostly larger than the wavelength of light, so the light passing through barely changes colour. In the sky, faint pink emission nebulae lie along the galaxy's plane, and stars keep a little of their colour.
- Glare, not flares (user, 2026-11-19). The eye sees glare around the sun: a tight core, a halo a few degrees wide and a faint veil, fading as rocks cover the disc. Very bright light (the sun, hot plumes, the brightest stars) blooms slightly. Both follow the player's Bloom setting (Off, Subtle or Strong; Subtle by default) in `render/post.ts`. No lens flares, ghosts or streaks: those are camera effects (see [visual-references.md](../research/visual-references.md)).
- The sky: the sun is a 0.2° disc, as seen from 2.7 AU. Behind it, the Milky Way crosses the sky as a band with dust lanes and a warm core, and the stars keep their real relative brightness and colours (`render/sky.ts`). The galaxy and stars are dimmer than a dark-adapted eye would see them, so they never compete with the sunlit field.
- God rays are allowed (user, 2026-11-19). In the belt they come from a volumetric dust pass (`render/post.ts`) that is lit by the sun and cut by the rocks' real shadows.
- The cutting laser is invisible to the eye: show the spot, the plume and an aiming dot. Only the laser camera sees the beam.

## What it changes in the code

This lands with the cockpit (build order step 3), since the HUD moves onto the visor and the MFDs then anyway.

| Where                                   | Now                                                                 | Change to                                                                                                                                             |
| --------------------------------------- | ------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `client/src/style.css`                  | `signal`, `ok`, `warn`, `cut`, `dock`, `prop`; Apple-only fonts     | The system's tokens (`ground` … `crew`). B612 and Sofia Sans Extra Condensed self-hosted through Fontsource, loaded before the first canvas MFD draw. |
| `client/src/game/resources.ts`          | four `TUG_COLORS` (tug 2 is the old warning hex); iron `#d9925b`    | No per-tug colours: your tug is `accent`, the other is `crew`. Iron becomes `#b39a74`.                                                                |
| `client/src/ui/Markers.svelte`          | hard-coded `#ffb070` and the dock colour at 55%                     | Tokens only (also flagged by the code audit).                                                                                                         |
| `client/src/render/view.ts`             | done for the mid belt: fill 0.12, sun `#fff3ea` at 3.5 with shadows | Per stage, from the table under **Light**.                                                                                                            |
| `client/src/render/ships.ts`, `glow.ts` | a visible orange beam                                               | Spot, plume and aiming dot; the beam only on the laser camera.                                                                                        |
| `client/src/render/mothership.ts`       | a glowing green dock shell                                          | Docking-target markings and floods; a ◇ marker in `nominal` on the HUD.                                                                               |

## Not needed yet

- **The agency's name** doesn't matter for now (user, 2026-11-19). EEV MERIDIAN in `marking` stands in wherever an insignia or patch would go.
- **Member states and module builders** set the flags and the second label languages. The design system's examples use French on the tugs as a placeholder.
