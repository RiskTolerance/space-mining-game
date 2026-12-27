import { type InputFocus, leaveTextField } from "../input/focus";
import type { CabDisplay } from "../cab/display";
import { softkeyFor } from "../cab/softkeys";
import type { Pointer } from "../input/pointer";
import type { CutterJob } from "../net/protocol/CutterJob";
import type { PanelName, UiAction } from "../ui/actions";
import type { Ui } from "../ui/state.svelte";
import type { Cab } from "./cab";
import { holder, otherSeat, SEATS } from "./crew";
import { atBoard, atShop, atWork, type Session, type Situation } from "./session";
import { screenSystem } from "./system-controls";
import type { Target } from "./targeting";

/**
 * Carries out what the UI, the keys and the cab's controls ask for
 * (`UiAction`): a message to the server, or a change on this client. An
 * action that doesn't fit the situation is dropped, as the server would.
 */
export class Actions {
  private readonly session: Session;
  private readonly ui: Ui;
  private readonly focus: InputFocus<PanelName>;
  private readonly pointer: Pointer;
  private readonly cab: Cab;
  private readonly display: CabDisplay;
  /** Whether we were between stops, and aboard, when `keepUp` last ran. */
  private betweenStops = false;

  constructor(
    session: Session,
    ui: Ui,
    focus: InputFocus<PanelName>,
    pointer: Pointer,
    cab: Cab,
    display: CabDisplay,
  ) {
    this.session = session;
    this.ui = ui;
    this.focus = focus;
    this.pointer = pointer;
    this.cab = cab;
    this.display = display;
  }

  /** To add an action, add its case here (and its member to `UiAction`). */
  perform(action: UiAction, s: Situation, target: Target | null): void {
    const { me, myShip } = s;
    switch (action.kind) {
      case "back":
        this.back();
        break;
      case "openPanel":
        if (action.panel === "board" && !atBoard(s)) break;
        if (action.panel === "shop" && !atShop(s)) break;
        this.focus.openPanel(action.panel);
        break;
      case "closePanel":
        this.closePanel(action.panel);
        break;
      case "control": {
        const asked = this.cab.press(action.name, s);
        if (!asked) break;
        if (myShip) this.cab.pushKey(myShip.id, action.name, true);
        this.perform(asked, s, target);
        break;
      }
      case "focusScreen":
        this.cab.focusScreen(action.name, s);
        break;
      case "leaveScreen":
        this.closePanel("screen");
        break;
      case "toggleDebug":
        this.ui.showDebug = !this.ui.showDebug;
        break;
      case "settings":
        this.ui.updateSettings(action.change);
        break;
      case "assist":
        // The tug holds the setting, so this works from whatever is in force now.
        if (s.canPilot && myShip) {
          this.session.send({ type: "assist", on: action.on ?? !myShip.assist });
        }
        break;
      case "launch":
        if (s.canPilot && myShip?.dock === "docked" && this.session.send({ type: "launch" })) {
          // The keys fly from here on.
          for (const panel of ["board", "shop", "screen"] as const) {
            if (this.focus.panels.includes(panel)) this.closePanel(panel);
          }
        }
        break;
      case "proposeWait":
        if (atBoard(s)) this.session.send({ type: "proposeWait", days: action.days });
        break;
      case "voteWait":
        if (atBoard(s)) {
          this.session.send({ type: "voteWait", yes: action.yes, days: action.days });
        }
        break;
      case "voteLeave":
        if (atBoard(s)) this.session.send({ type: "voteLeave", yes: action.yes });
        break;
      case "buyUpgrade":
        if (atShop(s)) this.session.send({ type: "buyUpgrade", upgrade: action.upgrade });
        break;
      case "buySpare":
        if (atShop(s)) this.session.send({ type: "buySpare", spare: action.spare });
        break;
      case "queueResearch":
        if (atShop(s)) this.session.send({ type: "queueResearch", research: action.research });
        break;
      case "moveResearch":
        if (atShop(s)) {
          this.session.send({ type: "moveResearch", research: action.research, to: action.to });
        }
        break;
      case "unqueueResearch":
        if (atShop(s)) this.session.send({ type: "unqueueResearch", research: action.research });
        break;
      case "voteStart":
        if (atShop(s)) this.session.send({ type: "voteStart", yes: action.yes });
        break;
      case "voteNewExpedition":
        if (atShop(s)) this.session.send({ type: "voteNewExpedition", yes: action.yes });
        break;
      case "switchSeat":
        if (me) this.session.send({ type: "takeSeat", ship: me.ship, seat: otherSeat(me.seat) });
        break;
      case "changeTug": {
        // The server refuses unless both tugs are at the Meridian and the seat
        // is free, and tells the player why.
        const other = me && s.ships.find((ship) => ship.id !== me.ship);
        const seat = other && (SEATS.find((x) => holder(other, x) === null) ?? "pilot");
        if (other && seat) this.session.send({ type: "takeSeat", ship: other.id, seat });
        break;
      }
      case "scan":
        if (target?.inRange && target.inArc) {
          this.cutterJob(s, { kind: "scan", rock: target.asteroid.id });
        }
        break;
      case "cutBlock":
        if (s.scan?.blocks[action.block]) {
          this.cutterJob(s, { kind: "kerf", rock: s.scan.rock, block: action.block });
        }
        break;
      case "craze":
        // The same key opens the job and calls it done, which the server
        // refuses until enough of the face is loose.
        if (myShip?.cutting.mode === "crazing") this.cutterJob(s, { kind: "finish" });
        else if (s.scan && myShip?.cutting.crazeCheck === "ready") {
          this.cutterJob(s, { kind: "craze", rock: s.scan.rock });
        }
        break;
      case "autoCutter":
        if (myShip) this.cutterJob(s, { kind: "auto", on: action.on ?? !myShip.cutting.auto });
        break;
      case "stopCut":
        if (myShip && myShip.cutting.mode !== "idle") this.cutterJob(s, { kind: "stop" });
        break;
      case "despin":
        if (myShip?.catch) this.cutterJob(s, { kind: "despin", block: myShip.catch.block });
        break;
      case "nextCamera":
        this.display.nextCamera();
        if (me) this.cab.pushKey(me.ship, softkeyFor(me.seat, "Next camera"), true);
        break;
      case "cabinLights":
        this.cab.toggleLights();
        if (me) this.cab.pushKey(me.ship, softkeyFor("pilot", "Cabin lights"), true);
        break;
      case "help":
        this.ui.keysList.toggle();
        this.ui.keys = this.ui.keysList.shown;
        break;
      case "openSystem":
        if (!atWork(s)) break;
        this.focus.openPanel("systems");
        this.session.openSystem(action.system);
        break;
      case "interact":
        if (me) this.session.send({ type: "interact", action: action.action });
        break;
      case "patchIn":
        if (me) this.session.patchIn(action.ship);
        break;
      default:
        action satisfies never;
    }
  }

