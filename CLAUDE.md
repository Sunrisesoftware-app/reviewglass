# ReviewGlass — notes for the build agent

A Windows 11 desktop companion for Claude Code sessions: a magnifier glass hanging from
a dock whose drawer is the panel — sessions and quota, threshold alerts, a live diff. Tauri v2, Rust core,
SvelteKit. Apache-2.0. Built first for the author's own use; the repository has been
public since 17.9.2026, and the name is kept (adr.rg.008, accepted 13.11.2026).

Read `docs/REVIEWGLASS-SPEC.md` before changing architecture. Section 6.3 is the module
contract list. The Atlas model (system `reviewglass`) is the source of truth for
modules, connections and decisions; the spec is its prose.

## Golden rules

- **Language.** Code, comments, commit messages and documentation in English.
  Conversation with the owner in Finnish.
- **License.** Apache-2.0. Never introduce a GPLv2-only dependency.
- **Absent data hides its element.** Every consumer of Claude Code data assumes a field
  may be absent *or of an unexpected type* (adr.rg.011). Never a zero, a dash or an
  error in place of a missing figure — and where the reason is something the user can
  act on, say the reason ("no CLI session is running").
- **`rate_limits` is account-wide.** Never a per-session figure (adr.rg.007). The gauge
  is borrowed from whatever CLI session is live (adr.rg.009); attribution is a separate,
  relative quantity, and the two are never blended.
- **A read surface.** ReviewGlass never writes into a session, a repository or a
  transcript. Transcripts are opened read-only, and only session state is read from
  them — never the conversation.
- **The glass never captures itself.** `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`
  on the glass and on the halo.
- **`explain-service` contains no provider-specific code.** A provider name outside
  `src-tauri/src/explain/backend` is a boundary violation.
- **Collectors always exit 0.** The status line collector always prints a line, or the
  user's status line goes blank; the hook collector prints nothing, and always leaves an
  event in the spool instead. They are native binaries (adr.rg.010), never shell scripts.
  Configured Windows paths use forward slashes.
- **Nothing shared lives under AppData.** The Claude desktop app is packaged, and
  Windows virtualises AppData for every child it runs — including the Desktop Code
  tab's sessions, their hooks and the build agent's shell. The spool is
  `~/.reviewglass/spool` (adr.rg.019). A check of the app is run with the app launched
  the way the owner launches it (Explorer or a plain PowerShell), never from the
  agent's shell.
- **Ship the affordance with the mechanism.** A visible control for every action, a
  discoverable first-run state, a named empty state. A feature reachable only by a
  keystroke nobody was told about is not finished.
- **A hideable window has a fixed point.** The tray icon and single-instance rule
  (adr.rg.015) are not optional: without them a hidden app becomes two processes.

## Working practice

- Verify before declaring done: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `pnpm check`. CI on windows-latest runs the same and is the gate.
- See a page without the app: `pnpm build`, then `node scripts/ui-harness/shoot.mjs`
  (`--only <name>`). It renders every window's every state in headless Edge, both themes,
  and measures contrast, text size, targets and names. The real windows (placement,
  transparency, click-through) still need the release build.
- The icons come from the SVGs in `docs/media/logo/`: edit those and run
  `python docs/media/logo/make-icons.py`, never the files in `src-tauri/icons`.
- After any dependency change, a Dependabot bump included, run `pnpm notices` and commit
  `THIRD-PARTY-NOTICES.txt` with it. It needs cargo-about, once
  (`cargo install cargo-about --locked --features cli`). `pnpm check` and
  `pnpm notices:check` say when it is due and need only cargo.
- A release is run through the install test before the owner publishes it:
  `pwsh scripts/install-test/run.ps1 -Tag v<version> -From v<older>`. It needs Windows
  Sandbox enabled. `-SelfTest` tests the test itself, anywhere.
- Run the gates on the merged tree after every merge, not only on the branches. Each
  parallel agent gets its own worktree and its own scratch folder.
- Build the release and run it: `pnpm tauri build`, then launch
  `src-tauri/target/release/reviewglass.exe` (the Desktop and Start Menu shortcuts point
  there). Stop the running instance first — it holds the config file. Measure on the
  release build, never the dev build.
