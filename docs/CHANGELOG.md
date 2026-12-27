# ReviewGlass CHANGELOG

Newest first. One entry per session; a session that ships several distinct things gets
sub-entries. What changed and *why*, with what was measured, so a later reader can tell
a decision from a habit.

## Session 16, 27.12.2026, the first release: 0.2.2 is published

**The owner's word:** publish 0.2.2 unsigned; the older drafts stay as drafts.

**Published** on GitHub at 18:35 as the latest release, from the draft below, with nothing
changed in it. Downloaded again without signing in: the installer matches `SHA256SUMS.txt`,
and `releases/latest`, which the README now points to, leads to it.

**Not done:** winget (its manifests are made and not submitted), signing, and a look at what
SmartScreen says of the published file.

## Session 16, 27.12.2026, version 0.2.2: the user's own status line is not lost

**Why:** the first real install test (the entry below) found it lost. The owner chose to fix
it before anything is published.

**What** (`src-tauri/src/bin/statusline.rs`):
- A status line of the user's own, kept at Connect, may take 5 s, not 1.5 s. The limit is for
  a command that never ends; Claude Code's documentation states no limit of its own.
- With such a line, the session's figures are stored before it is run, not after. Claude Code
  cancels a status line still running at the next update, and a slow one would have taken the
  quota figures with it.

**In the install test:** every one of three calls must print the user's line, not one of
three; a new step, `C.slow`, uses a line of 2.5 s and one that never ends, so the answer does
not hang on the machine's speed; the test closes its own window at the end (the sandbox shut
down but left it open, and the next run refused to begin).

**Measured in Windows Sandbox**, on an installer built here:

| | 0.2.1 | 0.2.2 |
|---|---|---|
| The user's line through PowerShell, three calls | lost 3 of 3 | printed 3 of 3 (1.1-1.6 s) |
| A line of 2.5 s | lost | printed (3.8 s) |
| A line that never ends | ReviewGlass's own after 1.5 s | ReviewGlass's own after 5.0 s |
| The figures stored before the end of that | 0.0 s | 5.0 s |

The whole test: 139 passed, 0 failed with the upgrade from 0.2.1 (before `C.slow` was
added), 89 passed, 0 failed without an upgrade (with it).

**Checked:** `cargo test` 277 passed, clippy, fmt, `pnpm check`; `-SelfTest` 148 of 148 in
PowerShell 7.7.1 and 5.1.

**Not verified:** a real Claude Code session with a slow line of the user's own.

**Landed:** main `9df78a3`, CI green; the tag v0.2.2 on it made a DRAFT release, not published:
`ReviewGlass_0.2.2_x64-setup.exe`, 2 516 136 bytes, SHA-256 `c33f0f12...c988`. The install test
on that downloaded installer:

| Upgrade from | Passed | Failed | Skipped |
|---|---|---|---|
| 0.2.1 | 140 | 0 | 0 |
| 0.2.0 | 140 | 0 | 0 |
| 0.1.0 | 137 | 0 | 3 (0.1.0 has no Start with Windows) |

