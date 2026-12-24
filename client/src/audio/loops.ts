import { JETS } from "../game/jets";
import type { Regime } from "../net/protocol/Regime";
import type { Heard } from "./heard";
import { PLACES, panOf } from "./pan";
import type { NoiseKind } from "./synth";

/** How a lasting sound should be sounding right now. */
export interface Drive {
  /** 0 is silent, 1 the sound's full level. */
  level: number;
  /** What the sound makes of its machine's effort, heat or pressure: 0–1. */
  tone?: number;
  /** How rough the going is: 0–1. */
  rough?: number;
  /** -1 (left) to 1 (right). */
  pan?: number;
}

/** What loops are built from. */
export interface Kit {
  ctx: BaseAudioContext;
  noise: Record<NoiseKind, AudioBuffer>;
}

/** A loop's audio nodes while it sounds. */
export interface Voice {
  out: AudioNode;
  /** Everything that has to be started, and stopped when the loop falls silent. */
  sources: AudioScheduledSourceNode[];
  /** Follows the loop's drive; `glide(param, value)` moves a parameter smoothly. */
  follow?(drive: Required<Drive>, glide: Glide): void;
}
export type Glide = (param: AudioParam, value: number) => void;

/** What a loop remembers between frames, for sounds that depend on change. */
export interface LoopInput extends Heard {
  /** Cargo is leaving the hold. */
  unloading: boolean;
  /** Propellant is entering the tanks. */
  refuelling: boolean;
  /** The days of an agreed wait are going by, with the tug shut down. */
  waiting: boolean;
}

/**
 * A sound that lasts as long as something does. To add one, add an entry
 * here: `drive` says when it sounds, `build` what it sounds like.
 */
export interface Loop {
  /** How far what `build` makes is turned up or down, dB. Set by measuring: docs/design/sound.md. */
  gain: number;
  drive(heard: LoopInput): Drive;
  build(kit: Kit): Voice;
}

/** How rough the cutter's hum gets with what the beam is doing to the face. */
const ROUGHNESS: Record<Regime, number> = {
  off: 0,
  outOfRange: 0,
  soak: 0.05,
  dross: 0.35,
  window: 0.12,
  glaze: 0.5,
  steam: 0.7,
  spatter: 0.9,
};

/** Life support's place in the breaker board's lists (the protocol's `Circuit`). */
const LIFE_SUPPORT = 4;