- Commit straight to `main` while the repo is single-author; keep CI
  green. Commit subject: what changed and why, in English; the body records what was
  measured.
- **A decision enters the Atlas model first.** New ADR → `decisions[]` in
  `model/systems/reviewglass.model.json` in the Atlas checkout, validate
  (`pnpm validate:models`, `pnpm review --system reviewglass`), PR, merge, then
  `pnpm --filter @atlas/mcp-worker exec wrangler deploy` (CI only dry-runs the deploy).
  Then render the repo mirror: `node scripts/adr-from-model.mjs`. A hand edit under
  `docs/adr/` is lost on the next run.
- End each session by updating `docs/CHANGELOG.md`, `docs/BUILD_INFO.json` and, when a
  lesson was learned, `docs/LESSONS.md`; put the status to Atlas
  (`atlas_put_status`, system `reviewglass`).
- The spec is Atlas artifact `REVIEWGLASS-SPEC`; `docs/REVIEWGLASS-SPEC.md` is its copy.
  Change both in the same session or neither.

## Session handover: what a cold start reads

1. **This file** — rules, practice, the lessons below.
2. **`docs/BUILD_INFO.json`** — where the build stands, what is next, how it is deployed.
3. **`docs/CHANGELOG.md`** — what shipped and why, newest first, with what was measured.
4. **`docs/adr/`** — the decisions, rendered from the Atlas model; `README.md` there is
   the index.
