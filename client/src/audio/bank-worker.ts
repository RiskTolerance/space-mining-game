/** Makes the sound bank off the main thread, and hands it over (see bank.ts). */
import { makeBank } from "./bank";

/** The part of the worker's global scope this uses (the DOM lib types `self` as a window). */
const scope = self as unknown as {
  postMessage(message: unknown, transfer: Transferable[]): void;
};

const bank = makeBank();
const samples = [...Object.values(bank.shots).flat(), ...Object.values(bank.noise)];
scope.postMessage(
  bank,
  samples.map((s) => s.buffer),
);
