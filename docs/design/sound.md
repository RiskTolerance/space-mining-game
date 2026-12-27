# Sound

Vacuum carries no sound. The crew hears what reaches their ears through the hull and the air of their own tug, and nothing else: the other tug, the rocks and the Meridian are silent until they touch the hull. The game's sounds are heard for hours, so every one is quiet, short on repetition and free of melody, and the console's tones are few.

Every sound is made in code (`client/src/audio/`); there are no audio files.

## How sound works

| Module           | What it does                                                                                                                            |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `heard.ts`       | `Heard`: one frame of the player's own tug, everything the sounds are made from                                                         |
| `ears.ts`        | `Ears`: turns state and events into cues (sounds to play once) and drives (how each lasting sound stands). Pure, and tested in Node     |
| `upkeep-ears.ts` | `UpkeepEars`: the part of `Ears` that listens to the tug's systems: alarms, switches, breakers and the hull probe                       |
| `shots.ts`       | `SHOTS`: the sounds that play once, each made from ringing metal, noise and tones (`synth.ts`)                                          |
| `loops.ts`       | `LOOPS`: the sounds that last, each with a `drive` (when, how loud, how rough) and a `build` (its audio nodes)                          |
| `pan.ts`         | Where on the tug things are, and how far to one side a seat hears them                                                                  |
| `bank.ts`        | Makes every shot's samples in a worker at start-up, about a third of a second's work                                                    |
| `mixer.ts`       | `Mixer`: plays cues and loops on any audio context, through the hull's low-pass filter, the volume and a limiter                        |
| `ship-audio.ts`  | `ShipAudio`: the browser's side. Waits for the first click or key, sleeps while the tab is hidden or the sound is off, holds the volume |

`main.ts` calls `ShipAudio.update(heard, events, dt)` once a frame.

- **Cues come from changes.** `Ears` compares each frame with the last one of the same tug, so joining, changing tug or reconnecting plays nothing by itself.
- **Loops follow state.** A loop whose drive is at level 0 fades in a tenth of a second and gives its nodes back a second later, so no loop can be left on. Nobody aboard means every level is 0.
- **A caught block** sounds when it reaches the deck, 1.3 s after the catch (`SETTLE_TIME`), and again when the berth lifts it off.
- **The departure board** has a tone for each vote cast, a longer one for a vote that's carried, and a call for all hands when the Meridian leaves. The vote that settles things plays only the longer tone: the server acts on that vote at once, so it's never on the board.
- **The shop** has two tones: one as anyone's purchase is fitted (`toneBought`), and one as the next stop starts and the tugs are free to launch (`toneStop`).
- **An agreed wait** shuts the tug down (`powerDown`) and wakes it (`powerUp`) as the skipped-time screen fades. In between, the cab's air drops to a third. `WAKE` in `ears.ts` follows the length of `--animate-skip` in `style.css`: change the two together.
- **Crazing an ice face** snaps as cells come loose (`iceCrack`) and ends in one long release when the face counts as cracked (`faceCrack`). The vapour thrown at the hull carries both, so only the tug whose beam did it hears them.
- **An ice drone landing** on the Meridian's intake (`droneLands`) reaches a docked tug through her clamps. A tug in flight hears no drone, however near.
- **The Meridian's burn** reaches a docked tug through her clamps (`meridianBurn`), and no other tug.
- **The systems' alarms** differ by how bad things are: two even pips for a caution (`toneCaution`), four quick alternating ones for a warning (`toneWarning`), and three falling, longer notes for a failure (`toneFailure`). An advisory is silent. Of several alarms at once, the worst sounds. A caution comes again after 40 s, a warning after 12 s and a failure after 20 s, until anyone aboard opens that system's panel; after that only a turn for the worse sounds the alarm. A gauge hovering at its limit sounds one alarm, not one per crossing, and a docked tug is quiet because the bay is at work.
- **The systems' switches** sound for everyone aboard, whoever works them, from where the machinery sits: breakers, valves, hatches, the pumps' change-over, the purge, and the window's carousel turning (`slideTurn`) until the new slide seats (`slideIn`). A breaker that opens by itself cracks louder than one thrown by hand.
- **The keys under the Main screens** click (`key`) as they go down, whether the player, a crewmate or the keyboard worked them. `Cab.pushKey` plays the click, because the camera and the cabin's lights aren't in the tug's state.
- **The hull probe** ticks as the probe touches a panel, then hisses louder the stronger the reading: only the player with the probe hears it.
- **A cab without power** loses its fans: with the main breaker or life support's open, `lifeSupport` drops to an eighth.
- **A jet stuck on** has no sound or puff of its own. The jets are heard and drawn from the snapshot, which everyone gets and which says nothing about a tug's systems.
- **Impacts** play `knock`, `hit` or `crash` by how hard the blow was (`impactStrength`), from the side of the hull that was struck.
- **Console tones** (`console: true`) are heard as they are, in the middle. Everything else goes through the hull's filter and is panned.

## Adding a sound

- **A sound that plays once:** add an entry to `SHOTS`. Then push a cue where `Ears` sees the change or event that sets the sound off, or call `ShipAudio.play({ shot, strength, from })` from the game loop for anything that isn't in the tug's state.
- **A sound that lasts:** add an entry to `LOOPS`. If its `drive` needs something `Heard` doesn't have, add that to `Heard` and to `hear`.
- **A sound's place on the tug** goes in `PLACES`, in the tug's frame.

## Levels

Loops are set by their measured loudness at full volume, from an offline render through `Mixer` (K-weighted, LUFS). The volume slider's default, 70%, takes 6 dB off everything.

| Loop                | Loudness | Loop         | Loudness |
| ------------------- | -------- | ------------ | -------- |
| Boosted drive       | −23      | Cutter       | −31      |
| Drive, full thrust  | −27      | Berth's arms | −33      |
| The Meridian's burn | −27      | Unloading    | −35      |
| Jets, all wide open | −31      | Refuelling   | −38      |
|                     |          | Life support | −46      |

A shot's `level` is its loudest sample at full strength, dB below full scale: −4 for a crash, −16 for a warning or a failure, about −25 for the console's small tones. The limiter leaves anything under 70% of full scale alone, and lets nothing past 97%.
