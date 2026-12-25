// A bar's button acts on the press, not on the release: the bars drag their window, and
// the glass must not lose a click to a pointer that moved a pixel. The keyboard and an
// assistive tool send a click with no pointer behind it, so that is answered as well;
// a mouse's own click, which follows the press, is not. Only the primary button counts:
// the right one belongs to the menu.
//
//   <button {...press(() => run())}>…</button>
export function press(run: () => unknown) {
  return {
    onpointerdown(e: PointerEvent) {
      if (e.button !== 0) return;
      e.stopPropagation();
      e.preventDefault();
      void run();
    },
    onclick(e: MouseEvent) {
      const pointer = e instanceof PointerEvent ? e.pointerType : "";
      if (e.detail > 0 || pointer !== "") return;
      e.stopPropagation();
      void run();
    },
  };
}
