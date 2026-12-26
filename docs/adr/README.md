# Architecture decision records

One file per decision, rendered from the Atlas model's `decisions[]` for system
`reviewglass`. The model is the source of truth; these files exist so the decisions
are readable in the repository without Atlas. Regenerate with:

```bash
node scripts/adr-from-model.mjs
```

A new decision is added to the model (a proposal or a PR against the Atlas repo), not
here. A hand edit here is lost on the next run.

- [ADR-0001](0001-license-is-apache-2-0.md) — License is Apache-2.0 *(accepted)*
- [ADR-0002](0002-explain-backend-is-a-pluggable-interface-with-tw.md) — Explain backend is a pluggable interface with two shipped implementations *(accepted)*
- [ADR-0003](0003-desktop-code-tab-is-primary-terminal-cli-is-a-su.md) — Desktop Code tab is primary; terminal CLI is a supported secondary surface *(accepted)*
- [ADR-0004](0004-inter-process-communication-is-a-file-spool-not-.md) — Inter-process communication is a file spool, not a network listener *(accepted)*
- [ADR-0005](0005-tauri-v2-with-a-rust-core-not-electron.md) — Tauri v2 with a Rust core, not Electron *(accepted)*
- [ADR-0006](0006-rectangle-only-magnifier-pixels-only-no-ocr.md) — Rectangle-only magnifier, pixels only, no OCR *(accepted)*
- [ADR-0007](0007-account-wide-quota-and-per-session-attribution-a.md) — Account-wide quota and per-session attribution are two quantities, never blended *(accepted)*
- [ADR-0008](0008-the-name-is-reviewglass-kept-by-the-owner-s-deci.md) — The name is ReviewGlass, kept by the owner's decision; the public release is no longer gated on it *(accepted)*
- [ADR-0009](0009-the-account-quota-gauge-is-borrowed-from-any-liv.md) — The account quota gauge is borrowed from any live CLI session *(accepted)*
- [ADR-0010](0010-the-collectors-are-native-binaries-not-shell-scr.md) — The collectors are native binaries, not shell scripts *(accepted)*
- [ADR-0011](0011-every-claude-code-field-tolerates-a-wrong-type-n.md) — Every Claude Code field tolerates a wrong type, not only an absence *(accepted)*
- [ADR-0012](0012-freeze-is-a-still-not-a-locked-live-region.md) — Freeze is a still, not a locked live region *(accepted)*
- [ADR-0013](0013-the-glass-is-a-window-a-permanent-title-bar-and-.md) — The glass is a window: a permanent title bar and three named modes *(accepted)*
- [ADR-0014](0014-a-cursor-halo-marks-the-pointer-on-screen-while-.md) — A cursor halo marks the pointer on screen while the glass follows it *(accepted)*
- [ADR-0015](0015-a-hideable-app-stays-findable-a-tray-icon-and-a-.md) — A hideable app stays findable: a tray icon and a single instance *(accepted)*
- [ADR-0016](0016-the-usage-loop-runs-on-its-own-thread-not-on-the.md) — The usage loop runs on its own thread, not on the panel's poll *(accepted)*
- [ADR-0017](0017-the-glass-reads-the-pane-column-boundaries-from-.md) — The glass reads the pane: column boundaries from pixels, structure never content *(accepted)*
- [ADR-0018](0018-the-dock-is-the-control-panel-and-the-fixed-poin.md) — The dock is the control panel and the fixed point: the glass hangs from it *(accepted)*
- [ADR-0019](0019-the-spool-lives-under-the-profile-root-not-appda.md) — The spool lives under the profile root, not AppData: the desktop app is packaged and virtualises AppData for its children *(accepted)*
- [ADR-0020](0020-the-panel-is-the-dock-s-drawer-in-the-dock-s-own.md) — The panel is the dock's drawer, in the dock's own window: one window that grows, not two that can drift apart *(accepted)*
- [ADR-0021](0021-the-drawer-is-sized-by-hand-from-its-free-corner.md) — The drawer is sized by hand from its free corner, and the size is remembered *(accepted)*
- [ADR-0022](0022-ui-automation-tells-which-session-a-column-belon.md) — UI Automation tells which session a column belongs to: the pane header's title, nothing below it *(accepted)*
- [ADR-0023](0023-the-explain-backends-the-claude-messages-api-wit.md) — The explain backends: the Claude Messages API with the user's own key, and the OpenAI-compatible chat protocol on loopback *(accepted)*
- [ADR-0024](0024-the-diff-tab-keeps-edits-by-session-as-the-deskt.md) — The Diff tab keeps edits by session, as the desktop app does: each session's own files, the hour before the start, an agent's own files set aside *(accepted)*
- [ADR-0025](0025-the-dock-is-visible-to-screen-capture-and-the-dr.md) — The dock is visible to screen capture and the drawer takes its own picture; the glass, the halo and the finder stay hidden *(accepted)*
- [ADR-0026](0026-inside-the-claude-app-the-glass-takes-its-frame-.md) — Inside the Claude app the glass takes its frame from the app: a click locks it to a pane, the box stays inside the frame, a window in front holds it *(accepted)*
- [ADR-0027](0027-when-a-pane-is-locked-the-glass-centres-on-the-s.md) — When a pane is locked the glass centres on the screen at Fit's width; a handle outside its corner; the arrow keys move the lock *(accepted)*
- [ADR-0028](0028-the-diff-window-the-locked-pane-s-session-s-diff.md) — The diff window: the locked pane's session's diff in a frameless window of its own, opened from the glass, first over the neighbouring pane, then where the user put it *(accepted)*
- [ADR-0029](0029-a-glass-the-user-has-placed-stays-placed-a-lock-.md) — A glass the user has placed stays placed: a lock centres it only until the first drag, and the place survives a restart *(superseded)*
- [ADR-0030](0030-lock-here-on-the-glass-s-bar-keeps-its-place-and.md) — 'Lock here' on the glass's bar keeps its place and size until the open lock beside it is pressed; the implicit placing of adr.rg.029 is gone *(accepted)*
- [ADR-0031](0031-a-session-that-waits-on-a-timer-is-still-found-b.md) — A session that waits on a timer is still found by its pane's title, and a chosen session with no recent edits shows its project's uncommitted changes *(accepted)*
- [ADR-0032](0032-other-applications-are-read-for-their-structure-.md) — Other applications are read for their structure only, and only at the user's click; a recorder measures what they expose before P9 is built *(accepted)*
- [ADR-0033](0033-the-glass-knows-the-screen-s-order-a-window-that.md) — The glass knows the screen's order: a window that comes to the front over the locked pane releases the lock, and the picture lets the mouse through *(accepted)*
- [ADR-0034](0034-the-diff-window-is-glued-to-a-side-of-the-glass-.md) — The diff window is glued to a side of the glass: one click opens it where there is room, a drag beside the glass glues it to that side, and it follows the glass's place and size *(accepted)*
- [ADR-0035](0035-the-glass-lets-the-screen-show-through-while-the.md) — The glass lets the screen show through while the pointer is over its picture *(accepted)*
- [ADR-0036](0036-a-session-in-a-window-of-its-own-is-read-by-its-.md) — A session in a window of its own is read by its message column, and Fit has a widest glass the user sets *(accepted)*
- [ADR-0037](0037-updates-are-the-user-s-to-fetch-github-releases-.md) — Updates are the user's to fetch: GitHub Releases and winget, and the app never asks the network for a version *(accepted)*
- [ADR-0038](0038-the-claude-code-integration-is-a-visible-step-in.md) — The Claude Code integration is a visible step in the app, with an undo, and the uninstaller asks the app to reverse it *(accepted)*
- [ADR-0039](0039-reviewglass-may-start-with-windows-a-toggle-that.md) — ReviewGlass may start with Windows: a toggle that is off by default, kept in the user's Run key and nowhere else *(accepted)*
- [ADR-0040](0040-still-from-the-dock-keeps-what-the-glass-showed-.md) — Still from the dock keeps what the glass showed, and a still stays the same still until it is resumed *(accepted)*
- [ADR-0041](0041-windows-stay-where-the-user-left-them-when-the-s.md) — Windows stay where the user left them when the screens change, and the dock grows with the display scaling *(proposed)*
- [ADR-0042](0042-reviewglass-recovers-by-itself-a-dead-page-is-lo.md) — ReviewGlass recovers by itself: a dead page is loaded again, a lost browser process restarts the app, an ended capture starts again *(proposed)*
- [ADR-0043](0043-the-product-has-its-own-mark-the-glass-over-a-pa.md) — The product has its own mark: the glass over a page, reading two lines large *(accepted)*
- [ADR-0044](0044-one-look-for-every-window-shared-tokens-that-fol.md) — One look for every window: shared tokens that follow the Windows theme, line icons, and a harness that renders every state *(proposed)*
