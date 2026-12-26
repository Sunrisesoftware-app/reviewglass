# ADR-0043: The product has its own mark: the glass over a page, reading two lines large

**Status:** Accepted
**Atlas id:** `adr.rg.043`
**Links:** `rg.dock-window` (Dock), `rg.panel-window` (Panel (the dock's drawer)), `rg.installer-integration` (Installer integration), `reviewglass`

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

Until 25.12.2026 the app, its tray icon, its taskbar button and its installer carried the framework's default logo, and the README had no mark at all. P7 ships the app to other machines and P8 makes a release public; a product that is to feel part of the user's desktop cannot wear another project's icon. The owner asked for an original mark drawn as SVG (25.12.2026), not a generated picture, and the name stays ReviewGlass (adr.rg.008). A magnifying-glass symbol reads as search in every other application.

## Decision

The mark is the product drawn: a page of small text on the dock's dark ground and, over it, the glass - an amber frame (#ffc800, the glass's own frame colour) around a light pane where two of the lines are read large - with the glass's tab outside its bottom-right corner. A second, simpler drawing (the glass and its two lines only) serves 16-32 px. The sources are docs/media/logo/reviewglass-mark.svg and reviewglass-mark-small.svg; make-icons.py renders every icon from them: icon.ico carries the small drawing for 16, 24 and 32 px and the full one from 48 px up, with 32 px first because Tauri takes the ICO's first entry as the window and tray icon; the installer gets a sidebar and a header picture. The mark stands in About and in the README's heading. The dock's switch keeps its letters RG: switched off, the small mark was an empty rectangle beside the drawer's icon. The mark is original work under the project's licence and uses nothing of Anthropic's or Tauri's marks.

## Consequences

The tray, the taskbar, Alt+Tab, the Start Menu and the installer show ReviewGlass's own face, and the social preview and README carry it. Changing the mark is editing two SVGs and running one script; two alternatives that were drawn (a round lens, an RG monogram) are kept beside them. The mark is not a registered trademark, and the name's situation is as adr.rg.008 records. Rejected: a magnifier with a handle (reads as search); a generated raster image (not reproducible, uncertain origin); a monogram alone (says nothing of what the tool does).
