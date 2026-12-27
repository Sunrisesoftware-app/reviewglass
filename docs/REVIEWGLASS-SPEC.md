# ReviewGlass — Product & Architecture Specification

**Version:** 0.8
**Date:** 2026-12-27
**Owner:** Petri Korhonen / Sunrise Software Oy
**Status:** In use by the author. P0-P2, P4 (with P4b and P4c) and P6 done, P3 built;
the glass locks to a Claude Code pane, gives it up when another window comes to the
front, and has the diff window glued to its side. P9 (the glass in other applications)
has its privacy line and its recorder; its lock waits on another means (7). P7 is built, and
its installer has been run on a clean Windows, in Windows Sandbox (8.5); the owner's
publishing of a release is left. The app is 0.2.2. P6 with a real backend, P5 and P8 wait.
**Model:** Atlas system `reviewglass` (modules `rg.*`, decisions `adr.rg.001`-`044`).
**Repository:** github.com/Sunrisesoftware-app/reviewglass, public since 2026-09-17 by
the owner's decision. The name is kept (`adr.rg.008`, accepted 2026-11-13).
The repo carries a copy of this document at `docs/REVIEWGLASS-SPEC.md`; this artifact is
the source of truth.

### What changed from v0.7

One day (2026-12-27), version 0.2.2. No new decision.

1. **The install test has run in a real sandbox** (8.5), and with it the installer, for the
   first time: installs, the first start, Connect and Disconnect, uninstalls and upgrades.
2. **A user's own chained status line gets five seconds, not one and a half** (6.3,
   `statusline-collector`). The test found it lost on a clean Windows without Git Bash.
   The session's figures are stored before that line is run.

### What changed from v0.6

One working day (2026-12-26), version 0.2.1. No new decision; `adr.rg.038` amended and the
text of `adr.rg.042` corrected to what the code does. Checked by unit tests and the install
test's own self-test, not on a running or an installed build.

1. **The install test exists** (8.5): install, upgrade and uninstall in Windows Sandbox, in
   one command, before a release is published. It has not run in a real sandbox yet.
2. **Connect, Disconnect and the uninstaller keep what they promise** (6.3,
   `installer-integration`). Writing that test from the code found that Disconnect wrote
   over the user's settings from before Connect, that their keys changed order, and that a
   cancelled uninstall had already disconnected.
3. **The licences are in the package** (8.1), generated from what ships and checked in CI.
4. **Every deliberate exit leaves a line** in the stall log (6.3, `capture-engine`).
5. **Signing has a second researched option** (8.3). Nothing is decided.

### What changed from v0.5

One overnight session (2026-12-25 to 26) on the owner's brief that the tool go into daily
use, and the packaging steps built after v0.5 was written. Eight decisions
(`adr.rg.037`-`044`), two amended (`adr.rg.003`, `adr.rg.033`). `041`, `042` and `044` were
built as proposals and accepted by the owner on 2026-12-26, with the 0.2.0 build in use.
Items 2 to 9 were checked by unit tests, by rendered pages and by eye on the drawings; what
was then observed on the running release build, and what was not, is in the CHANGELOG's
live checks of the same date.

1. **P7's steps 1 to 4 are built** (`adr.rg.037`, `adr.rg.038`): one version with an About,
   Connect and Disconnect in Settings, the NSIS installer, and the release workflow. The
   installer has not been run on a machine (6.3, `installer-integration`; 8).
2. **Start with Windows** (D11, `adr.rg.039`): the user's switch, off by default.
3. **The product has its own mark** (`adr.rg.043`): the glass over a page, reading two
   lines large. Tauri's default icons are gone (8.1).
4. **One look for every window** (6.4, `adr.rg.044`): shared tokens that follow the Windows
   theme, line icons, and a harness that renders and measures every state without the app.
   The halo stands still.
5. **No lock is held across git, and a graphics driver that does not answer cannot hang the
   app** (6.3, `diff-service`, `capture-engine`). A defect that
   could freeze every window was found and fixed. It may be the hang of 2026-11-23; that
   is an inference and is not proven (9).
6. **ReviewGlass recovers by itself** (`adr.rg.042`): a dead page, a lost browser process
   and an ended capture are each started again, within a budget.
7. **The windows stay reachable when the screens change, and grow with the scaling**
   (`adr.rg.041`).
8. **A still stays the same still** until it is resumed (`adr.rg.040`), whichever control
   asks for it.
9. **Smaller lines moved**: `claude -p` is a surface of its own (`print`, `adr.rg.003`
   amended); a second window of the Claude app in front releases a lock (`adr.rg.033`
   amended); an empty gauge names one of three reasons; session records are pruned after a
   day; a mistyped setting costs that setting.
10. **The Follow recorder is gone.** Its measurement was done on 2026-09-17.

### What changed from v0.4

Seven weeks and four decisions (`adr.rg.033`-`036`). The owner's
reports drove each of them: the glass had to be closed whenever another program came up,
the diff comparison was hardly used because it was a step too far, a control under the
glass could not be found, and a popped-out conversation made the glass two thirds of the
screen wide.

1. **The glass knows the screen's order** (`adr.rg.033`): a window of another application
   that comes to the front over the locked pane releases the lock, and the glass reads
   what is in front; in Follow the picture lets the mouse through.
2. **The diff window is glued to a side of the glass** (`adr.rg.034`, superseding
   `adr.rg.028`'s placement): one click opens it where there is room, and it follows the
   glass's place and size.
3. **The screen shows through the glass** under the pointer (`adr.rg.035`), so a control
   under it is found by sight.
4. **A session window is read by its message column, and Fit has a widest glass**
   (`adr.rg.036`, 60 % of the screen by default).
5. **The name is kept** (D4, `adr.rg.008` accepted 2026-11-13). Two e-commerce review
   services still trade as ReviewGlass; "for Claude Code" goes in the tagline, never in
   the name.
6. **Updates are the user's to fetch** (D10, 8.2): GitHub Releases and winget; the app
   itself never asks the network for a version.
7. **The Diff view follows the theme and gives each colour one meaning** (2026-11-23):
   yellow the latest edit, green added earlier, red removed, a darker shade the part of
   a line that changed, with a key for each (6.3, `panel-window`).
8. **Robustness, measured where it failed**: Windows ending the session aborted the app
   until it ended the process itself first (2026-11-11); a lock held across a window call
   hung the app (2026-10-08); a hang with the glass hidden left no line until the stall
   log's probe ran whatever is shown (2026-11-23); a hung app has a way out outside itself,
   the Start Menu's Stop ReviewGlass (9).
9. **P9 needs another means** (the owner's report, 2026-11-11): the box jumps with size
   changes, the column wavers with the text's width, Excel does not work, File Explorer's
   folder tree is not a box, and overlapping windows confuse it (7).

### What changed from v0.3

Eleven days of daily use, and one verdict from the owner on 2026-09-27: ReviewGlass is not
in daily use until it feels part of the Claude app, so polish comes before new phases (D8).
Ten decisions (`adr.rg.023`-`032`), one of them already superseded:

1. **P6 was built and observed** (`adr.rg.023`, 2026-09-23): the explain backends are the
   Claude Messages API with the user's own key, and the OpenAI-compatible chat protocol on
   loopback (6.3). Daily use with a real backend waits, by the owner's decision.
2. **The Diff tab is kept by session** (`adr.rg.024`), as the desktop app keeps its
   "Edited N files" card: each session's own files, the hour before the start found again
   at a restart, and an agent's own working files set aside.
3. **The dock can be captured and the drawer takes its own picture** (`adr.rg.025`): the
   glass, the halo and the finder stay hidden from capture; the dock does not.
4. **The frame** (`adr.rg.026`): inside the Claude app a click locks the glass to the Code
   pane under it, read from the app's accessibility tree, and the box stays inside the
   pane. A window of another application in front holds the picture, never the box.
5. **A lock begins in the middle of the screen at Fit's width** (`adr.rg.027`, amended the
   same day): the reading area is the whole pane, magnified. A tab below the glass's
   corner moves and hides it; the arrow keys move the lock to the neighbouring pane.
6. **The diff window** (`adr.rg.028`): the locked pane's session's diff in a frameless
   window of its own, one key or one button away.
7. **Lock here** (`adr.rg.030`, amended twice on 2026-09-30; it supersedes `adr.rg.029`,
   which placed the glass by inference from a drag): a button on the glass's bar keeps it
   where it is until an open lock beside it is pressed, across pane changes and restarts.
   Fit then widens and narrows the glass around the centre it was locked at, so the
   reading area runs along the pane's edges.
8. **A session that waits on a timer is still found** (`adr.rg.031`): by its pane's title
   in the last three days' transcripts, and a chosen session with no recent edits shows its
   project's uncommitted changes.
9. **Measured, not guessed.** A hidden ReviewGlass's idle cost was cut from about 120 to
   about 5 ms of CPU a second (2026-09-28). The owner's "stutter" was found by a stall log
   that times every stage of the glass's picture: every stage was fast, and half the typed
   characters were never published, because the skip-if-unchanged hash sampled one byte in
   250 (6.3, `capture-engine`).
10. **The desktop app changed under ReviewGlass** (2026-09-30): its main window's page is
    now named after the active session, and a click in its sidebar locked the glass to the
    whole window until that name was recognised (5.5).
11. **The next phase begins with a privacy line and a measurement** (`adr.rg.032`, D9):
    other applications are read for their structure only, at the user's click, and a
    recorder the user starts measures what they expose before P9's lock is built (5.6).

### What changed from v0.2

Twelve days of daily use moved the design more than the three measurements behind v0.2
did. Eleven decisions (`adr.rg.012`-`022`) and the phases they served:

1. **The glass became a window** with a permanent title bar and three named modes -
   Follow, Lens, Still (`adr.rg.013`) - and a freeze became a still, not a locked live
   region (`adr.rg.012`). In Follow a halo marks the pointer on screen (`adr.rg.014`).
2. **The glass reads the pane** (`adr.rg.017`): column boundaries found from pixels,
   structure and never content, so Follow holds the column under the cursor and a
   viewfinder frames it on the real screen.
3. **A hideable app has a fixed point** (`adr.rg.015`, `adr.rg.018`): a tray icon, a
   single instance, and a dock - a strip snapped to a screen corner from which the glass
   is switched on in a mode and off again. The glass hangs from the dock.
4. **The panel is the dock's drawer** (`adr.rg.020`), sized by hand from its free corner
   (`adr.rg.021`). v0.2's "two windows, not one" became four windows and one panel: the
   conventional panel window drifted apart from the dock and was removed (6.1).
5. **`PostToolUse` fires on both surfaces** (4.1, measured 2026-09-18). v0.2 drew the hook
   in the same "CLI only" bracket as the status line; that was an assumption about a
   neighbouring channel. The hook is the live diff's trigger everywhere.
6. **The spool lives under the profile root** (`adr.rg.019`): the Claude desktop app is
   packaged (MSIX) and Windows virtualises AppData for every child it runs, so a spool
   under `%APPDATA%` was invisible to the app that read it.
7. **P2's exit criterion was met** (five concurrent sessions, 2026-09-19), **P4 and P4b
   shipped**: the diff within a second, the whole file around a hunk, the previous edit
   as the baseline where git has none, and the latest edit in a colour of its own.
8. **UI Automation tells which session a column belongs to** (`adr.rg.022`): the pane
   header's title, nothing below it, only in the desktop app's windows. Follow chooses the
   session under the glass, and the Diff tab follows the eye.
9. **The roadmap was re-cut** (7): P6 before P5, and the "hawk eye" recorded as P6b.
10. **State is managed before any window exists** (10): a warm start panicked five times
    in five before this; every panic now leaves a line in `~/.reviewglass/panic.log`.

### What changed from v0.1

Three measurements contradicted the draft, and the architecture moved rather than the
measurements:

1. **`statusLine` does not run in the Desktop Code tab.** It runs in the terminal CLI.
   The primary surface depends on the undocumented channel and the secondary one on the
   documented channel - the inverse of what section 4 assumed. Recorded in 4.1; forces
   `adr.rg.003` and `adr.rg.009`.
2. **`context_window.current_usage` is an object, not a number** (5.1). One field of the
   wrong type failed the whole payload, which made "treat every field as optional"
   insufficient on its own. Forces `adr.rg.011`.
3. **The collectors are binaries, not shell scripts** (6.3), which removes the Git Bash
   path-mangling hazard the draft warned about rather than working around it. Forces
   `adr.rg.010`.

---

## 1. Purpose

ReviewGlass is a desktop companion for AI-assisted coding sessions. It solves three
problems that the Claude Code Desktop app does not currently address:

1. **Unreadable text.** With several parallel sessions open, per-session text becomes
   too small to read, and the Code surface exposes no font-size control. The only
   workaround is OS-wide display scaling, which distorts every other application.
2. **Invisible quota.** Subscription rate-limit consumption is not visible in a form
   that warns before a limit is reached. The user is surprised by a "94% of your Opus
   limit" notification with no preceding signal.
3. **No live view of the work.** Code being written by the agent is not observable in
   real time outside the session pane itself.

ReviewGlass is a magnifier glass that hangs from a small always-present dock, and a
panel - the dock's drawer - that surfaces session state, quota consumption and live
diffs. The glass magnifies any screen region; the drawer shows what the agents are doing
and what they are changing, down to the lines the latest edit brought.

It is built first for the author's own use, distributed later as an open-source tool.

---

## 2. Scope

### 2.1 In scope for v1

- Windows 11 only.
- Claude Code as the only instrumented agent.
- Local-only operation. No network egress except one explicitly user-triggered
  feature (see `explain-service`, section 6.3).
- Free, open-source distribution: an installer on GitHub Releases and a winget package
  (8.2), signed if a free route for open source is available (8.3). The app fetches no
  updates itself.

### 2.2 Explicit non-goals for v1

| Non-goal | Rationale |
|---|---|
| macOS support | Doubles capture, permission, and packaging work. Deferred to v2. |
| Codex / other agents | Their telemetry surfaces differ. The `session-source` abstraction (6.3) is designed so an adapter can be added without restructuring. |
| OCR of magnified text | Scope creep. The magnifier shows pixels; the diff view shows text. |
| Non-rectangular magnifier shapes | Circles and squares look attractive and are useless for reading code, which is line-oriented. Rectangle only. |
| Commercial licensing, telemetry, accounts | No commercial pressure exists. Adding these later is cheap; removing them is not. |
| Editing code from inside ReviewGlass | It is a read surface. Writing stays in the agent. |

---

## 3. Decisions

| ID | Decision | Resolution | Date |
|---|---|---|---|
| D1 | License | **Apache-2.0** | 2026-09-11 |
| D2 | Explain-service backend | **Both, behind a pluggable interface.** Remote API and a local compute unit are equal-status options; neither is hardcoded. | 2026-09-11 |
| D3 | Primary target surface | **Desktop Code tab is primary. Terminal CLI is a supported secondary surface**, not a separate build. | 2026-09-11 |
| D4 | Name | **Kept: ReviewGlass.** The research pass of 2026-10-04 (`docs/NAME-CLEARANCE.md`) found the registers it could query clear and the package names free, and two unrelated e-commerce review services trading as ReviewGlass with `reviewglass.com` and `reviewglass.app`. The owner kept the name; P8 no longer waits on it (`adr.rg.008`, accepted). What the tool is for is said in the tagline and the repository's description - "a magnifier and live diff for Claude Code" - never by putting Claude in the name. Decided by the owner. | 2026-11-13 |
| D5 | Collector form | **Native binaries, not shell scripts** (`adr.rg.010`). Removes the Git Bash / PowerShell question entirely. | 2026-09-11 |
| D6 | Payload tolerance | **A field of the wrong type costs that field only** (`adr.rg.011`), not only a field that is absent. | 2026-09-11 |
| D7 | Roadmap order | **P6 before P5.** The explain backend - local, or remote with the user's own key - is what the "hawk eye" (P6b) stands on; the cache and PR panels wait. Decided by the owner. | 2026-09-23 |
| D8 | Polish before new phases | **It must feel part of the Claude app.** Not in daily use until it does: windowed, locked to a pane, the diff a key away. New phases (P6 with a real backend, P5, autostart) wait until the tool is seamless. Decided by the owner. | 2026-09-27 |
| D9 | The next phase | **P9, the glass in other applications.** In daily use the glass found a text column in Chrome by pixels alone; locking to another application's reading area the way it locks to a Code pane is the next real gain. It starts with a measurement and a privacy decision. Decided by the owner. | 2026-10-04 |
| D10 | How updates arrive | **The user fetches them; the app never does.** (1) GitHub Releases: the installer run over the installed version; the app's About shows its version and opens the releases page in the browser. (2) A winget package, its manifest made by the release workflow. An in-app check (Tauri's updater) would be a second network path beside Explain and is not taken; it would need its own decision. Decided by the owner. | 2026-11-23 |
| D11 | Start with Windows | **The user's switch, off by default** (`adr.rg.039`). One value in the user's own Run key, which is the only place it is kept; Windows' own switch for startup apps is read and never overridden. It takes autostart out of what D8 holds back. Decided by the owner. | 2026-12-25 |

