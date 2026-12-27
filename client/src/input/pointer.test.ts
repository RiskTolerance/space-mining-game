import { afterEach, describe, expect, it, vi } from "vite-plus/test";

import { Pointer } from "./pointer";

afterEach(() => vi.unstubAllGlobals());

describe("a click on the view", () => {
  it("works the cab with the main button only, also while the page has the mouse", () => {
    const view = Object.assign(new EventTarget(), { requestPointerLock: vi.fn() });
    const page = Object.assign(new EventTarget(), { pointerLockElement: view as unknown });
    vi.stubGlobal("document", page);
    const onClick = vi.fn();
    new Pointer(view as unknown as HTMLElement, () => true, onClick);
    const click = (button: number) =>
      view.dispatchEvent(Object.assign(new Event("click"), { button }));

    click(2);
    click(1);
    expect(onClick).not.toHaveBeenCalled();
    click(0);
    expect(onClick).toHaveBeenCalledOnce();

    page.pointerLockElement = null;
    click(2);
    expect(view.requestPointerLock).not.toHaveBeenCalled();
    click(0);
    expect(view.requestPointerLock).toHaveBeenCalledOnce();
  });
});