5. **`docs/LESSONS.md`** — the pitfalls, with the story behind the rules above.
6. **`docs/REVIEWGLASS-SPEC.md`** — the product and architecture specification (v0.8,
   27.12.2026; 3 the product decisions D1-D11, 5.6 the line for other applications, 6.3
   the module contracts, 7 the roadmap in the owner's order, 8.2 how updates arrive). `docs/NAME-CLEARANCE.md` holds the name research.
7. Atlas (optional but useful): system `reviewglass` — `atlas_get_workspace` for status
   and thread, `atlas_get_rationale` for the ADRs as the model holds them.

The owner's machine has the spike rig still installed
(`~/.reviewglass/spike/`, `~/.claude/settings.json.bak-reviewglass-p0`); the real
collector replaced it in `settings.json` on 11.9.2026.

## Roadmap gates

- **P0** done: statusLine fires in the CLI, not in the Desktop Code tab.
- **P1** done. **P2** done (five concurrent sessions observed 19.9.2026). **P3** built;
  the toast is measured working.
- **P4** (live diff) built and observed 18.9.2026: `hook-collector`, `diff-service`, the
  Diff tab. **P4b** (the whole file around a hunk) observed 20.9.2026, with the previous
  edit as the baseline where git has none; the latest edit's lines are highlighted and
  a New view shows them alone (23.9.2026).
- **P6** (novice mode: the explain backend, local or remote with the user's own key)
  built and observed 23.9.2026 (adr.rg.023), before P5 by the owner's decision; the "hawk eye" is P6b, a vision
  that needs its own privacy decision first (spec v0.3, section 7).
- **P8** (public release) no longer waits on the name: the owner kept ReviewGlass on
  13.11.2026 (adr.rg.008 accepted). The repository itself is already public.
- **Session 7 (27–28.9.2026), polish before new phases** by the owner's verdict ("it must
  feel part of the Claude app"): the Diff tab by session (adr.rg.024), the drawer's own
  picture (adr.rg.025), the frame — a click locks the glass to a Code pane (adr.rg.026),
  a lock centres the glass at Fit's width with a move/hide tab and arrow keys (adr.rg.027,
  amended), the diff window (adr.rg.028). All observed by the owner.
- **Session 8 (29.9–4.10.2026)**: the stall log found the stutter (a sampled skip hash);
  **Lock here** keeps the glass's place, Fit widening around the locked centre
  (adr.rg.030, supersedes 029); a waiting session found by its pane's title, and its
  project's uncommitted changes when it has no recent edit (adr.rg.031); spec v0.4.
  Observed by the owner except adr.rg.031.
- **P9** (the glass in other applications) is next (spec D9). It starts with the privacy
  line of adr.rg.032 (structure only, at a click, never names or text, never a password
  manager) and the structure recorder in Settings > Measurements; the lock is designed
  from its files.
- **The name** (D4, adr.rg.008): kept by the owner on 13.11.2026. Two e-commerce review
  services still trade as ReviewGlass (`.com`, `.app`); the research is
  `docs/NAME-CLEARANCE.md`; the spec says so (D4, P8). Claude is named in what the tool is
  for, never in its name.
- **P7** (packaging) started 23.11.2026 with adr.rg.037 (updates: GitHub Releases and
  winget, the app never fetches one) and adr.rg.038 (the Claude Code integration is a
  visible step in Settings > Claude Code with an undo; the installer places files only,
  the uninstaller runs `reviewglass.exe --remove-integration`). Steps 1-4 are built; step
  5, install, upgrade and uninstall on a clean Windows 11, was run in Windows Sandbox on
  27.12.2026 (`scripts/install-test/`, about two minutes). It found a user's own status line
  lost where PowerShell is slow; 0.2.2 fixes that and is the first published release
  (27.12.2026, unsigned). Left of P7: winget and signing.
- **Session 14 (25-26.12.2026), v0.2.0, an overnight session towards daily use**: the mark
  (adr.rg.043), Start with Windows (adr.rg.039), the housekeeping list (adr.rg.040; 003 and
  033 amended), an audit for hangs, recovery and changing screens (adr.rg.041, 042),
  one look for every window (adr.rg.044). The owner accepted all three on 26.12.2026 with
  the build in use; what was seen on the release build is in the CHANGELOG's live checks.
- **Session 15 (26.12.2026), v0.2.1**: the licences ship with the app, the install test, and
  what writing it from the code found: the settings backup, the key order, the uninstaller's
  order, one publisher (adr.rg.038 amended). Every deliberate exit leaves a line in the
  stall log. Spec v0.7.
- **Session 16 (27.12.2026), v0.2.2**: the install test's first real runs, and the status
  line fix they led to. Spec v0.8.

## Layout

| Path | What |
|---|---|
| `src-tauri/src/capture/` | `rg.capture-engine`: Windows.Graphics.Capture, crop, dirty-region skip |
| `src-tauri/src/glass.rs` | `rg.glass-window` Rust side: modes, hotkeys, lens/halo rider thread, context menu |
| `src-tauri/src/tray.rs` | tray icon; the single-instance hook is in `lib.rs` |
| `src-tauri/src/session/` | `rg.session-source`: payload types, spool reader, transcript reader, merge |
| `src-tauri/src/usage.rs` | `rg.usage-model`: one gauge, N shares, burn rate |
| `src-tauri/src/notifier.rs` | `rg.notifier`: threshold logic (delivery is in `panel.rs`) |
| `src-tauri/src/dock.rs` | `rg.dock-window`: the strip, its corner, and the drawer that is the panel (adr.rg.020) |
| `src-tauri/src/panel.rs` | usage loop thread, the drawer's tab commands, alert settings |
| `src-tauri/src/config.rs` | `rg.config-store`: atomic JSON, one save at a time, a mistyped field costs that field, corrupt-file recovery |
| `src-tauri/src/spool.rs` | `rg.spool`: paths (`~/.reviewglass/spool`), atomic write, safe file names, how long a record stays |
| `src-tauri/src/bin/hook.rs` | `rg.hook-collector` (PostToolUse → `spool/events`) |
| `src-tauri/src/diff/` | `rg.diff-service` and the events reader: git diff per changed path, the Diff tab's data |
| `src-tauri/src/explain/` | `rg.explain-service` (provider-agnostic) and `backend/` (`rg.explain-backend`: local, remote, the key in Credential Manager) — the only place a provider is named |
| `src-tauri/src/follow_session.rs` | Follow chooses the session (adr.rg.022): the Code pane's header title under the cursor, by UI Automation; `uia::Reader` also serves the frame (lock_at, neighbour, the header title through the tree) |
| `src-tauri/src/frame.rs` | the frame (adr.rg.026–027): a click locks the glass to a pane, the windows in front (a second Claude window too), the arrow steps, the locked pane's neighbour |
| `src-tauri/src/diffwin.rs` | the diff window (adr.rg.028, adr.rg.034): created on open, attached to a side of the glass and following it, or free where the user left it |
| `src-tauri/src/picture.rs` | the drawer's own picture (adr.rg.025): WebView2 CapturePreview → clipboard and Pictures\ReviewGlass |
| `src-tauri/src/integration.rs` | `rg.installer-integration` (adr.rg.038): Connect and Disconnect, the collectors refreshed at every start; `src-tauri/windows/hooks.nsh` is the installer's side |
| `src-tauri/src/about.rs` | the version and the releases page's fixed address |
| `src-tauri/src/autostart.rs` | Start with Windows (adr.rg.039): the user's Run key, its states, the marker that carries it over an upgrade |
| `src-tauri/src/revive.rs` | recovery (adr.rg.042): a dead page loaded again, a lost browser process restarts the app within a budget (`~/.reviewglass/restarts.json`) |
| `src-tauri/src/display.rs` | the screens changed (adr.rg.041): the dock to its corner, the glass and the diff window only if out of reach; logical and physical pixels |
| `src-tauri/src/session_end.rs` | Windows ending the session (shutdown, restart, sign-out) ends the process before tao destroys its loop |
| `src-tauri/src/stall.rs` | the stall log, `~/.reviewglass/stall.log`: a line per slow stage of the glass's picture, a summary a minute; also what recovery, the capture and the screens did, and `quit by=` for every deliberate exit |
| `src-tauri/src/probe.rs` | the structure recorder (adr.rg.032): other applications' structure at a click, to `~/.reviewglass/measurements` |
| `src-tauri/src/diff/worktree.rs` | a session's project's uncommitted changes, for a chosen session with no recent edit (adr.rg.031) |
| `src-tauri/src/bin/statusline.rs` | `rg.statusline-collector` |
| `src/routes/glass`, `dock`, `halo`, `finder`, `diffwin` | the five windows; `src/lib/panel/` holds the drawer's tabs (Sessions, Diff, Settings), `StartWithWindows.svelte` and `quota.ts` (the quota's figures in words, for the dock and the tab) |
| `src/lib/theme.css` | the one source of the look (adr.rg.044): light and dark tokens, type, focus ring, shared classes |
| `src/lib/Icon.svelte`, `Mark.svelte`, `press.ts` | the line icons, the mark, a bar button that answers pointer and keyboard |
| `scripts/ui-harness/` | renders and audits every window's states without the app; its README lists the flags |
| `docs/media/logo/` | the mark's SVGs and `make-icons.py` |
| `scripts/check-version.mjs`, `winget-manifest.mjs` | one version in every manifest; winget's files for a release |
| `scripts/notices.mjs`, `scripts/notices/` | makes and checks `THIRD-PARTY-NOTICES.txt`; `about.toml` there is the list of licences that may ship |
| `THIRD-PARTY-NOTICES.txt` | whose code ships, with the licence texts; generated, never edited; installed beside the app with `LICENSE.txt` |
| `scripts/install-test/` | install, upgrade and uninstall in Windows Sandbox; its README has the rule that nothing in it acts on a real machine |
| `scripts/adr-from-model.mjs` | renders `docs/adr/` from the Atlas model |

