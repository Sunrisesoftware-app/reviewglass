# ADR-0042: ReviewGlass recovers by itself: a dead page is loaded again, a lost browser process restarts the app, an ended capture starts again

**Status:** Accepted
**Atlas id:** `adr.rg.042`
**Links:** `rg.glass-window` (Glass window), `rg.dock-window` (Dock), `rg.capture-engine` (Capture engine), `reviewglass`

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

The owner moves ReviewGlass into daily use: it runs for days, always on top. An audit on 25.12.2026 found three ways it could stop working without saying so. A WebView2 render process that dies leaves its window blank for good, because wry installs no handler for it. WebView2's browser process dying closes every webview at once. A screen capture that ended by itself (a frame could not be read, a monitor went, a driver reset) or failed to start was never started again, so the glass kept an old picture or stayed black until it was switched off and on. Starting a capture also ran on the main thread, 80-100 ms each time and without limit if the graphics driver hung.

## Decision

Every ReviewGlass webview is watched for WebView2's ProcessFailed. A page whose render process died is loaded again after half a second, at most three times a minute, then left alone with a line in the stall log; a page that stops responding is reloaded only after about ten seconds of repeated reports. The state a page needs survives a reload because it lives in the core: the drawer's open state, the first-run decision, the last frame (a still comes back as the same still), the user's own zoom, the finder's layout. When the browser process dies, ReviewGlass restarts itself after two seconds - but not while it is shutting down or Windows is ending the session, and at most three times in thirty minutes: the times are kept in ~/.reviewglass/restarts.json, so the count outlives the process and a steady death cannot loop. Past that it stays down and says so in the stall log, in the tray's tooltip and in a notification that tells the user to quit it from the tray and start it again. A capture that ended or would not start is started again every two seconds; it starts on its own thread under a small written-down state machine (a second start waits, a stop during a start waits for nothing, a start that lands too late ends itself and publishes nothing), stopping one waits at most a second, and a start with no answer for five seconds says on the glass that the graphics driver does not answer.

## Consequences

A crash in a web process costs half a second instead of the tool; a driver reset costs about two. The app may restart itself, which is new: after such a restart the glass is hidden, as at any start, and the single-instance rule (adr.rg.015) and the session-end path stand as before. A page left alone after three reloads stays blank until the app is restarted, and a session picked by hand in the drawer is forgotten when that page reloads. Whether a lost graphics device always ends the capture (so that the restart sees it) is not confirmed. Rejected: recreating the windows after a browser-process exit (all their wiring redone, untested, for a rare event); reloading without a limit (a page that dies at load would loop); restarting the capture at once (a broken driver would be hammered). Built 26.12.2026. Observed on the 0.2.0 release build the same day: a render process ended by hand was reloaded with its still and zoom, and the browser process ended by hand restarted the app once (1 of 3). Accepted by the owner on 26.12.2026.
