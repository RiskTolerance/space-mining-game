import {
  burst,
  finish,
  type Mode,
  type Random,
  SAMPLE_RATE,
  seeded,
  silence,
  strike,
  tone,
} from "./synth";

/**
 * Sounds that play once. To add one, add an entry here and play the entry by
 * its name: from `Ears` (ears.ts) if game state or an event sets it off, or
 * with `ShipAudio.play` from anywhere else.
 */
export interface Shot {
  /** How loud the sound's loudest sample is at full strength, dB below full scale. */
  level: number;
  /** Takes to choose between, so a sound that repeats doesn't sound copied. 1 if left out. */
  takes?: number;
  /** A sound from the console, heard as it is. Everything else comes through the hull. */
  console?: true;
  make: (random: Random) => Float32Array;
}

/**
 * How the tug's hull rings when struck: a few low, short-lived modes of the
 * whole frame, and the plating's higher, quicker ones.
 */
const HULL: readonly Mode[] = [
  [47, 0.9, 0.55],
  [73, 0.8, 0.5],
  [118, 0.7, 0.42],
  [176, 0.5, 0.36],
  [251, 0.4, 0.3],
  [347, 0.3, 0.24],
  [489, 0.2, 0.18],
  [655, 0.14, 0.14],
  [911, 0.08, 0.1],
];
/** A steel latch or valve: small, stiff and quick. */
const LATCH: readonly Mode[] = [
  [412, 0.5, 0.09],
  [731, 0.4, 0.07],
  [1290, 0.35, 0.05],
  [2150, 0.2, 0.03],
];

function shot(seconds: number, layers: (out: Float32Array) => void): Float32Array {
  const out = silence(seconds);
  layers(out);
  return finish(out);
}

/** Loose things in the cab settling after a blow: a few small ticks. */
function rattle(out: Float32Array, random: Random, count: number, gain: number): void {
  for (let i = 0; i < count; i++) {
    const at = 0.05 + random() * 0.45;
    strike(out, LATCH, random, { at, gain: gain * (1 - at) * random(), pitch: 1 + random() * 0.8 });
  }
}

/** Metal slipping against metal: quick small catches, each ringing the frame. */
function creak(random: Random): Float32Array {
  const length = 0.45 + random() * 0.6;
  const base = 190 + random() * 160;
  const body: Mode[] = [
    [base, 0.6, 0.07],
    [base * 1.62, 0.45, 0.05],
    [base * 2.41, 0.3, 0.035],
    [base * 3.9, 0.12, 0.02],
  ];
  return shot(length + 0.25, (out) => {
    let rate = 38 + random() * 25;
    for (let at = 0.01; at < length; at += 1 / rate) {
      rate *= 1 + (random() - 0.42) * 0.16;
      const swell = Math.sin((Math.PI * at) / length);
      strike(out, body, random, { at, gain: swell * (0.5 + 0.5 * random()), detune: 0.015 });
    }
  });
}

/** A run of console pips: [seconds in, pitch in Hz, length in seconds]. */
function pips(
  notes: readonly (readonly [at: number, hz: number, length: number])[],
  fall = 0.12,
): Float32Array {
  const [at, , length] = notes.at(-1)!;
  return shot(at + length + fall * 1.3, (out) => {
    for (const note of notes) tone(out, { at: note[0], hz: note[1], length: note[2], fall });
  });
}

