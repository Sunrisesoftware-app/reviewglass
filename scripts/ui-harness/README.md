# UI harness

See and measure ReviewGlass's windows without running ReviewGlass. The built pages are
served from disk, `mock.js` answers their Tauri calls from `fixtures.mjs`, and headless
Edge renders each state at the size Rust gives the window, in light and dark, at 100 %
and 150 % display scaling. Nothing opens on the screen, nothing outside the output folder
and a temporary Edge profile is written, and no dependency is added. Not part of the app.

```
pnpm build
node scripts/ui-harness/shoot.mjs                       # everything, to %TEMP%\reviewglass-ui
node scripts/ui-harness/shoot.mjs --only glass --theme dark --scale 1,2 --out C:/somewhere
node scripts/ui-harness/shoot.mjs --pairs               # also list every contrast pair seen
```

`--only` matches part of a scenario's name, `--build` takes another build folder (for a
before and after), `--no-audit` only takes pictures. A picture is named
`<scenario>.<theme>.<scale>.png`.

**What it checks** (`audit.mjs`, on what is really painted): text under 13 px; text under
4.5:1 and icons or control edges under 3:1; hit targets under 24 by 24 px; controls with
no name; text cut with no tooltip; controls outside the window; animations that never end;
script errors. A scenario can also list `presses` (a control must answer Enter and a click,
once each), `steady` (an event that must move no button and no field) and `equals` (an expression and
its value: the yellow rows of the diff are exactly the fixture's `fresh` lines).

**What it cannot show:** the real windows. Placement, transparency, click-through, the
capture and WebView2's own behaviour need the release build.

**Fixtures:** the strip (each mode, off, a high quota, a stale one, none for either
reason); the drawer (sessions with long titles and in each empty state, first run, the diff in every view and empty state, an
explanation, the first-request disclosure, the picture's note, settings in full and at its sections); the glass
(following, locked, covered, still, lens, narrow, wide, a 200 % bar, waiting, an error);
the diff window (attached, free, narrow, no matching session); the halo and the finder on
a half white, half dark ground. A new state is one `scenario(...)` line. When a type in
`src/lib/panel/types.ts` changes, change its fixture too.
