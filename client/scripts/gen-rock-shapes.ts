/**
 * Writes server/src/game/rock_shapes.bin: for each asteroid shape the client
 * draws (client/src/render/rock-geometry.ts), how far out its surface is in
 * every direction, so the server cuts, frees blocks and collides against
 * rocks as they're drawn rather than as spheres.
 *
 *   bun run gen:rock-shapes                       regenerate the table
 *   bun client/scripts/gen-rock-shapes.ts --check fail if it's out of date
 *
 * Layout, little-endian (read by server/src/game/shapes.rs):
 *   "RKSH", version u8, shape count u8, face size N u16, scale f32,
 *   then per shape, per cube face (+X -X +Y -Y +Z -Z), per row j, N samples
 *   along i: the surface distance in collision radii, × 255 / scale, as u8.
 * A face's sample (i, j) lies along major axis ± 1 plus the other two axes
 * (in x, y, z order) at -1 + (2i + 1) / N and -1 + (2j + 1) / N.
 */
import { Vector3 } from "three";

import { ASTEROID_DETAILS, ASTEROID_SHAPE_SEEDS, rockSurface } from "../src/render/rock-geometry";

const VERSION = 1;
/** Samples along each edge of a cube face: about 3° apart. */
const N = 32;
/** The largest distance a byte holds, in collision radii (shapes reach 1.05). */
const SCALE = 1.25;
const HEADER = 12;

/** What this script uses of the runtime it runs under (Bun); the client's types don't cover it. */
declare const Bun: {
  file(url: URL): { exists(): Promise<boolean>; bytes(): Promise<Uint8Array> };
  write(url: URL, data: Uint8Array): Promise<number>;
};
declare const process: { argv: string[]; exit(code: number): never };

const out = new URL("../../server/src/game/rock_shapes.bin", import.meta.url);

const shapes = ASTEROID_SHAPE_SEEDS.length;
const bytes = new Uint8Array(HEADER + shapes * 6 * N * N);
const view = new DataView(bytes.buffer);
bytes.set(new TextEncoder().encode("RKSH"));
view.setUint8(4, VERSION);
view.setUint8(5, shapes);
view.setUint16(6, N, true);
view.setFloat32(8, SCALE, true);

const dir = new Vector3();
let at = HEADER;
let furthest = 0;
for (const seed of ASTEROID_SHAPE_SEEDS) {
  const surface = rockSurface(seed, ASTEROID_DETAILS);
  for (let face = 0; face < 6; face++) {
    const axis = face >> 1;
    const sign = face & 1 ? -1 : 1;
    const [b, c] = [0, 1, 2].filter((k) => k !== axis) as [number, number];
    for (let j = 0; j < N; j++) {
      for (let i = 0; i < N; i++) {
        const d = [0, 0, 0];
        d[axis] = sign;
        d[b] = -1 + (2 * i + 1) / N;
        d[c] = -1 + (2 * j + 1) / N;
        const r = surface(dir.fromArray(d).normalize());
        furthest = Math.max(furthest, r);
        bytes[at++] = Math.round(Math.min(Math.max(r / SCALE, 0), 1) * 255);
      }
    }
  }
}
if (furthest > SCALE) throw new Error(`a shape reaches ${furthest}, past the table's ${SCALE}`);

const file = Bun.file(out);
const current = (await file.exists()) ? await file.bytes() : null;
const same =
  current !== null && current.length === bytes.length && current.every((b, i) => b === bytes[i]);
if (process.argv.includes("--check")) {
  if (!same) {
    console.error(
      "server/src/game/rock_shapes.bin is out of date with the client's rock shapes. " +
        "Run `bun run gen:rock-shapes` and commit it.",
    );
    process.exit(1);
  }
} else {
  await Bun.write(out, bytes);
  console.log(
    `Wrote ${out.pathname}: ${shapes} shapes, ${bytes.length} bytes${same ? ", unchanged" : ""}.`,
  );
}