export const LOOPS = {
  /** Fans, pumps and air behind everything: the cab is alive. */
  lifeSupport: {
    gain: -30,
    drive: ({ waiting, systems }) => {
      // With no power the fans stop, and the quiet is news in itself.
      const { main, breakers } = systems?.switches ?? { main: true, breakers: [] };
      const powered = main && (breakers[LIFE_SUPPORT] ?? true);
      return { level: waiting ? 0.3 : powered ? 1 : 0.12 };
    },
    build: (kit) => {
      const out = kit.ctx.createGain();
      const air = noise(kit, "white");
      const fan = noise(kit, "brown");
      air
        .connect(filter(kit, "bandpass", 420, 0.6))
        .connect(gain(kit, 0.5))
        .connect(out);
      fan
        .connect(filter(kit, "lowpass", 180))
        .connect(gain(kit, 0.6))
        .connect(out);
      const hum = tone(kit, "sine", 98);
      hum.connect(gain(kit, 0.035)).connect(out);
      const breath = tone(kit, "sine", 0.09);
      const swell = kit.ctx.createGain();
      breath.connect(gain(kit, 0.12)).connect(swell.gain);
      out.connect(swell);
      return { out: swell, sources: [air, fan, hum, breath] };
    },
  },

  /** The main drives, through the frame that holds them. */
  mainDrive: {
    gain: -10.5,
    drive: ({ throttle, seat, yaw }) => ({
      // Boost is three times the thrust: louder, but not three times as loud.
      level: throttle < 0.01 ? 0 : 0.2 + 0.45 * Math.min(throttle, 1) + 0.35 * boost(throttle),
      tone: 0.6 * Math.min(throttle, 1) + 0.4 * boost(throttle),
      pan: panOf(PLACES.drives, seat, yaw) * 0.5,
    }),
    build: (kit) => {
      const out = kit.ctx.createGain();
      const rumble = noise(kit, "brown");
      const low = filter(kit, "lowpass", 90, 0.8);
      rumble.connect(low).connect(gain(kit, 1)).connect(out);
      const roar = noise(kit, "white");
      const mid = filter(kit, "bandpass", 260, 0.7);
      const roarGain = gain(kit, 0.12);
      roar.connect(mid).connect(roarGain).connect(out);
      const a = tone(kit, "triangle", 41);
      const b = tone(kit, "triangle", 41.7);
      const body = gain(kit, 0.09);
      a.connect(body);
      b.connect(body);
      body.connect(out);
      return {
        out,
        sources: [rumble, roar, a, b],
        follow: ({ tone: effort }, glide) => {
          glide(low.frequency, 70 + 110 * effort);
          glide(mid.frequency, 200 + 320 * effort);
          glide(roarGain.gain, 0.12 + 0.4 * effort);
          glide(a.frequency, 38 + 12 * effort);
          glide(b.frequency, 38.6 + 12.4 * effort);
        },
      };
    },
  },

  /** Cold gas through the hull's jets. */
  jets: {
    gain: -14,
    drive: ({ jets, seat, yaw }) => {
      let gas = 0;
      let side = 0;
      for (let i = 0; jets && i < JETS.length; i++) {
        gas += jets.gas[i]!;
        side += jets.gas[i]! * panOf(JETS[i]!.at, seat, yaw);
      }
      if (gas < 0.01) return { level: 0 };
      return {
        level: Math.min(Math.sqrt(gas / 4), 1),
        tone: Math.min(gas / 4, 1),
        pan: side / gas,
      };
    },
    build: (kit) => {
      const out = kit.ctx.createGain();
      const gas = noise(kit, "white");
      const hiss = filter(kit, "bandpass", 1300, 0.7);
      gas.connect(hiss).connect(gain(kit, 0.6)).connect(out);
      const flow = noise(kit, "brown");
      flow
        .connect(filter(kit, "bandpass", 190, 0.8))
        .connect(gain(kit, 0.7))
        .connect(out);
      return {
        out,
        sources: [gas, flow],
        follow: ({ tone: open }, glide) => glide(hiss.frequency, 900 + 700 * open),
      };
    },
  },

  /** The cutter's supply and beam director at work, and what the face throws back at them. */
  cutter: {
    gain: -17,
    drive: ({ ship: { cutting }, rules, seat, yaw }) => {
      if (!cutting.firing) return { level: 0 };
      const [low, high] = cutting.window;
      // Half-way at the middle of the charge window.
      const heat = high > 0 ? cutting.charge / (low + high) : 0;
      return {
        level: 0.35 + 0.65 * Math.min(cutting.power / rules.cutter.power, 1),
        tone: Math.min(Math.max(heat, 0), 1),
        rough: ROUGHNESS[cutting.regime],
        pan: panOf(PLACES.cutter, seat, yaw),
      };
    },
    build: (kit) => {
      const out = kit.ctx.createGain();
      const hum = tone(kit, "sawtooth", 110);
      const over = tone(kit, "sawtooth", 165.4);
      const soft = filter(kit, "lowpass", 420, 0.9);
      hum.connect(gain(kit, 0.3)).connect(soft);
      over.connect(gain(kit, 0.13)).connect(soft);
      // A slow beat keeps the hum from sitting still.
      const beat = tone(kit, "sine", 5.3);
      const throb = gain(kit, 1);
      beat.connect(gain(kit, 0.1)).connect(throb.gain);
      soft.connect(throb).connect(out);
      // Crackle: noise that another, slow noise opens and shuts.
      const grit = noise(kit, "white");
      const slow = noise(kit, "white", 0.83);
      const gate = gain(kit, 0);
      slow
        .connect(filter(kit, "lowpass", 24))
        .connect(gain(kit, 14))
        .connect(gate.gain);
      const crackle = gain(kit, 0);
      grit
        .connect(filter(kit, "bandpass", 900, 0.8))
        .connect(gate)
        .connect(crackle)
        .connect(out);
      return {
        out,
        sources: [hum, over, beat, grit, slow],
        follow: ({ tone: heat, rough }, glide) => {
          glide(hum.frequency, 98 + 34 * heat);
          glide(over.frequency, (98 + 34 * heat) * 1.504);
          glide(soft.frequency, 260 + 620 * heat);
          glide(crackle.gain, 9 * rough);
        },
      };
    },
  },

  /** The Meridian's pumps filling the tug's tanks; the note climbs as they fill. */
  refuel: {
    gain: -21,
    drive: ({ refuelling, ship, rules, seat, yaw }) => ({
      level: refuelling ? 1 : 0,
      tone: Math.min(ship.propellant / rules.propellantCapacity, 1),
      pan: panOf(PLACES.tanks, seat, yaw),
    }),
    build: (kit) => {
      const out = kit.ctx.createGain();
      const motor = tone(kit, "triangle", 74);
      const stroke = tone(kit, "sine", 6.5);
      const pulse = gain(kit, 0.6);
      stroke.connect(gain(kit, 0.35)).connect(pulse.gain);
      motor.connect(gain(kit, 0.3)).connect(pulse).connect(out);
      const flow = noise(kit, "white");
      const pipe = filter(kit, "bandpass", 500, 1.2);
      flow.connect(pipe).connect(gain(kit, 0.9)).connect(out);
      return {
        out,
        sources: [motor, stroke, flow],
        follow: ({ tone: full }, glide) => {
          glide(motor.frequency, 66 + 26 * full);
          glide(pipe.frequency, 380 + 520 * full);
        },
      };
    },
  },

  /** The Meridian's gear working the hold's load off the deck. */
  unload: {
    gain: -19.5,
    drive: ({ unloading, seat, yaw }) => ({
      level: unloading ? 1 : 0,
      pan: panOf(PLACES.deck, seat, yaw),
    }),
    build: (kit) => {
      const out = kit.ctx.createGain();
      const drag = noise(kit, "brown");
      const step = tone(kit, "sine", 2.6);
      const pull = gain(kit, 0.7);
      step.connect(gain(kit, 0.3)).connect(pull.gain);
      drag
        .connect(filter(kit, "bandpass", 130, 0.6))
        .connect(gain(kit, 1.2))
        .connect(pull);
      const motor = tone(kit, "sawtooth", 55);
      motor
        .connect(filter(kit, "lowpass", 210))
        .connect(gain(kit, 0.16))
        .connect(pull);
      pull.connect(out);
      return { out, sources: [drag, step, motor] };
    },
  },

  /** The berth's arms drawing the tug in. */
  berth: {
    gain: -19,
    drive: ({ ship, seat, yaw }) => ({
      level: ship.dock === "berthing" ? 1 : 0,
      pan: panOf(PLACES.berthClamps, seat, yaw),
    }),
    build: (kit) => {
      const out = kit.ctx.createGain();
      const winch = tone(kit, "sawtooth", 82);
      const second = tone(kit, "sawtooth", 82.9);
      const housing = filter(kit, "lowpass", 340, 0.8);
      winch.connect(gain(kit, 0.16)).connect(housing);
      second.connect(gain(kit, 0.16)).connect(housing);
      housing.connect(out);
      const track = noise(kit, "brown");
      track
        .connect(filter(kit, "lowpass", 140))
        .connect(gain(kit, 0.7))
        .connect(out);
      return { out, sources: [winch, second, track] };
    },
  },

  /** The Meridian's own drive, felt by a docked tug through her clamps. */
  meridianBurn: {
    gain: -14,
    drive: ({ ship, meridianDrive }) => ({
      level:
        ship.dock === "docked"
          ? 0.3 * Math.min(meridianDrive, 1) + 0.7 * Math.min(Math.max(meridianDrive - 1, 0), 1)
          : 0,
      tone: Math.min(meridianDrive / 2, 1),
    }),
    build: (kit) => {
      const out = kit.ctx.createGain();
      const rumble = noise(kit, "brown");
      const deep = filter(kit, "lowpass", 60, 0.7);
      rumble.connect(deep).connect(gain(kit, 1)).connect(out);
      // A ship that size flexes: the rumble comes and goes over seconds.
      const flex = tone(kit, "sine", 0.31);
      const sway = gain(kit, 0.85);
      flex.connect(gain(kit, 0.15)).connect(sway.gain);
      const frame = noise(kit, "brown", 0.71);
      frame
        .connect(filter(kit, "bandpass", 165, 0.9))
        .connect(gain(kit, 0.7))
        .connect(sway);
      sway.connect(out);
      const pumps = tone(kit, "triangle", 58);
      pumps.connect(gain(kit, 0.05)).connect(out);
      return {
        out,
        sources: [rumble, flex, frame, pumps],
        follow: ({ tone: effort }, glide) => {
          glide(deep.frequency, 45 + 50 * effort);
          glide(pumps.frequency, 44 + 18 * effort);
        },
      };
    },
  },
} satisfies Record<string, Loop>;

