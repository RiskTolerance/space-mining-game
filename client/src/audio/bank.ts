import { makeShot, SHOT_NAMES, type ShotName } from "./shots";
import { loopNoise, type NoiseKind, SAMPLE_RATE } from "./synth";

/** Every sound's samples, made once at start-up: takes of each shot, and the loops' noise. */
export interface Bank {
  shots: Record<ShotName, Float32Array[]>;
  noise: Record<NoiseKind, Float32Array>;
}

export function makeBank(): Bank {
  return {
    shots: Object.fromEntries(SHOT_NAMES.map((name) => [name, makeShot(name)])) as Bank["shots"],
    noise: { white: loopNoise("white"), brown: loopNoise("brown") },
  };
}

/** Makes the bank in a worker, since it takes a second or so of arithmetic. */
export function loadBank(): Promise<Bank> {
  return new Promise<Bank>((resolve, reject) => {
    const worker = new Worker(new URL("./bank-worker.ts", import.meta.url), { type: "module" });
    worker.addEventListener("message", (event: MessageEvent<Bank>) => {
      resolve(event.data);
      worker.terminate();
    });
    worker.addEventListener("error", (event) => {
      reject(new Error(event.message || "sound worker failed"));
      worker.terminate();
    });
  });
}

/** The bank as audio buffers for `ctx`. */
export interface Buffers {
  shots: Record<ShotName, AudioBuffer[]>;
  noise: Record<NoiseKind, AudioBuffer>;
}

export function toBuffers(ctx: BaseAudioContext, bank: Bank): Buffers {
  const buffer = (samples: Float32Array) => {
    const out = ctx.createBuffer(1, samples.length, SAMPLE_RATE);
    out.getChannelData(0).set(samples);
    return out;
  };
  return {
    shots: Object.fromEntries(
      SHOT_NAMES.map((name) => [name, bank.shots[name].map(buffer)]),
    ) as Buffers["shots"],
    noise: { white: buffer(bank.noise.white), brown: buffer(bank.noise.brown) },
  };
}
