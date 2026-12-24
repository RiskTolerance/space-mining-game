import * as THREE from "three";

/** Seconds for a key to go down, and to come up again. */
const DOWN = 0.07;
const UP = 0.16;
/** Seconds for a lever or a knob to go over. */
const TURN = 0.18;
/** A key pressed again this soon is the same press: the server's answer to our own. */
const SAME_PRESS = 0.7;

interface Switch {
  object: THREE.Object3D;
  motion: "press" | "toggle" | "turn";
  axis: THREE.Vector3;
  travel: number;
  position: THREE.Vector3;
  quaternion: THREE.Quaternion;
  /** 0 at rest as modelled, 1 at the other end of its travel. */
  at: number;
  /** Where a lever or knob is going. */
  to: number;
  /** Seconds since a key was pressed. */
  pressed: number;
}

/**
 * Moves a cab's keys, levers and knobs. How each one moves is in the tug
 * model: a control's extras give its `motion`, `axis` and `travel`
 * (docs/design/sidecar-tug.md).
 */
export class Switches {
  private readonly switches = new Map<string, Switch>();
  private readonly moving = new Set<Switch>();
  /** The names of the levers and knobs put over: tripped, shut or off (docs/design/sidecar-tug.md). */
  readonly over = new Set<string>();

  /** Finds the controls under `root`, a clone of the tug model. */
  constructor(root: THREE.Object3D) {
    root.traverse((object) => {
      const { name, motion, axis, travel } = object.userData;
      if (typeof name !== "string" || !name.startsWith("Control · ") || !motion) return;
      this.switches.set(name, {
        object,
        motion,
        axis: new THREE.Vector3().fromArray(axis),
        travel,
        position: object.position.clone(),
        quaternion: object.quaternion.clone(),
        at: 0,
        to: 0,
        pressed: Infinity,
      });
    });
  }

  /** Presses the key named `name`, which comes up again by itself. */
  press(name: string): void {
    const key = this.switches.get(name);
    if (!key || key.motion !== "press" || key.pressed < SAME_PRESS) return;
    key.pressed = 0;
    this.moving.add(key);
  }

  /** Puts the lever or knob named `name` over, away from how the model has it, or back. */
  set(name: string, over: boolean): void {
    const lever = this.switches.get(name);
    if (!lever || lever.motion === "press" || lever.to === Number(over)) return;
    lever.to = Number(over);
    if (over) this.over.add(name);
    else this.over.delete(name);
    this.moving.add(lever);
  }

  update(dt: number): void {
    for (const s of this.moving) {
      if (s.motion === "press") {
        s.pressed += dt;
        s.at = Math.max(Math.min(s.pressed / DOWN, 1 - (s.pressed - DOWN) / UP), 0);
        if (s.pressed >= SAME_PRESS) this.moving.delete(s);
        s.object.position.copy(s.position).addScaledVector(s.axis, -s.travel * s.at);
      } else {
        const step = dt / TURN;
        s.at = s.to > s.at ? Math.min(s.at + step, s.to) : Math.max(s.at - step, s.to);
        if (s.at === s.to) this.moving.delete(s);
        const angle = s.travel * THREE.MathUtils.smoothstep(s.at, 0, 1);
        s.object.quaternion.setFromAxisAngle(s.axis, angle).multiply(s.quaternion);
      }
    }
  }
}
