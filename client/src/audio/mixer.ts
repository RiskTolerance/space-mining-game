import type { Seat } from "../net/protocol/Seat";
import type { Buffers } from "./bank";
import type { Cue, Drives } from "./ears";
import { type Drive, type Glide, LOOP_NAMES, type LoopName, loopOf, type Voice } from "./loops";
import { panOf } from "./pan";
import { shotOf } from "./shots";

/** The hull passes the lows and loses the highs: a gentle roll-off above this, Hz. */
const HULL_CUTOFF = 2400;
/** Seconds a loop takes to follow its drive: most of the way in three of these. */
const RISE = 0.05;
const FALL = 0.09;
/** A loop that has been silent this long gives its nodes back, s. */
const LINGER = 1;
/** Most shots sounding at once; past this, new ones wait their turn by being dropped. */
const MOST_SHOTS = 20;
/** Changes smaller than these aren't worth telling the audio thread about. */
const LEVEL_STEP = 0.01;
const PARAM_STEP = 0.01;

/** Makes up for a panner's halving of a centred sound's power in each ear. */
const CENTRED = Math.SQRT2;

const decibels = (db: number) => 10 ** (db / 20);

/** One loop while it has nodes. */
interface Playing {
  voice: Voice;
  gain: GainNode;
  pan: StereoPannerNode;
  /** The level and pan last asked for. */
  level: number;
  side: number;
  /** Seconds it has been asked for silence. */
  quiet: number;
  /** The value last asked of each of the voice's parameters. */
  asked: Map<AudioParam, number>;
}

/**
 * Plays cues and keeps the lasting sounds going, on any audio context (an
 * offline one renders the same mix to a file). Loops get their nodes when
 * they first sound and lose them after a second's silence, so nothing can be
 * left ringing.
 */
export class Mixer {
  /** Everything ends here: volume, then a limiter that only touches what would clip. */
  readonly master: GainNode;

  private readonly hull: BiquadFilterNode;
  private readonly loops = new Map<LoopName, Playing>();
  private readonly shots = new Set<AudioBufferSourceNode>();
  private takes = 0;

  constructor(
    private readonly ctx: BaseAudioContext,
    private readonly buffers: Buffers,
  ) {
    this.master = ctx.createGain();
    const limiter = ctx.createWaveShaper();
    limiter.curve = limiterCurve();
    // The curve covers inputs of -1 to 1, so it is drawn for twice the signal.
    const half = ctx.createGain();
    half.gain.value = 0.5;
    this.master.connect(half).connect(limiter).connect(ctx.destination);
    this.hull = ctx.createBiquadFilter();
    this.hull.type = "lowpass";
    this.hull.frequency.value = HULL_CUTOFF;
    this.hull.Q.value = 0.5;
    this.hull.connect(this.master);
  }

  /** Moves the lasting sounds towards `drives`, `dt` seconds on. */
  follow(drives: Drives, dt: number): void {
    for (const name of LOOP_NAMES) {
      const drive = drives[name];
      let playing = this.loops.get(name);
      if (drive.level <= 0) {
        if (!playing) continue;
        playing.quiet += dt;
        if (playing.quiet > LINGER) this.drop(name, playing);
        else this.steer(playing, { ...drive, level: 0 });
        continue;
      }
      if (!playing) this.loops.set(name, (playing = this.start(name)));
      playing.quiet = 0;
      this.steer(playing, drive);
    }
  }

  /** Plays `cue` once, as heard from `seat` with the head turned `yaw` radians to port. */
  play({ shot, strength = 1, from }: Cue, seat: Seat = "pilot", yaw = 0): void {
    if (this.shots.size >= MOST_SHOTS) return;
    const { level, console: plain } = shotOf(shot);
    const takes = this.buffers.shots[shot];
    const { ctx } = this;
    const source = ctx.createBufferSource();
    source.buffer = takes[this.takes++ % takes.length]!;
    // A touch of pitch either way, so a repeat never quite repeats.
    if (!plain) source.playbackRate.value = 0.96 + 0.08 * ((this.takes * 0.618) % 1);
    const gain = ctx.createGain();
    gain.gain.value = decibels(level) * strength * CENTRED;
    const pan = ctx.createStereoPanner();
    pan.pan.value = from ? panOf(from, seat, yaw) : 0;
    source
      .connect(gain)
      .connect(pan)
      .connect(plain ? this.master : this.hull);
    source.onended = () => {
      this.shots.delete(source);
      pan.disconnect();
    };
    this.shots.add(source);
    source.start();
  }

  /** Stops everything and lets go of its nodes. */
  silence(): void {
    for (const [name, playing] of this.loops) this.drop(name, playing);
    for (const source of this.shots) source.stop();
  }

  private start(name: LoopName): Playing {
    const { ctx } = this;
    const voice = loopOf(name).build({ ctx, noise: this.buffers.noise });
    const trim = ctx.createGain();
    trim.gain.value = decibels(loopOf(name).gain) * CENTRED;
    const gain = ctx.createGain();
    gain.gain.value = 0;
    const pan = ctx.createStereoPanner();
    voice.out.connect(trim).connect(gain).connect(pan).connect(this.hull);
    // Noise starts part-way in, so two loops on one buffer don't move together.
    for (const source of voice.sources) {
      if (source instanceof AudioBufferSourceNode) source.start(0, this.loops.size * 0.7);
      else source.start();
    }
    return { voice, gain, pan, level: 0, side: 0, quiet: 0, asked: new Map() };
  }

  private steer(playing: Playing, { level, tone = 0, rough = 0, pan = 0 }: Drive): void {
    const now = this.ctx.currentTime;
    if (Math.abs(level - playing.level) > LEVEL_STEP || (level === 0) !== (playing.level === 0)) {
      playing.gain.gain.setTargetAtTime(level, now, level > playing.level ? RISE : FALL);
      playing.level = level;
    }
    if (level === 0) return; // the rest can wait: nothing is heard
    if (Math.abs(pan - playing.side) > PARAM_STEP) {
      playing.pan.pan.setTargetAtTime(pan, now, FALL);
      playing.side = pan;
    }
    const glide: Glide = (param, value) => {
      const asked = playing.asked.get(param) ?? param.value;
      if (Math.abs(value - asked) <= Math.max(Math.abs(asked), 0.1) * PARAM_STEP) return;
      param.setTargetAtTime(value, now, RISE * 2);
      playing.asked.set(param, value);
    };
    playing.voice.follow?.({ level, tone, rough, pan }, glide);
  }

  private drop(name: LoopName, playing: Playing): void {
    this.loops.delete(name);
    for (const source of playing.voice.sources) source.stop();
    playing.pan.disconnect();
  }
}

/**
 * Straight up to 0.7 of full scale, then bending so that nothing passes 0.97:
 * a pile-up of loud sounds is squashed rather than clipped. The curve's input
 * is half the signal.
 */
function limiterCurve(): Float32Array<ArrayBuffer> {
  const straight = 0.7;
  const room = 0.97 - straight;
  const curve = new Float32Array(4097);
  for (let i = 0; i < curve.length; i++) {
    const x = ((i / (curve.length - 1)) * 2 - 1) * 2;
    const size = Math.abs(x);
    const out = size <= straight ? size : straight + room * Math.tanh((size - straight) / room);
    curve[i] = Math.sign(x) * out;
  }
  return curve;
}