The shortcut's exe is rebuilt from the same commit and was not started. Spec v0.8 is Atlas
artifact version 10 (106 193 bytes, the repository copy's size).

## Session 16, 27.12.2026, the install test in a real sandbox: P7 step 5 run

**Why:** the owner enabled Windows Sandbox. No ReviewGlass installer had ever been run.

**The first run** (0.2.1, upgrade from 0.2.0) gave 38 passed and 53 failed, in 36 minutes.
All but the first few minutes went into waiting for one thing: the debugging port the test
drives the app through never opened. The app was fine: its log had every start, 4 of 4 web
views. Everything in the sandbox runs elevated, and there WebView2 ignores both
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` and its policy under HKCU. The policy under HKLM
answered in a second (the three tried in one sandbox). The test now uses it, and no longer
waits in full, step after step, for a page that has never answered.

**Then, on the v0.2.1 draft's installer:**

| Upgrade from | Passed | Failed | Notes | Skipped | Time in the sandbox |
|---|---|---|---|---|---|
| 0.2.0 | 138 | 1 | 6 | 0 | 87 s |
| 0.1.0 | 136 | 0 | 6 | 3 (0.1.0 has no Start with Windows) | 86 s |

**Observed for the first time:** the silent and the double-click install, the first start,
Connect and Disconnect with their two backups, Start with Windows, a cancelled uninstall that
changes nothing, uninstalls, reinstalls within and after the hour, and three ways to upgrade
over a running older version. The Restart Manager's exit line was seen (`quit
by=restart-manager`). The sandbox image had a registered WebView2 (159.0.4402.78), so the
fault feared from WebView2Feedback#5697 did not come up.

**Found (fixed in 0.2.2, above): a user's own status line can be lost.** With Connect set to keep it and no
Git Bash on the machine, the collector runs it through PowerShell and gives it 1.5 s. In the
sandbox PowerShell alone took 1.29-1.85 s to print one word (0.16 s on the owner's PC), so 5 of
6 calls printed ReviewGlass's line instead. The step passes when one call in three is in time,
so the second run passed with the same flaw. With Git Bash the path is another and was not
measured there.

**Not verified:** SmartScreen, a real sign-in, a user without administrator rights, and how the
installer copes with a missing WebView2.

**Checked:** `-SelfTest` 143 of 143 in PowerShell 7.7.1 and 5.1.

## Session 15, 26.12.2026, the day in short

**The owner's word** (the morning after session 14's night): GitHub and the mark look good.
The app was running in the owner's own use, and see-through worked: a document under the
glass was closed through it. The Desktop shortcut still showed the old icon. The owner
accepted the three proposed decisions and asked for:
- the licence files in the package;
- the Desktop icon refreshed;
- an open item about ReviewGlass in the Sunrise Software site's backlog;
- how an install test in Windows Sandbox would go. Later a v0.2.1 draft release was
  approved for that test.

**What came of it:** 0.2.1. The licences ship, the install test exists, and writing that
test from the code found promises to the user that the code did not keep. They are fixed.

**How to read "checked" below:** unit tests, the page harness and the install test's own
self-test. **Nothing in 0.2.1 has been seen on a running or an installed build**, and the
install test has never run in a real sandbox.

**The Desktop icon:** the exe has carried the mark since 0.2.0; the old one came from
Windows' icon cache. A refresh was asked of Windows (`ie4uinit.exe -show`). The owner has
not said whether it helped.

| Id | Decision | State |
|---|---|---|
| `adr.rg.041` | Windows stay where the user left them when the screens change | accepted 26.12.2026 |
| `adr.rg.042` | ReviewGlass recovers by itself | accepted 26.12.2026; its text corrected |
| `adr.rg.044` | One look for every window | accepted 26.12.2026 |
| `adr.rg.038` | Amended: two copies of the settings, keys in their order, the uninstaller's order | accepted |

## Session 15, 26.12.2026, version 0.2.1

**Why:** the fixes below change what an install, an upgrade and an uninstall do, and the
install test needs a release that has them. v0.1.0 and v0.2.0 are drafts; neither was
published.

**What** (`383b6e2`): `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` say
0.2.1.

## Session 15, 26.12.2026, every deliberate exit leaves a line

**Why:** at about 09:49:43 the app ended in the owner's use, while two engineer agents were
writing the licence and install-test work. It left no panic line, no Windows crash or hang
report and no line in the stall log. Had it crashed, or had one of the agents stopped it?
- The install-test engineer's commands and file times showed nothing of theirs running
  between 09:47:28 and 09:50:33. The script with the stop step did not exist until 09:50:37.
- The web views' profile said `exit_type=Normal`, and the config had been saved at 09:49:39.
- Windows' own record of started programs showed no launch of Stop ReviewGlass.

**The owner then confirmed it: they had closed it themselves.** Nothing was wrong with the
app. What was wrong is that a click on quit and a forced stop could not be told apart,
because neither left a trace.

**What:**
- Quitting writes `quit by=` and where it was asked from: `dock-button`, `glass-button`,
  `tray-menu` or `right-click-menu` (`58230c5`).
- Windows ending the session writes `by=windows-session-end`. An installer or uninstaller
  that closes the app through Windows' Restart Manager sends the same message with a flag,
  and is named as `by=restart-manager` (`d3176a1`).
- An end without such a line was not asked for in the app: it was stopped from outside
  (Stop ReviewGlass, Task Manager) or it died.

**Checked:** `cargo check`. The Restart Manager's case was found by reading.

**Not verified:** no such line has been seen from a running build.

## Session 15, 26.12.2026, Connect, Disconnect and the uninstaller keep their promises

**Why:** the install test's expectations were read from the code and set beside the README
and `adr.rg.038`. In several places the code did something else.

| Before | Now | Commit |
|---|---|---|
| Disconnect, and so the uninstaller, wrote the connected file over `settings.json.bak-reviewglass`, the user's settings from before Connect | only a Connect that starts a new connection writes it; any other change keeps the file it found in `settings.json.bak-reviewglass-last` | `05f04e2` |
| Disconnect moved the user's last settings key into the place of the one it took out | every key keeps its order | `db58ec0` |
| Cancel at the uninstaller's "ReviewGlass is running" left the app installed but already disconnected, its startup entry gone | the question comes first; Cancel changes nothing | `f08cdda` |
| Settings > Apps would have said `sunrisesoftware`, winget's manifest Sunrise Software Oy; winget matches an installed package by name and publisher | Sunrise Software Oy in both, read from `tauri.conf.json` | `4fc7089` |
| The README said that an uninstall leaves only logs and the spool, and that all but the web views' data is under `~/.reviewglass` | it names everything that stays, and how to remove it | `095dfed` |
| A reconnect marker no install came for stayed for good | an uninstall while disconnected removes one older than an hour | `095dfed` |

- **A copy an older version already overwrote** is recognised by ReviewGlass's entries in
  it, and replaced at the next new connection. Settings names both copies, and says when
  Connect replaces an earlier one.
- **An upgrade that uninstalls first** leaves the copy from before Connect alone.
- **One flaky test is gone** (`f419eb5`): `hashing_a_megabyte_crop_is_cheap` asserted wall
  time and failed in 5 of 18 runs on a loaded machine. It now proves, without a clock, that
  every byte of a crop changes the hash; the timing is an ignored measurement.

**Checked:** unit tests on settings files with ReviewGlass's entries first, between and
last, and on the sequences of connecting, disconnecting, upgrading and editing by hand.

**Not verified:** the uninstaller's order and the publisher on an installed copy.

**Seen and left:**
- The uninstaller's disconnect stops before it disconnects if `reconnect.json` cannot be
  written.
- Disconnect also drops hook groups and an empty `hooks` object that were the user's own
  and already empty.
- `a_frames_lateness_is_read_on_the_performance_counters_clock` asserts under 50 ms of wall
  time and could fail on a loaded machine.
- An upgrade from 0.1.0 or 0.2.0 leaves the old publisher's registry key,
  `HKCU\Software\sunrisesoftware\ReviewGlass`.

## Session 15, 26.12.2026, the install test

**Why:** P7's last step, install, upgrade and uninstall on a clean Windows, had been open
since 23.11.2026 for want of a machine. Windows Sandbox is one, thrown away after each run.

**What** (`b9ab698`, `9959c3a`, `scripts/install-test/`): one command,
`pwsh scripts/install-test/run.ps1 -Tag v0.2.1 -From v0.2.0`. It fetches the releases,
drafts too, checks them against `SHA256SUMS.txt`, starts the sandbox and writes a report,
step by step. It covers:
- the installer file and the WebView2 runtime;
- a silent install and one by double click;
- the first start, a second start, Stop ReviewGlass and a quit;
- Connect and Disconnect, and what each copy of the settings holds;
- Start with Windows;
- the uninstaller, answered with Cancel and with OK, and silent, and what it leaves;
- the upgrade from an older version, three ways.

A difference that a newer version has fixed is shown as known, by name. The README says
that a release is run through it before it is published (`602be35`).

**It cannot act on a real machine** (`6becaf2`). As first written, the only guard was a check
of the user's name at the top of one script, and the mode that loads the script for testing
passed it by. Loaded on a developer's PC, its stop step would have opened the real Start
Menu's Stop ReviewGlass, and its reset step would have deleted `~/.claude` and
`~/.reviewglass`. That did not happen. Every function that stops, starts, installs, deletes
or writes now begins with one check: the sandbox's own Windows user, or files whose
resolved paths are under the self-test's temp folder. The self-test calls each on bait and
sees it refuse.

**Measured:** the self-test, 143 of 143 checks in PowerShell 7.7.1 and Windows PowerShell
5.1, every scenario against pretend machines, 20 of them. It was 92 checks at first and 114
with the guard.

**Not verified: it has never run in a real sandbox.** Windows Sandbox is not enabled on the
owner's PC; that takes administrator rights and a restart, and is the owner's step. Every
expectation marked "from source" was read from the code, so the first run will also show
which of them are wrong.

**Expected to fail there, for the image's reason:** by user reports
(MicrosoftEdge/WebView2Feedback#5697, open), the current sandbox image holds the WebView2
runtime's files but does not register it, and Microsoft's own installer for it fails. The
first silent install will then probably fail. The test records that, registers the runtime
and goes on; how ReviewGlass's installer handles a missing runtime is then not proven.

## Session 15, 26.12.2026, the licences ship with the app

**Why:** the installer distributes compiled crates and bundled JavaScript whose licences
ask for their notices to travel with them. There was no such file.

**What:**
- **`THIRD-PARTY-NOTICES.txt`** (`b76f28b`), made by `scripts/notices.mjs` from what ships:
  `cargo tree` for the three binaries, and Vite's own list of the modules it bundled. It
  names 272 crates (202 of them linked, the rest run while compiling) and 10 JavaScript
  packages, and also the Rust standard library, Microsoft's WebView2 loader, NSIS and
  Tauri's plug-in for it.
- **A licence off the accepted list stops the generation**, a GPL included. The list is
  MIT, Apache-2.0, BSD-3-Clause, Unicode-3.0, Zlib and MPL-2.0 (five crates, used as
  published).
- **It cannot go stale unseen.** `pnpm check` compares it with the lockfiles in under half
  a second. CI and the release workflow also build the pages and compare the bundle.
- **Both files are in the package** (`21c90d0`): `LICENSE.txt` and
  `THIRD-PARTY-NOTICES.txt` beside `reviewglass.exe`. Settings > About opens each; a copy
  without them says so. The installer shows no licence page: Apache-2.0 asks for no
  acceptance.

**What it costs:** a dependency change needs `pnpm notices` run and its file committed, a
Dependabot bump included. That needs `cargo-about`, which is not installed on the owner's
machine. The checks need only cargo.

**Checked:** unit tests that the bundle names the files the app opens, and that the page
cannot send a path; the harness for the About lines.

**Not verified:** the links on a running build, the files in an installed copy.

## Session 15, 26.12.2026, three decisions accepted, two texts amended

- **Accepted by the owner:** `adr.rg.041`, `042` and `044` (`4f87376`, `4a5fb2c`; Atlas #817,
  worker `1cbf3a6b`).
- **Amended:** `adr.rg.038`, with the rule for the two copies of the settings and the
  uninstaller's order. **Corrected:** `adr.rg.042`, which still said that the app does not
  restart itself when under two minutes old; the code has had the budget of three restarts
  in 30 minutes since `db8c631` (`d6eec66`; Atlas #820, worker `1769957a`).
- **The spec** was republished in Atlas as `REVIEWGLASS-SPEC` version 7 (98 465 bytes) after
  the acceptance. The text of v0.7 is later than that.

## Session 15, 26.12.2026, an open item for the Sunrise Software site

One item at the top of the site's own list (its PR #57, `1bde693`, documentation only). The
page's mockup and share picture show the old look. The site's facts about ReviewGlass were
last checked against main `7136169` (23.11.2026). Four things are to be decided there with
the owner: the mockup drawn again, where the mark goes, the product's state and wording,
and a download button once a release is published and signed.

## Session 15, 26.12.2026, the checks

**The gates on the merged tree** (`cargo fmt`, clippy `-D warnings`, `cargo test`,
`pnpm check`, `pnpm notices:check`):

All pass on the final tree, run once after the last change:
- `cargo fmt --check`: clean.
- clippy `--all-targets -D warnings`: clean.
- `cargo test`: 277 passed (263 library, 4 hook, 10 statusline), 8 ignored.
- `pnpm check`: 203 files, 0 errors, 0 warnings, the notices file against both lockfiles.
- `pnpm notices:check`: "third-party notices match (272 crates, 10 packages)", against the
  real bundle.
- The install test's `-SelfTest`: 143 passed, 0 failed, in PowerShell 7.7.1 and in Windows
  PowerShell 5.1. It tests the test against a pretend machine, not ReviewGlass.

**Observed after landing,** on the shortcut's exe rebuilt from main `c6ab988` and started
once (the dock strip only, about ten seconds, the owner's own copy not running at the time):
`start build=0.2.1 c6ab988`, `webview watching=4 of=4`, the config loaded, the integration
state answering with its new fields, and on quitting from the dock page the line
`quit by=dock-button`. No panic line.

**Not observed:** the other exit lines and About's licence links on a running build;
anything of the installer, the upgrade or the uninstaller on a machine; the Desktop icon
after the refresh.

### Landing (26.12.2026)

- **main** is `c6ab988`: the day's branch fast-forwarded onto it, not rebased or squashed.
  CI on windows-latest passed on the same commit first (PR #44), the notices check
  included.
- **Atlas:** `adr.rg.041`, `042` and `044` accepted (#817), `adr.rg.038` amended and
  `adr.rg.042` corrected (#820, worker `1769957a`), `docs/adr/` rendered from the model; the
  spec is artifact `REVIEWGLASS-SPEC` version 8 (v0.7, 105 104 bytes, the repository
  copy's size); the status is put.
- **v0.2.1:** the tag on `c6ab988` ran the release workflow and made a DRAFT release:
  `ReviewGlass_0.2.1_x64-setup.exe` (2 514 871 bytes, SHA-256 `efc34e18...9af5`, checked
  by download; listed with 7-Zip it carries `reviewglass.exe`, both collectors,
  `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt`), `SHA256SUMS.txt`,
  `winget-manifests-0.2.1.zip`. Not published; the installer has not been run. The v0.1.0
  and v0.2.0 drafts are still there, unpublished; the install test uses them as the
  versions to upgrade from.
- **The shortcut's exe** is rebuilt from main `c6ab988` (0.2.1). The owner had quit his
  running copy himself that morning, so nothing was stopped for the build. It was started
  once for the check above and quit again; it is left not running, as he left it.

## Session 14, 25-26.12.2026, the night in short

**The owner's brief** (evening of 25.12.2026): take ReviewGlass to a level where it can go
into daily use, overnight. The app still wore Tauri's logo. Decided before leaving:
- the work lands on main and the shortcut's exe is rebuilt for the morning;
- live tests on the release build are allowed overnight;
- besides the mark and the look, the scope is Start with Windows (off by default), the
  housekeeping list of 4.10.2026, version 0.2.0 with a draft release, and decisions
  entered into the Atlas model without asking.

**How it was made:** an orchestrating session directed parallel engineer agents, each in
its own git worktree, and merged their work into one branch. An independent agent then
read all the Rust changes, and its findings were fixed.

**How to read "checked" below:** the entries were written before the release build was
run. What they call measured is unit tests, benches and pages rendered in headless Edge.
What was then observed on the running release build, and what was not, is in the last
section of this block ("the checks"); where an entry says "not verified", read that
section for whether it since was.

**Decisions** (Atlas model; `docs/adr/` is rendered from it):

| Id | Decision | State |
|---|---|---|
| `adr.rg.039` | Start with Windows: a toggle off by default, kept in the user's Run key and nowhere else | accepted |
| `adr.rg.040` | Still from the dock keeps what the glass showed, and a still stays the same still until it is resumed | accepted |
| `adr.rg.041` | Windows stay where the user left them when the screens change, and the dock grows with the scaling | accepted 26.12.2026 |
| `adr.rg.042` | ReviewGlass recovers by itself: a dead page, a lost browser process, an ended capture | accepted 26.12.2026 |
| `adr.rg.043` | The product has its own mark | accepted |
| `adr.rg.044` | One look for every window, following the Windows theme | accepted 26.12.2026 |
| `adr.rg.033` | Amended: a second window of the Claude app in front releases the lock | not measured on a real one |
| `adr.rg.003` | Amended: `claude -p` is a surface of its own, `print` | |

## Session 14, 26.12.2026, version 0.2.0

**Why:** the night changes what the app looks like and how it survives, and v0.1.0 was
never published: it stayed a draft.

**What** (`20171ee`): `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` say
0.2.0. `check-version.mjs` passes.

## Session 14, 26.12.2026, an independent review of the Rust changes, and seven fixes

**Why:** the night's Rust work came from several hands and was merged in hours. One
reader who had written none of it read all of it.

**Fixed by the reviewer:**
- **A quit could start a capture** (`70b699b`). A glass poll still queued after the quit
  could start one, in the middle of creating its graphics device as the process exits.
- **Opening the drawer could move the dock to another corner** (`66ae600`). The night's
  own scaling change (`b906cc9`) caused it. At 150 % on 1920x1080 the default drawer is
  taller than the screen holds. Cut to the work area its centre is exactly the middle,
  and the snap read that as the top (or the left) and stored it. A centre on the middle,
  to a pixel, now keeps the corner the dock had.
- **An open drawer dragged to a screen with another scaling changed size** (`31e9a57`).
  From 200 % to 100 % the old screen's least width made it twice as wide, and the page's
  report stored that as the user's size. The limits and the remembered size are now set
  for the new screen first, and nothing is stored.

**Fixed after the review:**
- **The chained status line's timeout test raced the machine** (`75619a1`) and failed
  twice under load. It now proves the stop without reading a clock. The collector's own
  1.5 s limit is unchanged.
- **A corrupt event file was retried on every diff pass for an hour** (`09b2118`), 20 ms
  each time. One that still does not parse a minute after it was written is passed over.
- **The glass could lose its home** (`5d6c318`). Moved aside because its monitor was away,
  the first move by Fit or a pane lock was stored as the user's place. Away from home
  only a drag is stored now.
- **Self-restarts had no budget that outlived the process** (`db8c631`). A browser process
  lost in the first two minutes left a dead dock for good; one that died every few
  minutes restarted the app for ever. Now: at most three self-restarts in 30 minutes,
  counted in `~/.reviewglass/restarts.json`. Past that the stall log has a line, and the
  tray's tooltip and a notification say that the windows have stopped and how to start
  again.

**Not verified:** none of the seven on a release build.

## Session 14, 25.12.2026, the README's pictures show the app as it is now

**Why:** the README's picture is drawn, not captured (the glass excludes itself from
capture), and it still showed the old bars.

**What:**
- `docs/media/hero.html` draws the bar, the tab, the dock strip and the frame from the
  pages' own sizes, tokens and icons, checked against the UI harness's pictures
  (`76ecaa0`). `social-preview.png` carries the mark. GitHub takes that one by hand only,
  so its upload is the owner's.
- New: `drawer-diff.png`, the app's own Diff tab rendered with invented data by the same
  script, and shown in the README (`eb6d67f`).
- The README no longer says what P7 made untrue: the build makes no MSI, the installer
  creates Stop ReviewGlass, and the drawer has no window of its own.

## Session 14, 25.12.2026, Sessions and Settings finished

**Why:** the first pass gave every window one look. These two tabs still had tables that
shifted as figures arrived, and a page of settings with no way around it.

**Sessions** (`d0c3437`):
- Fixed columns, so no title and no figure moves another. A row has two lines; a cut
  title is told in full by a tooltip.
- The whole row is the target. "All sessions" is a row of its own.
- A share says whether it is of cost or of tokens. A high quota has an icon beside it,
  not colour alone. A reset more than a day away is told in days.
- The dock's strip and the tab take their figures' wording from one module
  (`src/lib/panel/quota.ts`).

**Settings** (`6d6a508`):
- Sections in this order: Claude Code, Start with Windows, Glass (with its shortcut),
  Quota alerts, Explain, Measurements (folded), About (with the mark). A row of names at
  the top jumps to each and stays in sight.
- The Claude Code connection is said in words: connected, partly, not connected, or held
  back by the user's own settings.
- The dock keeps its "RG": the mark did not read there while the glass is off.

**Menus** (`c3ad637`) say what the buttons say: Still, Follow, Open the drawer, Hide the
glass.

**The harness** (`875cd09`) now renders both tabs in every state. It also checks that the
diff's yellow rows are exactly the fixture's latest lines, in Hunks, File and New, and that
an event moves no field, as it already did for buttons.

**Not verified:** not seen by the owner, not seen in the app.

## Session 14, 25.12.2026, one look for every window, and a harness that shows it

**Why:** each window had its own colours, sizes and symbols, the bars were dark whatever
the Windows theme, and several texts were hard to read in a tool made for reading.
Nobody could see a page's every state without the running app.

**The harness** (`36c3a90`, `fee3eb1`): `scripts/ui-harness/` serves the built pages with
Tauri's calls answered by a mock, and headless Edge draws each state in light and dark at
100 % and 150 %. An audit measures what is painted: text size, contrast, hit targets,
names, clipping, the keyboard, movement that never ends. It is not in the bundle, and it
reports without failing a build.

**What it found, and what changed:**

| Where | Before | Now | Commit |
|---|---|---|---|
| All windows | their own colours and sizes | `theme.css`: light and dark tokens, no text under 13 px, a focus ring, line icons | `5135d49` |
| Bar buttons | answered the pointer only | answer the keyboard too | `5135d49` |
| Diff | line numbers 2.1-3.8:1; the lit view button 2.6:1 in dark | readable; the header and the colour key stay while the code scrolls; empty states named | `cf363e7` |
| Dock at 150 % | the drawer and quit buttons outside the window | inside; no figure moves what is beside it; "60 min" is an hour | `3a9b070` |
| Dock and diff window at 200 % | the quit and close buttons could fall outside | inside: the paddings give way first | `fc55fa8` |
| Glass's bar | a lock or a column reading wrapped it and changed the picture's height | one row at 900 px; the pane's name has a place of its own | `a2df322` |
| Glass's tab | buttons 20 px high | 27 px | `a2df322` |
| Halo | breathed all day; 2.3:1 on white | stands still, with a dark line beside the orange | `c6e2749` |
| Frame | yellow alone, 1.5:1 on white | a dark line beside it | `c6e2749` |
| Tray | named Ctrl+Alt+G and Ctrl+Alt+L whatever was set | the shortcuts as configured, read at the start | `c21ca43` |

The colours' meanings in the diff are unchanged (yellow, green, red, 23.11.2026).

**Decision:** `adr.rg.044`, built as a proposal and accepted by the owner on 26.12.2026. Two things look
different at once: the bars follow the light or dark theme, and the halo stands still.

**Not verified:** the harness cannot show the real windows: placement, transparency,
click-through and WebView2's own drawing need the release build.

## Session 14, 25-26.12.2026, days of uptime

**Why:** a tool in daily use runs for days, through crashes, sleep and unplugged screens.
Until now each of these could leave a window dead or out of reach until the next start.

- **A page whose web process died is loaded again** (`520af77`). wry handles this on macOS
  only, so on Windows a crashed page stayed a blank window. A dead page, or one hung for
  10 s, is reloaded, at most three times a minute. A lost browser process closes every
  webview, so the app restarts itself (the budget is in the review entry above). A still
  keeps its picture through a reload. Each step is a `webview` line in the stall log.
- **A capture starts off the main thread** (`e0f7b5f`). The start held the main thread for
  80-100 ms each time the glass was switched on or changed monitor, and without end if the
  graphics driver hung. It has a thread of its own now. One that does not answer in 5 s is
  said on the glass and in the stall log.
- **A mistyped setting costs that setting** (`1a9d572`). One value of the wrong type used
  to reset every setting. The names of the fields dropped go to the stall log, never their
  values.
- **The windows stay reachable when the screens change** (`28fc4ae`): a monitor unplugged,
  a new resolution or scaling, a moved taskbar. Once the screens have been quiet for 0.9 s
  the dock takes its corner. The glass and a free diff window move only if the user's place
  cannot be reached, to the nearest place where they are whole, never resized. That place
  is not stored, so when the monitor comes back, so do they.
- **The dock and the diff window grow with the scaling** (`b906cc9`). Their sizes were
  physical pixels, so at 200 % the buttons were half the size to the eye. Sizes are logical
  now. At 100 % every number is what it was. Elsewhere a drawer size stored before this
  opens larger, never larger than fits.
- **Two unbounded reads have caps** (`dba4a4b`): a tracked file's diff over 512 KB is named
  "too large" with its size and line counts, and a locked session window's column is
  looked for among 60 elements at most.

**Decisions:** `adr.rg.041` and `adr.rg.042`, built as proposals and accepted by the owner on
26.12.2026.

**Measured:** the rules and the geometry (100, 125, 150 and 200 %) by unit tests.

**Not verified:** no web process was killed, no screen changed and no scaling set on a
running app, and the capture's start was not timed on a release build.

## Session 14, 25.12.2026, the session reads: nothing old, nothing twice

**Why:** every status line record ever written stayed in `~/.reviewglass/spool/sessions`,
and the usage loop opened and parsed each one every two seconds. Every live transcript's
last 256 KB was read as often, changed or not.

**What:**
- The reader skips a record whose file was last written more than ten minutes ago, by the
  time in the directory listing (`640427b`).
- The status line collector removes records older than a day, after its line is out, at
  most 50 a run. Both collectors remove the half-written files a killed run leaves.
- What a transcript's tail said is kept by path, time and length, so an unchanged one
  costs one metadata call (`04c1a93`).

**Measured** (release profile without LTO, a temporary spool with 500 old records, 5 live
ones and 5 live 1 MB transcripts; median of 30 passes):

| | Before | After `640427b` | After `04c1a93` |
|---|---|---|---|
| One pass | 19-22 ms | 1.6-1.7 ms | 0.7-1.1 ms |
| The first pass, files not yet opened | 1360-1440 ms | 30-32 ms | |

The prune adds 0.06-0.07 ms to a status line with 20 records, and 4.5-5.4 ms to the first
run on 500 old ones.

**Left as it is:** every pass still lists all the folders under `~/.claude/projects`: 626
on the owner's machine, 24-27 ms of a 37-49 ms pass, about 2 % of a core. The proposed
fix, a directory watch with a slow full scan as the safety net, needs a live check.

## Session 14, 25.12.2026, an audit for hangs, leaks and slow growth

**Why:** the hang of 23.11.2026 was unexplained, and an app in daily use cannot have one.
The code was read for what could stop the main thread, grow, or lose a window.

**Found and fixed:**
- **The Diff tab could freeze every window** (`33bc731`). The diff loop held the list's
  locks while it ran git, five processes a path, and at the start a path for every file
  edited in the last hour. The tab's two commands waited for those locks on the main
  thread. Measured under that night's load: 20 git calls took 14.6 s, about 3.6 s a path.
  - Now no lock is held across git, and both commands run off the main thread.
  - A git call has 30 s. Git takes no `index.lock` (`GIT_OPTIONAL_LOCKS=0`) and starts no
    file-system monitor.
  - A session's uncommitted changes are diffed again only when something changed.
  - Two cuts inside a letter such as "ä" that would have ended the app are gone.
- **The arrow keys' lock was held while the Claude app was read** (`b8e498a`), the shape of
  the hang of 8.10.2026.
- **A restarted Claude app could go unrecognised** (`e50f1e2`): Windows reuses process ids,
  and a remembered answer stood for ever. It stands for 30 s now.
- **A start could poll at the full rate behind a hidden glass** (`24ea9ba`; the stall log
  of 23.11.2026 shows 1370 polls a minute). Every start begins hidden before any page can
  ask.
- **Two saves at once could reset every setting** (`24ea9ba`): they shared a temporary
  file. Saves are one at a time, and one that changes nothing writes nothing.
- **A capture that ended stayed ended** (`1fcc0c9`): the glass kept its last picture or
  stayed black. It is started again, every 2 s at most, and stopping one waits a second at
  most.
- **Alt+F4 destroyed the glass or the dock** until a restart (`53c53e7`). It hides the
  glass and closes an open drawer now.

**The hang of 23.11.2026:** the defect in the diff loop is certain and fixed. That it
caused that hang is the audit engineer's inference, about 60 % confident by their own
estimate. It is not proven. If the app hangs again, the stall log's `hang` lines are still
the first thing to read.

**Not verified:** not run on a release build.

## Session 14, 25.12.2026, the housekeeping list of 4.10.2026

Five things the owner had put aside for later:

- **The Follow recorder is gone** (`16d65dc`): the measure module, its commands, its state
  fields, its place in Settings and its analysis script. It was tooling for one
  measurement (17.9.2026). The stall log, the structure recorder and the two recordings
  the tracker's tests replay stay. A config that still carries its switch loads with its
  other settings intact.
- **A still stays the same still** (`48e4438`, `adr.rg.040`). Pressing Still on the dock
  for a still that was switched off replaced the captured picture with whatever was in
  that place now. It brings the captured one back, as the RG mark and the shortcut always
  did. The button's tooltip says which it will do. Two engine tests.
- **`claude -p` has a name** (`18f14c0`, `adr.rg.003` amended). It was "unknown" with blank
  figures and a promise that they would come. It is a surface of its own, shown as
  "claude -p", with a line saying why its figures are blank and where its edits are. It
  never feeds the gauge; a test pins that.
- **A session popped out in front of the locked pane releases the lock** (`3cf2c9e`,
  `adr.rg.033` amended). The Claude app's own windows were left out by process id, so the
  glass read the popped-out window under the hidden pane's name. The app's other windows
  are not looked at for 500 ms after a lock. Not measured on a real popped-out window:
  none was open. If one turns out to be owned or without a caption, the old behaviour
  stays.
- **An empty quota gauge says what to do** (`d0c9333`), in three cases that used to share
  advice: the status line is not set up (a button to Settings), no CLI session is running,
  or one is running and has not reported yet. No figure is shown that was not reported.

**Measured:** fmt, clippy and `pnpm check` clean at `d0c9333`, 200 tests on that branch.
None of the five seen on a release build.

## Session 14, 25.12.2026, Start with Windows (adr.rg.039)

**Why:** a companion used daily should be there after sign-in, and the owner decided on
25.12.2026 that it may be, by the user's own switch.

**What** (`f25ee7f`, `src-tauri/src/autostart.rs`, Settings > Start with Windows):
- Off by default. On, it is one value, `ReviewGlass`, in the user's Run key: the running
  exe's path and `--autostart`. The registry is the truth; nothing is copied to
  `config.json`.
- Settings names each state: off, on, on for another copy (its path, whether it is still
  there, and Use this copy), and on but switched off in Windows' own Startup apps, which
  ReviewGlass reads and never overrides.
- An upgrade keeps the choice. Tauri's uninstaller deletes the value, also when an
  installer uninstalls an older version first, so `--remove-integration` leaves
  `~/.reviewglass/autostart-restore.json` and `--restore-integration` puts the value back
  within the hour.

**Measured:** 205 tests on that branch, 11 of them new, on a fake key; no test touches the
real registry. The section's states rendered in headless Edge.

**Not verified:** a real sign-in, and the installer.

## Session 14, 25.12.2026, the product's own mark (adr.rg.043)

**Why:** the app, the tray, the taskbar and the installer carried the framework's logo.

**What** (`e186109`):
- The mark is the product drawn: a page of small text, and the amber-framed glass over it
  reading two lines large, with the glass's tab. It is an original drawing.
- A second, simpler drawing serves 16-32 px, where the page would be noise.
- The NSIS installer has its own sidebar and header pictures.
- `docs/media/logo/` holds the two SVGs, two variants that were not chosen, and
  `make-icons.py`, which makes every file from them.

**Checked:** `icon.ico` holds 16, 24, 32, 48, 64 and 256 px, with 32 px first because Tauri
takes the first entry as the window and tray icon. Every size was viewed on a light and a
dark ground.

**Not verified:** in the taskbar, the tray and the installer on a real Windows.

## Session 14, 26.12.2026, the checks

**The gates on the merged tree** (`cargo fmt`, clippy `-D warnings`, `cargo test`,
`pnpm check`):

All pass on the final tree (`db8c631` plus the version and the docs), run once after the
last merge:
- `cargo fmt --check`: clean.
- clippy `--all-targets -D warnings`: clean.
- `cargo test`: 266 passed (252 library, 4 hook, 10 statusline), 7 ignored.
- `pnpm check`: 203 files, 0 errors, 0 warnings.
- `pnpm tauri build`: `reviewglass.exe` and `ReviewGlass_0.2.0_x64-setup.exe` (2 477 837
  bytes). The exe's and the installer's embedded icon, extracted, is the small mark.

The gates also ran on the merged tree after each group of merges; one run failed (the
`is_still` seam, in LESSONS) and was fixed before the next merge.

### Live checks on the release build (26.12.2026)

The 0.2.0 build of the session's branch, launched through `Start-Process` from a plain
PowerShell (so it saw the real registry and AppData), with WebView2's remote debugging
on; read over CDP, `GetWindowRect`, the registry and `stall.log`. The owner was away, on
his leave of the evening before. Windows was in its light theme at 100 % scaling, one
monitor. The owner's own state (glass off, Follow, drawer tab) was put back afterwards.

**Observed working:**
- **Start:** `start build=0.2.0`, `webview watching=4 of=4`; the dock alone at its corner,
  470x44; glass, halo and finder hidden; `config: loaded` with the owner's existing file;
  `panic.log` did not grow in the whole run.
- **The look, in the real webview** (CDP page captures, light theme): the dock strip, the
  drawer's Diff tab, Settings and the glass's bar render as the harness shows them; the
  bar is one row at the owner's glass width (1536 px).
- **Live diff:** a file written by this Desktop session appeared in the Diff tab under
  "Agents' own files" with all 32 lines as the latest edit.
- **Settings > Claude Code:** "Connected" on the owner's existing connection; nothing in
  `settings.json` was touched.
- **Start with Windows, against the real registry:** off at first (no value); the toggle
  wrote `"<exe>" --autostart` to `HKCU\...\Run` and the section said "On. Windows starts
  this ReviewGlass, <path>"; off removed the value. Left off.
- **Glass:** Follow showed the screen at 200 % (canvas 1530x647, mean brightness 227);
  Still held the picture; switched off and Still pressed again on the dock, the same
  picture came back (the same hash).
- **A dead page comes back** (adr.rg.042): one of the app's render processes ended by
  hand; `stall.log`: `webview page=glass kind=1 reason=3 ... -> reloading`; the glass page
  returned with the same still, the same zoom, and the drawer still open.
- **A lost browser process restarts the app:** the app's WebView2 browser process ended
  by hand after about two minutes; `restarting ReviewGlass (1 of 3)`, one new process two
  seconds later, the dock in its corner, the glass hidden; `restarts.json` recorded it
  (removed after the test).
- **Single instance:** a second launch with `--autostart` left one process.
- **Quit:** `app_quit` ended the process at once; no panic line.
- **Idle cost, glass hidden, drawer closed:** 13.5 ms of CPU a second over 30 s across
  the app and its web processes (with the debugging port on); the core's working set
  35 MB. Most of it is the scan of every folder under `~/.claude/projects` (in `next`).

**Not observed, and why:**
- The tray icon, taskbar button and Start Menu as pixels (no capture path from here; the
  embedded icons were extracted from the exe instead).
- A sign-out and sign-in with Start with Windows on (it would have ended this session).
- The "another copy" and "switched off in Windows" states of Start with Windows (a write
  from the agent's shell goes to a private copy of the registry).
- A pane lock by a click, a popped-out session in front (adr.rg.033's amendment), the
  arrow keys, Alt+F4, and the menus' new wording: they need the mouse and keyboard on
  the Claude app.
- A monitor unplugged, a resolution or scaling change (adr.rg.041): one fixed monitor.
- The dark theme in the real webview (Windows was light; the harness covers dark).
- The installer run: P7 step 5, on a clean Windows.
- `claude -p` and a terminal `claude` session (no CLI session was started tonight), so
  the collector's prune of the five old spool records has not been seen either.

### Landing (26.12.2026)

- **main** is `5a6cb96`: the session's branch fast-forwarded onto it, not rebased or
  squashed, so the hashes cited above are the ones on main. CI on windows-latest passed on
  the same commit first (PR #43, 5 min 50 s).
- **Atlas:** the model carries 44 decisions (Atlas #815, worker `d4124916`), `docs/adr/` is
  rendered from it, the spec is artifact `REVIEWGLASS-SPEC` version 6 (98 295 bytes, the
  repository copy's size), and the status is put.
- **v0.2.0:** the tag on `5a6cb96` ran the release workflow and made a DRAFT release:
  `ReviewGlass_0.2.0_x64-setup.exe` (2 484 516 bytes, SHA-256 `1d5fc68e...1a49`, checked
  by download), `SHA256SUMS.txt`, `winget-manifests-0.2.0.zip`. Not published; the
  installer has not been run. The v0.1.0 draft is still there, unpublished.
- **The shortcut's exe** is rebuilt from main `5a6cb96`: two warm launches read over CDP
  (build `0.2.0 5a6cb96`, config loaded, 4 of 4 webviews watched), then started through
  the Desktop shortcut by Explorer and left running. Start with Windows is off: the
  owner's switch.

## Between sessions, 23.12.2026, SvelteKit 3 and Tauri 2.13: the ten open advisories

**Why:** ten Dependabot alerts were left on 23.11.2026: nine waited for SvelteKit 3 and
one, `glib`, for Tauri.

**What:**
- `@sveltejs/kit` 3.7.0 with adapter-static 4.0.2 and cookie (npm) 2.0.2; the `cookie`
  crate 0.18.3 for a newer advisory, GHSA-8wcq-xq25-7fhm (#41, `940121c`). The
  configuration moved from `svelte.config.js` into `vite.config.js`.
- Tauri 2.13.1, wry 0.58.2 and tao 0.38.0, so the lock has glib 0.22.11 and none below
  0.20 (#42, `c702b39`).

**Measured:** the gates pass, 194 tests, 5 ignored; `Cargo.lock` went from 531 to 479
packages.

**Not checked for this entry:** the alert list on GitHub itself.

## Session 13, 23.11.2026, Dependabot: 24 alerts, none in what ships, 14 closed by patch bumps

**Why now:** P7 ships the app to other machines, and GitHub listed 24 open Dependabot
alerts on `main` (6 high, 11 moderate, 7 low).

**What ships, and how it was checked:**
- **Rust:** the exe and the two collectors are built from `src-tauri/Cargo.lock`. The
  one Rust alert is `glib`. `cargo tree -i glib --target x86_64-pc-windows-msvc` prints
  nothing: glib comes in through gtk, which Tauri uses on Linux only.
- **Frontend:** what ships is what Vite writes to `build/`. Everything else in
  `pnpm-lock.yaml` is tooling.
  - SvelteKit's client imports devalue for server data. With `ssr = false` and no
    server load, that path is dropped from the bundle.
  - The bundle was searched before and after the bump. It contains none of devalue's
    error strings (`Invalid input`, `Invalid circular reference`), no `__data.json`, no
    cookie code (`samesite`) and no form-action code (`x-sveltekit-action`).
- **Tooling:** Vite's dev server runs only under `pnpm tauri dev`; the release build
  serves `build/` itself.

**Bumped:** all of these are inside the existing majors. `package.json` minimums were
raised to the patched versions.
- `@sveltejs/kit` 2.70.3 → 2.70.4
- `@sveltejs/adapter-static` 3.0.10 → 3.0.11
- `vite` 8.3.0 → 8.3.8
- `devalue` 5.9.2 → 5.9.4 (transitive)
- `source-map-js` 1.2.1 → 1.2.4 (transitive, through postcss)

`build/` went from 282 094 to 282 305 bytes.

| # | Package | Sev. | Advisory | Ships? | Fix |
|---|---|---|---|---|---|
| 27 | glib (Rust) | mod | GHSA-wrw7-89jp-8q8g iterator unsoundness | No: Linux-only (gtk) | Not fixed: needs glib 0.20, i.e. a Tauri/gtk-rs change upstream |
| 26, 4 | @sveltejs/kit | high | GHSA-3r8g-jcqq-3p5j remote `form` DoS | No: server-side, no remote functions | Not fixed: needs Kit 3.1.1 (major) |
| 25, 3 | @sveltejs/kit | mod | GHSA-6cf5-gc4q-fm3x `query.batch` collision | No: server-side | Not fixed: needs Kit 3.1.1 (major) |
| 24 | @sveltejs/kit | mod | GHSA-rqp5-r3wg-vg35 protocol-relative import in server route resolution | No: no server | **Fixed**: 2.70.4 |
| 22 | @sveltejs/adapter-static | mod | GHSA-jf9x-2fg2-hx4w prerendered paths as regex (Vercel config) | No: build-time | **Fixed**: 3.0.11 |
| 21, 2 | @sveltejs/kit | low | GHSA-pfhg-q3qv-9q6r redirect via `use:enhance` | No: no forms or `use:enhance` | Not fixed: needs Kit 3.0.0 (major) |
| 20, 1 | @sveltejs/kit | low | GHSA-27mw-82g8-phjj cache-control XSS in prerendered page | No: server response headers | Not fixed: needs Kit 3.0.0 (major) |
| 19 | vite | low | GHSA-9jrq-w75r-8gcw custom middleware cross-origin | No: dev server | **Fixed**: 8.3.8 |
| 18 | vite | mod | GHSA-rq7h-c2jc-7f22 `server.fs.allow` bypass (non-Windows) | No: dev server | **Fixed**: 8.3.8 |
| 17 | vite | mod | GHSA-vfpm-58rq-9qcg `?vite-wasm-instance` reads 4 bytes | No: dev server | **Fixed**: 8.3.8 |
| 16 | vite (launch-editor) | mod | GHSA-r825-w8mm-5pxw editor flag injection | No: dev server | **Fixed**: 8.3.8 |
| 15 | vite (launch-editor) | high | GHSA-587h-7wmj-h5pm `existsSync` bypass on Windows | No: dev server | **Fixed**: 8.3.8 |
| 14 | vite (launch-editor) | mod | GHSA-698v-4r3x-3vcv `%` not escaped on Windows | No: dev server | **Fixed**: 8.3.8 |
| 13 | devalue | high | GHSA-r9w8-h9r3-54w4 ArrayBuffer reviver | No: not in `build/` | **Fixed**: 5.9.4 |
| 11 | devalue | high | GHSA-j22f-vq7h-c4qm shared memory in `stringify` | No: not in `build/` | **Fixed**: 5.9.4 |
| 10 | devalue | mod | GHSA-hx4r-w6wj-j8fg sparse-array CPU in `uneval` | No: not in `build/` | **Fixed**: 5.9.4 |
| 8 | devalue | low | GHSA-wf3x-273g-mvxv sparse-array allocation | No: not in `build/` | **Fixed**: 5.9.4 |
| 6 | devalue | mod | GHSA-4q55-j62x-fr9h `__proto__` key coercion | No: not in `build/` | **Fixed**: 5.9.4 |
| 12 | source-map-js | high | GHSA-68fv-2mgg-jv7q source-map section DoS | No: build tooling (postcss) | **Fixed**: 1.2.4 |
| 5 | cookie | low | GHSA-pxg6-pf52-xh8x out-of-range characters | No: Kit's server runtime | Not fixed: Kit 2 pins `^0.6.0`; 0.7 arrives with Kit 3 |

Numbers 1–4 are duplicates of 20, 21, 25 and 26: Dependabot reports `package.json` and
`pnpm-lock.yaml` separately.

**Ten alerts remain open, and none of them ships.**
- Nine need SvelteKit 3, a major version, so they wait for the owner's decision.
- The tenth is `glib`, which waits on Tauri.
- An override of `cookie` to 0.7 was not made. It would cross a 0.x minor (a breaking
  range) under Kit 2, for code that never runs here.

**Checks:** all pass. No Rust dependency changed.
- `cargo fmt`
- clippy `-D warnings`
- `cargo test`: 176 passed, 5 ignored
- `pnpm check`: 203 files, 0 errors

## Session 13, 23.11.2026, the first release workflow run: v0.1.0 as a draft

**The owner's go-ahead:** tag `v0.1.0`, on `a71cab6`, pushed.

**The run** (release workflow, run 45225298946, windows-latest) succeeded at every step:
- the tag against the version;
- `pnpm check`, fmt, clippy and tests;
- the installer build;
- the checksum and the manifests;
- `winget validate` ("Manifest validation succeeded" in the log, not only the step's
  status, since the step may fail without failing the run);
- the draft release.

**The draft "ReviewGlass 0.1.0"** carries:
- `ReviewGlass_0.1.0_x64-setup.exe` (2 306 546 bytes);
- `SHA256SUMS.txt`;
- `winget-manifests-0.1.0.zip` (the three manifests).

**Checked by download:**
- `sha256sum -c` passes (`65be5887…195d`).
- The installer lists `reviewglass.exe` and both collectors.
- The zip holds the version, installer and locale manifests.

**Still to do:**
- The draft is not published.
- The installer has not been run: P7 step 5, on a clean Windows.
- Publishing is the owner's, preferably after step 5.

## Session 13, 23.11.2026, P7 step 4: the release workflow and winget's manifests

**Built:**
- `.github/workflows/release.yml` runs on a `v*` tag, on windows-latest:
  - the tag must be the version every manifest carries (`check-version.mjs`);
  - the same gates as CI;
  - `pnpm tauri build`;
  - the installer's SHA-256 into `SHA256SUMS.txt`;
  - winget's manifests, zipped and validated with `winget validate`;
  - a draft release with the installer, the checksum and the manifests attached, and
    notes covering install, upgrade, SmartScreen, uninstall and the checksum.
  - Nothing is published until the owner publishes the draft.
- `scripts/winget-manifest.mjs` makes winget's three files (version, installer,
  defaultLocale; schema 1.6.0) for `SunriseSoftware.ReviewGlass`: nullsoft, user scope,
  silent and interactive, the installer URL of the published release.
  - Submitting them to microsoft/winget-pkgs is the owner's step (P8).
- README: "Installing" (the installer, Connect, upgrade, uninstall) and "Building from
  source" (Connect from a source build; by hand as before; how a release is made).

**Checked:**
- The manifests made from the real `ReviewGlass_0.1.0_x64-setup.exe` passed
  `winget validate` locally ("Manifest validation succeeded"), and a bad version is
  refused.
- The workflow's YAML parses.
- The release notes step, run locally with the workflow's variables, renders as
  intended.

**Not yet run:** the workflow itself, because no tag has been pushed. The first run
makes a draft only.

## Session 13, 23.11.2026, P7 step 3: the NSIS installer

**Found in Tauri's own template.** Two of the step's needs were already met:
- The installer installs the crate's other binaries, both collectors, beside the app,
  and removes them on uninstall.
- It gives the Start Menu shortcut the app's identifier as its AppUserModelID. The
  notification plugin uses that identifier whenever the app runs from outside
  `target
elease`, so the toast identity comes with installing.

**Added** (`a1bf826`), in `src-tauri/windows/hooks.nsh` (`installerHooks`):
- After install:
  - the Start Menu entry Stop ReviewGlass (`taskkill /IM reviewglass.exe /F /T`);
  - `reviewglass.exe --restore-integration`.
- Before uninstall, unless the uninstaller runs with `/UPDATE`:
  `reviewglass.exe --remove-integration`.
- After uninstall: the Stop entry removed.

**An upgrade keeps its connection.** Tauri's installer offers to uninstall an older
version before installing the new one, without `/UPDATE`. That would have disconnected
the integration in the middle of an upgrade. Now:
- A connected ReviewGlass's `--remove-integration` first leaves
  `~/.reviewglass/reconnect.json`.
- The new installer's `--restore-integration` connects again within the hour, with the
  user's choice for their own status line.
- A real uninstall leaves nothing connected, and a first install connects only on
  Connect.
- A test covers the upgrade, a late reinstall and a first install against a temporary
  folder (198 tests in all).

**Atlas:** `adr.rg.038` amended (PR #730, `47908b0`; worker `25ab2517`) and rendered.

**Bundle targets:** NSIS only; the MSI is dropped.

**Checked:**
- `ReviewGlass_0.1.0_x64-setup.exe`, 2.3 MB, lists `reviewglass.exe` and both collectors
  (7-Zip).
- The generated `installer.nsi` includes the hooks, and makensis compiled them.

**Not yet done:** install, upgrade and uninstall have not been run. They wait for a clean
Windows (step 5), since installing on the owner's machine would replace the hand-made
Start Menu shortcut "ReviewGlass", which points at the build directory.

The shortcut's exe is `a1bf826`, started through Explorer, responding.

## Session 13, 23.11.2026, P7 step 2: the Claude Code integration in Settings (adr.rg.038)

**Built** (`56fe06f`):

*`src-tauri/src/integration.rs` and Settings > Claude Code*, now the Settings tab's first
section:
- The section shows the state: ReviewGlass's status line or the user's own, the
  after-edit hook, and the two collectors in `~/.reviewglass/bin` (current, older or
  missing).
- It warns about an unreadable settings file, `disableAllHooks` and
  `allowManagedHooksOnly`.
- Connect first lists what it will do. Then it:
  - copies the collectors from beside the app into `~/.reviewglass/bin`;
  - keeps the settings as `settings.json.bak-reviewglass`;
  - adds the two entries with an atomic write that keeps every other key, in its order
    (`serde_json` `preserve_order`).
- A status line of the user's own is chained or replaced. Either way it is remembered in
  `~/.reviewglass/integration.json` and comes back on Disconnect.
- Disconnect removes exactly ReviewGlass's entries.

*`src-tauri/src/bin/statusline.rs`: chaining.* The user's own command runs with the same
payload, through the shell Claude Code would use (Git Bash if installed, else
PowerShell), with no console window. Its output is the line. ReviewGlass's own line
stands in when the command fails, prints nothing, or takes more than 1.5 s.

*At start (`lib.rs`):*
- An installed collector that differs from the app's is replaced. It is renamed aside
  first, so a running copy is no obstacle.
- On the first start with no integration, the drawer opens on Settings, once.
  `config.integration.offered` records that it happened.

*`main.rs`:* `--remove-integration`, the uninstaller's call, runs before Tauri. It
disconnects, removes the collectors and always exits 0.

**Tested** (197 tests; clippy and svelte-check clean):
- 14 integration tests:
  - every settings shape the contract names: absent, empty, BOM, junk, the owner's
    hand-made configuration (recognised, not doubled), key order, the user's status
    line chained or replaced and restored, the user's hooks untouched, our hook taken
    out of a shared group, a hooks key of the wrong shape;
  - the file work end to end in a temporary folder: backup, record, a collector
    upgrade, the uninstaller's disconnect restoring the original file byte for byte.
- 3 collector tests through a real shell: output, failure and silence, the timeout.
- The file work takes its paths as a parameter, so no test touches the user's own
  files.

**Seen on the owner's machine** (release `56fe06f`, started through Explorer):
- The start-up pass replaced both collectors in `~/.reviewglass/bin` with the build's;
  the SHA-256 now matches.
- `settings.json` was untouched (last written 21.10.2026). No backup and no record were
  made, because nothing had to change.
- `integration.offered` became true, and the drawer stayed on its tab: the hand-made
  configuration was recognised as connected.
- The section itself is not yet seen by the owner.

**Also:** the Dependabot session's patch bumps (`c6093ef`) landed first. This step was
rebased onto them and re-checked.

## Session 13, 23.11.2026, P7 begins: two decisions, one version, an About

**The owner's go-ahead** for the P7 plan.

**Two decisions into the Atlas model first**, then rendered to `docs/adr/`:
- `adr.rg.037`: updates come from GitHub Releases and winget; the app never asks the
  network for a version.
- `adr.rg.038`: the Claude Code integration is a visible step in Settings > Claude Code,
  with an undo. The installer places files only, and the uninstaller runs
  `reviewglass.exe --remove-integration`.
- Atlas PR #729 (`f23b282`); worker `d3b075dd`.
- The first CI run failed on a stale embedded model. It passed after
  `pnpm --filter @atlas/mcp-worker bundle`.

**Step 1, one version and an About** (`aeb45c6`):
- `scripts/check-version.mjs` runs first in `pnpm check`, so CI runs it too. It fails
  when `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` disagree, naming
  each.
- `pnpm version:set <v>` sets all three manifests.
- Settings > About shows the version and build, and a button that opens the releases
  page through ShellExecute. The address is a constant in `about.rs`, never taken from
  input.
- Tested:
  - The check passes at 0.1.0.
  - It fails with every manifest named when `package.json` alone says 0.1.1.
  - Set mode at the same version changes nothing.
- 176 tests, two of them new; clippy and svelte-check clean.
- The shortcut's exe is `aeb45c6`, started through Explorer, responding. The About has
  not been seen by the owner yet.

## Session 13, 23.11.2026, spec v0.5

**The owner's call:** spec v0.5 next. The repository copy and the Atlas artifact
`REVIEWGLASS-SPEC` change together.

**Before:** they matched at v0.4 (Atlas version 4, 74 394 bytes, the repository copy's
size).

**What v0.5 brings in** (`docs/REVIEWGLASS-SPEC.md`, 85 481 bytes):
- The header: status, decisions `adr.rg.001`-`036`, the name kept.
- A "What changed from v0.4" list of nine.
- 2.1: distribution through GitHub Releases and winget, no update fetched by the app.
- 3, the decision table:
  - D4 resolved: the name is kept, and Claude is named in what the tool is for, never in
    its name.
  - A new D10: how updates arrive (the owner's decision of the same day). It enters the
    Atlas model as an ADR when P7 starts.
- 6.1: the diff window's line in the topology, and a paragraph on what runs.
- 6.3, the module contracts:
  - the stall log's hang lines (`capture-engine`)
  - `adr.rg.033`, `035` and `036` (`glass-window`), with `033` and `036` also in
    `finder-window`
  - the diff window by `adr.rg.034` and the Diff view's colours (`panel-window`)
  - the new settings (`config-store`)
  - collectors replaced on upgrade, the Stop entry and a visible first-run settings step
    (`installer-integration`)
- 7: P9 "started", with the owner's report of 11.11.2026; P7's exit criteria; P8 no
  longer waits on the name.
- 8:
  - 8.1: the MSI build's WiX validation shows as an "installation" in the Application
    log.
  - 8.2: rewritten to D10.
  - 8.3: SignPath Foundation first.
  - 8.4: no update check.
- 9: six risks, each of which fired, and the shared name.
- 10: the current phase and how a hang is read.

**Atlas:** `REVIEWGLASS-SPEC` version 5 (`art_e881479f57a6419a`, shared), 85 481 bytes as
Atlas lists it, the repository copy's size; version 4 stays as the previous one. Only
the byte count was compared: Atlas lists no hash.

**Also changed:** CLAUDE.md's handover list and roadmap notes; BUILD_INFO drops the
spec item.

## Session 13, 23.11.2026, closing: a hang leaves a line, and a way out

**The owner's go-ahead** for both follow-ups of the hang below.

**The stall log sees a hang whatever is on screen (`src-tauri/src/stall.rs`):**
- The main-thread probe runs while the glass is hidden too:
  - shown: every 100 ms, writing answers over 100 ms, as before
  - hidden: every 2 s, writing only answers over 1 s, with `glass=hidden`
- A probe unanswered for 10 s is a hang. The probe stays with it instead of posting more
  closures to a thread that runs none of them, and writes three kinds of line:
  - when it starts: `main ms=>10000 hang cmd=<name> cmd_ms=<n>`
  - every minute while it lasts: `still hung ms=…`
  - when it ends: `recovered after_ms=…`
- `cmd` names the timed command running on the main thread, or `none`. The timed
  commands are `glass_frame`, `panel_diffs` and `panel_file_view`.
- Two new tests; 174 in all. clippy and fmt clean.
- The hang path itself was not exercised on the release: there is no safe way to make
  the owner's app hang on purpose.

**Stop ReviewGlass:**
- A Start Menu entry, made by hand in the owner's profile: `taskkill /IM reviewglass.exe
  /F /T`, ending the app and its web views, which are its children.
- Used once, from Explorer, on the running 1944bf0. Four seconds later all 10 processes
  were still counted. When the new build was launched 10 s later, every ReviewGlass
  process was new (17:12:36): the app and 9 web views, none left of the old.
- The installer is to create the entry (P7). README says where it is.

**Lesson** (LESSONS.md, CLAUDE.md): a watchdog that sleeps when nothing is shown cannot
see a hang then.

The shortcut's exe is 04d97f8, started through Explorer, responding.

## Session 13, 23.11.2026, last: a hang that did not come back, and what runs

**The owner's report:** ReviewGlass froze and could not be got off the screen. Windows'
problem reporting froze too. The owner also asked for a plain list of the processes
that belong to ReviewGlass, since many other programs run beside it.

**Read after the fact:**
- The Application log: Application Hang 1002 and Windows Error Reporting 1001
  (AppHangB1, `reviewglass.exe` 0.1.0.0) at 16:54:28. Windows had closed the
  instance started at 16:49, the build 1944bf0.
- When this session looked, nothing of ReviewGlass was left: no `reviewglass.exe`, no
  web view with its identifier, no `WerFault.exe`.
- `panic.log` untouched since 11.11, so it was not a panic.
- `stall.log` had its `start` line at 16:49:15, written at the end of `setup`, so that
  launch was the primary instance. Nothing came after it. The main-thread probe runs
  only while the glass is shown, so a hang with the glass hidden leaves no line.
- No archived report: the hang's WER folder was not kept.
- The MsiInstaller "installed ReviewGlass" events at 16:37:35 are the WiX validation run
  during `pnpm tauri build`. No product is installed, and both shortcuts point at the
  build directory.

**Tried to reproduce, with the owner's leave:**
- The release (1944bf0) was started with WebView2's debug port. A watchdog
  (`IsHungAppWindow` on each of its windows, CDP `Runtime.evaluate` on each page, every
  2 s) would have written thread states and a minidump, then stopped the app after 20 s
  hung.
- The owner used it as before, from 16:57 to 17:03: no hang, every window and page
  responding.
- Restarted through the shortcut without the port: one `reviewglass.exe` and 9 web
  views, none orphaned.

**Cause: unknown.** Since the legend change touched only the page and a page's loop
cannot hang the host's window loop, a Rust-side hang is the likelier kind (cf. the
8.10.2026 lock). That is a guess until a hang leaves a trace.

**Changed:** README has "What runs on your machine": each process, how to tell
ReviewGlass's web views from other apps', and a one-line command that stops ReviewGlass
and nothing else.

## Session 13, 23.11.2026, later still: the Diff view's legend, one meaning per colour

**The owner's wish** (11.11.2026, on the list since): clearer legends of new, changed and
older code. Its wording survives only as that list line, so the view was read for what
it left unsaid.

**What was wrong:**
- In the hunk view a changed line is a pair. diff2html drew its removed half in its own
  yellow "change" colour (`#fdf2d0`; brown-yellow in the dark theme). That sat beside
  ReviewGlass's yellow, which means "the latest edit", so old code and the newest looked
  alike.
- The legend named only the latest edit and the earlier green rows. The red removed rows,
  the File view's red line where lines were cut, and the darker marks on the part of a
  line that changed went unexplained.
- The File view's green (`#e6ffec`) was not the hunk view's (`#dfd`).

**Changed (`src/lib/panel/Diff.svelte`):**
- One meaning per colour in every view:

  | Colour | Means |
  |---|---|
  | yellow | the latest edit |
  | green | added earlier, not committed |
  | red | removed |
  | darker shade | the part of a line that changed |

- diff2html's change colours are mapped to its own removed red and added green, in both
  themes. On a latest-edit row the changed part is a stronger yellow (`#ffd84d` light,
  `#7a6614` dark). The File view's added rows take the hunks' green.
- The legend is a row of keys. Each has a sample that is a row in miniature, with its
  `+` or `−` sign, so it does not rest on colour alone, plus a count and a tooltip:
  - latest edit (or "first edit seen")
  - added earlier
  - removed
  - lines removed here (the File view)
  - the part that changed
  - in the New view, that unchanged lines between are hidden
- The legend now shows whenever any of these is on screen, not only when the latest
  edit added lines.

**Measured** (the same harness, diff2html's real CSS, both schemes emulated):

| | Dark | Light |
|---|---|---|
| Rows | 9.02–14.71:1 | 14.71–17.22:1 |
| Removed row (red now) | 13.17:1 | 14.71:1 |
| Changed-part marks | 5.02:1 on a latest-edit row, about 7:1 on a removed row | over 10:1 |

`pnpm check` clean; no Rust changed (172 tests as at 1684daa). Not yet seen by the owner.

## Session 13, 23.11.2026, later: the Diff view readable in the dark theme

**The fault** (on the list since session 12): in Windows' dark theme the rendered hunks
were light text on light rows. diff2html drew its table in its light scheme, which gives
the code no text colour, so the drawer's `#ececec` fell on its light rows:
- the latest edit's highlighter, `#fff1a8`: 1.04:1
- added rows: 1.09:1
- deleted rows: 1.01:1

**Changed (`src/lib/panel/Diff.svelte`):**
- diff2html 3.4.56's own `colorScheme: auto`: the table follows the theme, and its dark
  ground is the drawer's `--bg`, so it does not sit on a darker slab.
- The highlighter rows take the theme's colours with a text colour of their own:
  - light: `#1b1b1b` on `#fff1a8`, as before
  - dark: `#f2f2f2` on `#4d4110`, the dark highlighter the whole-file and New views
    already used
- The legend's swatches are the rows' own colours in both themes. In the dark theme the
  "earlier" swatch is diff2html's dark added colour; before, it was its light `#dfd`.
- The hunk header (`@@ … @@`) opens the whole file, but it was diff2html's dim grey:
  - before: 3.3:1 in dark, about 2:1 in light
  - now: the drawer's muted grey, in both themes

**Measured:**
- Method: a harness with diff2html's real CSS and the same rules, its table made by
  diff2html with the same options. Opened in the built-in browser with the colour
  scheme emulated. Contrast was computed from the computed colours, with translucent
  grounds composited.
- Dark:

  | Row | Contrast |
  |---|---|
  | context | 14.71:1 |
  | added | 10.32:1 |
  | deleted (changed) | 10.40:1 |
  | latest edit | 9.02:1 |
  | hunk header | 5.46:1 |

- Light:

  | Row | Contrast |
  |---|---|
  | context | 17.22:1 |
  | added | 14.23:1 |
  | deleted | 15.41:1 |
  | latest edit | 15.09:1 |
  | hunk header | 5.17:1 |

- The light rows' colours are what they were; only the hunk header's text changed.
- `pnpm check` clean; cargo fmt, clippy and tests as before (no Rust changed).
- Observed by the owner the same day on the release build (main 1684daa) in Windows'
  dark theme: "the dark mode works well now".

## Session 13, 23.11.2026: the public face, a picture, and P7's update model

**The owner's wish:** someone opening a shared link to the repository should see at once
what ReviewGlass is. Claude Code's own zoom is modest, and a project that says "Claude"
up front gets noticed. The owner also asked whether to rename. The answer was no: the
name stays (adr.rg.008), and "for Claude Code" goes in the tagline, never in the name.
Using it in a description says what the tool works with; using it in a product name
would borrow a trademark.

**Changed on GitHub (by the owner's leave):**
- The description: "A magnifier and live-diff companion for Claude Code on Windows: read
  agent output at any size, see every session and your quota, watch each edit as it
  lands."
- Nine topics: claude-code, magnifier, accessibility, low-vision, ai-coding,
  developer-tools, tauri, windows, diff.

**The picture:**
- `docs/media/hero.html` is drawn, not captured. The glass excludes itself from capture
  (`WDA_EXCLUDEFROMCAPTURE`), which is why the owner photographed the screen.
- The layout follows that photograph of 23.11.2026: five Code panes, the first split
  between a new session and a waiting question, the glass locked here at 200 % with
  Column and Fit, its frame on the fourth pane, the dock in the corner, the tab under
  the glass.
- Every word is invented and in English. No real thread is shown.
- The glass's picture is a clone of the locked pane at twice the size, offset to the
  frame, so it shows exactly what the frame holds.
- `docs/media/render.ps1` renders it with headless Edge:
  - `reviewglass-hero.png`: 2400×1200, 249 kB, at the top of the README.
  - `social-preview.png`: 1280×640, 218 kB, with the name and the tagline.
- GitHub has no API for the social preview, so the owner uploads it by hand.

**The README** opens with one line naming Claude Code, the picture, and a note that the
picture is drawn and why.

**P7's update model, the owner's decision:**
- (1) GitHub Releases, with the installer run over the installed version.
- (2) A winget package.
- The app itself never fetches an update. An opt-in in-app check would be a second
  network path beside Explain and needs its own decision.
- It enters the Atlas model as an ADR when P7 starts. `BUILD_INFO.json` `next` lists
  what P7 needs besides.

**Not changed:** no code, so nothing to build; the spec follows with v0.5.

## Session 12, 15.11.2026: a dark-theme contrast fault in the Diff view on the list, docs only

**The owner's word**, given 15.11.2026 in the Sunrise Software site's session 12: the fault
the site's session 11 found (14.11.2026, round AE) is this repository's work and goes on
its list. The fix is its own work later.

**The fault:** in Windows' dark theme the latest edit's rows in the rendered hunks are
light text on the light highlighter, `#ececec` on `#fff1a8`. It was seen when the site's
mockup (adr.sws.021, `docs/mockups/reviewglass-mockup.py` in
`pkorrrhonen-cmd/sunrisesoftware-site`) drew ReviewGlass's own SvelteKit pages in Edge over
a staged Tauri core, and the site's picture was taken in the light theme for that reason.

**Read from main 2654ab4 (the CSS, not drawn):**
- `src/lib/panel/Diff.svelte`: `.rendered :global(tr.rg-fresh td ...)` sets `#fff1a8`
  whatever the theme. Its comment says diff2html's table is drawn in its light scheme.
- diff2html 3.4.56's light scheme gives the code no text colour, so it inherits the dark
  `--fg` (`#ececec`) of the drawer and the diff window.
- Contrast: 1.04:1 on the latest edit's rows. The same cause gives 1.09:1 on diff2html's
  added rows (`#dfd`) and 1.01:1 on its deleted rows (`#fee8e9`).
- In the dark theme the legend's swatch is the dark highlighter (`#4d4110`), beside rows
  in the light one.
- The whole-file and New views have a dark highlighter of their own and are not affected
  (8.55:1).

**Changed:** `docs/BUILD_INFO.json` `next` has the fault beside the Diff view's legends,
with what done means: every row of the rendered diff in the dark theme with a text colour
of its own at 4.5:1 or more (WCAG AA), the swatch the colour of the rows, the light theme
unchanged, both themes seen on the release build.

**Not changed:** no code; nothing to build.

## Session 11, 13.11.2026: the name is kept (adr.rg.008 accepted), docs only

**The owner's word**, given while the Sunrise Software site's page for ReviewGlass was written
(the site's copy round S, item S.1): the name ReviewGlass is kept and stays, and this
repository's record that the name is unresolved was old.

**Changed:**
- `adr.rg.008` in the Atlas model (Atlas #673): proposed to accepted, retitled "The name is
  ReviewGlass, kept by the owner's decision; the public release is no longer gated on it";
  `docs/adr/` rendered from the model with `scripts/adr-from-model.mjs`.
- README, CLAUDE.md and BUILD_INFO no longer say that P8 waits on the name; the name item
  left `next`.
- `docs/NAME-CLEARANCE.md` keeps the research of 4.10.2026 under an outcome line.
- **Not changed:** the spec. `docs/REVIEWGLASS-SPEC.md` is the copy of the Atlas artifact
  `REVIEWGLASS-SPEC` and the two change together or not at all, so its D4 and P8 rows follow
  with spec v0.5, which is already on the list.

**Checked:** `pnpm validate:models` OK and `pnpm review --system reviewglass` found no break
in the Atlas branch; no code changed here, so no build.

## Session 10, 12.11.2026, later: the message column and the widest glass (adr.rg.036)

**The owner's choice:** the glass over a popped-out session window should follow the
message column.

**Measured first, by UI Automation, with the owner's leave:**
- The window was widened to 1600 px for two seconds and restored to 1098,25 534x708.
- The message list spans the page, but the messages sit in a centred column about
  928 px wide.
- At the usual width of about 830 px the column is the window less its padding. Reading
  it alone would narrow a 2x glass by only about 40 px.
- Shown the figures, the owner chose the column and a widest glass of their own.

**Built (adr.rg.036, Atlas #662):**
- A lock on a session in a window of its own reads its message column. The conversation's
  scroll area is found by its class (`overflow-y-auto` and `[contain:strict]`, a bounded
  breadth-first walk). The column is the span of the messages shown in its list, read at
  the lock and at every reread.
- The page is the frame when the column is within 40 px of it, or cannot be read.
- Fit has a widest glass, a share of the screen width: Settings > Glass, 40-100 %, 60 %
  by default, 100 = no limit. A column times the zoom wider than that keeps the zoom,
  and the box follows the pointer along the column, as a locked frame wider than the box
  always did. Only a column too wide for the screen lowers the zoom, as before.
- The Fit button's tooltip names the limit.

**Measured:**
- The scroll area was found in the real popped-out window, by its handle, in 58 ms. At
  its present 518 px the column is the page, as designed.
- The column code was not run against a wide window; that is the owner's look.
- 172 tests (the column frame's rule from the measured figures), clippy and svelte-check
  clean.

**A slip, recorded:** a scratch command meant as a placeholder ran the WM_ENDSESSION
probe and closed the owner's ReviewGlass at 15:43. It was relaunched at once. panic.log
grew 0 bytes: the session-end fix held.

## Session 10, 12.11.2026: see-through under the pointer (adr.rg.035), the diff follows the clicked pane, the bar drags again

**The owner's look at adr.rg.034:** "quite ok". Four reports came with it:
- In four panes side by side, a click on pane 2 (an AvoQ thread) left the Sunrise
  site's index file in the diff window.
- The glass moved only from the tab's small cross. Before, the bar dragged it once
  unlocked.
- A conversation popped out into a window of its own over the Code app makes the glass
  needlessly wide, about 65 % of the screen. Narrowed by hand, it follows well.
- With the glass over a window, one cannot tell exactly where a control under it is.
  On web pages the glass often goes to the full width.

**The diff follows the clicked pane:**
- The pane titles were measured. Every live session's title is in its transcript's
  tail, and the AvoQ thread's title matches its live session.
- The view that stayed behind was the file picked in the last session. A whole-file or
  New view was pinned and survived the session change.
- A change of the chosen session now drops the picked file and its view, and the newest
  edit of the session now shown comes up.
- A lock whose pane names no known session says so in the diff window. Every lock is a
  line in the stall log (`lock title=... session=...`), so the next miss shows its
  cause.

**The bar drags again:** the bar dragged the glass only when the pointerdown's `detail`
was 1. The tab's cross and the bar's ✥ never checked it, and only they still worked.
`detail` on a pointerdown changed with the WebView2 runtime. The page now counts a
double press itself (500 ms, 6 px), and the second press still freezes rather than
drags.

**The picture's area is re-sent when it changes:** a ResizeObserver reports it, not
only a window resize. The bar wrapping to a second row moves the picture, and the
click-through area must move with it.

**See-through under the pointer (adr.rg.035, Atlas #658):**
- In Follow, while the pointer is over the picture, the dark ground goes and the
  picture is drawn at 55 % opacity by default. The screen behind shows in place at its
  own size, under the magnified picture.
- It fades over 150 ms, and the bar and the tab stay solid.
- The rider that already decides the click-through tells the page (`glass:through`),
  so nothing new polls.
- Controls: ◐ on the bar, and Settings > Glass (on/off, 25-75 %).

**The popped-out window's width - measured, not changed:**
- A lock in a session's own window takes the whole page (`own_window`). The messages
  sit in a "Keskusteluviestit" element inside it.
- At the window's present 518 px the message column is 490 px, the window's width
  less padding. Whether the column stays narrower than a wide window is not measured
  yet.
- The choice waits for the owner.

**Measured:** 171 tests, clippy and svelte-check clean. Not yet seen by the owner.

## Session 10, 11.11.2026, later: Windows ending the session no longer aborts ReviewGlass

panic.log had "cannot move state from Destroyed" three times, the last two on 62ee8be,
after the shutting-down flag of 8.10.2026 that was meant to end it. Windows' System log
put each one on the second a shutdown from the Start menu was logged (event 1074:
6.10 21:09:31, 29.10 20:47:45, 9.11 22:01:58).

**The cause:** tao's hidden "Tao Thread Event Target" window answers WM_ENDSESSION by
destroying the event loop, and the message loop keeps running. The next message to any
of ReviewGlass's windows asks the destroyed loop for work; tao panics, and the release
build aborts.

**The fix:** `session_end.rs` subclasses that window after tao, so it is called first.
On WM_ENDSESSION (wParam TRUE) it marks the app as shutting down and ends the process.
Windows would end it once the message returned anyway, and the config is written
atomically on every change.

**Measured:**
- `WM_ENDSESSION` sent to the running 4325366 reproduced the panic line exactly
  (runner.rs:371).
- The same message to f761f1d ended it cleanly; panic.log grew 0 bytes.
- clippy, cargo test and svelte-check are clean.
- Main f761f1d is rebuilt and relaunched through Explorer.

## Session 10, 11.11.2026: the diff window glued to the glass (adr.rg.034), the model put right

**The owner, after a month of occasional use:** basic use in the Code app is fine; the
diff comparison is hardly used because it should be easier to reach. Ctrl+Alt+D works;
the owner wants the same in one click, the window coming up on a side of the glass with
room, movable by a drag to the left, right, above or below the glass, and then glued to
it, following its size as the glass fits the pane.

**Also reported (P9, other applications):** the box jumps with every size change and
the read column wavers with the width of the text; Excel does not work well; overlapping
windows are a challenge; File Explorer's folder tree is not recognised as a box; through
the glass the X in a window's corner cannot be found or pressed. "These other
applications need some other means." Recorded for P9; nothing changed for them here.

**Built (adr.rg.034, Atlas #652; supersedes adr.rg.028's placement):**
- `diffwin.rs`: the window is attached to a side of the glass, or free.
  - **Opening:** one click on ⧉ Diff (or Ctrl+Alt+D) opens it on the side the user
    last chose, or before any choice on the first of right, left, below and above
    with room for a diff that reads (420 px beside the glass, 240 px above or below).
  - **Attached:** the shared edge is the glass's: beside it, its top and body height
    (the tab's strip excluded); above or below, its left and width. The thickness is
    the user's, remembered per orientation.
  - **Short of room:** narrowed to the minimum, then moved onto the screen, never cut.
- `lib.rs`: the glass window's own Moved and Resized events move the attached window.
  This is event-driven with no poll, and the Lens is not followed.
- The diff page:
  - Four side buttons (◧ ◨ ⬒ ⬓) attach it in one click; the lit one names the side.
  - A drag or a resize the user started is reported when it ends. Dropped within
    64 px of a side (or over the glass), the window attaches to the side its centre
    lies towards, and a resize of its free edge sets the thickness.
  - Dropped further away, it is free and stays there; the title row then says "free -
    drag beside the glass to attach".

**The Atlas model put right (the daily drift read):** `rg.spool` now points at
`src-tauri/src/spool.rs`. `rg.transcripts` (Claude Code's own files) has no repository
path. `rg.installer-integration` is marked planned (P7). Baseline accepted: 0 stale,
1 planned.

**Measured:** 171 tests (6 new, on the placement: the side order, the shared edges,
the tab cleared below, narrowing and moving onto the screen, a drop attaching or
freeing, an old config opening attached); clippy and svelte-check clean.

**AvoQ (read for the hawk eye, the owner's question):** AvoQ covers the code side. It
has the plan for a plain-language diff explanation ("T2 Reviewglass", phase 3), an LLM
judge reading diffs against the plan, and one OpenAI-compatible endpoint (local or
remote) with secret masking. Nothing in it captures or reads the screen. The vision half
of the hawk eye would be new work in either place.

## Session 9, 8.10.2026, later: the hang, and "covers Claude" (adr.rg.033 amended)

**The owner's first afternoon with adr.rg.033:** browsing Claude under the glass was
good, since the mouse now passes through. But Explorer and Excel did not take over:
the glass still showed the Claude pane, a click on Explorer did not activate it, and
the app "crashed" on Print Screen.

**Measured:** panic.log had nothing new. stall.log had "main ms=>10000" on every
probe from 16:05:53: ReviewGlass's main thread was hung, not crashed.

**The cause, a deadlock of my own making:**
- The rider read the picture's rectangle in a `match` scrutinee, whose lock guard lives
  until the end of the match.
- Inside the match it asked the glass for its position, which waits for the main thread.
- The main thread was in `glass_set_picture`, a synchronous command, waiting for that
  lock.

The rectangle is now copied out first, and `glass_set_picture` is async (LESSONS:
"A lock held across a window call waits for the main thread forever").

**The release, amended:** the owner's words were "covers Claude", and an Explorer
window over Claude, beside the locked pane, did not release the lock. A foreground
window of another app that overlaps the Claude window now releases it. The shell's
windows (taskbars, desktop, start menu, task view) never do.

Atlas #447, worker eac35bba. 165 tests. Main 62ee8be, rebuilt and launched through
Explorer; the owner's look is next.

## Session 9, 8.10.2026: the glass knows the screen's order (adr.rg.033)

**The owner's week of use:** perfect over Code panes, but anything else that came up - a
console, File Explorer, a browser, the browser Claude opens itself, Excel - meant closing
ReviewGlass every time. Reading Excel came to nothing, and windows were hard to close and
move. The owner's words: "very static; it does not answer the way varied PC work should".

**The cause, from the configuration:**
- All five of ReviewGlass's windows are always on top of the whole desktop, with no
  taskbar entry.
- adr.rg.026 made a window in front of the locked pane hold the glass on its last
  picture.

So the glass stayed over the new window, still showing Claude, and took its clicks.

**The owner's choice (asked 8.10.2026):**
- When another application comes up over Claude, the pane reading ends, the glass is
  released, and it reads the window in front.
- The mouse goes through the picture, which never darkens, so a box can be dragged out
  from behind the glass.
- The dock stays on top.
- A separate "always on top" button is not needed in this model: the glass is on top and
  follows the window in front.

**Built:**
- `frame.rs`: a foreground window of another process that overlaps the locked pane, or
  the Claude app minimised, releases the lock at once. The bar names the window. A
  covering window that is not in the foreground (the taskbar) still only holds the
  picture.
- `glass.rs`: in Follow, the rider makes the picture click-through while the cursor is
  over it, using the rectangle the page reports. The bar and the tab take the pointer.
- The glass page: no dimming; the source holds only on the bar or the tab. The wheel's
  zoom, the double-click's freeze and the right-click menu move to the bar in Follow.

**A shutdown panic fixed:** panic.log, 6.10.2026, build e433ed1: tao aborted with
"cannot move state from Destroyed" as the app closed. Background threads (the stall
probe's main-thread request, the rider, the loops' events) now stop on a shutting-down
flag set by quit and by the run loop's exit events.

Atlas #446, worker 07e548b6. 164 tests. Main 35a9300 and the shutdown fix, rebuilt and
launched through Explorer. Not yet seen by the owner. The spec takes adr.rg.033 in v0.5.

## Session 8, 4.10.2026: the waiting session, spec v0.4, the name, and P9's first step

The owner's batch (4.10.2026): (a) and (b) of the waiting-session decision now, the spec
and the documentation put right with the name research included, and P9 (the glass in
other applications) started with its privacy decision and a measurement. The fan
measurement is not needed: no stutter since the skip-hash fix.

- **A waiting session** (adr.rg.031, Atlas #429). A pane's title that matches no live
  session is looked for in the last three days' transcripts, through an mtime cache, and
  a title already answered is not looked for again. A chosen session with no edit in the
  list shows its project's uncommitted changes from git (`panel_worktree`, off the main
  thread, at most 40 files, denylist first, no fresh lines, read again every 10 s). The
  Diff tab and the diff window say what they are showing. 067ca03. Not yet seen by the
  owner.
- **Spec v0.4** (repo copy and Atlas artifact REVIEWGLASS-SPEC v4, both 74 394 bytes):
  - what changed from v0.3, covering adr.rg.023 to 032;
  - D8 (polish before new phases) and D9 (P9 next);
  - D4 with the name finding;
  - 5.5 with the app's renamed main page, and 5.6, the line for other applications;
  - five windows in 6.1, and the module contracts brought up to date;
  - P4c done and P9 next in the roadmap;
  - privacy and risks.

  The model's module acceptance criteria were brought in step in the same Atlas PR
  (#431).
- **The name** (docs/NAME-CLEARANCE.md, ADR-0008 still proposed). The registers that
  could be queried hold no ReviewGlass mark, but two unrelated e-commerce review services
  trade as ReviewGlass and hold `reviewglass.com` and `reviewglass.app`. Not a legal
  clearance. The owner chooses: keep, rename before P8, or a professional search first.
- **P9's first step** (adr.rg.032, Atlas #431). Other applications are read for their
  structure only, at the user's click: never names, values or text, and never a password
  manager or a credential dialog. A structure recorder in Settings > Measurements > Other
  applications writes, per click, the element's and its ancestors' structure to
  `~/.reviewglass/measurements/apps-<time>.log`. It stops after eight hours or 2000
  clicks. 9f00546.
- **Lessons**: a sampled check misses a small change; the application you read changes
  under you; a control the user can see beats a rule the app infers (LESSONS.md,
  CLAUDE.md).

163 tests. Atlas: 32 decisions, worker be9f9910.

## Session 8, 30.9.2026, later still: locked here, Fit widens around the locked centre (adr.rg.030 amended again)

**What the owner saw:** the box stayed in the pane but fell short of its edges. The
zoom was rounded up to a step (275 %), which left 654 of 680 px. The owner asked
for the box to run along the pane's edges, and allowed the locked glass to widen
sideways but not to move.

**The fix:** Fit sets the window's width again, at the user's zoom. A locked glass
widens and narrows around the horizontal centre it was locked at, and moves only as
far as it must to stay on its monitor. For a pane locked by a click, whose width
comes from the app and is exact, Fit applies at once and to the pixel: a 1 px slack
and no waits. The waits and the 16 px slack stay for the pixel detector's readings.
The zoom buttons belong to the user again.

Atlas #418, worker fd96822f. Main 37d4a8d, rebuilt and running. **Observed by the
owner:** "now it works, the box runs along the pane's edges; the lock helped a lot".

## Session 8, 30.9.2026, later: locked here, Fit fits the pane by the zoom (adr.rg.030 amended)

**The owner's first use of Lock here:** the pane lock seemed gone. The picture moved
while the mouse was elsewhere, and the yellow box left the pane. The windows'
rectangles showed that the lock was there: the finder framed the middle pane, 680 px
wide. The glass, however, had been locked 1806 px wide, the width the sidebar case
had given it. At 200 % the reading area was 903 px, so the reading area and the box
spilled into the neighbouring panes.

**The fix:** while the glass is locked here with Fit on, Fit sets the zoom instead of
the window's width. The zoom is the canvas width over the pane's width, rounded up
to a zoom step so the box is never wider than the pane, within 150–400 %. The zoom
readout shows ⇔, and the zoom buttons stand aside with a tooltip that says why.

**Observed by the owner:** "now it works, the yellow box stays in the pane". Atlas
#417, worker d44421ad. Main b2b23ef, rebuilt and running.

## Session 8, 30.9.2026: "Lock here" (adr.rg.030, supersedes adr.rg.029)

**The owner the same morning:** the glass still jumped. A change of pane moved it,
a click on the project list in the left sidebar spread it over the whole screen,
and they asked for a button of their own. Two causes:

- adr.rg.029 stopped only the centring. Fit's width still followed each pane and,
  when widening, pushed the window back onto its monitor.
- The app now names its main window's page after the active session. UI Automation
  read `Arki-sovelluksen kehitys ja tietosuoja - Claude Code` for the main window,
  while popped-out sessions' pages carry their title alone. A sidebar click
  therefore climbed to the page and took the main window for a session's own
  window.

**What changed:**

- **Lock here** on the bar. The glass keeps its place and size: no centring, no Fit
  width, no drag and no resize. The handles, grips and size buttons say why they do
  nothing. The bar shows **🔒 Locked here** with an open lock 🔓 beside it that
  releases it. The place and size at locking are stored as the user's own, so a
  restart opens the glass as it was locked. The drag-placed rule of adr.rg.029 is
  removed.
- A page named `… - Claude Code` is the main window's. A page click in the window
  that holds the locked pane (its sidebar, its title bar) leaves the pane lock as
  it is.
- The bar's base text is 13 px instead of 12, and the bar is 30 px high instead
  of 28.

Atlas #416, worker 98a409ec, ADR-0030 rendered, ADR-0029 superseded. Main 79bffd4,
rebuilt and launched through Explorer. Not seen on screen by the agent (the glass
excludes itself from capture); the owner's look decides.

## Session 8, continued (29-30.9.2026): the stutter found, and a placed glass stays placed

**The stutter was a skip, not a wait.** The owner narrowed it down: it comes only
while typing into Claude's input with the glass showing it, one to four changes a
second, and the fan speeds up then. The stall log answered it. Every stage was fast:
crop at most 2 ms, the main thread at most 4 ms, the page's round trip at most 15 ms,
no draw over 1 ms. Meanwhile `published` stayed far below `arrived`, for example
259 of 1609 in one minute of typing. The frames were never late; they were never
published. The publish skip compared a hash of 4096 sampled bytes, one byte in 250
for a megabyte crop. A typed character changes a hundred-odd bytes, and about half
the time none of them was sampled. `crop_hash` now reads every byte, eight at a time,
and each step is a bijection, so one changed pixel always changes the hash. The old
hash missed 78 of the 79 one-pixel changes the new test makes. Main b2b9641. The
owner the next morning: no stutter at all; typing through the glass is effortless.
The first minute after the fix read `arrived=1734 published=1616`. The fan was not
measured: the sampler's run failed, and the owner did not report it again. The
glass-visible cost stays on the list.

**A placed glass stays placed (adr.rg.029).** After moving the glass, a click on
another pane now and then sent it back to the middle of the screen. The owner could
not say when, and the reason was the "now and then". adr.rg.027 centres on a lock
from none, and a lock is lost and found again in several cases: when the glass is
hidden or in Still, when the lock is released, and when Claude redraws the pane and
its UI Automation element goes stale. The centring also saved the middle as the
position, so a restart lost the place.

The fix:

- `glass.placed` is set by a drag the user starts that moves the window.
- A move by code never sets it, and a press whose first move comes later than a
  second is not a drag.
- While it is set, a lock applies Fit's width only.
- The glass menu's **Centre on the screen** centres the glass and clears the flag.

Tests: an old config without the flag centres as before, and the flag and the
position survive a reopen. Atlas #413, worker af031274, ADR-0029 rendered. Main
ae7bb15, rebuilt and launched through Explorer.

## Session 8 (29.9.2026): the stall log, and a README for visitors

**The owner's report.** A full day's use: "excellent when the panes are not too wide".
The stutter they had reported on 28.9.2026 was located by their own eye: the text in the
glass stutters and lags while the same text appears in the Claude app's input without
delay, and after a moment it eases. So the wait is in ReviewGlass's path from the screen
to the canvas, not in the machine or in Claude. The measurement of 28.9.2026 had found
the Claude UI thread never over 41 ms; it had not measured the glass while shown.

**Measured before fixed (LESSONS, 28.9.2026): the stall log.** `src-tauri/src/stall.rs`,
`~/.reviewglass/stall.log`, always on and bounded at 2 MB (then `stall.log.1`). A line
only when a stage is slow, with the local time so "it stuttered at 14:32" finds it:

- `late`: the compositor's frame reached the capture thread late (its
  `SystemRelativeTime` against the performance counter), 100 ms or more;
- `crop`: the GPU-to-CPU copy of the box or the pane band, 40 ms or more;
- `main`: the core's main thread answered a 10 Hz probe 100 ms late or more. Every
  synchronous Tauri command runs on the main thread, and that includes the glass's
  frame poll, the Diff tab's `panel_diffs` and `panel_file_view` and the dock's
  commands, so a busy main thread is a glass with no new picture. This is the first
  suspect from reading the code;
- `cmd`: `glass_frame`, `panel_diffs` and `panel_file_view`, by name, when a body takes
  30 ms or more;
- `uia`: the frame thread's UI Automation reads (`root_at` on every tick, `rect_of`,
  the neighbour, the covering check), 50 ms or more;
- `covered`: a window over the box held the picture (on, by whom; off, after how long);
- the page's side over `stall_note` (`js-*` kinds only, 300 characters at most):
  `js-rtt` (a frame poll's round trip), `js-late` (the poll timer fired late: the page
  was busy), `js-draw`, and `js-longtask` (a garbage collection shows here);
- `minute`: one summary a minute from each side while the glass is shown. The core
  reports frames arrived and published and the worst times; the page reports polls,
  frames, MB received, the worst times and the JS heap.

Timings, sizes and command names only. The probe sleeps while the glass is hidden. It is
shown in Settings > Measurements with its path, line count and a Show in folder button.
The first line of the first launch was already a finding of sorts: the first
`glass_frame` took 107 ms (the capture attaching). It was served before `setup` had
written its `start` line, as the lesson of 23.9.2026 says commands can be.

**README for visitors.** The repository has been public since 17.9.2026, and its README
still said P4b was next. It now covers:

- the app as it is: the click-lock to a pane, the diff window and explain;
- setting it up, because there is no installer: the two collectors in
  `~/.claude/settings.json`, and that the status line becomes ReviewGlass's;
- the keys, each with its mouse equivalent;
- a note that the project is independent of Anthropic.

The privacy section had said that screen pixels are never written to disk. The drawer's
picture (adr.rg.025) is saved when the user asks for it, and it is not the screen; the
section now says so and names the local diagnostic logs.

Verified: `cargo fmt`, `clippy -D warnings`, `cargo test` (148 passed, a new one for the
lateness clock) and `pnpm check` are clean. The shortcut's exe was rebuilt from main
ffa59f0 and launched through Explorer; the log was written.

## Session 7 closes — 28.9.2026 (0.1.0)

The owner at the close: "everything works". Session 7 was polish, by the owner's verdict
that ReviewGlass must feel part of the Claude app before anything new: the Diff tab by
session (adr.rg.024), the drawer's own picture (adr.rg.025), the frame (adr.rg.026), a lock
that centres the glass at Fit's width with a tab and arrow keys (adr.rg.027, amended after
its first use), and the diff window (adr.rg.028); on the way, a stuck covered box and a
stretched picture fixed, and ReviewGlass's hidden idle cost cut about twenty-fold after the
owner's report of stalls — which, measured, were the sessions' own builds.

One finding is left for session 8: a session that only waits on a timer (a wake-up every
few hours) is not recognised when its pane is locked — it is not "live" (nothing written
for longer than the 10-minute TTL), and it has no recent edits to show. BUILD_INFO's first
next step proposes matching every session's title, and showing the project's uncommitted
changes from git when there are no recent edits.

## Session 7 (28.9.2026, afternoon): the diff window — 28.9.2026 (0.1.0)

adr.rg.028 (Atlas #404), the owner's wish of 27.9.2026 with their choices of 28.9.2026:
the locked pane's session's diff in a frameless window of its own.

- **Opened and closed** from the glass's bar (⧉ Diff, lit while open) and by Ctrl+Alt+D
  (registered on its own: taken by another app, it fails alone). The window is created
  when opened and destroyed when closed: a fifth webview only while it is there.
- **What it shows**: the Diff tab's view of one session — the locked pane's, following
  the lock (Follow's sighting is now sent to every window, not only the dock); with no
  lock, the drawer's choice made by hand (`selection:changed`).
- **Where**: the first time over the locked pane's neighbouring pane at its size (at
  least 560×400; the frame loop keeps the neighbour, read as the pane's tree sibling);
  with no neighbour, the middle of the screen; once the user has moved or resized it,
  where they left it, across restarts — only a drag or a resize started on the window
  itself is stored. Always on top like the glass, the last clicked above; capturable.
- **The window**: a dark title row naming the session, draggable, with a close ✕; edges
  resize; the drawer's theme and the Diff tab's component inside.

152 tests (placement: over the neighbour, widened to the minimum, the user's place wins,
the middle without a neighbour), clippy and svelte-check clean.

## Session 7 (28.9.2026, afternoon): a hidden ReviewGlass costs almost nothing — 28.9.2026 (0.1.0)

The owner: with ReviewGlass on for long, typing in the Claude app stalls now and then,
the fan speeding up with it, and closing ReviewGlass seemed to cure it at once. Measured
with their leave, read-only apart from one click to lock a pane:

- Freshly started, in every state (glass hidden; shown and locked; shown without UI
  Automation) the Claude app's UI thread answered WM_NULL in under 6 ms, never over
  50 ms, and the Claude app's CPU stayed at 1.7–2.7 % of the machine (1.65 % without
  ReviewGlass). A 90-minute monitor with the glass hidden recorded the owner's stalls at
  12:22–12:26: the Claude UI thread's worst answer 26.6 ms, ReviewGlass steady; a
  per-second burst logger then caught the bursts in the sessions' own tools (node at 6 %
  of the machine, workerd), with ReviewGlass nowhere near the top.
- But hidden, ReviewGlass was not idle: ~120 ms of CPU a second (12 % of a core) across
  its tree — the WebView2 GPU process 36 ms/s, the browser process 30, a page 22 — because
  the halo's page ran its breathing animation in a hidden window, and the hidden glass
  asked for a frame thirty times a second.
- Fixed: the halo animates only while shown (`halo:shown`); the hidden glass polls once a
  second; the frame loop rests while it has nothing to watch. Measured after: ~4.7 ms of
  CPU a second across the tree (0.5 % of a core), the GPU process at 0.

## Session 7 (28.9.2026, later still): a covered box keeps moving; a box is moved onto the screen, never cut — 28.9.2026 (0.1.0)

The owner: the reading area was right and the centring fine, but in Follow the picture
looked slightly stretched and stuck, and the box in the pane was about 80 % of it. Measured
with their leave (the release build with a debug port, one click on the pane's bottom
padding to lock, the cursor moved by the agent, read over CDP and user32):

- The bar said "held — another window in front". The box was where the click had been —
  x −11, y 1141, 795×286 — reaching over the taskbar (`Shell_TrayWnd`, untitled, y 1392).
  Covered held the box; the held box never entered the pane; so it stayed covered. The
  box also hung 11 px off the screen, was cropped, and was drawn stretched over the glass.
- Fixed: covered stops only the picture (nothing is published); the box keeps following
  the cursor inside the frame, so the covering test clears as soon as the box leaves the
  window in front. Every Follow and Lens box is moved onto its monitor rather than cut.
  An untitled covering window is named: the taskbar by its class.

Measured after the fix, same leave: locked to "SCC2 kehitys jatkuu", not covered, the box
794×286 inside the 795-px pane at three cursor points exactly as computed (the left and
bottom edges clamped, the top-left corner clamped); at the pane's left edge the engine's
frame was 794×286 = the canvas 1588×572 / zoom 2 — no stretch. 150 tests, clippy and
svelte-check clean.

## Session 7 (28.9.2026, later): a lock centres the glass at Fit's width — adr.rg.027 amended

The owner's first use of the placement below: the locked pane and the glass beside it
were right, but the reading area was now about half the locked pane. The logic error was
ours: two panes of one size hold text of one size, so a glass the neighbour's size shows
half a pane at 200 % and magnifies nothing more. The build before it, whose reading area
was the whole pane (Fit: the glass as wide as the pane times the zoom), had been right.
The owner's call: back to that, with the glass centring on the screen when a pane is
locked, to be moved by hand.

- A lock from none centres the glass on the screen once Fit has its width (without Fit's
  waits: a lock is the user's act). A lock that moves between panes, by a click or an
  arrow, leaves the glass where it is; only Fit's width follows.
- The placement over the neighbour, its three-quarter height, its re-placing and the
  hand-move tracking are gone; the glass's size and place are stored as before.
- Kept: the tab outside the corner, the window cut to the glass and the tab, Ctrl+Alt+←/→
  and focused ←/→, neighbours from the tree, the header title through the tree.

adr.rg.027 amended in the model (Atlas #399). 148 tests, clippy and svelte-check clean.

## Session 7 (28.9.2026): the glass's place follows the locked pane — 28.9.2026 (0.1.0)

The owner's hand on the frame: "the pane lock steadied the use and made it controlled —
a good change in the right direction". The glass itself was not controlled: it opened
where it had last been, on top of whatever lay there, and reaching for its controls
crossed the picture, which dimmed and flickered. Asked the same morning, the owner chose
the details below; adr.rg.027 (Atlas #397, worker fbec0077) records them.

- **Beside the pane.** With a pane locked, the glass lies over the neighbouring pane —
  the next to the right, or the previous for the last in the row — at its width and
  three quarters of its height, so that pane's message box stays visible and clickable.
  It is placed again when the lock moves, follows the window when it moves, and a glass
  moved or resized by hand stays until the lock moves to another pane. Its locked size
  and place are never stored as the user's own; Fit applies to the unlocked Follow only.
- **Neighbours from the tree.** The first measurement found two points "locking nothing":
  the owner's glass was lying on them. A pane's neighbours are therefore its siblings in
  the UI Automation raw view (0.4–2 ms), and a header under the glass is read through the
  tree, pruned to the pane's top 48 px (6–7 ms, the same title as by points).
- **The tab.** A small tab hangs below the glass's bottom-right corner, outside it, with a
  move handle and a hide button; the window is cut to the glass and the tab, so the strip
  beside the tab takes no click.
- **The arrows.** Ctrl+Alt+← / → from anywhere, and ← / → while the glass has the focus,
  move the lock to the neighbouring pane (registered on their own: taken by another app,
  they fail alone). A click inside the already locked pane no longer re-locks it.

149 tests, clippy and svelte-check clean; read-only live diagnostic as above. Not yet
seen by the owner's hand.

## Session 7 (continued): the frame — a click locks the glass to a pane — 27.9.2026 (0.1.0)

adr.rg.026 (Atlas #395, worker 5fb9a1c3), in the owner's words confirmed the same day:
inside the Claude app the glass takes its frame from the app.

- **The click.** While the glass is shown in Follow with the column lock on, a press of
  the primary button over a window of `claude.exe` locks the glass to the pane there: the
  Code pane's element through UI Automation, or a popped-out session window's page. The
  button is polled every 20 ms (swapped buttons respected); nothing is hooked, and a
  click is never swallowed or recorded. A click on another pane moves the lock; a click
  on the sidebar or a resize handle leaves it.
- **The frame.** The finder window becomes the pane — a quiet outline — and the box, the
  glass's source rectangle, moves inside it, clamped: the cursor outside leaves the box at
  the nearest edge. The frame is the engine's pane, so Fit follows it. The pane's element
  is kept and read twice a second, so the frame follows the window.
- **A window in front.** Four times a second the windows above the app's are looked at:
  another application's visible window over the box, or the app minimised, holds the
  glass on its last picture (nothing is published), the box goes dashed, and the bar
  says "held — <window> in front". It never widens for it.
- **The bar.** "▣ <session title>" with a release ✕; "click a pane to lock" while the
  cursor is over the app with nothing locked; a note when a click found no pane. The
  locked pane's session chooses the Diff tab's, and Follow's cursor-based choosing
  stands aside while locked. Over the app the pixel detector is not consulted.

Measured, read-only (`cargo test --lib live_lock -- --ignored --nocapture`, no mouse):
four panes locked to their own rectangles with their session titles in 3–12 ms, the
popped-out SCC2 window to its page, the sidebar and the handle between two panes to
nothing; no window covered a box. 148 tests, clippy and svelte-check clean. Known
limit, by the decision's wording: a window of the Claude app itself (a popped-out
session) in front of the locked pane is not "another application" and does not hold
the glass. Not yet seen by the owner's hand.



## Session 7: the Diff tab by session, the drawer's own picture, sessions that wait on their agents — 27.9.2026 (0.1.0)

The owner's verdict at the start: ReviewGlass is not yet in daily use because it does not
feel like part of the Claude app, which they always run windowed. The direction agreed:
polish before new phases — the glass bound to the app's window and panes (a frame locked
by a click, the windows in front recognised, a frameless diff window beside the pane),
and first the three things that made the drawer hard to use that day. P6's real backend,
autostart, P5, P7 and P8 wait.

- **A session waiting on its subagents stays listed.** The Atlas session vanished from the
  Sessions tab whenever it launched agents: a session's age was its own transcript's, and
  a parent writes nothing while its agents work (measured: 7, 7, 8, 17 and 27 minutes of
  stillness against a 10-minute TTL). Its age is now the newest write in its own or its
  subagents' transcripts.
- **The Diff tab by session (adr.rg.024).** One list of the 30 newest files across every
  session lost the owner's `lukitus.ts` nine minutes after its edit (four sessions, 50
  files in 24 minutes; it ranked 48th). Now each session keeps up to 100 project files
  and 100 set-aside files (400 in all), grouped under the session's name, each file named
  first with its project and folder under it; a worktree is named by its repository. An
  agent's own files (its temp scratchpad, `~/.claude`) sit in a closed group of their own.
  Events stay in the spool for the hook's hour and the reader remembers what it read, so
  a restart finds the last hour's edits again — the first build deleted events on read,
  and the live check showed a restarted app with an empty list while four sessions
  worked.
- **The drawer's own picture (adr.rg.025).** No screenshot tool could see the drawer: every
  ReviewGlass window was excluded from capture. The dock no longer is (the glass, the halo
  and the finder still are: affinity measured 0x0 for the dock, 0x11 for the other three),
  and a 📷 button at the end of the tab row renders the drawer through WebView2 and puts
  it on the clipboard (PNG and DIB) and in `Pictures\ReviewGlass`.

Measured on the release build (launched from a plain PowerShell with a debug port, with
the owner's leave, no mouse): the camera gave a 638×711 picture of the drawer without the
strip, on the clipboard as PNG and DeviceIndependentBitmap and saved as
`ReviewGlass-2026-09-27-201009.png`; an Edit of `docs/CHANGELOG.md` in this worktree
reached the Diff tab as "CHANGELOG.md — reviewglass/docs" under the session "Reviewglass
projektin tila", a Write in the agent's scratchpad as a set-aside file, and both were
listed again after a quit and relaunch. The subagent case was not live at the time (no
session was waiting on an agent); its test pins it. 142 tests, clippy and svelte-check
clean. Atlas: adr.rg.024 and adr.rg.025 (atlas#393, worker ed41066b), the modules in step.

**The frame, measured first.** For the next step — the glass locked to a Code pane by a
click, inside the app's window — the app's structure was read (read-only, no mouse): the
main window windowed at 2387×1167, four panes of ~528 px whose rectangles are exact to
±1 px and stable across four runs, a popped-out session window with no pane (its page is
its frame), keyboard focus inside a pane's message box, the z-order check for windows in
front in 0.03 ms and a pane read in ~3 ms. The frame's decision (adr.rg.026) stands on
these numbers.

## Session 6, closing: P6 observed, one fix from what it showed — 23.9.2026 (0.1.0)

**P6 observed** on the release build (main `11877c1`, rebuilt 16:48, launched from a
plain PowerShell with the owner's leave, driven over CDP, no mouse). No local model
server runs on this machine, so the local backend was checked against a loopback test
server that speaks the same protocol, answers with a canned text and records what it
receives. A throwaway repository, one agent edit (four lines added to `main()`).

- **Off** (the owner's setting and the default): no Explain button on the hunk.
- **Local** (127.0.0.1:18434, model `rg-test`): "Check the local server" listed `rg-test`;
  one Explain button on the hunk; after the click the explanation stood above the diff
  with "via Local · rg-test on 127.0.0.1:18434 — stays on this machine". The test server
  received `/v1/chat/completions` with the system instructions and a user message of
  exactly the path, a declaration and the hunk — nothing else of the file.
- **Remote, no key**: "No API key is stored. Add one in Settings > Explain…" at once, and
  no disclosure (the order fixed earlier the same day).
- **Remote, a throwaway key** (stored for the check, removed after): the disclosure showed
  `POST https://api.anthropic.com/v1/messages`, the version and fallback headers, the key
  as "(your key, read from Windows Credential Manager — not shown)" — the key's text
  appeared nowhere — and the body. "Don't send" closed it; nothing was sent; the
  confirmation stayed unset.
- The owner's explain settings were restored (Off, not confirmed, no key stored).

**One fix from what it showed.** The declaration sent was "def collect(folder):" while
the change was inside `main()`: git's hunk header names the last declaration before the
hunk's first line, and that line was the blank one above `def main():`. The declaration
is now the nearest less-indented declaration above the first changed line in the working
copy, and git's header context only when there is no working copy to read
(`enclosing_declaration`, with the live case as its test). 130 tests.

**Session 6 closes here.** Shipped in it: the latest edit highlighted and the New view;
Follow choosing the session (adr.rg.022); the startup crash read from its own log and
fixed (state on the builder, `~/.reviewglass/panic.log`); spec v0.3 and the model's
modules in step; P6 (adr.rg.023). Session 7 starts from the owner's own look at P6 with a
real backend and at Follow, then the spec's P6 contract, then the hawk eye as a decision.

## Session 6 (continued): P6 built — one hunk explained in plain words, local or with the user's own key — 23.9.2026 (0.1.0)

P6 before P5 was the owner's decision the same day: the explain backend is what the hawk
eye (P6b) will stand on. The protocols are a decision of their own (adr.rg.023, Atlas
#349): the remote backend speaks the Claude Messages API with the user's own API key, the
local one the OpenAI-compatible chat completions protocol on loopback (Ollama, LM
Studio, llama.cpp's server).

- **explain-service** (`src-tauri/src/explain/`, no provider named): off by default in a
  fresh installation, and a config file from before P6 is off too. One hunk of a path the
  diff loop has listed, on that hunk's button; the secret-file denylist first; up to 400
  lines. The prompt holds the hunk, the file's path and the declaration around it — git's
  function context from the hunk header, or the nearest less-indented declaration line in
  the working copy — and nothing else. The language follows the setting, or the system's
  with "auto". One request at a time: a new one cancels the one in flight, and Cancel in
  the UI drops the request's future, which drops the connection. Every answer names the
  backend it came through. The first remote request of an installation returns its exact
  method, URL, headers (the key withheld) and body instead of sending, and is sent only on
  the user's yes; the yes is asked for only when a key is stored.
- **explain-backend** (`src-tauri/src/explain/backend/`, the only place a provider is
  named): the local backend takes a loopback host only; the remote one uses
  `claude-opus-5` unless the setting names another, at effort medium, max_tokens 16000,
  with the server-side refusal fallback (`fallbacks: "default"`); a refusal is shown as
  an answer, not an error; 60 s timeout (the spec had proposed 30 s); no retries. HTTP
  through reqwest over native-tls (SChannel). The key lives in Windows Credential Manager
  as the generic credential `ReviewGlass/explain-remote`, never in the settings file or a
  log, and is never handed back to the page.
- **The UI.** Settings > Explain: Off / Local / Remote; the local host, port and model
  with "Check the local server" (lists its models, sends no prompt); the remote model and
  the key — stored, removable, never shown again; the language; and a line saying what is
  ready or what is missing. The Diff tab: an Explain button on each hunk header when a
  backend is ready and the file is not denied; the explanation above the diff with the
  backend named and Cancel while it runs; the disclosure with "Send it" and "Don't send".

Measured: clippy clean, 129 tests (16 new, among them both backends against a loopback
HTTP server that records what it receives — the key, version and fallback headers, a body
equal to its disclosure, refusals, cut-off answers, 401/429/529/404, a silent local
endpoint reported as unavailable, the model list); the Credential Manager round trip run
once (write, read, replace, delete a throwaway credential); svelte-check 0 errors, 0
warnings. Not yet seen on screen; no local model server runs on this machine (ports 11434,
1234 and 8080 closed), so the live check uses a loopback test server.

## Session 6 (continued): spec v0.3, and the model's modules brought in step — 23.9.2026 (0.1.0)

The specification had stood at v0.2 since 11.9.2026, before eleven decisions and four
windows. v0.3 is the Atlas artifact `REVIEWGLASS-SPEC` version 3 (shared) and its copy
`docs/REVIEWGLASS-SPEC.md`, changed together; the two are the same 58 970 bytes.

- **What changed from v0.2**, ten points, at the top: the glass as a window with three
  modes, the pane read, the fixed point, the drawer, the hook on both surfaces, the
  spool under the profile root, P2/P4/P4b done, UI Automation for the session under the
  cursor, the roadmap re-cut, state before any window.
- **Decisions:** D4 records the public repository (the name gates P8 only); D7 records the
  owner's P6-before-P5.
- **4.1** gains the two PostToolUse rows (both surfaces, 18.9.2026). **5** gains the
  transcript's `custom-title`, the hook as the trigger on every surface, the watcher
  marked not built, and 5.5, the desktop app's accessibility tree.
- **6.1** is redrawn: the hook under "both surfaces", the spool at `~/.reviewglass/spool`,
  four windows and one panel, with why the panel window went. **6.2** names diff2html,
  `similar` and UI Automation. **6.3** gains `dock-window`, `halo-window` and
  `finder-window`, rewrites `glass-window`, `panel-window` (the drawer), `diff-service`
  (statuses, the denied view, baselines, the latest edit, the whole file),
  `hook-collector` and `spool-watcher`, and extends `session-source` with the session
  under the cursor.
- **7** carries every phase's state, P4b, P6 as next, P6b the hawk eye as a vision with
  its privacy condition, P5 after it. **8.4** adds what is read and why (the pane title,
  the working copies in memory, the panic log) and the memory measured today.
  **9** adds four risks, two of which fired. **10** the builder rule, the launch rule and
  the leave for screen checks.

The model's modules had fallen behind the code and are brought in step in the same
session (Atlas #348, worker deployed): the spool's path (it still said `%APPDATA%`), the
hook on both surfaces, the spool watcher's polling, the panel as the dock's drawer
(`src/lib/panel`, it still said "the conventional tabbed window"), the dock's drawer and
handle, the diff service's statuses and the denylist as a denied view (its acceptance
still said "no DiffView"), the session source's titles and pane read, and four paths.

Measured for 8.4 (the running app, idle: the glass hidden, the drawer closed, minutes
after start): ten processes, 318 MB of private bytes, 15 MB of it the Rust core and the
rest nine WebView2 processes; 660 MB of working set. On 11.9.2026 it was about 700 MB
private across eight.

## Session 6 (continued): the startup crash, read from its own log and fixed — 23.9.2026 (0.1.0)

The crash seen during the Follow check, reproduced with the owner's leave. With the
panic log in place (`~/.reviewglass/panic.log`, #27), five launches right after a quit
died within a second, all five logging on the main thread "state() called before
manage() for reviewglass_lib::config::Store" — four of them before the build agent's
probe had made a single call, so the probe was not the cause.

- **The cause.** Tauri creates the windows declared in `tauri.conf.json` before
  `setup` runs, and creating a WebView2 pumps messages while it waits for the
  controller. A page already loaded — fast when WebView2 is warm, as it is right after
  a quit — has its commands served in that gap; the state was managed in `setup`, so a
  command reaching the config through `app.state()` panicked. Possible since the
  first build; a warm start made it near certain.
- **The fix.** Every piece of state is managed on the builder, before the app and any
  window exist. The config directory is computed as Tauri's `app_config_dir` does (the
  config directory joined with the bundle identifier) from the context generated
  before the builder; the file is the same.

Measured on the release build of the fix, the same five warm launches with the probe
calling the dock's state command from the first moment the page existed: all five
stayed up, each answering about 3 500 calls (the first at 0.65–0.85 s after launch),
no line added to the panic log. A rule in CLAUDE.md and the story in LESSONS.md.

## Session 6 (continued): Follow chooses the session — adr.rg.022 — 23.9.2026 (0.1.0)

The owner's wish of 20.9.2026, next on the list they agreed: while the glass follows,
the Diff tab should show the session of the column the glass is reading. Pixels
cannot say which session a column is; the desktop app's accessibility tree can.

- **The decision first** (adr.rg.022, Atlas #344, amended in #345): UI Automation is a
  read source for one thing only, which session is under the cursor. What is read:
  the element under the cursor and its ancestors up to the Code pane, and the names
  on the pane's header row until one is "<title>, rename session"; for a session the
  desktop app has opened in a window of its own, the page's name. Only windows of the
  desktop app's process (claude.exe) are read at all. Nothing below the header row,
  nothing written, nothing kept but the current pane's rectangle and title.
- **Desktop sessions are named by their titles.** Each Desktop transcript carries a
  `custom-title` record every few lines — the title the desktop app shows, session
  state and not conversation. The transcript reader takes the newest (leniently) and
  keeps a title once seen, since a long transcript may hold one only beyond the tail.
  The Sessions table shows Desktop sessions by those titles instead of folder names.
- **follow_session.rs.** A UI Automation client on a thread of its own (COM,
  multithreaded apartment). While the glass is shown in Follow, not held, with the
  switch on: the window under the cursor is checked first (the desktop app's, or
  nothing is asked); a read happens only when the cursor leaves the pane it was last
  found in, plus a re-check every 4 s; a point that found nothing is not asked again
  within 40 px for 1.5 s. The title is matched to a session's name (exactly, then by
  case) and sent to the dock, which makes it the choice, marked as Follow's. A miss
  leaves the choice as it was; a choice by hand stands until the pane changes.
- **The affordance.** A checkbox on the Sessions tab, "Follow chooses the session
  under the glass" (on by default), with a line saying what Follow sees: the title
  it is on, a title that is not in the table, or why it is idle. The Diff tab's
  filter line says "chosen by Follow".

Measured without the mouse, against the owner's running desktop app through the
ignored diagnostic `live_pane_titles` (read-only, points given, the cursor never
moved): the main window's three Code panes read their titles in 4.5–15 ms each
("Luviamo projektin tila ja kirjautumisvirhe", "Suno v6 korjaukset jatkuu", "Atlas
kehitys ja kirjautumisongelman ratkaisu"), every point marked as the desktop app's
window. The first query of a run found nothing: it is what wakes Chromium's
accessibility tree. On the same screen the owner had three sessions open in windows
of their own, whose pages are named with the session titles — the reason for the
amendment. clippy clean, 114 tests (9 new: the header title, the page title, the
pane class token, the header points, title matching, the claude.exe image, the
known-pane and miss holds, the transcript title). svelte-check 0 errors, 0 warnings.

Observed on the release build (main `23b2d01`, rebuilt 15:15, launched from a plain
PowerShell; the cursor moved with `SetCursorPos` with the owner's leave and put back
afterwards; the drawer read over CDP). The Sessions table named every live Desktop
session by its title. By the time of the check the owner's session windows stood over
the main window, so the three points landed on windows of their own — the amended
path:

- Three moves, three reads (12.0, 4.5, 4.1 ms), each choosing its session: "Virus-
  seuranta näkymät ja tiedotteet", then "Tilastosilta Projektin tilanteen
  tarkistus", then Virus-seuranta again; the row bold, the note "… is chosen by
  Follow", the switch's line naming the title.
- A choice by hand (another row) held through a re-check 5 s later with the cursor
  still in the same window: one read, no new choice.
- Over the dock: no read, the choice held. Back to a point in the same window: no
  read (the known rectangle held).
- Switch off: moving to another window changed nothing ("off: the choice is yours
  alone"). Switch on: the window under the cursor was chosen at once.
- Cost with the cursor still for 10 s: no UI Automation read; ReviewGlass used 1.14 s
  of CPU (the glass rendering in Follow) against 0.22 s with the glass off. The
  desktop app used 10.5 s with Follow on and 15.7 s with the glass off: its load is
  the owner's running sessions, and Follow's share is not separable from it.

One crash on the way: the first launch of the rebuilt exe died about a second after
start (Windows Error Reporting: 0xc0000409 in reviewglass.exe, the release build's
panic-abort) while the build agent's readiness probe was already calling the dock's
state command; the second launch stayed up. The release build's stderr goes nowhere,
so nothing said why: a panic now leaves a line in `~/.reviewglass/panic.log`, and
the cause is to be read from there.

## Session 6: the latest edit in a colour of its own — 23.9.2026 (0.1.0)

The owner had used the drawer, the handle and the session choice the day before:
"the direction is right; the Diff view is fine". The wish: see the code that is new
in its own window, or in the diff in a different colour — ReviewGlass's own effect,
nothing written into the files.

In a tracked file the Diff tab measures against HEAD, so the latest edit and every
earlier uncommitted change looked the same. What was missing was a memory of the file
as it stood at the previous edit.

- **The diff loop remembers every listed file.** The working copy is kept in memory
  for every file in the list that reads as text within the 512 KB cap — tracked files
  too, no longer only those git has no baseline for — and dropped with the view. Each
  view carries `fresh`: the lines the latest edit brought, 1-based in the working
  copy, measured against the remembered copy (`similar`, 250 ms timeout, line endings
  normalised). At the first sighting every line the diff adds is fresh, and the view
  says so (`fresh_from_previous`).
- **A highlighter.** The Diff tab paints the fresh lines yellow with a darker bar at
  the left — in the Hunks view over diff2html's rows by their new-side number, in the
  File view over the green tint — and older uncommitted additions stay diff-green. A
  legend under the header names both colours and counts the new lines.
- **New: the new code alone.** A third view beside Hunks and File shows only the
  fresh lines, as they stand now, in runs with their line numbers and "lines a–b
  unchanged" between them; a named empty state when the latest edit only removed
  lines. This is the "own window" of the wish, inside the drawer: the drawer is one
  window (adr.rg.020) and can now be made as large as the work area (adr.rg.021).
- **File and New pin their file.** With no file clicked, the Diff tab follows the
  newest edit; an edit to another file used to take an open File view away. That was
  the one-time fall-back to the hunks seen on 20.9.2026: the build agent's own edit
  to `Diff.svelte` landed between two writes of the watched script.

Measured: cargo clippy clean, 105 tests (4 new: fresh lines by content across line
endings; a tracked file's latest edit apart from older uncommitted work; fresh lines
outside a repository; the state remembering a tracked file between edits);
svelte-check 0 errors, 0 warnings.

Observed on the release build (main `6ceb181`, the shortcut's exe rebuilt 14:29,
launched from a plain PowerShell with the owner's leave, driven over CDP, no mouse): a
throwaway repository with one committed file, edited twice through this session's own
Edit tool so the hook fired as for any agent edit.

- First edit (four lines added, one changed): the view `changed`, fresh 1, 2, 3, 5,
  `fresh_from_previous` false; the Hunks view painted exactly those four rows
  (rgb 255 241 168), the legend "new — the first edit ReviewGlass saw of this file (4
  lines)"; File the same four lines; New the three runs with "lines 4–4 unchanged".
- Second edit (three lines): with New open, it re-read in place and showed lines 9–11
  alone, "new in the latest edit (3 lines)". The HEAD diff held seven added lines; the
  three fresh rows were yellow and the first edit's four green (rgb 221 255 221), the
  legend naming both; File the same split.
- With File open on that file, a write to another file put the other file at the top
  of the list and left the view where it was: File, the same file, lines 9–11 yellow.

The owner decided the same day that P6 (the explain backend, local or remote with the
user's own key) comes before P5 (cache and PR panels), since the hawk eye stands on
P6's backend.

## Session 5 (continued): the owner's proposal — a drawer sized by hand, a chosen session, and the column's session read from the pane — 20.9.2026 (0.1.0)

The owner followed a script being written in the Diff tab and wrote up what the tool
should do next: the code showed only the left edge of each line and the drawer could
not be enlarged; with five sessions live, one should be choosable on the Sessions tab
and the Diff tab should show that one alone; Follow should choose the session of the
column the glass is on; and, later, a "hawk eye" — an AI watcher through a key of
one's own — should read the columns and the code as they change and raise what looks
wrong. "Now the benefits this tool was started for begin to show."

- **The drawer is sized by hand from its free corner** (adr.rg.021, Atlas #319,
  supersedes adr.rg.020's "a setting, not a drag"). A visible handle (◢ ◣ ◥ ◤, named)
  in the corner diagonally opposite the snapped one; dragging it resizes the window
  with the operating system's own resize, the snapped corner staying put; the size
  persists as `dock.drawer_width` / `dock.drawer_height` and is what the drawer opens
  to next time. Resizable only while open, between 640 × 344 and the work area;
  closed, the strip cannot be resized. The Diff tab's file list stops at 260 px, so a
  wider drawer goes to the code.
- **A chosen session filters the Diff tab.** The Sessions table's first column is a
  radio: the header's for all sessions, a row's for that one, the chosen row bold in
  the accent and the note under the table saying what the choice means. The choice is
  module state shared with the Diff tab (not persisted: sessions come and go); the
  Diff tab shows the chosen session's views alone with a line saying so and "show all
  sessions" one click away, names the session when it has no edits, and the Sessions
  tab names a chosen session that has left the table with the same way out. Nothing
  clears the choice but the user.
- **Follow → the column's session: measured, not built.** Pixels cannot say which
  session a column belongs to, so the question was whether the desktop app's
  accessibility tree can. A read-only UI Automation probe (PowerShell, no mouse) says
  yes: the Code panes are groups named "Primary pane" / "Secondary pane" (class
  `dframe-pane`) with real bounding rectangles, and a point on a pane's header row
  hits a button named "<session title>, rename session", with "<project>, <branch>"
  beside it. Structure, never content — adr.rg.006 stands — and only the header row
  would ever be read, since the chat's text is exposed too. Walking children from the
  window returns nothing; reading by points works. To be decided as an ADR (UI
  Automation as a read source) before it is built as a Rust read at (column centre,
  pane top + 24 px) when Follow's pane changes.
- **Hawk eye: a vision, recorded.** It fits adr.rg.002's pluggable backend (local or
  remote, one's own key), but a continuous send of every change is a different
  privacy line from today's "one hunk, on demand, payload disclosed" and needs its own
  decision. Into spec v3's roadmap as a vision item, not built.

Observed on the release build (main `3d3e189`, rebuilt 20:57, launched from a plain
PowerShell, driven over CDP; the drag itself is the OS's, so the size was changed
through the window command and the rest of the chain read): the handle present and
named in the free corner (◣, `nesw-resize`, for a top-right dock); a resize to 900 ×
760 remembered as 900 / 716 in the config and the window's right edge exactly where
it was (x 1652 + 900 = the work area's edge less the margin); the Diff tab's grid at
"260px 598px"; closed, the strip 470 × 44 in the same corner; reopened, 900 × 760
again. Three Desktop sessions in the table; choosing this session made its row bold
(weight 700), the note said so, the Diff tab read "Only project-docs-status-check
(1 of 1) · show all sessions" and listed exactly that session's file; the link
restored all; choosing a session with no edits gave the named empty state with the
same way out. The size was restored to 640 × 620 and the drawer closed afterwards.

## Session 5: the repository was already public; P4b, the whole file around a hunk; the previous edit as the baseline where git has none — 20.9.2026 (0.1.0)

The session opened from the cold-start list and found one thing nobody had picked up:
the Atlas project thread's line of 17.9. that the repository is public by the owner's
decision (name probes that day: web search, GitHub and npm empty; crates.io refused
the probe), while README, CLAUDE.md, BUILD_INFO and adr.rg.008 still said "private
until P8". Fixed first (PR #21, docs only): the name check still gates P8 — the
installer and the bundle identifier — not the source. adr.rg.008 revised in the model
(Atlas #318, worker deployed), rendered to `docs/adr/`; the thread line marked
handled. The rebase merge rewrote the commit ids, so the ADR's consequences cite a
commit that landed as `9b3df50`; to be corrected with the next model change.

The owner's look at the dock with its drawer, session 4's closing item: everything
works. The one observation was the Diff tab's empty area for a file outside any
repository, and the wish to watch such a file — a script being written — come into
being, its code live.

- **P4b: the whole file around a hunk, read-only.** `panel_file_view(path)`
  (`src-tauri/src/diff/file.rs`) reads the working copy once and hands it over with
  the last diff's marks: the lines it added, the positions it removed lines before,
  the hunks by their new-side start. Only a path the diff loop has listed since start
  can be opened, so the panel's IPC cannot be turned into a file reader; the
  secret-file denylist, the 512 KB cap and the binary check apply as to a new file's
  diff. The Diff tab's header gains a Hunks | File toggle; File opens at the first
  change, a hunk header in the rendered diff opens the file at that hunk (click, or
  Enter once tabbed to), ‹ › walk the changes with a count, added lines tinted, a red
  cut mark where lines were removed, the current change's line number in the accent.
  Picking another file returns to its hunks. A `diff:update` re-reads an open file,
  so a file being written updates in place.
- **The previous edit is the baseline where git has none.** A file outside any
  repository, or not yet tracked, used to show "not inside a git repository" with
  nothing, or the whole file as new on every edit. The diff loop now remembers the
  working copy of such a file at its previous edit (in memory, text within the cap,
  one per listed path, dropped with the view) and shows what the latest edit brought
  against it, as a unified diff in git's form (the `similar` crate, Apache-2.0); the
  first sighting shows the whole file as new. `DiffView.baseline` says which — `head`,
  `last-edit`, `whole-file` — and the view's header says it in words; a write of the
  same content says "no change since the previous edit". Nothing is written for this
  either.

Measured: cargo clippy clean, 101 tests (7 new: marks by new-side line, removals-only
and the synthesised addition, the working copy with its marks, refusals reading
nothing, the previous-edit baseline outside a repository, an untracked file's second
edit measured from its first, the state remembering between edits); svelte-check 0
errors, 0 warnings.

Observed on the release build (main `a42aefa`; the shortcut's exe rebuilt 20.9.2026
20:24, launched from a plain PowerShell, driven over CDP with the owner's leave while
they were away from the machine): a script written under the profile root, outside
any repository, seven times.

- The first write listed the file 0.11 s after the hook's clock, as `outside git,
  +21`, the header saying "the whole file, new", 21 added lines rendered.
- The second write showed 0.24 s after the hook as `+13 −3`, "since the previous
  edit", two hunks rendered with 13 added, 3 removed and 15 context lines; the same
  figures from the core (`panel_file_view`: 13 added lines, cuts before lines 8 and
  25, hunks at 2 and 13). A path never edited is refused: `not-offered`, "not a file
  the agent has edited since ReviewGlass started".
- The File toggle opened the working copy at its first change: 31 lines, the 13
  added lines tinted, the two cut marks in red, "1/2"; › went to line 13 and ‹ back
  to 2.
- With the File view open, the fourth and fifth writes re-read it in place (33 → 34 →
  37 lines, the marks following, the list's counts too), the drawer's DOM not
  re-mounted. After the third write the view had fallen back to the hunks once; that
  did not reproduce in two further tries and stays an open observation.
- The hunk headers were not wired: diff2html marks the header's two cells `d2h-info`
  and the inner div only `d2h-code-line`, so the effect matched nothing. Fixed
  (`a42aefa`), rebuilt, seen: two header rows with the title, a tab stop and the
  pointer; a click on the second opened the file at line 25 ("2/2", scrolled 163 px);
  back on Hunks the rows were wired again; Enter on the first row opened the file at
  line 5 ("1/2").

A synthetic DOM click does not open the drawer, because the strip's button acts on
pointer-down; a real press does, and the core's `dock_drawer` command served from CDP.

## Session 4, closing: a visible way out — 19.9.2026 (0.1.0)

The owner's last observation of the session: the dock has no quit button, and the
drawer's ✕ closes only the drawer. Quitting lived in the dock's right-click menu and in
the tray — a mechanism without its affordance, against this repo's own rule. The strip
now ends in a ✕ that quits ReviewGlass for real (the glass, the drawer, the process),
red on hover so it is not mistaken for the drawer's toggle beside it. The menus and the
tray keep their quit items.

Session 4 closes here: the hook spike, P4 built and observed, the spool moved
(adr.rg.019), P2's exit criterion met, the drawer (adr.rg.020). Next session starts
from the owner's look at the dock with its drawer, then P4b and spec v3.

## Session 4 (continued): the panel is the dock's drawer, in the dock's own window — 19.9.2026 (0.1.0)

The owner's verdict on the Diff tab was about the box it came in: the panel was a loose
conventional window, opened beside the dock but not of it, and no real UX design had
been done for it. The panel — Sessions, Diff, Settings — should be attached to the
dock, open from it, move with it, never be two separate windows that can be apart.
Decided (adr.rg.020, Atlas #317): one window that grows, 640 px wide open, the tabs in
the drawer.

- **The dock window is the panel's window.** Closed, the 470×44 strip as before. Open,
  the same window is 640 × (44 + 620): the drawer unfolds below the strip in a top
  corner and above it in a bottom one (the page lays itself out `column-reverse`
  there, so the strip is always the row nearest the screen's edge), snapped to the
  same corner. The Rust side positions the window from the size it is about to have
  before resizing, so a bottom-corner drawer never spends a frame below the screen. A
  drag with the drawer open moves the whole thing, and a snap re-lays it out.
- **The strip's ▤ button opens and closes the drawer** (it reads ▴ or ▾ while open,
  pointing the way it closes); the tray's item and left click, the glass's bar button
  and its menu all open the same drawer — there is no other window. The tabs sit in
  the drawer's first row; the last tab is remembered (`dock.drawer_tab`), the drawer
  starts closed at every start. Its height is a setting (`dock.drawer_height`, 620),
  not a drag.
- **Four windows, not five.** The panel window, its close-to-hide handling, its
  size-on-resize command and `place_panel` are gone; the panel's components moved to
  `src/lib/panel/` and mount inside the dock route; the diff loop's update event goes
  to the dock. The Diff tab's list and hunk are sized for 640 px and scroll inside the
  drawer's height. The usage poll runs every 2 s while the drawer is open and every
  5 s while it is a strip.
- The drawer is excluded from capture with the dock, so it can never appear inside
  the glass.

Verified on the release build, launched from a plain PowerShell (adr.rg.019's rule)
and driven over CDP without touching the cursor: no panel window exists; the strip is
470×44 at (8,8) with no drawer in the page; opening gives 640×664 at (8,8) with the
tabs Sessions · Diff · Settings and the strip as the top row; the Diff tab remembered;
a hook event appears in the drawer's Diff tab with the hunk rendered; moved to
(1500,900) and snapped, the open window sits bottom-right with its bottom on the work
area's edge and the strip as the bottom row; closed, the strip is 470×44 in that
corner; `panel_show` (the glass's and the tray's route) opens the drawer on the
remembered tab.

## Session 4 (continued): P2's exit criterion met — five concurrent CLI sessions — 19.9.2026 (0.1.0)

Open since 11.9.: "five concurrent sessions in the panel with correct shared-vs-attributed
semantics". The owner asked whether the build agent could run the CLI sessions itself.
It can: a Claude Code CLI started under a pseudo-terminal (Windows ConPTY, `pywinpty`)
believes it is interactive, renders its status line and runs the collector — print mode
never does (4.1). No window, no focus taken; the owner's screen and mouse untouched.

- **Method** (`scratchpad/cli_sessions.py`, kept out of the repo): five `claude --model
  haiku` sessions in five throwaway directories, each driven through its ConPTY — the
  trust dialog answered (its default is "No, exit"; the marker is moved to "Yes" and
  checked before Enter, since a redraw can put it back), one prompt ("reply with one
  word") sent once the input box is idle, the reply awaited by the collector's own
  rendered line (`ctx 23% · 5h 9%`) appearing on the session's screen. About 0.02 $ of
  Haiku per session.
- **Measured, 19.9.2026:** five records in `~/.reviewglass/spool/sessions`, one per
  session, each carrying `rate_limits` with the same figures — 5-hour 9 %, 7-day 55 %,
  the same `resets_at` — and its own cost (0.016–0.026 $) and context (23 %). The
  app's own reader (`session::read_all`, the code the panel renders, run through the
  diagnostic test `live_reading` while the sessions were alive) listed all five as
  `Cli / Both` with cost and context per session and the quota flag set, beside the
  agent's own Desktop session and the owner's second one through the transcript
  channel, and the previous runs' sessions still inside the 10-minute TTL as
  transcript-only. Shared gauge, per-session attribution, never blended.
- The first three attempts failed for reasons worth a line each: the prompt sent
  before the input box existed (no reply, a first-call record with no `rate_limits`);
  a `\r` typed into a heredoc arriving as a real carriage return; one session's trust
  dialog answered while it was redrawing.

The dock's gauge shows the 5-hour figure again; the panel's Sessions tab lists the
sessions while their records are younger than ten minutes.

## Session 4 (continued): the spool moves to the profile root — the owner saw nothing, and why — 18.9.2026 (0.1.0)

The owner opened the Diff tab and asked for an edit; nothing appeared. The hook had
fired — the event file was there, from the build agent's shell — and the app read an
empty directory at the same path.

- **The cause** (adr.rg.019). The Claude desktop app is a packaged (MSIX) application,
  `Claude_pzs8sxrjxfjjc`, and Windows virtualises AppData for a packaged process and
  every child it starts. The Desktop Code tab's sessions, the hooks and collectors they
  run, and the build agent's own shell all wrote `%APPDATA%\ReviewGlass` into
  `%LOCALAPPDATA%\Packages\Claude_…\LocalCache\Roaming`, visible only with the package
  identity; the app started from its shortcut read the real `Roaming`, where the
  directory did not exist — `hook_installed: false`, `collector_installed: false`, and
  every event unconsumed. The app's own config directory escaped because the real app
  had created it first: virtualisation merges what exists and redirects what is new.
  The profile root is not virtualised (`~/.claude` is real for everyone), so the spool
  moved to **`~/.reviewglass/spool`**, beside the collectors' binaries, in the one
  function the app and both collectors share (`spool.rs`). Spec 6.1's "plain files
  under the user profile" is now literally true.
- **Measured across the boundary**, the way the owner launches the app (a plain
  PowerShell `Start-Process` of the release exe, remote debugging on): `hook_installed`
  true; one `Edit` from the build agent's Desktop session — the real path, the hook run
  by Claude Code — appeared in the Diff tab within the first poll (0.06 s after the
  edit's tool call returned): `gauge.rs`, `changed`, `+10 −3`, session id the agent's
  own, the hunk rendered; the event consumed. Before the move, the same launch showed
  nothing for four events in a row. `collector_installed` is now false until a CLI
  session runs the reinstalled statusLine collector, which is the honest state: the
  P0 spike's session record had lived in the package cache all along, visible to the
  agent and never to a plain process, unnoticed because no CLI session had been run
  outside the desktop app since.
- **A rule for every check from here on:** the app under test is launched the way the
  owner launches it (Explorer or a plain PowerShell), never from the agent's shell,
  which is itself a child of the packaged app. A check that has passed only from the
  agent's shell has proved the mechanism, not the delivery.
- Both collectors rebuilt and reinstalled under `~/.reviewglass/bin`; the spool data
  in the package cache is abandoned. The installer (P7) inherits the rule: nothing
  shared lives under AppData.

## Session 4 (continued): P4 built — the events reader, the diff service, the Diff tab — 18.9.2026 (0.1.0)

Built in the background while the owner had the machine, so nothing here has been seen
on screen yet; the exit criterion (an agent edit in the panel within ~1 s) is to be
observed, as P2's was.

- **The events reader** (`src-tauri/src/diff/events.rs`, the events half of
  `rg.spool-watcher`): consumes `spool/events/*.json` oldest first into `ChangeEvent`s,
  field by field (adr.rg.011; only `ts` is required), retries a file that will not
  parse once and then leaves it to the collector's prune, deletes what it has read, and
  consumes events from before the app started without reporting them — the live diff
  is live; what happened before it watched is git's to tell.
- **The diff service** (`src-tauri/src/diff/mod.rs`, `rg.diff-service`): the denylist
  first (`.env*`, `*.pem`, `*.key`, `id_*`, `*.tfvars` by default, in the config as
  `diff.denylist`, matched against the file name, case-insensitively) — a denied path
  is listed as touched but never handed to git; then `git rev-parse --show-toplevel`
  for the repository, `ls-files --error-unmatch` for tracked-or-not, `diff HEAD` scoped
  to the path for the unified text and `--numstat` for the counts. A new file is shown
  as the addition it is, synthesised in unified form (size-capped at 512 KB, binary
  detected); a path outside any repository, a deleted file, a binary, a file identical
  to HEAD and a git error each get their own status and a reason in the user's terms.
  Git runs without a console window (`CREATE_NO_WINDOW`; this is a GUI process). The
  loop runs on its own thread every 300 ms; every event for one path within a tick
  becomes a single diff, which is the debounce; the views (30 at most, one per path,
  newest first) go to the panel with a `diff:update` event.
- **The Diff tab** (`src/routes/panel/Diff.svelte`): the files touched since start,
  newest first, each with `+N −M` or its status word, the tool and how long ago; the
  selected file's diff rendered by **diff2html** (MIT; its dependencies `diff`,
  BSD-3, and `@profoundlogic/hogan`, Apache-2.0), not hand-rolled (spec 6.2). Three
  empty states, each with its reason: the hook collector has never run (its events
  directory does not exist), no edit since ReviewGlass started, or a file git cannot
  show (the reason from the service).
- Eleven new tests, four of them against a throwaway git repository: a tracked edit
  gives `changed` with +2 −1 and the hunk text; a new file gives `untracked` with the
  synthesised addition; unchanged, missing, denied (the file exists and git is never
  asked), binary and outside-a-repository each give their status. 94 tests in all;
  the frontend bundle builds with the renderer.

- **Observed on the release build** (`0.1.0 31dc6d0`, the shortcut's exe), once, with
  the owner away from the mouse: the panel opened on the Diff tab shows the named
  empty state; a one-line edit to a committed file in a throwaway repository, with the
  collector run on the PostToolUse payload an agent's edit produces, appeared in the
  panel **0.23 s** after the hook ran — `probe.txt`, `changed`, `+1 −1` (the file's
  only line had no trailing newline, so the append changed it rather than adding to
  it), the unified text carrying the line, diff2html rendering it as one deleted and
  one inserted line; a `.env` written next to it was listed as `denied` with no text.
  The exit criterion (an agent edit in the panel within ~1 s) is met on the
  synthesised path; the owner's own edit from a live session is the same path with
  the hook fired by Claude Code, which the spike already measured.

## Session 4: the hook spike — PostToolUse fires on both surfaces — 18.9.2026 (0.1.0)

P4 (live diff) opens with the measurement the topology had assumed and P0 had never
made: section 6.1 put the PostToolUse hook under "CLI sessions only", next to the
statusLine, but 4.1 measured only the statusLine and the native diff panel. The primary
surface is the Desktop Code tab (adr.rg.003), so the answer decides P4's shape.

- **`hook-collector` built** (`src-tauri/src/bin/hook.rs`, `reviewglass-hook.exe`,
  installed beside the statusLine collector under `~/.reviewglass/bin`). A native binary
  (adr.rg.010): reads the PostToolUse JSON from stdin field by field (adr.rg.011), writes
  `spool/events/<ts>-<tool_use_id>.json` with the session id, the transcript path, the
  cwd, the tool and the file path — **never the edit's content** (`old_string`,
  `new_string`, a Write's `content` stay in the payload and go nowhere) — exits 0 and
  prints nothing. An unparseable payload still leaves an event with the byte count and
  the reason, so "ran and failed" is never mistaken for "never ran". It prunes events
  older than an hour on every run, so a spool nobody reads stays a handful of files.
  Configured in `~/.claude/settings.json` (backup `settings.json.bak-reviewglass-p4`)
  with the matcher `Edit|Write|MultiEdit|NotebookEdit` and a five-second timeout.
- **Measured, the same way 4.1 records its rows:**

| Question | Surface | Result | Date |
|---|---|---|---|
| Does `PostToolUse` fire? | Desktop Code tab | **Yes.** Claude Code 2.1.274, session `entrypoint: claude-desktop`. One `Write` from the build agent's own session produced `spool/events/1789740911042-toolu_01HQ….json` with the session id, the transcript path, the cwd, `tool: Write` and the file path, 1 501 bytes read from stdin. The session had been running when the hook was configured; it fired without a restart. | 2026-09-18 |
| Does `PostToolUse` fire? | Terminal CLI (print mode, `claude -p`) | **Yes.** Claude Code 2.1.268, `entrypoint: sdk-cli`. One `Write` produced its event the same way. The statusLine did not run in that session, as 4.1 already said of print mode. | 2026-09-18 |

- **Consequences.** The hook is the live diff's primary trigger on *both* surfaces;
  the "CLI sessions only" bracket in 6.1 was a diagram's assumption, not a
  measurement, and moves to "both surfaces" in spec v3. The transcript's tool records
  are not needed as a trigger, so the rule that only session state is ever read from a
  transcript stands untouched. The filesystem watcher (5.4) stays what it was: the
  agent-agnostic fallback for v2. A third `entrypoint` value exists, `sdk-cli`, which
  the transcript reader maps to `Unknown` by design (a new surface is exactly what a
  guess would get wrong); how the panel treats such sessions is a P4 question.
- **Planned extension, from the owner:** after the hunk view, a read-only view of the
  whole file around the change — the diff tab shows the hunks with context (the spec's
  `DiffView`), and a "whole file" toggle opens the file at the hunk. A read surface
  still; nothing is written. Recorded in the roadmap for spec v3 as P4b.

Next in P4: `spool-watcher` grows an events reader (`ChangeEvent`), `diff-service`
runs `git diff` scoped to the path with the debounce, the untracked case and the
secret-file denylist, and the Diff tab renders `DiffView` with an existing diff
renderer. Exit criterion unchanged: an agent edit appears in the panel within ~1 s.

## Session 3 (continued): the second recording, and the dock holds the glass — 17.9.2026 (0.1.0)

The owner recorded again with build `2ed3568`: 50 s in Follow
(`docs/measurements/follow-2026-09-17-owner-2-follow.log`) and 36 s in Lens
(`…-owner-3-lens.log`; the lens does not scan, so there is nothing to hold and nothing
to measure beyond the ride). What the Follow recording says:

- **Reading is calm now.** From 9.6 s to 45 s — the reading itself — the window did not
  resize once. The lock held the right edge of the column at 1463 at 2010 on all 43
  scans while the band read 1975 on twelve of them (a 35 px range); the column at 2011
  at 2557 or 2560 against the band's 37 px range; `none` reached the lock once in 146
  scans (three were read). Seventeen changes reached the glass in 50 s against fifty in
  84 s before, and every one between the settling of the first six seconds and the end
  was a "none" decision for Fit.
- **What remained was the trip to the dock.** At 45–48 s the cursor went to the dock's
  corner to stop the recording; over the dock the band read 0..1456 (the wide-column
  wait held that) and then 0..912 — 36 % of the screen, so it widened at once, to
  1374 px. Eleven of the 146 scans had the cursor over the dock; seven of 218 in the
  first recording, and the rest of that recording's top-strip readings came from the
  strip right beside it.
- **The dock holds the glass.** While the cursor is over the dock, Follow holds its
  source rectangle and scans nothing, as it does while the pointer is over the glass
  itself: reaching for the dock is not reading. The rider thread, which watches the
  cursor anyway, reports the dock's rect to the engine. Replayed against both
  recordings with the dock's scans left out: the second recording's widening to
  1374 px is gone (880 → 825 → 1326, the last with the cursor in the sidebar on the way
  out), the first recording's numbers hold (48 changes to 22, no `none` to the lock).
- **A pause keeps the column's memory.** The tracker now forgets its column only when
  the lock is switched off; a hover, a menu or the dock keeps the furthest line in
  memory, which ages out by itself, so a column comes back after a trip to the dock
  exactly as it was.
- **And the dock's Still has a meaning.** With the source held over the dock, Still
  from the dock freezes what the glass was showing before the cursor left for the dock
  — the answer to the question left open this morning, to be confirmed by the owner
  and, if kept, recorded as a decision.

Both replays are pinned in Rust tests (`replay_of_the_first_recording`,
`replay_of_the_second_recording`), scans over the dock skipped as the engine now skips
them. Verified on the release build over CDP: in Follow, the picture's hash is unchanged
while the cursor sits on the dock. The return to following was not proven by that run
(the check moved the cursor vertically over a white page, which hashes the same twice),
and no further live run was made: the owner was working at the machine, and a
verification that takes the mouse is an interruption (LESSONS).

## Session 3 (continued): the column holds — three tunings from the first recording — 17.9.2026 (0.1.0)

The owner's call on the three proposals: all three as one change, verified against
the recording before recording again.

- **The right edge is the furthest line in memory** (`capture/track.rs`,
  `ColumnTracker`, between the detector and the lock). Per column — the same left edge
  within 8 px — the right edge the lock holds is the widest reading of the last ten
  seconds, not the widest in the current 400 px band. The left edge stays as read; it
  never moved in the recording.
- **A lost column is held for two seconds.** A `none` with a column in hand keeps that
  column; a found column replaces it at once, so a column switch goes column to column
  with no cursor-centred picture in between; after two seconds of `none` the lock lets
  go. The tracker resets whenever scanning stops (lock off, hover, a menu), so a column
  is never remembered across a gap.
- **A wide column waits.** In Fit, a widening to a column wider than half the screen
  waits three seconds — longer than the lock's hold on a lost column, so a reading that
  only persisted through a hold never widens the glass. Everything narrower widens at
  once, as before. (Proposed as "a widening beyond +25 % waits"; against the recording
  that would have delayed the owner's own switch from a code column to the chat column,
  +68 %, by three seconds, while the case that hurt was the 1497 px reading at the top
  of the screen. The screen share is the better test.) Where the 1497 px readings came
  from: the cursor's trips to the dock and the tab strip, y below 110, where the band is
  a quarter title bar and the sidebar's gutter is uniform in 75 % of the slices, under
  the 80 % a plain gutter needs — so sidebar and chat merged into one "column".

Verified against the recording, twice. A Rust test replays the 218 scans through the
tracker (`replay_of_the_first_recording`) and pins the numbers; a Python replay of the
same scans through the old and the new Fit rules counts the resizes.

| | raw readings / old Fit | tracked / new Fit |
|---|---|---|
| changes told to the glass | 50 | 23 |
| `none` reaching the lock | 12 | 0 |
| right edges held in the column at 1463 | 1998, 2001, 2010, 2036 | 2010, 2036 |
| window resizes in 84 s | 9 | 6 |
| widths over 1500 px | 2 (2252, twice) | 0 |
| width sequence | 825 → 866 → 826 → 609 → 1378 → 2252 → 828 → 2252 → 825 | 825 → 866 → 830 → 609 → 1378 → 828 |

What remains in the new sequence is the owner's own movement: the 866 is the 2036 px
line, held for ten seconds and then let go (830); the 609 and the 1378 are the left
column and the chat column. The 23 changes are column switches and a right edge growing
to a longer line. The scan line in the log now carries both readings, `pane=` from the
band and `lock=` from the tracker, and the reader shows both side by side.

Next: the owner records again with this build in the same situations, and the same
reader says whether the picture is calm; then the recorder goes.

## Session 3 (continued): a measurement log for Follow — 17.9.2026 (0.1.0)

Observation 1 — Follow still drifts and the text in the glass changes width — is to be
taken as one conversation with measurements (the owner's ask). The measurements need a
source, so this is the instrument: temporary tooling, to be removed once the tuning is
settled.

- **The log** (`src-tauri/src/measure.rs`): one line per event, seconds since switch-on
  first. `scan` is every run of the detector with the cursor and the column it read
  (`x0..x1/width` or `none`) and whether the reading counted as a change beyond the
  8 px jitter; `src` is the source rectangle when it moved, at most ten a second, with
  the mode and the hover and hold flags; `pane-event` is what the glass was told;
  `fit` is Fit's decision from the glass page (the column, the zoom, the width it
  wants against the width it has, and `widen`, `shrink`, `shrink-wait`, `none` or
  `skip` with the reason); `view`, `resized`, `hover`, `hold`, `release`, `mode`,
  `lock` and `fit-toggle` are the state changes around them. Structure only: never a
  pixel, never a character of text.
- **The affordance**: Settings → *Measurements* → "Record Follow measurements", with
  the path shown (`%TEMP%\reviewglass-follow.log`). Off by default; switching it on
  starts the file over; it stays on across a restart (a new file per run) and stops
  itself after 200 000 lines. Nothing is written while it is off — one atomic load on
  the hot paths.
- **The reader**, `scripts/analyze-follow-log.py`: counts and distributions of the
  detector's readings (width, edges, how long a reading held, the largest edge jumps),
  how often the glass was told, Fit's decisions by kind, resizes and the gaps between
  them, and a timeline of changes. It is what the conversation reads from.
- **Checked on the release build** over CDP: the switch creates the file with its
  header, Follow over a column with the lock and Fit on writes every kind of line
  (13 scans, 5 pane events, 5 Fit decisions, 2 resizes in 14 s of cursor movement),
  and nothing is written after the switch is off. A first hint in that small sample,
  to be confirmed on the owner's reading: the detector alternated between the column
  and `none` as the cursor moved down the same column, and with `none` the lock has
  nothing to hold, so the source rectangle fell back to the cursor's x — a sideways
  jump that Fit never sees (it keeps the width on `none`).

- **Record and Stop, the same evening.** The owner's first recording came in through a
  checkbox and a quit; a recorder that looks like one is easier: a red **Record**
  button that turns into **Stop**, the elapsed time and the line count ticking beside
  it, and every recording its own file named by its local start time
  (`reviewglass-follow-YYYYMMDD-HHMMSS.log`), so a new one never overwrites the last
  and a restart never truncates it (the first version did both, being a persisted
  setting that started the file over). A recording ends with Stop or with the app.
- **The first recording** (84 s, 218 scans, 50 pane events, 9 resizes; kept as
  `docs/measurements/follow-2026-09-17-owner-1.log`) says three things, each a
  separate cause of restlessness:
  1. *The right edge flickers, the left edge never does.* In the column at x 1463 the
     right edge read 2010 (58 times), 2001 (22), 1998 (3) and 2036 (3): a 38 px range;
     in the column at 2011, 2523 to 2560, 37 px; the left edges were exact every time.
     Each flicker crosses the 8 px jitter, reaches Fit, and Fit's 16 px slack on the
     window is 11 px of column: sixteen shrink-waits were scheduled and cancelled, and
     one outlier reading (2036) widened the glass at once from 825 to 866 px and let it
     narrow back two seconds later. The "level of the line that reaches furthest" is
     read per band, so it changes with every scroll.
  2. *A `none` inside a column throws the picture sideways.* 12 of 218 scans read
     `none` with the cursor inside a column it had just read; Fit keeps the width on
     `none` as designed, but the lock has nothing to hold and the source rectangle
     falls back to the cursor's x — 548 px at t 35.4, 180–190 px and back at 37.6 and
     40.5–41.0. That is the drift.
  3. *The top strip reads as a 1497 px column* (0..1497 at y below 110, 58 % of the
     screen, under the 70 % rule) and the glass widened at once to 2252 px, twice.
  Proposals, to talk through: a per-column memory of the widest right edge over the
  last ten seconds (the furthest line over time, not per band); the lock holds its
  column on `none` while the cursor stays inside it and lets go when the cursor leaves
  or after two seconds; and a widening beyond a quarter of the current width waits
  like a narrowing does.

## Session 3: a still that holds, a menu that stays put — 17.9.2026 (0.1.0)

Three of the four observations from session 2's close (2, 3 and 4), taken as one change
in the engine and the rider, and a fourth cause found on the way that sat under two of
them.

- **Still from the dock was black** (observation 3). `dock_activate("still")` on a
  glass that was off froze an engine that had published no frame: the still flag
  stopped every frame before one had arrived. A freeze now asks whether a frame is *in
  hand* — the capture is running and has published since it attached — and with none
  it lets one frame through and starts the hold after it, the path a still restored
  from disk already took. Leaving a still cancels a freeze still waiting for its frame,
  or the next frame would have frozen a glass that was following again. Semantics as
  they fall out: Still from the dock is a still of where the glass last looked, since
  at the click the cursor is on the dock; at a first start with nothing looked at yet,
  the top-left corner of the screen. What the dock's Still *should* mean is open.
- **The picture and the lens hold while a menu is open** (observations 2 and 4). Every
  ReviewGlass menu — the glass's right-click menu, the `Aa` sizes, the dock's — holds
  the engine for as long as it is open: no frame is published, the source rectangle
  stays where it was at the click, the pane scan pauses, and the rider does not move
  the lens, so the menu no longer has to be chased. `popup` blocks until the menu
  closes, so the hold is a bracket around it; a pick reaches `on_menu` afterwards
  through the event loop, inside a 120 ms grace in which nothing is published either,
  so a frame composed while the menu was closing cannot slip into a still. After the
  grace the next frame is forced through. "Freeze this picture" therefore keeps the
  frame that was right-clicked on — never the menu.
- **The canvas was wiped on every state change** (found on the way). `reportView`
  assigned the canvas size on every relayout, and assigning a size clears a canvas. A
  following glass repaints within a frame; a still gets no frame, so it stayed black —
  and that is why the old still showed the menu: the last frame published before the
  freeze, menu and all, was the one that refilled the canvas after the wipe. The canvas
  is now sized only when the picture area really changed, and the last frame is painted
  back at the new size, so a resized still scales instead of going blank.

Measured on the release build (warm launch, the second start after the build), from
outside over CDP and window rects, with the owner's mouse in use at the same time — so
every check compares two reads taken in the same state, never a read from before a menu
with one from after it:

- Still from the dock with the glass off since start: still mode, a picture within
  0.6 s, the same canvas hash a second later. Off, then Still again: a picture within
  0.3 s.
- Lens with the menu open: the window rect unchanged after the cursor moved 500 px and
  the canvas hash unchanged; "Freeze this picture" picked from the menu by keyboard:
  the still's hash equals the hash read under the menu, holds a second later, and the
  window is where the lens was.
- Follow with the menu open: the canvas hash unchanged; after Esc the glass is still
  visible and following, and the hash changes with the cursor again.
- The first run of the same checks, before the canvas fix, showed the still as a black
  canvas (hash 0) after the menu pick — the wipe made visible by the hold, which had
  taken away the pending frame that used to refill it.

Four new engine tests (a freeze without a frame waits for one, a freeze with one holds
at once, leaving a still cancels a pending freeze, a hold pauses and a release forces
the next frame); 72 tests in all. Observation 1 (Follow restless, the width changes)
is untouched and is the next conversation, with measurements.

## Session 2, closing: observed with the dock in use, not yet fixed — 13.9.2026

The owner's verdict at the end of the day: "the direction is good now." Four things
seen in use, recorded here as the start of session 3, in the owner's order:

1. **Follow still drifts, and the text in the glass changes width — restless.** The
   two-second shrink delay and the anchored edge were not enough. To be taken as one
   conversation with measurements (the owner's ask): candidates are a longer hold, a
   width that only ever grows within one column visit, Fit off by default with a
   one-click fit, and row snapping so the picture moves by whole lines.
2. **Lens: a right-click should hold the lens still while the menu is open.** The menu
   pops at the cursor, below and to the right, and the lens rides after the cursor as
   the user reaches for it, so the menu has to be chased. The rider should pause from
   the click until the menu closes (the X, or a pick), then ride again.
3. **Still from the dock is black.** `dock_activate("still")` on a hidden glass freezes
   an engine that has published no frame, so nothing ever shows. "Freeze this picture"
   from the menu works because a frame is in hand. The restore path already solves
   this (`freeze_after_publish`: let one frame through, then hold) and Still-from-off
   must take it. Not intended; a bug.
4. **The still keeps the menu in the picture.** Freezing from the right-click menu
   captures the menu itself — a system popup, not excluded from capture — into the
   still ("Freeze this picture, Leave lens…" visible in it). Freeze the frame from
   before the menu opened, or freeze a beat after the menu has closed.

## Session 2 (continued): the dock — 13.9.2026 (0.1.0)

The owner's verdict after a day with the pane build: the glass, alone on the screen,
demanded attention — it appeared at start wanted or not, its controls sat on the thing
being read, and it resized itself. Agreed: a control panel in a corner, from which the
glass is switched on and off; the glass on a rubber band to it (adr.rg.018, Atlas
#305/#306).

- **The dock** (`rg.dock-window`, `src/routes/dock`): a 470×44 strip, always on top,
  excluded from capture, snapped to a screen corner (top-left by default; dragged
  anywhere it snaps to the nearest corner of its monitor's work area and the corner is
  remembered). One button per glass mode — **Follow · Lens · Still** — lit in the mode's
  colour when the glass is on in that mode; a click on the lit button switches the
  glass off. The account gauge in miniature (5-hour percentage, time to reset, dimmed
  when stale) or the reason there is none ("no CLI session", "not reported yet"), the
  panel button, and the build stamp behind the `RG` mark. Right-click: panel, quit.
- **The glass and the panel start hidden.** `glass.visible` is no longer restored;
  every start begins with the dock alone. The glass's bar keeps its controls
  (adr.rg.013) so the glass can still be left from itself; the tray remains the
  fallback. The glass's state is now broadcast to every window (`glass:state`), so the
  dock's lit button is always the glass's mode, whichever way it was changed.
- **One click, one key.** The `RG` mark on the dock is a switch: a click shows the
  glass as it last was (mode and all), a click on the lit mark hides it. The global
  shortcut does the same from any application — `Ctrl+Alt+G` had existed since session
  1 without being said anywhere; it is now in the mark's tooltip and the dock's menu,
  and the Settings tab lets the owner change it (parsed and registered before it is
  stored; a combination another application holds is refused with the reason and the
  old one stays). Verified over CDP: `last` restores Still after an off; `NotAKey` is
  refused; `Ctrl+Alt+R` takes effect at once and reads in the dock.
- **The panel is the dock's drawer.** The owner saw the panel land in the middle of
  the screen at every click on the shortcut: the single-instance hook still showed the
  glass and the panel (session 1's behaviour). It now brings the dock forward and
  nothing else. And the panel opens beside the dock — under a dock at the top, above one
  at the bottom, flush with its outer edge — at a remembered size (500×620 by default,
  stored when the user resizes it); its position is never stored, the dock's is.
- **Verified on the release build** by reading window rects and the dock's DOM over
  CDP: at start the dock is at (8,8) and the glass and the panel hidden; a second
  launch of the exe changes nothing; `panel_show` opens the panel at (8,58); `dock_activate` Follow shows
  the glass and lights Follow, Still relights, off hides everything; a
  `SetWindowPos` to (1500,900) snapped the dock to (2082,1340) — bottom-right of the
  work area, above the taskbar — with `corner: bottom-right` in the config, and back.

## Session 2: the glass reads the pane — 13.9.2026 (0.1.0)

The owner's verdict on session 1 was that the glass did not yet make the work easier:
it followed the hand sideways while the eye read down a column, and its width was a
guess over panes that are twice as wide with two Code-tab columns as with five. This
session gives the glass a sense of the column (adr.rg.017), without OCR and without a
UI Automation dependency.

- **Pane detection in the capture engine.** `capture/pane.rs`: a 400 px band around the
  cursor is classified column by column as uniform or textured; a uniform run wide
  enough to be a gutter (≥ 28 px), or one that carries a border line, is a boundary;
  the pane is the textured span between the nearest boundaries. Structure, never
  content — the band is scanned in the capture callback and dropped. Seven unit tests
  cover a gutter, a border inside padding, an indentation gap, a caret, a cursor in a
  gutter, a strip too narrow to be a pane, and an empty band. Scans at most 4/s while
  the cursor moves, 1/s while it rests; 8 px hysteresis so the picture never nudges.
- **Pane lock.** In Follow the source rectangle takes its row from the cursor and its
  column from the pane; a pane wider than the source shows its left part, a narrower
  one sits centred. Off, or with no pane found, Follow behaves as before.
- **Fit.** The glass's width follows the pane at the current zoom, capped at the
  monitor minus a margin and kept on the monitor; when the pane does not fit even so,
  the zoom in effect comes down (never below 150 %) and the bar shows it as `150%↓`
  with the reason in the tooltip. The user's own zoom and width are never overwritten
  by a value the fit derived: `glass_set_view` takes a `derived` flag and
  `glass_save_size` skips the width while Fit is on; turning either off restores the
  user's own.
- **The viewfinder** (`rg.finder-window`, `src/routes/finder`): a fourth window,
  click-through and excluded from capture, framed on the engine's source rectangle by
  the rider thread in the Follow colour. It shows what the detector found and where the
  glass is looking, so a wrong guess is visible instead of silent.
- **The bar.** Two toggles, `Pane` and `Fit` (Fit disabled without the lock), and a
  value that says the pane's width in screen pixels or **"no column here"** — the
  reason, not a number, when nothing is found (adr.rg.011 applied to layout).

- **Second pass the same afternoon, from the owner's first look.** The lock is labelled
  **Column**, not "Pane" (a vulgar homonym in spoken Finnish; the code keeps `pane`).
  The **Aa** button opens a menu of bar sizes (100–200 %, the current one checked)
  instead of a blind five-step cycle, and the bar **wraps** to a second row when its
  buttons no longer fit, so a larger size never pushes a control out of sight — checked
  in a 700 px glass at 150 % and 200 %: three rows, nothing hidden.
- **CSP fix.** `connect-src ipc: http://ipc.localhost` was missing: Tauri's IPC over the
  custom protocol was blocked, every first `invoke` failed and fell back to postMessage.
  One first call survived that; two concurrent ones (a relayout effect added this pass)
  both rejected and the poll never started — "Waiting for the first frame…" forever on
  a release build that was fine in dev. Found through WebView2 remote debugging (CDP),
  which is now the way to see inside a release webview (`docs/LESSONS.md`).

- **Start-up race fixed.** The windows in `tauri.conf.json` are created before `setup`
  runs, so the glass's first `invoke` can land before the core has registered its
  state and is rejected with no message; the page then sat on "Waiting for the first
  frame…" for good. It had passed every earlier check because a freshly built exe
  loads its webview slowly enough to lose the race the right way. Measured: the build
  without the fix failed 3 of 3 warm launches from the Desktop shortcut; with the
  retry (`stateWhenReady`, 250 ms steps, the reason shown on the picture after a
  second) 4 of 4 launches show the picture within six seconds.

- **Detector, second version, from the owner's test over real columns.** The right
  Code column was found only in the middle fifth of the screen; near the top and
  bottom the pane jumped to the whole width, and on the left the sidebar and chat
  merged. Two causes, both in the "uniform over every row" rule. (1) A tab strip, an
  input box or a hover highlight crosses every gutter on its rows; the band is now
  cut into 25 px slices and a column is *blank* when uniform in the cursor's slice
  and *strong* when uniform in ≥ 60 % of them (a plain gutter without a border line
  needs ≥ 80 %, so a block indented for most of the band still does not pass). (2) The
  end of a short line leaves a pane's text area blank on the cursor's row too, so a
  blank run reached far into the text and its weakest column sank the whole run; a
  boundary is now the run's strong core alone. The band also slides onto the screen
  at the edges instead of being clipped. Checked offline on a screenshot with the
  Python port of the same rules (`scratchpad/detect2.py`; live and port agree on the
  same screen): the right column 1896–2470 px and the middle column 1208–1842 px at
  every height from the tab strip to the input box, where the first version had
  found them at one height in five. Fourteen detector tests.
- **Margins, and an edge that does not breathe.** The pane had been the textured
  span exactly: the picture began on the first glyph and the longest lines lost their
  ends, because a column only the longest line reaches counts as blank in most slices.
  Now the text's edge is the gutter's last *clear* column (as blank as the gutter's
  blankest, give or take one slice), a 5 % margin (12 px at least) is added into the
  gutter, and where the gutter carries a line — a border, a scrollbar — within three
  margins' reach, the edge sits on the line: that is the pane's own edge and it stays
  put as the cursor scrolls past longer and shorter lines, so Fit does not resize the
  glass on every row. On the screenshot: right column 1846–2533, middle 1158–1845, at
  every height, text at 1896–2480 and 1208–1842 inside. Fifteen detector tests.
- **Calmer, from the owner's verdict that the glass "jumps and flickers".** Three
  changes. The pane's edge is the level of the line that reaches furthest (the
  one-slice tolerance cut the ends of the longest lines). Fit widens at once but
  narrows only after a narrower reading has held for two seconds, so the glass no
  longer breathes with every row's line length. And a pane wider than 70 % of the
  screen is not a column: "no column here", the glass keeps its size, no jump to the
  full screen width. The larger question — a glass on a rubber band to the dock,
  switched on and off from there — is the dock's (next).
- **Build stamp on the bar**: `0.1.0 c4c4521`, with `+` when the tree had uncommitted
  changes (`build.rs` asks git), so a test never assumes the wrong build.

Measured on the release build, this machine (2560×1440, one monitor): idle CPU
2.3–3.7 % of one core over 20 s with the screen not static (the Code tab streaming),
lock on and off alike — the scan is inside the noise of what the screen is doing.
Over the empty desktop the detector reports one 2560 px pane and the fit widens the
glass to 2520 px at 150 %; over the Desktop app's sidebar + chat column it reports
0–1365 px and the glass fits to 2395 px at 175 %; the finder lands on the source
rectangle to the pixel (window rects read back with `GetWindowRect`). Over the Code tab's columns: to be
measured by the owner, since the glass and its overlays are excluded from every
capture path and cannot be screenshotted by the build agent.

Atlas: adr.rg.017 and `rg.finder-window` merged in Sunrisesoftware-app/atlas#302,
renumbered from 018 in #303, the guard's retirement record in #304; MCP worker
redeployed. `docs/adr/` re-rendered. The spec (6.3 `capture-engine`, `glass-window`;
6.1 topology) is still at v0.2 and now owes both this and session 1's changes.

## Session 1 (continued): the glass becomes a window — 12.9.2026 (0.1.0)

The first extended hands-on session, and it moved the glass more than the spec did.
Seven changes, all from use, none of which could have been known before it.

- **P3 shipped: threshold alerts.** `rg.notifier` decides what crossed (75 % and 90 %
  by default, per window, once per reset period, re-armed on a new `resets_at` or a
  falling percentage); the usage loop delivers a Windows toast. The usage model moved to
  its own thread so alerts fire from a closed panel (adr.rg.016). Settings tab: the
  thresholds, on/off, and a **test notification** button — measured on this machine,
  the toast appears, attributed to "Windows PowerShell" because an unpackaged exe
  borrows its notification identity (P7 fixes that).
- **Tray icon and single instance** (adr.rg.015). Two instances were measured alive at
  once after the user "closed" an app that had only hidden itself.
- **Lens mode, then a still.** The lens rides on the cursor at its own size. Freeze
  became a **still** rather than a locked live region (adr.rg.012): the first real use
  was to capture an instruction, park it, and go work in Power BI.
- **Two bugs behind the lens "vibrating".** The window was repositioned from the
  webview's 30 Hz poll; it now rides on a Rust thread at ~120 Hz. And the dirty-region
  skip was wrong whenever the source rectangle moved — see `docs/LESSONS.md`.
- **The glass is a window** (adr.rg.013): a permanent title bar with the mode as three
  labelled buttons (Follow, Lens, Still), zoom, size, halo, chrome scale, panel, hide,
  quit; a 3 px border in the mode's colour; a right-click menu with the same actions.
  The bar's own size steps 100–200 % and is remembered.
- **Cursor halo** (adr.rg.014): a third window, click-through and excluded from
  capture, marks the pointer on screen while the glass follows it. Verified centred to
  the pixel.
- **Size drift fixed.** `glass_set_view` had persisted the canvas size as the window
  size, shrinking the window on every restart (900×340 had become 632×352). Sizes are
  now stored only on a user resize, from the window's real inner size, per mode.

Documentation brought to the family standard: `docs/adr/` rendered from the Atlas model
by `scripts/adr-from-model.mjs`, `docs/LESSONS.md`, this file, `docs/BUILD_INFO.json`,
and `CLAUDE.md` restructured with a cold-start section.

## Session 1: from spec to P2, and the spike that inverted the design — 11.9.2026 (0.1.0)

- **Set-up.** Atlas system `reviewglass` drafted from `REVIEWGLASS-SPEC` v1, validated
  in studio (seven lenses, provisional green light), promoted and merged (#292). Repo
  created private under Sunrisesoftware-app; Tauri v2 + Rust + SvelteKit scaffold, two
  windows, Apache-2.0, CI on windows-latest. Rust toolchain installed.
- **P0 spike, first reading wrong, then right.** `statusLine` runs in the terminal CLI
  and **not** in the Desktop Code tab (2.1.268). The first reading said the opposite,
  because the logged sessions were assumed to be Desktop ones; the transcript's
  `entrypoint` field settled it. Consequences: `rg.session-source` ships two
  implementations (adr.rg.003), the account gauge is borrowed from any live CLI session
  (adr.rg.009), and `surface` is measured from the transcript rather than guessed. Model
  corrected in #293; recorded in the decision log as `disagreed`.
- **P1 shipped: the magnifier.** Windows.Graphics.Capture via `windows-capture`,
  `WDA_EXCLUDEFROMCAPTURE` on the glass, monitor re-attach on crossing, zoom 150–400 %.
  Idle CPU measured on a release build: 14 % of one core, then **1.35 %** after
  skipping the crop when no dirty region intersects the source (0.06 % of a 24-thread
  machine); 30.9 % with the screen churning. Both installers build (NSIS 1.4 MB, MSI
  2.1 MB). A frame-decode bug (`Uint8Array` vs `ArrayBuffer`) found by the owner on
  first run and fixed; visible controls added the same day.
- **P2 built: the session panel.** `reviewglass-statusline` as a native binary
  (adr.rg.010), installed in place of the spike script. Payload parser made lenient per
  field after `context_window.current_usage` turned out to be an object (adr.rg.011).
  Both channels verified on this machine — a Desktop session via transcript, a CLI
  session via the spool. One shared gauge, N relative shares, never blended; the panel
  names why a figure is missing. Five concurrent sessions not yet observed (P2's exit
  criterion stays open).
- **Spec v0.2** published as Atlas artifact `REVIEWGLASS-SPEC` v2, repo copy in step.