## Lessons that became rules

Full stories in `docs/LESSONS.md`. The short forms:

- **A payload with no surface marker is not evidence about the surface** (11.9.2026).
  The spike's first reading was backwards. Read a transcript's `entrypoint`, never guess.
- **Optional is not lenient** (11.9.2026). `current_usage` changed type and one strict
  `Option` failed the whole payload. Every Claude Code field parses leniently.
- **A skip keyed on "the input did not change" must include every input** (12.9.2026).
  The dirty-region skip ignored the rectangle's own position; the lens vibrated.
- **Never write a derived value back as the setting it came from** (12.9.2026). The
  canvas size was stored as the window size and the window shrank on every restart.
- **A hideable window needs a fixed point** (12.9.2026). Two instances were alive at
  once before the tray existed.
- **A session runs the status line that existed when it started** (11.9.2026). The
  installer must say so.
- **State is managed on the builder, never in `setup`** (23.9.2026). Tauri creates the
  config windows before `setup`, and their commands can be served in between; a warm
  start panicked 5 of 5. A panic is logged to `~/.reviewglass/panic.log`: read it first.
- **A packaged app's children write to an AppData nobody else can see** (18.9.2026).
  The first live diff passed every agent-side check and showed the owner nothing.
- **Compute the reading area before building a layout for the glass** (28.9.2026). A glass
  the neighbouring pane's size read half a pane at 200 %: the glass is the pane times the
  zoom, or it is not a magnifier.
