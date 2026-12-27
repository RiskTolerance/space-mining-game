import type { Seat } from "../net/protocol/Seat";
import type { UiAction } from "../ui/actions";
import type { AimedControl } from "../ui/state.svelte";
import { SEAT_NAMES } from "./crew";
import { atWork, type Situation } from "./session";

/** What a named part of the cab does when it's clicked, and when it can be. */
export interface CabControl {
  /** The words by the reticle while the part is aimed at, such as "Flight assist: on". */
  label: string | ((s: Situation) => string);
  /** The seats the part works from; both if left out. */
  seats?: readonly Seat[];
  /** Why the part can't be used now, in a few words for the reticle, or null if it can. */
  blocked?: (s: Situation) => string | null;
  /** The action a click asks for. */
  press: (s: Situation) => UiAction;
}

/**
 * What the cab's switches and screens do, by their name in the tug model. A
 * feature registers its parts once, at start-up; a part nobody registered
 * can't be clicked, and a registered part the model lacks is never aimed at.
 * No part works once the stop is over.
 */
export class ControlRegistry {
  private readonly controls = new Map<string, CabControl>();

  /** Says what the part named `name` (`Control · <Panel> · <Name>`) does. */
  register(name: string, control: CabControl): void {
    if (this.controls.has(name)) throw new Error(`cab control "${name}" is registered twice`);
    this.controls.set(name, control);
  }

  /** Has a click on the screen named `name` (`Screen · <Seat> · <Name>`) put the view on that screen. */
  registerScreen(name: string, screen: Omit<CabControl, "press">): void {
    this.register(name, { ...screen, press: () => ({ kind: "focusScreen", name }) });
  }

  /** What the reticle says about `name`; null if nobody registered it. */
  describe(name: string, s: Situation): AimedControl | null {
    const control = this.controls.get(name);
    if (!control) return null;
    const { label } = control;
    return {
      name,
      label: typeof label === "string" ? label : label(s),
      blocked: this.whyBlocked(control, s),
    };
  }

  /** What a click on `name` asks for; null if the part does nothing now. */
  press(name: string, s: Situation): UiAction | null {
    const control = this.controls.get(name);
    if (!control || this.whyBlocked(control, s) !== null) return null;
    return control.press(s);
  }

  private whyBlocked({ seats, blocked }: CabControl, s: Situation): string | null {
    const seat = s.me?.seat;
    if (!seat) return "Nobody aboard";
    if (!atWork(s)) return "The stop is over";
    if (seats && !seats.includes(seat)) {
      return `${seats.map((x) => SEAT_NAMES[x]).join(" or ")} seat only`;
    }
    return blocked?.(s) ?? null;
  }
}
