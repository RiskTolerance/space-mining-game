/** The right mouse button, as a key code (see `Keyboard.watchRightButton`). */
export const RIGHT_BUTTON = "MouseRight";

/**
 * The game's keys, by their place on the keyboard (`KeyboardEvent.code`).
 * Whatever reads one of these keys or draws its letter takes the key from
 * here, so a key moves with one edit. The pilot's and the cutter's keys may
 * share a place: a player sits in one seat at a time. A panel's own keys,
 * which work only while that panel is open, are in the panel's component.
 */
const EVERYONE = {
  back: "Escape",
  debug: "Backquote",
  help: "KeyK",
  systems: "KeyM",
  switchSeat: "Tab",
  changeTug: "KeyT",
  camera: "KeyH",
  lights: "KeyN",
  board: "KeyB",
  shop: "KeyU",
  launch: "KeyL",
  assist: "KeyX",
  // The cutter's jobs, which a lone player starts from the pilot's seat too.
  scan: "KeyV",
  block1: "Digit1",
  block2: "Digit2",
  block3: "Digit3",
  craze: "Digit4",
  autoCutter: "KeyC",
  stopCut: "Backspace",
  despin: "KeyG",
  fire: "Space",
} as const;

/** The keys the pilot holds down to fly. Either Shift burns. */
const PILOT = {
  ahead: "KeyW",
  astern: "KeyS",
  left: "KeyA",
  right: "KeyD",
  up: "KeyR",
  down: "KeyF",
  rollLeft: "KeyQ",
  rollRight: "KeyE",
  // Either one turns the nose to where the pilot looks.
  turn: "KeyZ",
  turnButton: RIGHT_BUTTON,
  burn: "ShiftLeft",
  burnRight: "ShiftRight",
} as const;

/** The keys the cutter holds down to set the beam by hand. */
const CUTTER = {
  powerUp: "KeyW",
  powerDown: "KeyS",
  sweepSlower: "KeyA",
  sweepFaster: "KeyD",
  spotTighter: "KeyQ",
  spotWider: "KeyE",
} as const;

export const KEYS = { ...EVERYONE, ...PILOT, ...CUTTER };
export type KeyName = keyof typeof KEYS;

/** The keys that work in each seat, for the test that no two of them share a place. */
export const SEAT_KEYS = {
  pilot: { ...EVERYONE, ...PILOT },
  cutter: { ...EVERYONE, ...CUTTER },
};

/** What is printed on the keys that aren't a letter or a digit. */
const PRINTED: Readonly<Record<string, string>> = {
  Escape: "Esc",
  Backquote: "`",
  Backspace: "Bksp",
  ShiftLeft: "Shift",
  ShiftRight: "Shift",
  [RIGHT_BUTTON]: "right mouse",
};

/** What is printed on the key that does `name`, for the screens and panels to show. */
export function keyLabel(name: KeyName): string {
  const code = KEYS[name];
  return PRINTED[code] ?? code.replace(/^(Key|Digit)/, "");
}

/** Several keys side by side, such as "W S". */
export function keyLabels(...names: KeyName[]): string {
  return names.map(keyLabel).join(" ");
}