export const SHOTS = {
  // --- Blows to the hull ---
  /** A nudge against something: a knock and little else. */
  knock: {
    level: -13,
    takes: 3,
    make: (random) =>
      shot(0.5, (out) => {
        strike(out, HULL, random, { soft: 0.004 });
        burst(out, random, { gain: 0.25, low: 120, high: 900, fall: 0.06 });
      }),
  },
  /** A hard bump: the frame booms and the cab rattles. */
  hit: {
    level: -7,
    takes: 3,
    make: (random) =>
      shot(0.9, (out) => {
        strike(out, HULL, random, { gain: 1.1, soft: 0.002 });
        strike(out, HULL, random, { at: 0.035, gain: 0.45, soft: 0.003, pitch: 1.27 });
        burst(out, random, { gain: 0.4, low: 90, high: 2200, fall: 0.13 });
        rattle(out, random, 5, 0.12);
      }),
  },
  /** A crash: the frame booms, plating crunches and loose things go over. */
  crash: {
    level: -4,
    takes: 2,
    make: (random) =>
      shot(1.6, (out) => {
        strike(out, HULL, random, { gain: 1.3, soft: 0.0015, pitch: 0.88 });
        burst(out, random, { gain: 0.55, low: 35, high: 160, soft: 0.006, fall: 0.5 });
        for (let i = 0; i < 9; i++) {
          const at = random() * 0.22;
          strike(out, HULL, random, { at, gain: 0.35 * random(), pitch: 1 + random() });
          burst(out, random, { at, gain: 0.3 * random(), low: 250, high: 3500, fall: 0.07 });
        }
        rattle(out, random, 14, 0.16);
      }),
  },
  /** The structure taking up a load, or the sun's heat. */
  creak: { level: -27, takes: 5, make: creak },

  // --- The tug's own machinery ---
  /** A manoeuvring jet's valve snapping open. */
  jetValve: {
    level: -22,
    takes: 4,
    make: (random) =>
      shot(0.11, (out) => {
        strike(out, LATCH, random, { gain: 0.8, soft: 0.0008, detune: 0.08 });
        burst(out, random, { at: 0.004, gain: 0.3, low: 500, high: 3200, fall: 0.07 });
      }),
  },
  /** The main drive lighting. */
  driveLight: {
    level: -15,
    make: (random) =>
      shot(0.9, (out) => {
        burst(out, random, { gain: 1, low: 30, high: 110, soft: 0.05, fall: 0.6 });
        burst(out, random, { gain: 0.35, low: 110, high: 480, soft: 0.03, fall: 0.4 });
      }),
  },
  /** The cutter's supply closing its contactor. */
  beamOn: {
    level: -23,
    make: (random) =>
      shot(0.5, (out) => {
        strike(out, LATCH, random, { gain: 1, pitch: 0.8 });
        strike(out, HULL, random, { gain: 0.3, pitch: 2 });
        tone(out, { at: 0.01, hz: 190, to: 760, length: 0.28, gain: 0.16, soft: 0.08, fall: 0.16 });
      }),
  },
  beamOff: {
    level: -25,
    make: (random) =>
      shot(0.4, (out) => {
        strike(out, LATCH, random, { gain: 1, pitch: 0.66 });
        tone(out, { hz: 520, to: 130, length: 0.24, gain: 0.13, soft: 0.01, fall: 0.1 });
      }),
  },
  /** The cutter's supply shedding its load as a stretch of the cut breaks through. */
  cutThrough: {
    level: -22,
    takes: 3,
    make: (random) =>
      shot(0.35, (out) => {
        strike(out, HULL, random, { gain: 0.8, pitch: 1.5, soft: 0.003 });
        strike(out, LATCH, random, { at: 0.012, gain: 0.5 });
      }),
  },

  /** A cell of an ice face coming loose: a dry snap, and the vapour patting the hull. */
  iceCrack: {
    level: -27,
    takes: 4,
    make: (random) =>
      shot(0.3, (out) => {
        strike(out, LATCH, random, { gain: 0.5, pitch: 0.8 + random() * 0.5 });
        strike(out, HULL, random, { at: 0.02, gain: 0.35, soft: 0.006, pitch: 1.7 });
        burst(out, random, { at: 0.01, gain: 0.25, low: 200, high: 1800, fall: 0.12 });
      }),
  },
  /** A whole ice face letting go: a run of snaps under a long breath of vapour. */
  faceCrack: {
    level: -17,
    make: (random) =>
      shot(1.8, (out) => {
        for (let i = 0; i < 6; i++) {
          const at = i * 0.07 + random() * 0.05;
          strike(out, LATCH, random, { at, gain: 0.5 - i * 0.06, pitch: 0.6 + random() * 0.5 });
        }
        strike(out, HULL, random, { at: 0.05, gain: 0.7, soft: 0.02, pitch: 0.95 });
        burst(out, random, { at: 0.06, gain: 0.5, low: 70, high: 900, soft: 0.08, fall: 1.3 });
      }),
  },

  // --- The berth and the deck ---
  /** An ice drone settling on its saddle, far off through the Meridian's frame. */
  droneLands: {
    level: -21,
    takes: 2,
    make: (random) =>
      shot(1.4, (out) => {
        strike(out, HULL, random, { gain: 0.8, soft: 0.02, pitch: 0.7 });
        strike(out, HULL, random, { at: 0.32, gain: 0.4, soft: 0.015, pitch: 0.82 });
      }),
  },
  /** The berth's arms taking hold of the hull. */
  berthCatch: {
    level: -12,
    make: (random) =>
      shot(1.1, (out) => {
        strike(out, HULL, random, { gain: 0.9, soft: 0.008, pitch: 0.92 });
        strike(out, HULL, random, { at: 0.17, gain: 0.6, soft: 0.006, pitch: 1.1 });
        burst(out, random, { at: 0.02, gain: 0.16, low: 60, high: 420, soft: 0.03, fall: 0.5 });
      }),
  },
  /** The berth's clamps closing one after another. */
  clampsClose: {
    level: -9,
    make: (random) =>
      shot(1.3, (out) => {
        for (const [at, gain, pitch] of [
          [0, 0.8, 1.05],
          [0.21, 0.9, 0.97],
          [0.39, 1.1, 0.9],
        ] as const) {
          strike(out, HULL, random, { at, gain, pitch, soft: 0.0025 });
          strike(out, LATCH, random, { at: at + 0.02, gain: gain * 0.3, pitch: 0.7 });
          burst(out, random, { at, gain: gain * 0.2, low: 150, high: 1500, fall: 0.06 });
        }
      }),
  },
  /** The clamps letting go: a hiss as they lose pressure, then a clunk. */
  clampsOpen: {
    level: -11,
    make: (random) =>
      shot(1.2, (out) => {
        burst(out, random, { gain: 0.16, low: 400, high: 2600, soft: 0.02, fall: 0.35 });
        strike(out, HULL, random, { at: 0.16, gain: 1, soft: 0.003 });
        strike(out, LATCH, random, { at: 0.17, gain: 0.35, pitch: 0.6 });
        strike(out, HULL, random, { at: 0.31, gain: 0.7, soft: 0.003, pitch: 1.12 });
      }),
  },
  /** The tug shut down for days of waiting: a breaker opens and the machines run down. */
  powerDown: {
    level: -16,
    make: (random) =>
      shot(1.7, (out) => {
        strike(out, LATCH, random, { gain: 0.6, pitch: 0.7 });
        strike(out, HULL, random, { at: 0.006, gain: 0.35, soft: 0.003 });
        tone(out, { at: 0.05, hz: 190, to: 52, length: 1, gain: 0.32, soft: 0.05, fall: 0.35 });
        tone(out, { at: 0.05, hz: 287, to: 76, length: 0.9, gain: 0.14, soft: 0.05, fall: 0.3 });
        burst(out, random, { at: 0.03, gain: 0.12, low: 150, high: 1100, soft: 0.05, fall: 0.6 });
      }),
  },
  /** The tug waking: a breaker closes and the machines run up. */
  powerUp: {
    level: -16,
    make: (random) =>
      shot(1.8, (out) => {
        strike(out, LATCH, random, { gain: 0.6, pitch: 0.85 });
        strike(out, HULL, random, { at: 0.006, gain: 0.35, soft: 0.003 });
        tone(out, { at: 0.08, hz: 52, to: 190, length: 0.95, gain: 0.3, soft: 0.25, fall: 0.55 });
        tone(out, { at: 0.08, hz: 76, to: 287, length: 1, gain: 0.12, soft: 0.3, fall: 0.5 });
        strike(out, LATCH, random, { at: 0.9, gain: 0.25, pitch: 1.1 });
      }),
  },
  /** A block's weight coming onto the cargo deck, grit and all, and the tie-downs closing. */
  blockDown: {
    level: -10,
    takes: 2,
    make: (random) =>
      shot(1.4, (out) => {
        strike(out, HULL, random, { gain: 1, soft: 0.007, pitch: 0.82 });
        burst(out, random, { gain: 0.3, low: 80, high: 1100, soft: 0.01, fall: 0.35 });
        for (let i = 0; i < 6; i++) {
          burst(out, random, {
            at: 0.05 + random() * 0.4,
            gain: 0.12,
            low: 300,
            high: 2500,
            fall: 0.04,
          });
        }
        strike(out, LATCH, random, { at: 0.62, gain: 0.35, pitch: 0.7 });
        strike(out, LATCH, random, { at: 0.74, gain: 0.35, pitch: 0.74 });
      }),
  },
  /** A block coming off the deck. */
  blockOff: {
    level: -15,
    make: (random) =>
      shot(0.9, (out) => {
        strike(out, LATCH, random, { gain: 0.4, pitch: 0.7 });
        strike(out, HULL, random, { at: 0.09, gain: 0.8, soft: 0.01, pitch: 0.9 });
        burst(out, random, { at: 0.08, gain: 0.2, low: 100, high: 900, soft: 0.02, fall: 0.3 });
      }),
  },

  // --- The tug's systems, and the crew's hands on them ---
  /** A breaker opening by itself: a crack from the board behind the seats. */
  breakerTrip: {
    level: -13,
    takes: 2,
    make: (random) =>
      shot(0.5, (out) => {
        strike(out, LATCH, random, { gain: 1, soft: 0.0008, pitch: 0.72 });
        strike(out, HULL, random, { at: 0.004, gain: 0.45, soft: 0.002, pitch: 1.3 });
        strike(out, LATCH, random, { at: 0.05, gain: 0.4, pitch: 0.95 });
        burst(out, random, { gain: 0.3, low: 300, high: 5000, fall: 0.05 });
      }),
  },
  /** A breaker or a switch on its board thrown by hand. */
  breaker: {
    level: -18,
    takes: 3,
    make: (random) =>
      shot(0.35, (out) => {
        strike(out, LATCH, random, { gain: 0.5, pitch: 1.2 });
        strike(out, LATCH, random, { at: 0.028, gain: 0.9, pitch: 0.85 });
        strike(out, HULL, random, { at: 0.03, gain: 0.2, soft: 0.002, pitch: 1.4 });
      }),
  },
  /** A coolant or vent valve: a small motor turns it home. */
  valve: {
    level: -19,
    takes: 2,
    make: (random) =>
      shot(0.95, (out) => {
        // Small speakers start above 200 Hz: the overtones carry the motor there.
        for (const [over, gain] of [
          [1, 0.12],
          [3, 0.09],
          [5, 0.05],
        ] as const) {
          tone(out, { hz: 138 * over, to: 163 * over, length: 0.38, gain, soft: 0.03, fall: 0.08 });
        }
        burst(out, random, { gain: 0.14, low: 200, high: 900, soft: 0.06, fall: 0.5 });
        strike(out, HULL, random, { at: 0.42, gain: 0.6, soft: 0.004, pitch: 1.2 });
        strike(out, LATCH, random, { at: 0.425, gain: 0.35, pitch: 0.75 });
      }),
  },
  /** A pressure hatch: it swings to, its dogs turn and the seal takes up. */
  hatch: {
    level: -13,
    make: (random) =>
      shot(1.2, (out) => {
        burst(out, random, { gain: 0.12, low: 100, high: 700, soft: 0.06, fall: 0.3 });
        strike(out, HULL, random, { at: 0.18, gain: 1, soft: 0.004, pitch: 0.85 });
        strike(out, LATCH, random, { at: 0.34, gain: 0.4, pitch: 0.7 });
        strike(out, LATCH, random, { at: 0.45, gain: 0.35, pitch: 0.74 });
        burst(out, random, { at: 0.36, gain: 0.1, low: 1500, high: 5000, soft: 0.02, fall: 0.4 });
      }),
  },
  /** The coolant loop changing pumps: one runs down, the other up. */
  pumpOver: {
    level: -21,
    make: (random) =>
      shot(1.9, (out) => {
        strike(out, LATCH, random, { gain: 0.35, pitch: 0.8 });
        strike(out, LATCH, random, { at: 0.66, gain: 0.35, pitch: 0.9 });
        for (const [over, gain] of [
          [1, 0.16],
          [3, 0.1],
          [5, 0.05],
        ] as const) {
          const down = { hz: 118 * over, to: 58 * over, length: 0.55, soft: 0.02, fall: 0.15 };
          const up = { hz: 56 * over, to: 122 * over, length: 0.7, soft: 0.12, fall: 0.4 };
          tone(out, { at: 0.03, gain, ...down });
          tone(out, { at: 0.7, gain, ...up });
        }
        burst(out, random, { at: 0.8, gain: 0.12, low: 250, high: 900, soft: 0.2, fall: 0.6 });
      }),
  },
  /** A puff of gas across the laser's output window. */
  purge: {
    level: -19,
    make: (random) =>
      shot(1.2, (out) => {
        strike(out, LATCH, random, { gain: 0.3, pitch: 1.1 });
        burst(out, random, { at: 0.01, gain: 0.5, low: 700, high: 5500, soft: 0.02, fall: 0.95 });
        burst(out, random, { at: 0.01, gain: 0.3, low: 120, high: 500, soft: 0.02, fall: 0.5 });
      }),
  },
  /** The carousel of cover slides turning, tooth by tooth. */
  slideTurn: {
    level: -20,
    make: (random) =>
      shot(1.8, (out) => {
        tone(out, { hz: 94, length: 1.5, gain: 0.13, soft: 0.08, fall: 0.15 });
        for (let at = 0.06; at < 1.5; at += 0.16) {
          strike(out, LATCH, random, { at, gain: 0.3 + 0.12 * random(), pitch: 1.25 });
        }
      }),
  },
  /** A fresh slide seating over the window. */
  slideIn: {
    level: -17,
    make: (random) =>
      shot(0.6, (out) => {
        strike(out, HULL, random, { gain: 0.45, soft: 0.003, pitch: 1.35 });
        strike(out, LATCH, random, { at: 0.004, gain: 0.6, pitch: 0.8 });
      }),
  },

  // --- The console ---
  /** One of the keys under a Main screen, pressed and let up. */
  key: {
    level: -27,
    takes: 3,
    console: true,
    make: (random) =>
      shot(0.16, (out) => {
        strike(out, LATCH, random, { gain: 0.8, soft: 0.0008, pitch: 1.9 });
        strike(out, LATCH, random, { at: 0.07, gain: 0.35, soft: 0.0008, pitch: 2.3 });
      }),
  },
  /** A scan came back. */
  toneScan: {
    level: -23,
    console: true,
    make: () =>
      pips([
        [0, 988, 0.03],
        [0.07, 1175, 0.03],
        [0.14, 1480, 0.07],
      ]),
  },
  /** The rock in the sights came within the cutter's reach. */
  toneLock: {
    level: -26,
    console: true,
    make: () =>
      pips([
        [0, 880, 0.035],
        [0.085, 1320, 0.05],
      ]),
  },
  /** A block came free. */
  toneFree: { level: -23, console: true, make: () => pips([[0, 698, 0.09]], 0.3) },
  /** A block's tumble is slow enough to catch. */
  toneCalm: {
    level: -24,
    console: true,
    make: () =>
      pips([
        [0, 698, 0.05],
        [0.11, 932, 0.08],
      ]),
  },
  /** A block is aboard. */
  toneCatch: {
    level: -21,
    console: true,
    make: () =>
      pips(
        [
          [0, 587, 0.07],
          [0.11, 740, 0.07],
          [0.22, 880, 0.12],
        ],
        0.35,
      ),
  },
  /** Something wants a hand soon. */
  toneCaution: {
    level: -21,
    console: true,
    make: () =>
      pips([
        [0, 622, 0.09],
        [0.17, 622, 0.09],
      ]),
  },
  /** Something wants a hand now. */
  toneWarning: {
    level: -16,
    console: true,
    make: () =>
      pips([
        [0, 932, 0.11],
        [0.15, 698, 0.11],
        [0.3, 932, 0.11],
        [0.45, 698, 0.11],
      ]),
  },
  /** Something has gone, and stays gone until it's fixed: falling, lower and longer. */
  toneFailure: {
    level: -16,
    console: true,
    make: () =>
      pips(
        [
          [0, 466, 0.16],
          [0.24, 370, 0.16],
          [0.48, 277, 0.36],
        ],
        0.3,
      ),
  },
  /** The hull probe's contact with a panel. */
  probeTouch: { level: -28, console: true, make: () => pips([[0, 1568, 0.012]], 0.05) },
  /** What the hull probe hears of a hole, brought down to where people hear. As loud as its reading. */
  probeHiss: {
    level: -16,
    console: true,
    takes: 2,
    make: (random) =>
      shot(1, (out) => {
        burst(out, random, { gain: 1, low: 1600, high: 4500, soft: 0.05, fall: 1.1 });
        burst(out, random, { gain: 0.3, low: 700, high: 1500, soft: 0.08, fall: 0.8 });
      }),
  },
  /** Someone's vote is in on the departure board. */
  toneVote: {
    level: -22,
    console: true,
    make: () =>
      pips(
        [
          [0, 523, 0.08],
          [0.13, 659, 0.12],
        ],
        0.3,
      ),
  },
  /** The crew agreed: the vote is carried. Picks up where a vote's tone leaves off. */
  toneCarried: {
    level: -20,
    console: true,
    make: () =>
      pips(
        [
          [0, 659, 0.09],
          [0.13, 784, 0.09],
          [0.26, 1047, 0.2],
        ],
        0.4,
      ),
  },
  /** The crew bought an upgrade, and the bay is fitting it. */
  toneBought: {
    level: -22,
    console: true,
    make: () =>
      pips(
        [
          [0, 784, 0.05],
          [0.09, 587, 0.05],
          [0.18, 988, 0.14],
        ],
        0.35,
      ),
  },
  /** The next stop starts: the tugs are free to launch. */
  toneStop: {
    level: -20,
    console: true,
    make: () =>
      pips(
        [
          [0, 440, 0.12],
          [0.2, 659, 0.12],
          [0.4, 880, 0.24],
        ],
        0.4,
      ),
  },
  /** All hands: the Meridian is about to leave. */
  toneRecall: {
    level: -17,
    console: true,
    make: () =>
      pips(
        [
          [0, 523, 0.14],
          [0.2, 659, 0.14],
          [0.4, 784, 0.32],
        ],
        0.6,
      ),
  },
} satisfies Record<string, Shot>;

export type ShotName = keyof typeof SHOTS;
export const SHOT_NAMES = Object.keys(SHOTS) as ShotName[];

export function shotOf(name: ShotName): Shot {
  return SHOTS[name];
}

/** Makes every take of `name`: the same samples each time. */
export function makeShot(name: ShotName): Float32Array[] {
  const { make, takes = 1 } = shotOf(name);
  return Array.from({ length: takes }, (_, take) => make(seeded(name, take)));
}

export function secondsOf(samples: Float32Array): number {
  return samples.length / SAMPLE_RATE;
}