The architecture decisions are `adr.rg.001`-`044`, rendered in the repository under
`docs/adr/` (`adr.rg.029` superseded by `adr.rg.030`; `adr.rg.028`'s placement by
`adr.rg.034`); this table keeps the product-level ones. D10 is `adr.rg.037` in the model.

### 3.1 Consequences of D1 (Apache-2.0)

- `LICENSE` at repository root, verbatim Apache-2.0 text.
- Optional `NOTICE` file; add one only if third-party attribution actually requires it.
  The components' own licences do ask for their notices to travel with the binaries:
  `THIRD-PARTY-NOTICES.txt` carries them (8.1).
- Per-file license headers are recommended by the license but not required. Decide once
  and apply consistently rather than per-file.
- Tauri and the core Rust crates are MIT or MIT/Apache-2.0 dual, so there is no
  compatibility problem. Note that Apache-2.0 is one-way incompatible with GPLv2:
  a GPLv2-only dependency cannot be introduced later without relicensing.

### 3.2 Consequences of D2 (pluggable explain backend)

The explain feature is no longer a single service with a provider setting. It becomes
a consumer plus an interface with two shipped implementations (see `explain-backend`,
section 6). This changes the module boundary and the privacy posture:

- Default state remains **no backend configured**. A fresh installation performs no
  inference of any kind.
- A local backend addresses a `127.0.0.1` endpoint. Loopback traffic is not egress and
  must not be described as such, but the distinction has to be visible in the UI so the
  user always knows which mode is active.
- The interface is deliberately thin, so a third backend can be added without touching
  the diff or panel layers.

### 3.3 Consequences of D3 (Desktop primary, CLI secondary)

- Both surfaces read the same `~/.claude/settings.json`, so a single installer
  configuration covers both. No per-surface setup.
- Session records must carry a `surface` marker. With several Desktop tabs and one or
  more terminal sessions running at once, "which window do I switch to" is only
  answerable if the panel says where each session lives.
- The P0 spike must be run against **both** surfaces, not just Desktop, because the
  fallback path differs per surface (see section 4).

---

## 4. Prerequisite spike (Phase 0)

**Complete. The outcome is in 4.1, and it is not the one this section expected — read
4.1 before 4. The text below is kept as written, because what the spike was asked and
what it returned are both worth having.**

The entire quota panel assumes Claude Code executes the configured `statusLine`
command in the Desktop app's Code tab. The `statusLine` feature is documented from a
terminal perspective. If it does not fire in Desktop sessions, the data source for
Phase 1 changes completely.

**Test:** configure a trivial passthrough statusline that appends its stdin to a log
file. Run it against both surfaces and confirm the log receives JSON containing a
`rate_limits` object:

1. A **Desktop Code tab** session (primary surface, D3).
2. A **terminal CLI** session (secondary surface, D3).

Record the result per surface. They may differ, and the architecture must accommodate
whichever combination is observed.

**Outcomes:**

- **Fires on both:** proceed with the architecture below unchanged. `session-source`
  ships with one implementation.
- **Fires in CLI only:** the quota panel works for terminal sessions and needs a
  second `session-source` implementation for Desktop, built on transcript JSONL files.
  Desktop-created sessions are stored separately from CLI sessions
  (`AppData/Roaming/Claude/claude-code-sessions/` vs `~/.claude/projects/`). This is
  the most likely awkward case, since Desktop is the primary surface.
- **Fires on neither:** both surfaces use the transcript path.

In any fallback case, transcripts yield token counts but **not** rate-limit
percentages. The quota panel then shows consumption trends rather than official limit
percentages, and the optional OAuth usage probe (never specified beyond this mention,
and not built) would become the only source of true percentages. That probe is
reverse-engineered from Claude Code's bundled client rather than documented, so it is
always optional and always fails soft.

### 4.1 Results

| Question | Surface | Result | Date |
|---|---|---|---|
| Is there a native diff panel? | Desktop Code tab | **No.** `/tui` has no function in Code sessions, so neither renderer exists there. `/diff` consequently has no surface to draw on and does nothing. | 2026-09-11 |
| Is there a native diff panel? | Terminal CLI | **Yes.** Shipped in v2.1.260. Requires the fullscreen renderer, a git repo, and a terminal ≥110 columns; auto-opens at ≥144. State persists in `~/.claude.json` as `diffSidebarOpen`. | 2026-09-11 |
| Does `statusLine` run? | Desktop Code tab | **No.** Measured on Claude Code 2.1.268. A Desktop session (`entrypoint: claude-desktop`) started after the passthrough was configured, which produced user and assistant messages, wrote nothing to the log. A CLI session in the same directory three minutes later wrote on every message. | 2026-09-11 |
| Does `statusLine` run? | Terminal CLI | **Yes.** Measured on Claude Code 2.1.268. The first call of a session carries no `rate_limits`, no `prompt_cache` and a null `context_window.current_usage`; from the first API response on, `rate_limits` carries `five_hour` and `seven_day` with `used_percentage` and `resets_at`, `session_name` appears, and `prompt_cache` follows on the next call. `pr` was absent outside a git repository, as specified. Print mode (`claude -p`) runs no status line at all: it has no line to render. | 2026-09-11 |
| Does `PostToolUse` run? | Desktop Code tab | **Yes.** Measured 2026-09-18 on 2.1.274 (`entrypoint: claude-desktop`): a `Write` with the hook configured wrote its event, in a session that was already running when the hook was configured - unlike the status line, no restart is needed. | 2026-09-18 |
| Does `PostToolUse` run? | Terminal CLI | **Yes.** Measured 2026-09-18 on 2.1.268 in print mode (`entrypoint: sdk-cli`), where no status line runs. Such a run is the surface `print` (6.3). | 2026-09-18 |

**This is the outcome section 4 called "the most likely awkward case": fires in CLI only,
on the secondary surface, while the primary surface is blind to the channel.**

**CLI payload, measured 2026-09-11 (Claude Code 2.1.268).** Top-level keys:
`session_id`, `transcript_path`, `cwd`, `scratchpad_dir`, `prompt_id`, `effort`, `model`,
`workspace`, `version`, `output_style`, `cost`, `context_window`, `exceeds_200k_tokens`,
`fast_mode`, `thinking`, and — once the session has made an API call — `session_name`,
`rate_limits` and `prompt_cache`.