  /**
   * Closes the departure board and the shop once there is nothing to do at
   * them, and the systems panel once we're no longer at work aboard. Opens the
   * shop as the Meridian leaves a stop behind, and closes the shop as the next
   * stop starts. A panel the player has open stays in front of the shop.
   * Asks for the gauges of the repair screen the view is on.
   */
  keepUp(s: Situation): void {
    if (!atBoard(s)) this.closePanel("board");
    const betweenStops = s.mission?.phase === "shop" && atShop(s);
    if (betweenStops && !this.betweenStops) this.focus.openBehind("shop");
    else if (!atShop(s) || (this.betweenStops && !betweenStops)) this.closePanel("shop");
    this.betweenStops = betweenStops;
    const working = atWork(s);
    if (!working && this.focus.panels.includes("systems")) this.closePanel("systems");
    // The server sends a system's gauges only while its panel is open. The
    // systems panel sees to its own; a repair screen up close needs them too.
    if (!s.me || this.focus.panels.includes("systems")) return;
    const screen = working ? this.ui.focus : null;
    const system = screen && screenSystem(screen.screen);
    if (system !== this.session.upkeep.opened) this.session.openSystem(system);
  }

  /** Backs out one level: the text field, the panel in front, the captured mouse, then the menu. */
  private back(): void {
    const step = this.focus.back(this.pointer.locked);
    switch (step.kind) {
      case "stopTyping":
        leaveTextField();
        break;
      case "closePanel":
        this.closePanel(step.panel);
        break;
      case "freeMouse":
        this.pointer.release();
        break;
      case "openMenu":
        this.focus.openPanel("settings");
        break;
      default:
        step satisfies never;
    }
  }

  private closePanel(panel: PanelName): void {
    if (panel === "screen") {
      this.cab.leaveScreen();
      return;
    }
    if (panel === "systems") this.session.leaveSystems();
    this.focus.closePanel(panel);
  }

  /** Asks for a cutter job if the cutter's controls are ours and the tug is out of the bay. */
  private cutterJob(s: Situation, job: CutterJob): void {
    if (s.flying && s.canCut && s.rules) this.session.send({ type: "cutterJob", job });
  }
}
