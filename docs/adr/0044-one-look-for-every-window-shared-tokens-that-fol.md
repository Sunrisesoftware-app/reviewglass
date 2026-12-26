# ADR-0044: One look for every window: shared tokens that follow the Windows theme, line icons, and a harness that renders every state

**Status:** Proposed
**Atlas id:** `adr.rg.044`
**Links:** `rg.glass-window` (Glass window), `rg.dock-window` (Dock), `rg.panel-window` (Panel (the dock's drawer)), `rg.halo-window` (Cursor halo), `rg.finder-window` (Viewfinder), `reviewglass`

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

The owner's standard since 27.9.2026 is that ReviewGlass must feel part of the Claude app, and he reads with low vision. Each window had grown its own colours, sizes and symbols: font glyphs and emoji as icons, bars that were always dark beside a light Claude app, text down to 10 px, control edges at 1.4:1, bar buttons that answered the pointer only, a dock whose buttons left the window at 150 % scaling. None of it could be looked at without the running app, whose windows exclude themselves from capture.

## Decision

src/lib/theme.css is the one source of colours, type sizes, spacing, the focus ring and the shared control styles, in a light and a dark set that follow the Windows theme; every page uses it, the bars included. No text is under 13 px; text is at least 4.5:1 and control edges at least 3:1 in both themes; meaning is never carried by colour alone (a sign or an icon goes with it); every control has a name, a visible focus ring, a keyboard route and a target of at least 24 px; nothing moves when a figure arrives; motion is short and honours reduced motion; the halo stands still. One set of line icons replaces glyphs and emoji. One name per thing across bars, menus, tray and Settings: Follow, Lens, Still, Open the drawer. The Diff view's colour meanings are unchanged (yellow the latest edit, green added earlier, red removed). scripts/ui-harness renders every window in every named state with fixture data in headless Edge, light and dark, at 100, 150 and 200 %, and measures contrast, text size, targets and layout shifts; its findings were brought to zero.

## Consequences

The windows read as one product next to the Claude app in either theme, and a change to the look can be seen and measured without the app, by an agent as well as by a person. The bars are no longer always dark: with a light Windows theme the dock strip and the glass's bar are light (to go back, give the chrome tokens the dark values in theme.css). The halo no longer pulses. A right-click on a bar button no longer activates it. The harness reports and does not yet fail a build. Rejected: copying the Claude app's own styles or assets (not ours to use, and they change); a component library (weight for five small pages); keeping the bars dark in both themes (foreign beside a light app, by the owner's standard). Built 25-26.12.2026 on the agent's judgement under the owner's standard; proposed until the owner has seen it, the theme-following bars and the still halo in particular.