- **A hold released by what it holds never releases** (28.9.2026). Covered held the box, so
  the box never left the window covering it. A state may stop the picture, not the thing
  that would end the state; a box is moved onto the screen, never cut.
- **A hidden webview is not an idle one** (28.9.2026). A hidden page kept animating and
  polling (12 % of a core); every page that animates or polls is told it is hidden.
- **When the owner reports a slowdown, measure it before fixing it** (28.9.2026): per-process
  CPU per second, the Claude window's WM_NULL round trips, and the times the owner names.
  The stalls were the sessions' own builds; the measuring found ReviewGlass's idle cost.
  The stall log (`~/.reviewglass/stall.log`) is that measurement, always on.
- **A sampled check misses a small change** (29.9.2026). The skip hash read one byte in
  250 and lost half the typed characters. A "nothing changed" check sees the smallest
  change the user cares about; measure published against arrived, not only latency.
- **The application you read changes under you** (30.9.2026). The Claude app renamed its
  main page and a sidebar click locked the whole window. Read what the app exposes now
  before reading ReviewGlass's code; guard a reading with a second check.
- **No lock across anything that leaves the process** (8.10.2026, widened 25.12.2026): a
  window, UI Automation, a child process, a file someone else owns. The rider held the
  picture's lock while asking the glass for its place, and the app hung; the diff loop held
  its locks across git while the main thread waited. Copy the value out, let go, then
  call; a command sharing a lock with a background thread runs `async`. In edition 2021 a
  guard in an `if let` condition lives through the whole body: take it in a `let` first.
- **A watchdog that sleeps when nothing is shown cannot see a hang then** (23.11.2026).
  The main-thread probe slept with the glass hidden, and a hang left no line. "Is it
  alive" is probed whatever is on screen; a hung app has a way out outside itself (the
  Start Menu's Stop ReviewGlass).
- **A merge without conflicts can still be wrong** (25.12.2026). One branch marked a
  function test-only, another began to use it; git merged both and the build broke. The
  gates run on the merged tree.
- **Parallel workers need separate scratch folders** (25.12.2026). A worktree separates the
  repository only; one agent ran another's helper script.
- **A rule about halves needs an answer for the exact middle** (26.12.2026). A drawer cut to
  the screen is centred on it, and the dock would have changed corners. Nothing said means
  nothing changed: the corner it had stands.
- **An exit that leaves no line cannot be told from a kill** (26.12.2026). The owner's own
  click on quit cost half an hour of forensics. Every deliberate end writes where it was
  asked from; silence then means stopped from outside, or dead.
- **A test kit for a clean machine must be unable to act on a real one** (26.12.2026). One
  check at the top was passed by in the mode written for testing. The guard is in every
  function that stops, starts, deletes or writes, and the self-test proves the refusal.
- **A promise in the README is a test** (26.12.2026). Reading the code against the words
  users were given found a lost backup and an uninstall that could not be cancelled.
- **A decision's text is checked against the code, not the plan** (26.12.2026). adr.rg.042
  was accepted with a rule the code had already replaced.
- **A control the user can see beats a rule the app infers** (30.9.2026). The drag-placed
  rule (adr.rg.029) still let the glass jump; Lock here (adr.rg.030) did not.