**How the surfaces were told apart.** Not from the statusLine payload, which offers no
marker: both surfaces write their transcript under `~/.claude/projects/<slug>/` and both
carry a `scratchpad_dir` under `AppData/Local/Temp/claude/`. The spec's earlier note about
Desktop sessions living in `AppData/Roaming/Claude/claude-code-sessions/` does not hold on
2.1.268. The marker is inside the transcript itself: records carry
**`entrypoint`**, `"claude-desktop"` or `"cli"`.

Four consequences for the architecture:

- **`session-source` ships two implementations after all.** `ClaudeStatusLineSource` serves
  CLI sessions; `ClaudeTranscriptSource`, reading the JSONL under `~/.claude/projects/`,
  is the only way a Desktop session reaches the panel. It is no longer conditional.
- **`surface` comes from the transcript's `entrypoint`, not from a guess.** This satisfies
  the `session-source` contract's "derive it from available signals" requirement exactly,
  and the Desktop path has to open the transcript anyway.
- **The account quota is not lost, but it is borrowed.** `rate_limits` is account-wide, so a
  single CLI session running anywhere supplies the gauge for every session in the panel,
  Desktop ones included. When no CLI session is live the gauge has no source and must be
  hidden, not zeroed — and the panel must say *why* it is absent, because "no CLI session
  running" is a condition the user can act on, unlike "no Pro/Max plan".
- **Per-session attribution for Desktop sessions comes from transcript token counts**, which
  are in different units from the quota again. This does not change adr.rg.007; it widens
  it: attribution now has two derivations, and neither may be blended with the gauge.

Two smaller findings worth keeping:

- The first call of a session carries no `rate_limits`, no `prompt_cache` and a null
  `context_window.current_usage`, exactly as section 5.1 predicts. The absent-data path is
  the normal opening state of every session, not an edge case.
- A session started **before** `statusLine` was configured never runs it. The installer must
  tell the user that running sessions are unaffected until they are restarted.

**Consequence for the roadmap.** The diff panel Anthropic shipped on 2026-09-03 does
not overlap with P4 on the primary surface, because it does not exist there. P4 is
therefore kept as originally specified rather than re-scoped. Two secondary points
worth recording:

- On the CLI the native panel splits terminal width between conversation and diff.
  Below roughly 144 columns this makes both halves narrower, which *worsens* the
  original small-text problem rather than relieving it. P1 gains value alongside the
  native panel, not despite it.
- The native panel can attach selected lines to the next prompt. ReviewGlass cannot
  replicate this: it observes sessions and never writes into them. This is a genuine
  advantage of the native feature on the surface where it exists, and should not be
  chased.

**P1 was unblocked by this result and has since shipped.** It depends on no Claude Code
channel at all, which is why the spec put it first.

---

## 5. Data sources

Five channels, four of them in use. Each degrades gracefully, and which one carries a
session depends on the surface it runs on — the finding of section 4.1, and the reason
5.2 exists at all.

### 5.1 statusLine JSON (primary for CLI, documented)

Claude Code pipes a JSON object to a configured command on stdin, on every assistant
message, after `/compact`, on permission-mode change, on vim-mode toggle, and on a
`refreshInterval` timer. **In the terminal CLI only** (4.1).

Fields consumed:

| Field | Use |
|---|---|
| `session_id`, `session_name` | Session identity and panel row label |
| `workspace.current_dir`, `workspace.project_dir` | Which project a session belongs to |
| `transcript_path` | A direct pointer to the file that knows the surface |
| `model.id`, `model.display_name` | Model attribution |
| `rate_limits.five_hour.{used_percentage,resets_at}` | Account-wide 5h quota |
| `rate_limits.seven_day.{used_percentage,resets_at}` | Account-wide weekly quota |
| `cost.total_cost_usd`, `cost.total_duration_ms` | Per-session cost and elapsed time |
| `cost.total_lines_added/removed` | Per-session change volume |
| `context_window.used_percentage`, `context_window.current_usage` | Per-session context fill |
| `prompt_cache.*` | Cache health panel (P5) |
| `pr.number`, `pr.url`, `pr.review_state`, `pr.kind` | PR panel without GitHub API |
| `effort.level`, `thinking.enabled`, `fast_mode` | Session configuration display |

**Known constraints that shape the design:**

- `rate_limits` appears only for Claude.ai Pro/Max accounts, only after the first API
  response of a session, and each window is dropped once its `resets_at` passes.
  Every field must be treated as optionally absent, not as null.
- `rate_limits` has **no per-model breakdown**. The user's "Opus limit" notification
  corresponds to a model-specific weekly limit that this channel does not expose.
- `context_window.current_usage` is **an object** of token counts
  (`input_tokens`, `output_tokens`, `cache_creation_input_tokens`,
  `cache_read_input_tokens`), not a number - measured on 2.1.268, correcting v0.1. It is
  `null` before the first API call and again after `/compact` until the next call.
- **A field may change type, not only disappear.** Optional fields handle an absence and
  do nothing about a wrong shape: on 2.1.268 the `current_usage` mismatch failed the
  entire payload, costing the session, the model, the cost and the quota over a field
  nothing reads. Every field is therefore parsed leniently - a value that does not fit
  becomes absent and its neighbours are untouched (`adr.rg.011`). The two cases collapse
  to the behaviour the spec already prescribes for an absence.
- `prompt_cache` requires Claude Code v2.1.251+. Handle absence.
- `pr` is absent outside a git repo and disappears when the PR merges or closes.

### 5.2 Claude Code transcripts (primary for Desktop, undocumented)

`~/.claude/projects/<slug>/<session_id>.jsonl`, written for every session on both
surfaces whether or not a status line is configured. Since `statusLine` does not run in
the Desktop Code tab, this is the **only** channel that reaches the primary surface, and
it is load-bearing rather than a fallback (`adr.rg.003`).

Fields consumed: `entrypoint` (`"claude-desktop"`, `"cli"`, or `"sdk-cli"` for a
`claude -p` run — the only surface marker there is), `sessionId`, `cwd`, `version`, the
record kinds, for a count of assistant turns, and the `customTitle` of `custom-title`
records - the session's title as the desktop app shows it, which names Desktop sessions in
the Sessions table and is what `adr.rg.022` matches a pane's header against. The record
recurs every few lines of a live session; a title once seen is kept, since a long transcript
may hold one only beyond the tail that is read. Nothing else. **The conversation itself is
never read**, and the file is opened read-only and never written, truncated or moved.

What it does not carry: `rate_limits`, cost, or context percentages. That absence is what
forces the borrowed gauge of `adr.rg.009`.

Being undocumented, it is the channel most likely to change shape. Its reader tolerates a
half-written last line (a growing file is appended to while it is read), skips any record
it cannot parse rather than treating it as the end of the data, and falls back to the file
name for a session id — so a format change degrades this channel rather than emptying the
panel.

### 5.3 PostToolUse hook (primary, documented, both surfaces)

Fires after every `Edit`, `Write`, `MultiEdit` or `NotebookEdit` (the configured
matcher), receiving the changed file path in its JSON input, **in the Desktop Code tab
and in the CLI alike** (4.1). This is the real-time trigger for the live diff on every
surface; the transcript's tool records are not needed and are not read.

The hook must be non-blocking and fast. It writes one content-free event file - which
file, which session, which tool, when - and exits 0. It never returns a non-zero exit
code, because PostToolUse "blocking errors" surface in the session UI without actually
blocking anything, which would be pure noise. It prunes its own events older than an
hour, so a ReviewGlass that is not running leaves nothing to pile up.

### 5.4 Filesystem watcher (fallback, universal - not built)

Would watch the project directory for changes and run `git diff` on modification. Slower
and coarser than the hook, but agent-agnostic: the path a future Codex adapter reuses.
Not built in v1: the hook turned out to reach both surfaces (5.3), which took away the
reason v0.2 had for it.

### 5.5 The desktop app's accessibility tree (Desktop only, `adr.rg.022`)

The Claude desktop app is a Chromium application and answers Windows UI Automation. Two
facts are taken from it: which session the point under the cursor belongs to
(`adr.rg.022`), and the rectangle of the Code pane a click lands in (`adr.rg.026`). In the
main window each Code pane is a group (class token `dframe-pane`) whose header row holds a
button named "<session title>, rename session"; a pane's neighbours are its siblings in
the raw view. A session opened in a window of its own has a page named with the session's
title alone. The main window's page was named "Claude" until late September 2026 and is
now named after the active session, "<title> - Claude Code" (read 2026-09-30): such a page
is the main window's, never a session's own window, or a click in the sidebar would lock
the glass to the whole window. Only windows of the desktop app's process are asked, only
the pane, its class names, its rectangle and its header row are read - the same tree
exposes the chat's text, which is never touched - and only while the glass is in Follow.
The first query of a run wakes Chromium's accessibility and finds nothing; a read takes
4-15 ms (2026-09-23).

### 5.6 Other applications' accessibility trees (P9, `adr.rg.032`)

