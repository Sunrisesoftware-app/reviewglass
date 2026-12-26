# ADR-0041: Windows stay where the user left them when the screens change, and the dock grows with the display scaling

**Status:** Accepted
**Atlas id:** `adr.rg.041`
**Links:** `rg.dock-window` (Dock), `rg.glass-window` (Glass window), `rg.config-store` (Config store), `reviewglass`

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

The dock and the glass kept coordinates that could end up off every screen after a monitor was unplugged, the resolution or scaling changed, or the taskbar moved; daily use on a laptop with an external monitor makes that ordinary. Windows itself moves windows during such a change, and the pages reported those moves as if the user had dragged them, so the dock could learn a new corner from where Windows put it. Separately, the dock strip (470x44), the drawer and the diff window's minimums were sized in physical pixels, so at 150 % and 200 % scaling they stayed small while everything around them grew (at 200 % the dock's buttons were 20 px high). The owner's standard is a calm tool: nothing jumps.

## Decision

ReviewGlass acts once, after the screens have been quiet for 0.9 s, and only if they really differ from before; reports of moves are ignored while a change settles. The dock takes its configured corner on the user's screen if it exists, else on the nearest. The glass and a free diff window move only when less than 96 px of them can be reached, and then to the nearest place where they are whole: never re-centred, never resized by this rule. That place is temporary and is not stored, so they return when their screen returns; an attached diff window follows the glass, and a glass under Lock here (adr.rg.030) needs no special rule. The same check runs at start and when the diff window opens. The dock strip, the drawer, their limits and margins, and the diff window's minimums, thickness, gap and snap distance are logical pixels times the monitor's scale, re-applied on a display change; the drawer size and the diff window's thickness are stored in logical pixels, a free diff window's rectangle stays physical because it is a place on the desktop.

## Consequences

Docking a laptop and a monitor that sleeps overnight cost nothing: no window is lost and none is moved for good. The dock's window is subclassed to hear WM_DISPLAYCHANGE and work-area changes, which tao does not pass on. At 100 % nothing changes by a pixel (pinned by tests); above 100 % an old config's drawer opens larger than before, never larger than fits. If Fit changes the glass's width while it is displaced, the temporary place becomes its own. The glass's size is still in physical pixels and tao rescales it on a scaling change, as before. Rejected: re-centring (it jumps); storing the new place (the user's is lost); leaving it to Windows (it moves windows without regard to the dock's corner); polling the screens (an idle cost). Built 26.12.2026. Accepted by the owner on 26.12.2026; a real monitor unplug and a scaling change are still to be observed.
