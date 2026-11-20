/**
 * Builds rock and landmark shapes off the main thread (see rock-shapes.ts).
 * Answers with one entry per job: that shape at each level of detail, as
 * transferable arrays.
 */
import { buildShape } from "./rock-geometry";
import { packGeometry, type ShapeRequest } from "./rock-pack";

/** The parts of the worker's global scope this uses (the DOM lib types `self` as a window). */
const scope = self as unknown as {
  addEventListener(type: "message", listener: (event: MessageEvent<ShapeRequest>) => void): void;
  postMessage(message: unknown, transfer: Transferable[]): void;
};

scope.addEventListener("message", (event: MessageEvent<ShapeRequest>) => {
  const { jobs, details } = event.data;
  const transfer: ArrayBuffer[] = [];
  const shapes = jobs.map((job) =>
    buildShape(job, details).map((geometry) => packGeometry(geometry, transfer)),
  );
  scope.postMessage(shapes, transfer);
});