Most Windows applications answer UI Automation too, and a browser, an editor or a
terminal says something about its structure: a page's main landmark, an editor's text
area, a document's bounds. The same trees expose everything the application shows, as
element names and values, so the line is drawn before anything is built. From an
application other than the Claude desktop app, ReviewGlass reads structure only - control
type, localized type, class name (cut to 80 characters), framework, ARIA role, landmark
type, rectangle, off screen - never a name, a value, help text, an automation id or any
text; only at a point the user clicked, never on hover or a timer; and nothing at all
from a password manager or a Windows credential dialog. A recorder in Settings >
Measurements, started and stopped by the user and stopping by itself after eight hours or
2000 clicks, writes that structure for each click outside ReviewGlass and the Claude app
to `~/.reviewglass/measurements/apps-<time>.log`, with the application's executable name
(not the window's title) and how long each read took. P9's lock is designed from a day
of those files. A Chromium or Electron application keeps its accessibility on once a
client has asked, until it restarts; that cost is measured before P9 ships.

---

## 6. Architecture

### 6.1 Topology

```
Claude Code session 1..N  (Desktop Code tab and terminal CLI)
  │
  ├─ CLI sessions only
  │    statusLine collector ──► ~/.reviewglass/spool/sessions/<session_id>.json   (atomic)
  │
  ├─ both surfaces
  │    PostToolUse hook ──────► ~/.reviewglass/spool/events/<ts>-<tool_use_id>.json (content-free)
  │    transcript (Claude Code's own)  ~/.claude/projects/<slug>/<id>.jsonl        (read-only)
  │
  └─ Desktop Code tab only
       the desktop app's accessibility tree: a pane's header title             (read-only, 5.5)

ReviewGlass process (Tauri v2)
  ├─ Rust core: session sources, usage model, diff loop and git, capture, follow-session,
  │             the frame (a click locks the glass to a pane), the stall log,
  │             recovery (6.3, glass-window), a watch on the screens
  ├─ glass    frameless, always-on-top: the magnifier, in Follow, Lens or Still
  ├─ dock     a strip in a screen corner; its drawer is the panel (Sessions, Diff, Settings)
  ├─ halo     a ring on the pointer in Follow; click-through
  ├─ finder   the frame around the locked pane and the box the glass shows; click-through
  └─ diffwin  the locked pane's session's diff, glued to a side of the glass or free,
              created when opened (adr.rg.028, adr.rg.034)
```

The split down the middle is the P0 result made structural: the status line reaches CLI
sessions, the hook and the transcript reach every session, and only the transcript
knows which is which.

**No network listener. No localhost port. No IPC socket.** Inter-process
communication is plain files under the user profile - `~/.reviewglass/spool`, never
under AppData: the Claude desktop app is packaged, and Windows virtualises AppData for
every child it runs, the collectors included (`adr.rg.019`). This is both the simplest
implementation and the strongest privacy claim for the public repository.

**Five windows, one panel.** v0.2 kept the glass and a conventional panel window apart,
since hosting both in one window is the failure mode that stalls projects of this shape.
That still holds for the glass. The panel did not survive as a window of its own: opened
beside the dock but not of it, it could drift away from the thing it belonged to, and in
the owner's words no design had been done for it. It became the dock's drawer, in the
dock's own window, growing from the strip in the corner the dock is snapped to
(`adr.rg.020`) and sized by hand from its free corner (`adr.rg.021`). The halo and the
finder are single-purpose overlays that never take a click. The glass, the halo and the
finder are excluded from capture, so the glass never shows ReviewGlass itself; the dock
and the diff window are not, so a screenshot or a screen share sees them like any other
window (`adr.rg.025`, `adr.rg.028`). The diff window is created when it is opened and
destroyed when it is closed. The other four are created once, at the start, and Alt+F4
never destroys them: it hides the glass, as Esc does, and closes an open drawer.

**What runs.** One `reviewglass.exe`, its WebView2 processes as its children (five to nine,
recognised by the identifier `app.sunrisesoftware.reviewglass` in their command line),
and the two collectors for milliseconds at a time. The README lists them, because a user
running many sessions and tools must be able to tell ReviewGlass's processes from the
rest, and a hung app is ended from outside: `taskkill /IM reviewglass.exe /F /T` ends the
app and its web views and nothing else (9).

### 6.2 Technology stack

| Layer | Choice | Rationale |
|---|---|---|
| Shell | Tauri v2 | Transparent always-on-top windows with an HTML/CSS UI at a fraction of Electron's footprint. Electron reserves 200-300 MB before doing anything. |
| Core | Rust | Required by Tauri; also the right layer for Win32 capture interop. |
| Capture | `windows-capture` crate over `Windows.Graphics.Capture` | Microsoft's current recommendation over the legacy Magnification API. |
| Watcher | none yet | The spool is read on a 300 ms tick; `notify` stays the choice for 5.4 if it is ever built. |
| Pane identity | Windows UI Automation through the `windows` crate | The only structural source for which session a column belongs to (`adr.rg.022`) and for a locked pane's rectangle (`adr.rg.026`). |
| Frontend | SvelteKit (adapter-static) | Small bundle, no virtual-DOM overhead in an overlay redrawn continuously. |
| Diff rendering | `diff2html` (MIT) | Do not hand-roll a diff renderer. |
| Line diff | `similar` (Apache-2.0) | Where git has no baseline (a file outside a repository, or untracked), and for the lines the latest edit brought. |

### 6.3 Module contracts

Modules are specified in Atlas contract form: inputs, outputs, dependsOn.

---

**`statusline-collector`** *(native binary, ships as an installed asset - `adr.rg.010`)*

- **inputs:** statusLine JSON on stdin
- **outputs:** atomic write to `~/.reviewglass/spool/sessions/<session_id>.json`; a
  rendered status line string on stdout. Installed as
  `~/.reviewglass/bin/reviewglass-statusline.exe`
- **dependsOn:** none
- **contract:** MUST always print a status line to stdout. `statusLine` is a
  single-value setting, so ReviewGlass takes over the user's status line entirely; if
  the collector prints nothing the line goes blank. Its own work MUST complete in well under
  the 300 ms debounce window. A status line of the user's own, chained at Connect
  (`adr.rg.038`), is run through the shell Claude Code would use and may take 5 s before
  ReviewGlass's line stands in for it: the limit is for a command that never ends, not for
  a slow one. The record is then stored before that command is run, because Claude Code
  cancels a status line still running at the next update. MUST exit 0 on any internal
  failure, falling back to a minimal status line. After its line is out and its record
  stored, it removes session
  records older than a day, at most 50 a run, so the spool stays small whether or not the
  app runs. MUST store the payload verbatim and uninterpreted, so a field the
  app does not read yet is still there when it learns to. MUST refuse a session id that
  is not a safe file name rather than writing to a path of the payload's choosing.
  MUST report a parse failure on stderr under `REVIEWGLASS_DEBUG` and say nothing
  otherwise: a collector that has quietly stopped understanding Claude Code is the
  failure nobody would notice.
- **platform note:** on Windows, Claude Code runs status line commands through Git Bash
  when installed, otherwise PowerShell. Git Bash consumes unquoted backslashes, silently
  mangling Windows-style paths. Shipping the collector as a native binary that Claude
  Code invokes directly removes the question - no shell interprets the command or its
  path (`adr.rg.010`). Forward slashes in configured paths remain the convention.

---

**`hook-collector`** *(native binary, ships as an installed asset - `adr.rg.010`)*

- **inputs:** PostToolUse JSON on stdin, on both surfaces (5.3)
- **outputs:** `~/.reviewglass/spool/events/<ts>-<tool_use_id>.json` containing
  `{ts, session_id, transcript_path, cwd, hook_event, tool, tool_use_id, file_path}` -
  never the file's content. Installed as `~/.reviewglass/bin/reviewglass-hook.exe`,
  configured with the matcher `Edit|Write|MultiEdit|NotebookEdit`
- **dependsOn:** none
- **contract:** fire-and-forget; always exits 0; never writes to stderr; does no git
  work itself; prunes its own events older than an hour, and the half-written files a
  killed run leaves.

---

**`spool-watcher`** *(Rust)*

- **inputs:** the spool directory, `~/.reviewglass/spool` (`adr.rg.019`)
- **outputs:** `SessionSnapshot` and `ChangeEvent` values
- **dependsOn:** none
- **contract:** reads by polling, not by filesystem events: the session records on the
  usage loop's tick, the events on the diff loop's 300 ms tick. MUST tolerate partially
  written files (readers retry once on parse failure, then leave the file for the next
  pass). MUST expire session records whose file has not been touched within a TTL
  (10 minutes) so closed sessions leave the panel — Claude Code writes no close record on
  either channel, so age is the only signal a session ended. A record whose file was last
  written before the TTL is skipped by the time in the directory listing, never opened.
  An event file that still does not parse a minute after it was written is passed over.
  MUST handle N concurrent
  writers and one reader without locking. Event files are read once and left in place
  for the hook's own prune: the reader remembers which it has read, so a restarted app
  finds the last hour's edits again (`adr.rg.024`); older events are passed over. The path
  is named in one function that the app and both collectors share, and nothing shared
  ever lives under AppData.

---

**`session-source`** *(Rust, trait)*

- **inputs:** spool records (CLI sessions); transcript records (every session)
- **outputs:** normalized `SessionSnapshot`
- **dependsOn:** `spool-watcher`, the transcript directory
- **contract:** the abstraction boundary that lets a future Codex adapter be added
  without touching consumers, and the place the two Claude Code surfaces are reconciled.
  **v1 ships BOTH implementations** (`adr.rg.003`), not one plus a conditional:
  `ClaudeStatusLineSource` reads the spool and reaches CLI sessions;
  `ClaudeTranscriptSource` reads the JSONL under `~/.claude/projects/` and is the only
  thing that reaches a Desktop session, because `statusLine` does not run there.
  Every `SessionSnapshot` MUST carry a `surface` field (`desktop` / `cli` / `print` /
  `unknown`) taken from the transcript's **`entrypoint`**, never guessed: the statusLine payload
  carries no marker, and on 2.1.268 both surfaces write transcripts under
  `~/.claude/projects/` and both carry a `scratchpad_dir`, so neither separates them.
  A session seen on both channels is one session keyed by `session_id`, with the
  statusLine record winning field by field (fresher, richer) while the transcript owns
  `surface` outright. A session already found through the spool resolves its surface
  from the transcript its own payload names, rather than depending on a directory scan
  reaching it. Transcripts are opened read-only and never written, truncated or moved.
  What a transcript's tail said is kept by its path, modification time and length, so an
  unchanged one is not read again. **`print`** is a `claude -p` run (`entrypoint`
  `sdk-cli`): its hooks run, so its edits reach the Diff tab, but it renders no status
  line, so it has no figures and is never a source for the gauge.
  A Desktop session's name is its transcript's `custom-title` (5.2); a statusLine
  `session_name` wins where both exist.
- **which session is under the cursor** (`adr.rg.022`, `follow_session.rs`): while the
  glass is shown in Follow and the owner's switch is on, a UI Automation client on a
  thread of its own reads the pane header's title (or a session window's page name) at
  the cursor, only in the desktop app's windows, and matches it exactly (then by case)
  to a session's name; the match becomes the session choice that filters the Diff tab.
  A read happens only when the cursor leaves the pane it was last found in, plus a
  re-check every 4 s; a point that found nothing is not asked again within 40 px for
  1.5 s; nothing is read over ReviewGlass's own windows. A miss leaves the choice as it
  was; a choice made by hand stands until the pane changes. A pane locked by a click
  (`adr.rg.026`) names its session the same way.
- **a session that waits** (`adr.rg.031`): a title that matches no live session is looked
  for in the transcripts written in the last three days, the newest first, exactly and
  then ignoring case; the files are read through a cache keyed by their modification
  time, and a title already answered is not looked for again on every read. A session's
  working folder is found by its id from the transcript named by it - a UUID only, never
  a path. Only the session state the reader already reads is used.

---

**`usage-model`** *(Rust)*

- **inputs:** stream of `SessionSnapshot`
- **outputs:** `AccountQuota` (shared) and `SessionAttribution[]` (per session)
- **dependsOn:** `session-source`
- **contract — this is the module most easily specified wrongly:**
  - `rate_limits` values are **account-wide**. All concurrent sessions report the same
    `five_hour.used_percentage`. The model MUST NOT present the shared percentage as a
    per-session figure.
  - `rate_limits` arrives only through `statusLine`, which runs only in the CLI, so the
    gauge is **borrowed from whatever CLI session is live** and shown for every session
    including Desktop ones (`adr.rg.009`). With no CLI session the gauge has no source
    and MUST be hidden with its reason named: "no CLI session is running" is a condition
    the user can act on, unlike "no Pro/Max plan", so the two absences MUST NOT share a
    message.
  - Attribution has **two derivations**: statusLine cost deltas for CLI sessions,
    transcript token counts for Desktop ones. They are not comparable unit for unit, so
    each share carries its basis and a mixed set is flagged rather than blended.
  - Per-session attribution is a **separate, derived** quantity. It answers "which
    session is consuming most" in relative terms only.
  - Attribution and quota are different units. Quota weights by model; token counts do
    not. The UI MUST show them as two distinct things: one shared gauge plus N
    relative shares, never a single blended number.
  - Burn rate is computed from consecutive `(used_percentage, observed_at)` pairs, and
    is absent until two samples exist far enough apart: a rate from one point is not an
    estimate but a fabrication. Time-to-limit is a linear projection and MUST be
    labelled as an estimate.
  - `resets_at` is Unix epoch seconds. Crossing it resets the window; the model MUST
    discard pre-reset samples rather than averaging across the boundary. 94 % to 3 % is a
    reset, not a fall of 91 points per hour.

---

**`capture-engine`** *(Rust)*