export type LoopName = keyof typeof LOOPS;
export const LOOP_NAMES = Object.keys(LOOPS) as LoopName[];

export function loopOf(name: LoopName): Loop {
  return LOOPS[name];
}

/** How far into the boost the drive is: 0 at full thrust, 1 at three times that. */
function boost(throttle: number): number {
  return Math.min(Math.max((throttle - 1) / 2, 0), 1);
}

function noise({ ctx, noise: buffers }: Kit, kind: NoiseKind, rate = 1): AudioBufferSourceNode {
  const source = ctx.createBufferSource();
  source.buffer = buffers[kind];
  source.loop = true;
  source.playbackRate.value = rate;
  return source;
}

function tone({ ctx }: Kit, type: OscillatorType, hz: number): OscillatorNode {
  const source = ctx.createOscillator();
  source.type = type;
  source.frequency.value = hz;
  return source;
}

function gain({ ctx }: Kit, value: number): GainNode {
  const node = ctx.createGain();
  node.gain.value = value;
  return node;
}

function filter({ ctx }: Kit, type: BiquadFilterType, hz: number, q = 0.7): BiquadFilterNode {
  const node = ctx.createBiquadFilter();
  node.type = type;
  node.frequency.value = hz;
  node.Q.value = q;
  return node;
}
