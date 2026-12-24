import type { Seat } from "../net/protocol/Seat";
import type { Vec3 } from "../net/protocol/Vec3";

/** The seats' eyes in the tug's frame, m: `EyePilot` and `EyeCutter` in tug.glb. */
const EARS: Record<Seat, Vec3> = { pilot: [-5.5, 1.17, -6.1], cutter: [-3.6, 1.17, -6.1] };
/**
 * The furthest a sound goes to one side, 0–1. A hull carries sound round to
 * both ears, so nothing is ever in one ear alone.
 */
const WIDEST = 0.65;
/** Sounds nearer than about this, m, are all around rather than to one side. */
const AROUND = 1.5;

/** Where the tug's machinery sits, in its frame (metres, nose -Z, up +Y). */
export const PLACES = {
  drives: [-0.6, 0.1, 9],
  /** The cutting head, with its output window: the `Laser` anchor. */
  cutter: [-4.5, -0.5, -9.1],
  deck: [0, -0.8, 0],
  tanks: [-5, -0.5, 5],
  berthClamps: [0, 2.5, 2],
  breakers: [-3.35, 0.8, 0],
  pumps: [-5.9, 0.4, 1.3],
  radiators: [2.35, 2.6, 7.2],
  cockpitHatch: [-4.5, 0, -2.4],
  tunnelHatch: [-4.5, 0, 2.9],
} satisfies Record<string, Vec3>;

/**
 * How far to one side a sound at `from` on the tug is heard, -1 (left) to 1
 * (right), by someone in `seat` with their head turned `yaw` radians to port.
 */
export function panOf(from: Vec3, seat: Seat, yaw: number): number {
  const ear = EARS[seat];
  const x = from[0] - ear[0];
  const y = from[1] - ear[1];
  const z = from[2] - ear[2];
  const right = x * Math.cos(yaw) - z * Math.sin(yaw);
  return (WIDEST * right) / Math.hypot(x, y, z, AROUND);
}