- **inputs:** target rectangle in virtual-desktop coordinates, zoom factor
- **outputs:** scaled frame buffer
- **dependsOn:** none
- **contract:**
  - MUST call `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` on the glass
    window. Without this the glass captures itself and produces infinite recursion.
  - MUST be per-monitor DPI aware and handle mixed-scaling multi-monitor setups. It
    attaches to the monitor under the source rectangle and re-attaches when the
    rectangle crosses to another.
  - MUST throttle when the source region is static, to keep idle CPU negligible. The
    effective mechanism is the compositor's dirty regions: when none intersects the
    source box the crop is skipped entirely, which is what the cost actually sits in —
    a crop allocates a staging texture and copies through it.
  - Zoom is clamped to 150-400%. Above roughly 400% bitmap scaling visibly degrades;
    offering higher factors would promise sharpness the technique cannot deliver.
  - A hidden glass holds no capture session at all.
  - **Its start and its end cannot hang the app** (`adr.rg.042`). A capture starts on a
    thread of its own, one at a time; a start that was switched off meanwhile ends itself,
    and its frames are never published. One that does not answer in 5 s is said on the
    glass and in the stall log. A stop is waited for one second at most. A capture that
    ended by itself, or would not start, is started again, every 2 s at most.
  - **Nothing that changed is skipped.** A frame is not published when nothing in the box
    changed: the compositor's dirty regions first, then a hash of the crop. The hash reads
    every byte. It used to sample one byte in 250, and a typed character, a hundred-odd
    bytes, was missed about half the time, so the glass caught up in bursts (2026-09-29).
  - **The box inside a frame** (`adr.rg.026`): while a pane is locked, the box follows the
    cursor and is clamped to the pane; with the cursor outside, it stays at the nearest
    edge; a box wider than the pane is centred on it.
  - **The stall log** (`~/.reviewglass/stall.log`, always on, at most 2 MB, then
    `stall.log.1`): a line, with the local time, whenever a stage of the picture is slow -
    the compositor's frame late, the crop, the core's main thread, a synchronous command
    by name, a UI Automation read, a covering window, the glass page's round trip, timer
    or draw - and a summary a minute while the glass is shown. Timings, sizes and names
    only. The core's main thread is probed whatever is on screen: every 100 ms while the
    glass is shown, every 2 s while it is hidden (a line only for an answer over 1 s). A
    probe unanswered for 10 s is a hang: a line when it starts, one a minute while it
    lasts and one when it ends, each naming the timed command on the main thread, if any
    (2026-11-23: a hang with the glass hidden had left no line).
  - **An exit line in the same log.** Every deliberate end writes `quit by=` and where it was
    asked from: `dock-button`, `glass-button`, `tray-menu`, `right-click-menu`,
    `windows-session-end`, or `restart-manager` when an installer or uninstaller closes the
    app through Windows. A restart by ReviewGlass itself has its recovery line instead. An end
    with neither was a stop from outside (Stop ReviewGlass, Task Manager) or a death.
    Seen so far: `dock-button`, `glass-button` and `restart-manager` (2026-12-27).
  - **Pane detection** (`adr.rg.017`): the column under the cursor is found from pixels -
    a gutter or a border line between two textured spans is a boundary, an indentation
    gap narrower than a gutter is not - and a tracker holds the column through brief
    losses (the right edge is the furthest line of the last ten seconds; a lost column is
    held two seconds). Structure only, never content: no OCR (`adr.rg.006`).

---

**`glass-window`** *(Tauri window + frontend)*

- **inputs:** frame buffer, user input, the dock's activation
- **outputs:** rendered overlay
- **dependsOn:** `capture-engine`, `config-store`, `dock-window`
- **contract:** a window like any other (`adr.rg.013`): frameless and always-on-top,
  with a permanent title bar carrying the drag handle, the mode as three labelled
  buttons, zoom, size, the halo toggle and a chrome-scale step; resizable by explicit
  grips. Three named modes: **Follow** (the glass stays put and shows the column around
  the cursor, held by the pane lock, with Fit sizing the glass to the column),
  **Lens** (the glass rides on the cursor, click-through), **Still** (the picture stops -
  a still, not a locked live region, so a captured instruction survives working
  elsewhere, `adr.rg.012`; it stays that same still until it is resumed, whichever control
  asks for Still again, `adr.rg.040`). Switched on and off from the dock (`adr.rg.018`) or
  the global shortcut, which the dock names. Starts hidden at every start. In Follow the
  source holds still while the pointer is over the glass or the dock, so reaching for a
  control never swaps the picture. Geometry, zoom and mode persist; the parked glass and the
  lens keep separate sizes, stored only when the user resizes. Every action has a visible
  control as well as its keyboard or mouse gesture.
- **The frame** (`adr.rg.026`, `adr.rg.027`): a click on a Code pane locks the glass to it;
  the bar names the pane's session, offers the release and says when a window in front
  holds the picture. A lock from none centres the glass on the screen at Fit's width - the
  pane's width times the zoom - so the reading area is the whole pane. A tab below the
  glass's bottom-right corner, outside it, moves and hides the glass without the pointer
  crossing the picture. Ctrl+Alt+Left/Right from anywhere, and Left/Right while the glass
  has the focus, move the lock to the neighbouring pane.
- **Lock here** (`adr.rg.030`): a button on the bar keeps the glass's place until the open
  lock beside it is pressed: no centring, no drag, no resize, and the place and size
  survive a restart. Fit still sets the width - the locked pane's width times the user's
  zoom, at once and to the pixel for a pane locked by a click - growing and shrinking
  around the centre the glass was locked at, so the reading area runs along the pane's
  edges and the glass does not move.
