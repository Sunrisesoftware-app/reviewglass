# ADR-0040: Still from the dock keeps what the glass showed, and a still stays the same still until it is resumed

**Status:** Accepted
**Atlas id:** `adr.rg.040`
**Links:** `rg.dock-window` (Dock), `rg.glass-window` (Glass window), `rg.capture-engine` (Capture engine)

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

adr.rg.018 gave the dock a Still button and adr.rg.012 defined a still, but what Still means when pressed on the dock was left open on 17.9.2026: at the click the pointer is on the dock, and the glass may be off. The code had settled into an answer nobody had recorded, with one contradiction: a still that was switched off came back unchanged from the RG mark and the hotkey, but Still on the dock replaced it with a new picture of the same place. The owner put the record on the housekeeping list of 4.10.2026.

## Decision

With the glass on in Follow, Still holds the picture in hand; the source does not move while the pointer is on the dock, so it is what the glass showed before the pointer left for it. With the glass off after Follow, Still switches it on with one new picture of the place it last looked at, then holds. With the glass off after a still, Still brings that same still back, as the RG mark and the hotkey do. Asking for Still on a still that holds its picture changes nothing; only Follow or Lens ends it. A click on the lit button switches the glass off. The button's tooltip says which of these it will do.

## Consequences

A captured instruction survives the glass being switched off and on in the same run. A new still of the same place takes Follow first. Pixels are never written to disk, so after a restart a still is one new picture of its stored place (adr.rg.012); at a first start with nothing looked at, that place is the screen's top-left corner. Freezing ends a pane lock (adr.rg.026). Rejected: Still from off refused or disabled (a visible button that does nothing); always a new picture (loses what the user captured); storing the picture on disk (screen pixels at rest, a privacy decision of its own). Left open: Ctrl+Alt+F with the glass hidden changes the mode unseen, and in Lens the glass rides over the pointer, so the dock's buttons may not be reachable.
