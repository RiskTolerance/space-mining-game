import type { MiningEvent } from "../net/protocol/MiningEvent";
import { type Bank, loadBank, makeBank, toBuffers } from "./bank";
import { type Cue, Ears } from "./ears";
import type { Heard } from "./heard";
import { Mixer } from "./mixer";

/** Seconds the whole mix takes to fade when the sound is cut or comes back. */
const FADE = 0.04;
/** Frames that change the lasting sounds come this far apart, s: 30 a second is plenty. */
const STEP = 1 / 30;

/**
 * The sound of the player's own tug. A browser only lets a page make sound
 * once the player has clicked or pressed a key, so the audio context waits
 * for that. While the tab is hidden or the sound is off, the context sleeps.
 */
export class ShipAudio {
  private readonly ears = new Ears();
  private bank: Bank | null = null;
  private ctx: AudioContext | null = null;
  private mixer: Mixer | null = null;
  private volume = 0;
  private sleepTimer: ReturnType<typeof setTimeout> | undefined;
  private since = 0;
  private heard: Heard | null = null;

  constructor() {
    loadBank()
      .catch((err: unknown) => {
        console.warn("Making sounds on the main thread; the worker failed.", err);
        return makeBank();
      })
      .then((bank) => {
        this.bank = bank;
        this.open();
      })
      .catch((err: unknown) => console.error("No sound", err));
    // Any gesture may be the first, or the one after the system took the audio away.
    const gesture = () => this.gesture();
    for (const type of ["pointerdown", "pointerup", "keydown"] as const) {
      window.addEventListener(type, gesture, { capture: true, passive: true });
    }
    document.addEventListener("visibilitychange", () => this.wakeOrSleep());
  }

  /** Sets the master volume, 0–1 as the player's slider shows it; 0 is off. */
  setVolume(volume: number): void {
    if (volume === this.volume) return;
    this.volume = volume;
    this.wakeOrSleep();
  }

  /** Hears one frame: the tug's state (null when not aboard one) and what happened. */
  update(heard: Heard | null, events: readonly MiningEvent[], dt: number): void {
    // The ears listen even while nothing can be played, so that coming back
    // doesn't set off everything missed.
    const cues = this.ears.listen(heard, events, dt);
    this.heard = heard;
    if (!this.awake()) return;
    for (const cue of cues) this.play(cue);
    this.since += dt;
    if (this.since < STEP) return;
    this.mixer?.follow(this.ears.drives, this.since);
    this.since = 0;
  }

  /** Plays a sound at once, for what isn't in the tug's state or events. */
  play(cue: Cue): void {
    if (!this.awake()) return;
    this.mixer?.play(cue, this.heard?.seat, this.heard?.yaw);
  }

  private awake(): boolean {
    return this.mixer !== null && this.ctx?.state === "running" && this.wanted();
  }

  private wanted(): boolean {
    return this.volume > 0 && !document.hidden;
  }

  private gesture(): void {
    this.ctx ??= new AudioContext({ latencyHint: "interactive" });
    this.open();
    if (this.ctx.state !== "running") this.wakeOrSleep();
  }

  /** Builds the mixer once there are both sounds and somewhere to play them. */
  private open(): void {
    if (this.mixer || !this.ctx || !this.bank) return;
    this.mixer = new Mixer(this.ctx, toBuffers(this.ctx, this.bank));
    this.mixer.master.gain.value = 0;
    this.bank = null; // the buffers hold copies
    this.wakeOrSleep();
  }

  private wakeOrSleep(): void {
    const { ctx, mixer } = this;
    if (!ctx) return;
    clearTimeout(this.sleepTimer);
    const loudness = this.wanted() ? this.volume ** 2 : 0;
    mixer?.master.gain.setTargetAtTime(loudness, ctx.currentTime, FADE);
    if (this.wanted()) {
      // Rejected before the first gesture: the next one tries again.
      if (ctx.state !== "running") ctx.resume().catch(() => {});
      return;
    }
    this.sleepTimer = setTimeout(() => {
      mixer?.silence();
      void ctx.suspend();
    }, FADE * 6000);
  }
}