- **The screen's order** (`adr.rg.033`): while a pane is locked, a window of another
  application that becomes the foreground window over the Claude app's window, or the app
  minimised, releases the lock at once (the shell's own windows do not); the bar says
  which window came to the front, and the glass reads whatever is in front, by pixels as
  outside the app. A window that overlaps the box without being in front still only holds
  the picture (`adr.rg.026`). A second window of the Claude app - a session popped out, or
  the main window in front of one - counts as such a window (amended 2026-12-25); its
  menus, dialogs and tool windows do not, and the app's other windows are not looked at
  for 500 ms after a lock. This is not yet measured on a real popped-out window. In
  Follow the picture lets the mouse through: the wheel's
  zoom, a double-click's freeze and the right-click menu are on the bar.
- **See-through** (`adr.rg.035`): in Follow, while the pointer is over the picture, its
  ground is dropped and the magnified picture drawn at the user's level (25-75 %, 45 by
  default; the bar's see-through button and Settings > Glass), fading in and out over 150
  ms, so the window behind shows in place and a control is found without moving the glass.
  The bar and the tab stay opaque.
- **A session window's column and the widest glass** (`adr.rg.036`): a lock on a session
  popped out into a window of its own takes the message column as its reading area (the
  span of the messages in the conversation's scroll area, read at the lock and at each
  reread), or the page where the column is within 40 px of it. Fit never makes the glass
  wider than the user's share of the screen (Settings > Glass, 40-100 %, 60 by default);
  a wider column keeps the zoom and is read by moving the pointer along it.
- The bar's base text is 13 px at bar size 100 %, and a menu offers 125-200 %. What the bar
  says about the pane has a place of its own, so a lock does not move the buttons.
- **When the screens change** (`adr.rg.041`, `display.rs`) - a monitor gone or back, another
  resolution or scaling, a moved taskbar - nothing is done until they have been quiet for
  0.9 s. Then the glass, and a free diff window, stay where the user left them whenever
  that place can be reached; when it cannot, they are moved to the nearest place where
  they are whole, never resized. That place is not stored as the user's, so they go home
  when the screen comes back. While the glass is away only a drag gives it a new home.
- **Recovery** (`adr.rg.042`, `revive.rs`), for every window: a page whose web process died,
  or that has not answered for 10 s, is loaded again, at most three times a minute, and
  takes its state from the core; a still keeps its picture. A lost browser process closes
  every page, so the app restarts itself, at most three times in 30 minutes, counted in
  `~/.reviewglass/restarts.json`. Past that it stays as it is, and the stall log, the
  tray's tooltip and a notification say so. Each step is a line in the stall log.

---

**`dock-window`** *(Tauri window + frontend)*

- **inputs:** glass state, the usage view, user input
- **outputs:** activation of the glass; the drawer
- **dependsOn:** `glass-window`, `usage-model`, `config-store`
- **contract:** the control panel and the fixed point (`adr.rg.018`): a strip snapped to a
  screen corner, visible at every start, carrying the three mode buttons (a click shows
  the glass in that mode, a click on the lit one hides it), the account gauge in
  miniature (the same account-wide figure as the panel, its absence named), the drawer
  button, the build stamp and a visible quit. Dragged anywhere, it snaps to the nearest
  corner and remembers it. Its drawer is the panel (`adr.rg.020`): the same window grows
  from the strip away from the screen's edge and back; its free corner is a named handle
  that resizes it with the snapped corner fixed, and the size is remembered
  (`adr.rg.021`). The tray, the glass's bar and its menu open the same drawer; there is
  no other panel window. **Still** from the dock keeps what the glass shows, brings back a
  still that was switched off, or, from a glass that was off in Follow, takes one new
  picture of the place it last showed; the tooltip says which (`adr.rg.040`). Its sizes are
  logical pixels, made physical by the scaling of the screen it is on, and the drawer is
  never larger than that screen holds. When the screens change it takes its corner again,
  on the screen the user left it on if that is there, else on the nearest
  (`adr.rg.041`). A drawer that fills the screen says nothing about the side, so the
  corner stands.

---

**`halo-window`** *(Tauri window + frontend)*

- **inputs:** the cursor position, glass mode
- **outputs:** a ring on the pointer
- **dependsOn:** `glass-window`
- **contract:** while the glass is in Follow, a ring rides on the pointer so the eye, on
  the parked glass, still knows where the hand is (`adr.rg.014`). Centred to the pixel;
  never takes a click; excluded from capture; hidden in Lens and Still and while the
  glass is hidden; it does not animate, and a dark line beside the orange carries it on a
  white ground; off by one click on the glass's bar, and the choice persists.

---

**`finder-window`** *(Tauri window + frontend)*

- **inputs:** the engine's source rectangle, the pane
- **outputs:** a frame on the real screen
- **dependsOn:** `capture-engine`
- **contract:** while the glass is in Follow with the pane lock on, a frame drawn on the
  real screen around the rectangle the glass shows, in the Follow colour: it answers
  what the pane detector found and where exactly the glass is looking (`adr.rg.017`).
  Coincides with the source rectangle to the pixel; never takes a click; excluded from
  capture; hidden in Lens and Still, while the glass is hidden, while the lock is off and
  while no pane is found. While a pane is locked by a click (`adr.rg.026`) the window is
  the pane and draws its outline, with the box inside it; while a window in front holds
  the picture it says so. In a session window of its own the outline is the message
  column (`adr.rg.036`); a lock released by a window in front takes the frame away with
  it (`adr.rg.033`).

---

**`panel-window`** *(the dock's drawer - frontend, `src/lib/panel/`)*

- **inputs:** `AccountQuota`, `SessionAttribution[]`, `DiffView`, `FileView`, the Follow
  sighting; later `CacheStats`, `PrInfo`
- **outputs:** user interactions
- **dependsOn:** `usage-model`, `diff-service`, `dock-window`
- **contract:** the dock's drawer (`adr.rg.020`), not a window of its own. Tabs in its
  first row: **Sessions** (the default: one shared quota gauge above, N relative shares
  below, never blended; Desktop sessions by their titles), **Diff**, **Settings**; the
  last tab is remembered. All tabs render correctly when their data source is absent
  (no Pro/Max plan, no git repo, no CLI session, older Claude Code version) by hiding the
  affected element rather than showing zeros or errors — and by naming the reason
  wherever the user can act on it. **The session choice:** a row of the Sessions table is
  one large button, for all sessions or one; the Diff tab then shows that
  session's edits alone and says so, with "show all sessions" one click away. Follow can
  make the choice (5.5, `session-source`), marked as Follow's, behind a visible switch on
  the Sessions tab that says what Follow sees.
- **An empty gauge** says which of three it is, and what to do: ReviewGlass's status line
  is not set up in Claude Code (a button to Settings), no CLI session is running (run
  `claude` in a terminal; a `claude -p` run does not count), or one is running and has not
  reported yet.
- **Settings by sections**, with a row of names that jumps to each: Claude Code
  (`installer-integration`), Start with Windows (`adr.rg.039`), Glass, Quota alerts,
  Explain, Measurements (the stall log and the structure recorder, folded), About. **Start
  with Windows** names what the registry says: off, on, on for another copy, or on but
  switched off in Windows' own Startup apps.
- **The Diff tab by session** (`adr.rg.024`): the list is grouped under each session's
  name, the session with the newest edit first; each file named first, with its project
  and folder under it; an agent's own working files - its scratchpad, `~/.claude` - in a
  group of their own at the end, closed until opened.
- **A chosen session with no recent edit** (`adr.rg.031`) shows its project's uncommitted
  changes instead: the tab says so, marks no line as fresh, reads them again every ten
  seconds while shown, and offers the whole-file view on them.
- **The drawer's own picture** (`adr.rg.025`): a camera button at the end of the tab row
  renders the drawer's page (WebView2, no screen capture) to the clipboard and to
  `Pictures\ReviewGlass`, and says where it went.
- **The diff window** (`adr.rg.028`, placement by `adr.rg.034`): the Diff tab's view of one
  session in a frameless window of its own, opened and closed by one click on the glass's
  Diff button or Ctrl+Alt+D. It shows the locked pane's session and follows the lock (a
  change of session drops the picked file, so the clicked pane's newest edit comes up);
  with nothing locked, what the drawer's choice shows. It is attached to a side of the
  glass - the user's last choice, or the first of right, left, below and above with room
  for a diff that reads (420 px beside, 240 px above or below) - sharing the glass's edge
  and following its moves and resizes; four side buttons in its title row choose, a drop
  beside the glass attaches, a drop away frees it where the user left it. A placement
  ReviewGlass makes is never stored as the user's.
- **The colours of the diff** (2026-11-23): one meaning each, in every view and both
  themes - yellow (with a bar) the latest edit, green added earlier and not committed,
  red removed (in the whole-file view a red line where lines were cut), a darker shade
  the part of a line that changed. The rendered hunks follow the theme on the drawer's
  own ground, and diff2html's own yellow for a changed line gives way to its red and
  green. A legend row names each mark on screen with a sample - a row in miniature, its
  sign included, so the key does not rest on colour alone - and a count. Every row's text
  is at 4.5:1 or more against its ground in both themes (measured 9-17:1).

---

**`diff-service`** *(Rust)*

- **inputs:** `ChangeEvent`
- **outputs:** `DiffView` (path, status, baseline, unified text, add/remove counts, the
  lines the latest edit brought); `FileView` (the working copy with the last diff's marks)
- **dependsOn:** `spool-watcher`, `config-store`
- **contract:** runs `git diff HEAD` scoped to the changed path, in the repository that
  contains it, on its own 300 ms loop; a tick is the debounce: every event for one path
  within it becomes one diff. Never edits, stages or writes into a repository.
  - **Git cannot hang the app.** No lock is held while git runs, the panel's commands run
    off the main thread, and a git call that has not answered in 30 s is ended and said
    so. Git is run with `GIT_OPTIONAL_LOCKS=0` and without its file-system monitor, so it
    takes no `index.lock` in the agent's repository and leaves no process behind.
  - **Statuses, each with its reason:** changed, unchanged, untracked, not in a
    repository, denied, missing, too large (a new file, or a tracked file's diff, over
    512 KB), binary, git failed.
  - **Denylist first:** a path matching the configurable secret-file denylist (`.env*`,
    `*.pem`, `*.key`, `id_*`, `*.tfvars`) is shown as denied - the user sees that the
    agent touched it - and is never handed to git or read.
  - **Where git has no baseline** (outside a repository, or untracked) the baseline is
    the working copy remembered from the previous edit ReviewGlass saw, diffed with
    `similar` in git's unified form; the first sighting shows the whole file as new. The
    view says which baseline it has: `head`, `last-edit` or `whole-file`.
  - **The latest edit:** the working copy of every listed file that reads as text within
    the cap is remembered in memory (dropped with the view) and each view carries the
    lines the latest edit brought against it; at the first sighting, every added line.
    The Diff tab paints them with ReviewGlass's own highlighter and leaves older
    uncommitted work diff-green; a New view shows them alone.
  - **The whole file (P4b):** `panel_file_view` reads the working copy of a path the
    loop has listed - no other path - under the same denylist, cap and binary check, and
    returns it with the last diff's marks (added lines, where lines were removed, the
    hunks). The hunk view stays the default; a hunk header opens the file at that hunk.
  - **Kept by session** (`adr.rg.024`): up to 100 project files and 100 set-aside files a
    session, 400 in all, so a busy session cannot push a quiet one's out; the remembered
    working copies are held to 64 MB, the newest views' first.
  - **A project's uncommitted changes** (`adr.rg.031`): for a chosen session with no edit
    listed, `git status` in the repository of the session's working folder names the
    changed, staged, untracked and renamed files, each diffed as an edit is, the denylist
    first, at most 40, the newest first, the rest counted. Off the main thread. Nothing is
    written. The last answer is kept in memory for up to four sessions and given again
    while nothing it was read from has changed.

---

**`explain-service`** *(Rust + frontend) — novice mode*

- **inputs:** a selected diff hunk, explicit user action
- **outputs:** natural-language explanation
- **dependsOn:** `diff-service`, `explain-backend`
- **contract:**
  - MUST be explicitly user-triggered by a button on a specific hunk. MUST NOT run
    automatically, on a timer, or as a background process.
  - MUST be disabled by default in a fresh installation, with no backend selected.
  - MUST honour the same secret-file denylist as `diff-service`.
  - MUST display which backend is active whenever a request is made, so local and
    remote modes are never confused for one another.
  - MUST NOT contain any provider-specific logic. It composes a request and hands it
    to the backend interface.
  - Construction of the prompt is this module's responsibility: the hunk, the file
    path, and the surrounding declaration are sufficient context. It MUST NOT send the
    whole file, the repository, or the session transcript.

---

**`explain-backend`** *(Rust, trait + two implementations)*

- **inputs:** an explain request (hunk, path, context)
- **outputs:** explanation text, or a typed failure
- **dependsOn:** `config-store`
- **contract:**
  - The trait is intentionally minimal: one call in, text or error out. Adding a third
    backend must require no change outside this module.
  - **`RemoteBackend`** — a hosted API addressed over the public internet. Credentials
    MUST be stored in Windows Credential Manager, never in a settings file, never in
    the repository, never in logs. On first use per installation it MUST show the
    exact payload that will leave the machine and require confirmation.
  - **`LocalBackend`** — an endpoint on `127.0.0.1` provided by a local compute unit.
    Configured by host, port, and model name. Loopback traffic is not egress and MUST
    NOT be described as such in the UI, but the active mode MUST remain visible.
    Failure to reach the endpoint is a normal, expected state (the local unit may
    simply be off) and MUST produce a plain "backend unavailable" message, not an
    error dialog.
  - Both implementations MUST time out and MUST be cancellable from the UI: 60 s, and a
    cancel drops the connection itself, not merely the answer (`adr.rg.023`).
  - Neither implementation may retry automatically. A failed explanation is a
    user-visible non-event, not something to keep attempting in the background.
  - **As built** (`adr.rg.023`): `RemoteBackend` speaks the Claude Messages API with the
    user's own key, sent only in the `x-api-key` header; the model is a setting, and a
    refusal is shown as a refusal, never as an error. `LocalBackend` speaks the
    OpenAI-compatible chat completions protocol, on a loopback host only (127.0.0.0/8,
    `::1` or `localhost`), with a model name the user sets. One request at a time.

---

**`notifier`** *(Rust)*

- **inputs:** `AccountQuota`
- **outputs:** Windows toast notifications
- **dependsOn:** `usage-model`
- **contract:** configurable thresholds (default 75% and 90%) per window. Fires once
  per threshold per window; resets at `resets_at`. Never repeats within a window.

---

**`config-store`** *(Rust)*

- **inputs:** user settings
- **outputs:** persisted configuration
- **dependsOn:** none
- **contract:** JSON under the user profile
  (`%APPDATA%/app.sunrisesoftware.reviewglass/config.json`, which the app creates itself
  and is therefore real, not virtualised). Contains no secrets. Writes atomically (temp
  file plus rename). A corrupt config file resets to defaults, keeps the old one beside
  it as `.bak`, and says so visibly rather than failing to start. A value of the wrong
  type costs that setting alone, and its name goes to the stall log (the rule of
  `adr.rg.011`, held to the app's own file). Saves are one at a time, and one that changes
  nothing writes nothing. Opened before the app's windows exist (10). A value derived from a
  setting is never written back as the setting: Fit's width is not the user's width; a glass
  locked here (`adr.rg.030`) stores its place and size as the user's own, because locking is
  the user adopting them. The diff window's side or free place (`adr.rg.034`), the
  see-through switch and level (`adr.rg.035`) and Fit's widest glass (`adr.rg.036`) are the
  user's settings. The drawer's size and the attached diff window's thickness are stored in
  logical pixels (`adr.rg.041`). Start with Windows is not here: the registry holds it
  (`adr.rg.039`).

---

**`installer-integration`** *(Rust, Settings > Claude Code, and the installer's hooks)*

- **inputs:** existing `~/.claude/settings.json`
- **outputs:** both collectors placed under `~/.reviewglass/bin`; updated settings with
  `statusLine` and `PostToolUse` entries; the app's own toast identity
- **dependsOn:** none
- **contract:** MUST back up the existing settings file before modification. MUST
  detect an existing `statusLine` value and ask before replacing it, offering to
  chain the previous command. MUST be reversible by the uninstaller. MUST warn when
  workspace trust has not been accepted, since neither hooks nor status line run
  until it is, and when `disableAllHooks` or `allowManagedHooksOnly` is set, which
  suppresses both silently. MUST tell the user that sessions already running are
  unaffected until they are restarted, since a session only runs the status line that
  existed when it started (4.1) - the hook, measured, does not need the restart. MUST
  place the spool and the collectors under the profile root, never under AppData
  (`adr.rg.019`). MUST give the app its own toast identity: the unpackaged exe's toasts
  are attributed to Windows PowerShell today. MUST replace both collectors on every
  upgrade. MUST create the Start Menu entry Stop ReviewGlass (`taskkill /IM
  reviewglass.exe /F /T`), the way out of a hung app whose tray no longer answers.
- **As built** (`adr.rg.038`): the installer places files only. The settings step is
  Connect in Settings > Claude Code, which shows the change first and has Disconnect as
  its undo; the first start on a machine without it opens there. The collectors are
  replaced at every start when they differ from the ones the app ships. The uninstaller runs
  `reviewglass.exe --remove-integration` and the installer's last step runs
  `--restore-integration`, so an upgrade that uninstalls first keeps the connection.
- **Two copies of the user's settings**, beside `settings.json`:
  - `settings.json.bak-reviewglass` is the file from before Connect. Only a Connect that
    starts a new connection writes it, and Connect says when it replaces an earlier copy.
  - `settings.json.bak-reviewglass-last` is the file as the last other change found it:
    Disconnect, the uninstaller, or completing a part connection. A new Connect removes it.
  - An upgrade that uninstalls first leaves the first copy alone. One that a version up to
    0.2.0 overwrote is told by ReviewGlass's entries in it, and is replaced.
- **The user's keys keep their order** through Connect and Disconnect.
- **The uninstaller's order:** it asks to close a running ReviewGlass first, and only then
  calls `--remove-integration`, so Cancel changes nothing. While disconnected, that call
  removes a `reconnect.json` older than the hour in which it stands.
- **The publisher** is Sunrise Software Oy, set in `tauri.conf.json` and read from there by
  the winget manifest, because winget finds an installed package by name and publisher.
- **What an uninstall leaves**, as the README tells the user:
  - `~/.reviewglass`: the logs, the spool, recordings, and up to three small records
    (`reconnect.json`, `autostart-restore.json`, `restarts.json`);
  - the app's settings under `%APPDATA%`, its web views' data under `%LOCALAPPDATA%`, and
    the key `HKCU\Software\Sunrise Software Oy\ReviewGlass`, which the uninstaller's own
    "Delete the application data" removes;
  - the copies of the Claude Code settings, saved pictures, and an Explain key in Windows
    Credential Manager.
- **Start with Windows** (`adr.rg.039`, `autostart.rs`): Tauri's uninstaller deletes the
  Run value. The same two calls carry the user's choice over an upgrade, by a marker,
  `~/.reviewglass/autostart-restore.json`, that is good for an hour. A real uninstall
  leaves no Run value.
- The installer, upgrades and uninstalls have been run in Windows Sandbox (8.5, 2026-12-27),
  not yet on a user's own machine.

---

### 6.4 The look (`adr.rg.044`)

- **One source:** `src/lib/theme.css` holds the colours for light and dark, the type scale,
  the control sizes and the focus ring, and every window takes them from there. The
  windows follow the Windows theme, the glass's bar and the dock included.
- **Legible by rule:** no text under 13 px; text at 4.5:1 or more and the edge of anything
  that can be operated at 3:1 or more, in both themes. Colour is never the only sign: a
  high quota has an icon, a lit mode its word.
- **Icons** are ReviewGlass's own line drawings (`Icon.svelte`), and never the only name of
  a control. Every button on a bar answers the pointer and the keyboard.
- **Stillness:** a figure, a lit word or a lock moves nothing beside it, and nothing
  animates without end.
- **The harness** (`scripts/ui-harness/`) renders the built pages with a mocked core in
  headless Edge, each state in both themes and at 100 and 150 % scaling, and measures
  these rules on what is painted. It is not in the bundle and does not yet fail a build.
  It cannot show the real windows: placement, transparency and click-through.
- **The mark** (`adr.rg.043`): a page of small text and the amber-framed glass over it, with
  a simpler drawing for 16-32 px. Every icon file is made from the SVGs in
  `docs/media/logo/`.

---

## 7. Roadmap

Each phase is independently useful and independently shippable.

| Phase | Deliverable | Modules | Exit criterion |
|---|---|---|---|
| **P0** | Spike | — | **Done.** Diff-surface question resolved per surface; statusLine confirmed on both surfaces (CLI yes, Desktop no); PostToolUse on both (2026-09-18) |
| **P1** | Magnifier | `capture-engine`, `glass-window`, `halo-window`, `finder-window`, `dock-window`, `config-store` | **Done.** Readable magnified text over the Code tab, no self-capture, geometry persists. Idle CPU 1.35 % of one core with a static source. Since grown into three modes, the pane lock and the dock (`adr.rg.012`-`018`) |
| **P2** | Session panel | `statusline-collector`, `spool-watcher`, `session-source`, `usage-model`, `panel-window` | **Done.** Five concurrent CLI sessions observed 2026-09-19 through the app's own reader, with the same account-wide figures and per-session cost and context, beside Desktop sessions from their transcripts |
| **P3** | Burn rate & alerts | `notifier`, `usage-model` extension | **Built.** The toast measured working through the test button (2026-09-12); a real threshold crossing not yet observed |
| **P4** | Live diff | `hook-collector`, `diff-service`, the Diff tab | **Done.** An edit in the Diff tab 0.23 s after the hook (2026-09-18), on both surfaces |
| **P4b** | The whole file, the new code, the session under the glass | `diff-service`, `session-source`, the drawer | **Done.** The whole file around a hunk (2026-09-20); the previous edit as the baseline where git has none; the latest edit highlighted and a New view (2026-09-23); the drawer sized by hand (`adr.rg.021`); a session choice, made by hand or by Follow (`adr.rg.022`) |
| **P4c** | Part of the app | `glass-window`, `finder-window`, `panel-window`, `diff-service`, `session-source` | **Done** (D8, 2026-09-27 to 10-04). The Diff tab by session, the drawer's picture, the frame, the centred lock with its tab and arrows, the diff window, Lock here, the waiting session (`adr.rg.024`-`031`). Observed by the owner |
| **P6** | Novice mode | `explain-service`, `explain-backend` | **Built and observed** (2026-09-23, `adr.rg.023`). Explanation on demand through both backends - local on loopback, or remote with the user's own key; disclosure and credential storage verified. Daily use with a real backend waits (D8) |
| **P9** | The glass in other applications | `capture-engine`, `glass-window`, a reader of other applications' structure | **Started** (D9): the privacy line (`adr.rg.032`) and the recorder are built, and the glass already gives a locked pane up to a window in front and reads it by pixels (`adr.rg.033`). The owner's report of 2026-11-11 asks for another means before the lock is built: the box jumps with size changes, the column wavers with the text's width, Excel does not work, File Explorer's folder tree is not a box, overlapping windows confuse it. The plan as first written: a click in another application locks the glass to its reading area - a page's main content, an editor's text - as a click on a Code pane does, with Lock here and the box along the area's edges; where an application says nothing about its structure, the pixel column detector stays. Starts with a measurement of what Chrome, Edge, VS Code and the terminals expose, and the privacy line of `adr.rg.032`; the recorder that measures it is built (5.6) |
| **P6b** | Hawk eye | `explain-service`, `explain-backend`, `diff-service` | **Vision.** A watcher through the P6 backend that reads the columns and the new code as they change and raises what looks wrong. A continuous send is a new privacy line (opt-in, per repository, denylist, payload disclosed) and needs its own decision before anything is built |
| **P5** | Cache & PR panels | drawer tabs | Waits (D8). `prompt_cache` and `pr` surfaces rendered, absent-data paths verified |
| **P7** | Packaging | `installer-integration`, the release workflow | **Steps 1-4 built** (2026-11-23): the version and About, Connect in Settings, the NSIS installer, the release workflow with winget's manifests; Start with Windows beside them (D11). **Step 5:** the installer has been run on a clean Windows (8.5, 2026-12-27); the owner's publishing of a draft is left. Exit: clean install, upgrade and uninstall on a fresh Windows 11 machine; both collectors placed and replaced on upgrade; the settings step visible and undoable; the app's own toast identity; Stop ReviewGlass in the Start Menu; a release on GitHub and its winget manifest (D10) |
| **P8** | Public release | — | A signed or documented installer, release notes. The name is kept (D4) and the repository is already public |
| **v2** | macOS, Codex adapter | new `session-source` impl, ScreenCaptureKit backend | out of v1 scope |

Phase 1 alone solved the original complaint and was shipped to the author before anything
else was written. That ordering held up: it was the one phase that depended on no Claude
Code channel, and the channel the other phases depended on turned out not to exist on the
primary surface.

**The session of 2026-12-26** added no phase. It took what was built towards daily use: the
mark, Start with Windows, one look, recovery, the audit for hangs, and the housekeeping
list of 2026-10-04. What remains of it is the owner's look, and four things only a real
machine can show: a sign-in with the switch on, a monitor unplugged, a real popped-out
session window, and the installer. **0.2.1**, the same day, added no phase either: it is P7's
step 5 prepared, and what preparing it found. **0.2.2** (2026-12-27) is step 5 run, and the
one fault it found.

---

## 8. Packaging and distribution

### 8.1 Build

The release is one NSIS installer, for the user only, with no administrator rights:

```
src-tauri/target/release/bundle/nsis/ReviewGlass_<version>_x64-setup.exe
```

`src-tauri/windows/hooks.nsh` adds what Tauri's template cannot know (6.3,
`installer-integration`). The installer carries the product's mark as its icon, header and
sidebar (`adr.rg.043`). The MSI that v0.5 named as secondary is dropped.

Three binaries ship: the app, and the two collectors - the statusLine collector and the
PostToolUse hook collector - placed by Connect under `~/.reviewglass/bin` (`adr.rg.010`,
`adr.rg.019`), which is why the crate declares `default-run`.

Two licence files are installed beside the app, and Settings > About opens them:
`LICENSE.txt`, and `THIRD-PARTY-NOTICES.txt` with the components and their licence texts.
`pnpm notices` (`scripts/notices.mjs`) makes the second from what ships: the crates of the
three binaries by `cargo tree`, and the JavaScript packages Vite put in the pages. A licence
outside the accepted list (`scripts/notices/about.toml`) stops it. `pnpm check` compares the
file with the lockfiles, and CI and the release workflow also with the built pages, so a
dependency change without it fails.

Starting with Windows is not the installer's to decide: the app's own switch does it, off
by default (D11).

### 8.2 Updates

Decided by the owner (D10, 2026-11-23): the app never fetches an update, so its privacy
line (8.4) holds without an exception.

1. **GitHub Releases.** Each release carries the NSIS installer; run over the installed
   version it upgrades in place (the same identifier, the running instance stopped
   first, the collectors replaced). The app's About shows its version and a button that
   opens the releases page in the browser - the browser fetches, not the app.
2. **winget.** The release workflow makes the package's manifest
   (`scripts/winget-manifest.mjs`); once the owner has submitted it,
   `winget upgrade` updates ReviewGlass the way it updates the rest of the machine.

A release is a `v*` tag: `.github/workflows/release.yml` checks the version, runs CI's
gates, builds the installer and makes a **draft** release, which the owner publishes after
the install test has passed on it (8.5).

Not taken: Tauri's updater plugin (`"createUpdaterArtifacts": true`, signed `.sig` files
checked against a project keypair), which would make the app ask a server for versions.
It would be a second network path beside Explain, opt-in at the least, and needs its own
decision. If it is ever taken, the keypair's private half is kept where losing it cannot
strand installed copies.

### 8.3 Signing

Not required for personal use or an open-source release. A SmartScreen warning on an
unsigned build is expected and should be documented in the README rather than worked
around. An EV certificate no longer bypasses the first-run SmartScreen prompt and does
not justify its premium.

Two options stand side by side. Neither is decided, applied for or bought:

- **SignPath Foundation:** free for open-source projects, by application.
- **Microsoft Artifact Signing** (formerly Trusted Signing), as researched on 2026-12-26: the
  Basic plan is USD 9.99 a month for 5 000 signatures a month and one certificate profile
  of each type, with no hardware token. The certificate names the publisher, not the
  application, so one subscription would sign every product of Sunrise Software Oy. Public
  Trust is available to organisations in the EU by Microsoft's quickstart; to individuals
  only in the USA and Canada, by community answers. The validation of the company's identity
  can be refused.

### 8.4 Privacy posture

Stated plainly in the README, because it is a genuine differentiator:

- Screen pixels are read, scaled, and displayed. They are never written to disk or
  transmitted. The one picture ReviewGlass saves is one the user asks for: the drawer's
  camera button renders the drawer's own page - not the screen - to the clipboard and
  `Pictures\ReviewGlass` (`adr.rg.025`).
- Session data is read from files Claude Code already writes on the same machine: the
  spool the collectors fill, and the JSONL transcripts, which are opened read-only. Only
  session state is read from a transcript - its surface, folder, version, record kinds
  and title - never the conversation. The hook records which file an edit touched,
  never its content.
- While the glass is in Follow, the desktop app's accessibility tree is asked which
  session is under the cursor: the pane header's title, nothing below it, only in the
  desktop app's windows (`adr.rg.022`). A click locks the glass to the pane under it: its
  class names and rectangle are read, nothing else (`adr.rg.026`). The same tree exposes
  the chat; it is not read.
- The files an agent edits are read to show their diff: git answers for a repository;
  elsewhere, and to mark the latest edit, the working copy is remembered in memory
  between edits and forgotten with the view. Nothing is written into a file, a
  repository or a session.
- Other applications (P9, `adr.rg.032`) are read for their structure only, at the user's
  click - never names, values or text, never a password manager - and only while the user
  records, into a local file, until the lock is built (5.6).
- A session that has left the live table is found by its pane's title in the transcripts
  of the last three days - the title only, the session state the reader already reads
  (`adr.rg.031`) - and its project's uncommitted changes are read from git, on request,
  under the same denylist.
- A crash writes one line - build, thread, place, message - to
  `~/.reviewglass/panic.log`, on this machine only. The stall log
  (`~/.reviewglass/stall.log`) holds timings, sizes and command names, what recovery and
  a change of screens did, where a quit was asked from, and the names of settings that
  could not be read - never their values, never pixels or text.
- Start with Windows is one value in the registry, there only while the switch is on:
  ReviewGlass's own path, in the user's Run key (`adr.rg.039`). Two small files beside the
  logs hold the app's bookkeeping: `restarts.json`, the times of its own restarts, and
  `autostart-restore.json`, the Run value for an upgrade.
- The account quota reaches ReviewGlass only through a terminal `claude` session, because
  that is the only surface Claude Code runs a status line on. A Desktop-only user sees
  sessions but no gauge, and the panel says so rather than showing a blank.
- No analytics, no accounts, no network listener, and no update check: updates come from
  GitHub Releases or winget when the user asks for them (8.2).
- The explain feature is off by default with no backend selected. A fresh installation
  performs no inference.
- When enabled, it offers two modes. A **local** backend keeps everything on the
  machine over loopback. A **remote** backend is the only path on which anything
  leaves the machine, is user-triggered per hunk, and discloses its payload before the
  first send.
- Only the selected hunk and its immediate context are ever sent. Never the file,
  the repository, or the conversation.

**One measurement that does not support a claim in 6.2.** On 2026-09-11 the running app
held about 700 MB of private bytes across eight processes, essentially all of it
WebView2's. On 2026-09-23, with four windows, idle (the glass hidden, the drawer closed,
a few minutes after start): 318 MB of private bytes across ten processes, 15 MB of it the
Rust core and the rest nine WebView2 processes (660 MB of working set). The stack table's
"a fraction of Electron's 200-300 MB" still does not hold as written. This is recorded
rather than quietly dropped, and it should not stand in the README unexamined.

### 8.5 The install test

The gate before a release is published: `scripts/install-test/run.ps1` runs a release,
drafts too, in Windows Sandbox and writes a report.

- **It covers** a silent install and one by double click, the first start, Stop
  ReviewGlass and a quit, Connect and Disconnect with both copies of the settings, Start
  with Windows, the uninstaller answered with Cancel and with OK, what an uninstall leaves,
  and the upgrade from an older version. What it cannot check (SmartScreen, a real sign-in,
  how anything looks, the glass over a Claude window) is listed in its README.
- **It MUST NOT be able to act on a real machine.** Every function that stops, starts,
  installs, deletes or writes checks first that it runs as the sandbox's own Windows user,
  or that its resolved paths are under the self-test's temp folder. The self-test proves
  the refusal.
- **State (2026-12-27):** run in Windows Sandbox on 0.2.1 and 0.2.2, about 90 seconds a run;
  the figures are in the CHANGELOG. The sandbox runs everything elevated, where WebView2
  takes a debugging port only from its policy under HKLM; the test sets that there.

---

## 9. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| statusLine does not run in Desktop Code tab | Removes the primary data source | **This fired.** The transcript reader is no longer a fallback but the primary surface's only channel; the account gauge is borrowed from a CLI session (`adr.rg.003`, `adr.rg.009`) |
| Claude Code changes the statusLine JSON shape | Panel degrades or breaks | **This fired, in a form the mitigation did not cover.** Treating every field as optional survives a field that disappears and not a field that changes type; `current_usage` changed type and failed the whole payload. Every field is now parsed leniently (`adr.rg.011`) |
| The transcript format changes | Desktop sessions vanish from the panel | The channel is undocumented and load-bearing, which is uncomfortable and unavoidable. Its reader skips what it cannot parse and falls back to the file name for a session id, so a change degrades the channel rather than emptying it |
| User already has a status line configured | ReviewGlass silently replaces it | Installer detects, asks, offers to chain |
| Capture recursion | Unusable overlay | `WDA_EXCLUDEFROMCAPTURE`, verified in P1 |
| Mixed-DPI multi-monitor | Misaligned or wrongly scaled capture | Per-monitor DPI awareness from the start, not retrofitted |
| Idle CPU cost of continuous capture | Tool becomes annoying to leave running | Measured in P1: 14 % of one core before the dirty-region skip, 1.35 % after |
| A packaged app virtualises what its children write | Collectors write where the app cannot read | **This fired** (2026-09-18): the spool under AppData was invisible to the app. It lives under the profile root (`adr.rg.019`), and the app under test is launched the way the owner launches it |
| The desktop app changes its pane structure | Follow stops choosing the session | Every read then finds "no match", never a wrong session; the choice stays as it was and the Sessions tab says what Follow saw (`adr.rg.022`) |
| Chromium's accessibility cost in the desktop app | The desktop app does more work while Follow runs | Reads only when the cursor changes pane, every 4 s otherwise; measured at 4-15 ms per read. The app's own load could not be separated from the owner's running sessions on 2026-09-23 |
| State missing when a window's first command arrives | The app dies on start | **This fired** (2026-09-23, 5 of 5 warm starts). State is managed on the builder, before any window exists; a panic leaves a line in `~/.reviewglass/panic.log` |
| The desktop app renames what ReviewGlass reads | The frame locks to the wrong thing | **This fired** (2026-09-30): the main window's page took the active session's name, and a sidebar click locked the glass to the whole window. Recognised by its " - Claude Code" ending; a page click in the window that holds the locked pane leaves the lock as it is (`adr.rg.030`) |
| A skip that misses a change | The glass shows stale text | **This fired** (2026-09-29): the publish skip's sampled hash missed half the typed characters. It reads every byte now; the stall log made the cause visible in a day |
| A reader of other applications' accessibility trees (P9) | Wakes accessibility in browsers and editors, and could read what it must not | The line is drawn first (`adr.rg.032`): structure and rectangles only, never names or text, only at a click, never a password manager; the cost Chromium's accessibility adds is measured before P9 ships |
| Another program comes to the front over the locked pane | The glass is in the way of everything else, and is closed | **This fired** (2026-10-08, "the tool is very static"). The foreground window releases the lock and the glass reads what is in front (`adr.rg.033`) |
| A lock held across a window call from a background thread | The app hangs | **This fired** (2026-10-08): the rider held the picture's lock while asking the glass for its place, and the main thread waited on that lock. A value is copied out before any window call; a command sharing a lock with one runs `async` |
| Windows ends the session under the app | The app aborts at every shutdown | **This fired** (until 2026-11-11): tao destroys its loop on WM_ENDSESSION and the next message panicked. The app ends its own process first; reproduced and verified by sending WM_ENDSESSION |
| A hang with nothing on screen | No trace, and no way out but Windows' own | **This fired** (2026-11-23, not reproduced under a watchdog). An audit on 2026-12-25 found a defect that could cause it - the diff loop's locks held across git while the main thread waited for them - and fixed it; that it was the cause is an inference, about 60 % by the engineer's estimate, not proven. The main-thread probe runs whatever is shown and writes a hang's start, length and the command in flight; Stop ReviewGlass ends a hung app from the Start Menu |
| A library's own colours collide with ReviewGlass's marks | A mark reads as its opposite | **This fired** (2026-11-23): diff2html's yellow for a changed line beside ReviewGlass's yellow for the latest edit, and its light scheme in the dark theme (1.01-1.09:1). One meaning per colour, the library's colours mapped onto it, contrast measured in both themes |
| A child process or a driver does not answer | The app hangs with it | The rule: no lock across anything that leaves the process. A git call ends at 30 s; a capture starts off the main thread, and its stop is waited for one second at most (2026-12-25) |
| The app restarts itself in a loop | Windows flash up for ever, or a dead app looks alive | At most three self-restarts in 30 minutes, counted in a file that outlives the process; then the tray and a notification say that the windows have stopped (`adr.rg.042`). Unit tested; no process was killed on a running app |
| The dock's window is subclassed to hear of a changed screen | A fault there is a fault in the dock's own messages | tao passes on neither message, so there was no smaller way. The hook only signals, and the work is done later (`adr.rg.041`). Not yet observed with a real monitor change |
| The Claude app's second window is not what was assumed | A lock stays while the glass reads another window | The rule needs a window with a caption and no owner; none was open to measure. If a popped-out one is different, the behaviour is what it was before (`adr.rg.033`, amended) |
| The new look is wrong to the eye that uses it | The tool is worse where it was calm | The bars follow the theme and the halo stands still; contrast is measured, the look is not. The owner accepted `adr.rg.044` on 2026-12-26 with the build in use; the dark theme in the real windows is still to be looked at |
| The sandbox image's own WebView2 is broken | The first silent install in the install test fails for the image's reason | Did not come up on 2026-12-27: the image had it registered. By user reports (WebView2Feedback#5697, open) the runtime's files are there but not registered, and Microsoft's installer for it fails. The test records it, registers the runtime and goes on; how ReviewGlass's installer handles a missing runtime is then not proven |
| The install test's expectations are read from source | A failed step may be a wrong expectation, not a fault | The report marks each such step. In the first real runs (2026-12-27) every expectation held but one, and that one was the product's fault (8.5) |
| A dependency is raised without its notices | The package would ship a notices file that is not true | `pnpm check` and CI fail until `pnpm notices` has been run on that branch, a Dependabot bump included. It needs `cargo-about` (8.1) |
| The name is shared with unrelated products | A visitor finds someone else | Accepted (D4): the description and tagline say "for Claude Code"; the research is kept |
| Scope creep into an IDE | Project never ships | Non-goals in 2.2 are binding |

---

## 10. Notes for the build agent

- Repository language: English for code, comments, commit messages, and documentation.
- All configured file paths on Windows use forward slashes.
- Every consumer of Claude Code data must assume the field may be absent **or of an
  unexpected type**. The correct behaviour for both is to hide the element, not to render
  a zero. Absent data should also say *why* it is absent wherever the reason is something
  the user can act on.
- License is Apache-2.0. Do not introduce a GPLv2-only dependency at any point.
- `explain-service` must contain no provider-specific code. If a provider name appears
  outside `explain-backend`, the boundary has been violated.
- ReviewGlass is a read surface. It never writes into a session, a repository or a
  transcript.
- P0-P2, P4, P4b, P4c and P6 are done and P3 is built. P9 has its privacy line and
  recorder and waits on another means (7); P7 has its last step left (7); P6 with a real
  backend, P5 and P8 wait.
- No lock is held across anything that leaves the process: a window, UI Automation, a
  child process, a file someone else owns.
- A page is looked at with the harness first (6.4); the gates are run on the merged tree.
- A hang is read from the stall log's `main ... hang` lines before anything is guessed;
  a hung app is ended with Stop ReviewGlass, never by guessing which `msedgewebview2.exe`
  is ours.
- An end of the app is read from the stall log's `quit by=` line first: without one, it was
  stopped from outside or it died.
- When the owner reports a slowdown, measure it before fixing it: the stall log
  (`~/.reviewglass/stall.log`) names the stage; per-process CPU separates ReviewGlass from
  the sessions' own builds.
- Tauri creates the windows declared in `tauri.conf.json` before `setup` runs, and serves
  a loaded page's commands while it creates the others. Every piece of state is managed
  on the builder, never in `setup`; a panic is logged to `~/.reviewglass/panic.log`, and
  that log is read before anything else is guessed.
- Nothing shared lives under AppData (`adr.rg.019`). The app under test is launched the
  way the owner launches it - Explorer or a plain PowerShell - never from the agent's
  shell, whose children see a virtualised AppData.
- A check that needs the screen or the mouse is run with the owner's leave, once per
  change; everything that can be verified without the screen comes first.
- Ship the affordance with the mechanism: a visible control for every action, a
  discoverable first-run state, and a named empty state. A feature reachable only by a
  keystroke nobody was told about is not finished.
- The name is kept (D4). Claude is named in what the tool is for, never in its name; the
  research pass of 2026-10-04 is in `docs/NAME-CLEARANCE.md`.
