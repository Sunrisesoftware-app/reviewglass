# Lessons

Observed pitfalls and what they taught. One entry per lesson, newest first, dated. A
lesson that becomes a rule moves into `CLAUDE.md`; a lesson that becomes a decision
becomes an ADR (`docs/adr/`, rendered from the Atlas model). This file keeps the ones
that are neither yet, and the story behind the ones that are.

## A promise in the README is a test (2026-12-26)

"Run the installer on a clean Windows" had stood open since 23.11.2026, waiting for a
machine. When the test was at last written, its expectations were read from the code and
set beside the words users had been given, and the reading alone found what the waiting had
not. Disconnect wrote the connected file over the backup of the user's own settings. It
changed the order of their keys. Cancelling an uninstall left the app installed and already
disconnected. Two sentences in the README about what lies where, and what an uninstall
leaves, were not true. Nothing had been run yet.

Lesson: every sentence that promises the user something is an expectation to check
against the code when it is written, and again when the code changes. A step that waits for
a machine can have its test written today, and the writing alone finds things.

## A test kit for a clean machine must be unable to act on a real one (2026-12-26)

The install test stops ReviewGlass, uninstalls it and clears `~/.claude` and
`~/.reviewglass`. In the sandbox that is its work. Its one guard was a check of the Windows
user's name at the top of the script, and the mode written for testing the script,
load-only, passed that check by. A function called after such a load would have opened the
real Start Menu's Stop ReviewGlass entry or deleted the developer's real profile. Nothing
did. It came to light because the owner's app had just ended by itself, as it seemed, and
the kit was one of the suspects (the next entry).

Lesson: the guard belongs in every function that stops, starts, deletes or writes, not at
the door. It checks the real account and the resolved path, links included. And the
self-test proves the refusal: it calls each function on bait and sees it say no.

## An exit that leaves no line cannot be told from a kill (2026-12-26)

The app ended one morning while agents were at work on the same machine. There was no
panic line, no Windows crash report, nothing in the stall log. Half an hour went into file
times, command histories, the web views' profile and Windows' own records, to learn whether
it had crashed or been stopped by a script. The owner had closed it with a click. The app
knew that and had not written it down.

Lesson: every deliberate end writes a line that says where it was asked from. Then silence
means something: the app was stopped from outside, or it died.

## A decision's text is checked against the code, not the plan (2026-12-26)

`adr.rg.042` was written while the recovery was being built, and said that the app does not
restart itself when it is under two minutes old. The review replaced that rule with a budget
of three restarts in 30 minutes. The decision was rendered into the repository afterwards
with the old sentence in it, and the owner accepted it so. It was corrected the same
morning, from the code. Lesson: a decision written before its last fix has landed is a
draft. Before it is published at the session's end, each statement in it is read against
the code.

## "Which half of the screen" needs an answer for the exact middle (2026-12-26)

The dock snaps to the corner its centre is nearest to. That night its sizes had just
become logical pixels, and at 150 % scaling on a 1920x1080 screen the default drawer was
taller than the work area. It was cut to fit, from margin to margin, so its centre was
exactly the screen's middle. The rule asked "is the centre past the middle?", the answer
was no, and no meant the top. Opening the drawer of a dock in a bottom corner would have
moved it to the top one and stored that. The independent review found it. The tests had a
drawer cut to a small screen and checked its size; none asked which corner it was in.

Lesson: a rule that splits a line in two decides what the exact middle means. Here it says
nothing about the side, so the corner the dock had stands. And a size that is cut to fit
is a case of its own for every rule that reads the window, not only for the one that cuts.

## Parallel workers with one scratch folder overwrite each other (2026-12-25)

Several agents worked at once, each in a git worktree of its own, and shared one folder
for temporary files. Two of them wrote a helper script under the same name. One
overwrote the other's, and one ran the other's script by mistake. It was noticed, and
nothing was committed from it. Lesson: a worktree separates the repository and nothing
else. Each parallel worker gets a private scratch folder, named for it, before it starts.

## A merge without conflicts can still be wrong (2026-12-25)

Two branches were each sound on their own. In one, a start-up change removed the only use of
`Engine::is_still` outside the tests, and the function was marked `#[cfg(test)]`
(`24ea9ba`). In the other (`48e4438`), the fix for the dock's Still began to use it
in the app. The two edits touched different lines, git merged them without a word, and the
merged tree did not build: the function it called existed only in tests (`8a14247`).
Lesson: git compares lines, not meaning. The gates run on the merged tree after every
merge; a green branch says nothing about the sum.

## A lock held across a child process is a lock held across a window call (2026-12-25)

The rule of 8.10.2026 said: no lock across a window call. The audit found its other forms.
The diff loop held the list's locks while it ran git, five processes a path, and at the
start a path for every file edited in the last hour. The Diff tab's commands waited for the
same locks on the main thread, so opening the tab could freeze every window for as long as
git took. Measured under load: 20 git calls, 14.6 s. The arrow keys' lock was held the
same way, through a reading of the Claude app: the guard was taken in an `if let`
condition, and in edition 2021 such a guard lives to the end of the body.

This may be what hung the app on 23.11.2026. The defect is certain; the link is the audit
engineer's inference, about 60 % by their own estimate, and nothing has proven it.

Lesson: no lock is held across anything that leaves the process: a window, UI Automation, a
child process, a file someone else owns. Copy out, let go, call, then put the answer in.
Take the value out in a `let` of its own before an `if let` or a `match`. And give every
child process a time limit.

## A watchdog that sleeps when nothing is shown cannot see a hang then (2026-11-23)

Build 1944bf0 hung once, with the glass hidden; Windows closed it after five minutes
(AppHangB1). The stall log, written to catch exactly this, had nothing after the start
line: its main-thread probe slept while the glass was hidden, a choice made on 28.9.2026
to cut the hidden app's idle cost. The cut was right for the picture's stages and wrong
for the hang, which does not care what is on screen. Six minutes under an outside
watchdog did not bring it back, so its cause is still open.

Lesson: a probe for "is the app alive" runs whatever the app shows, at a rate that
costs nothing; a probe that gives up on a hang stays with it and says when it ended.
And a hung app needs a way out that does not go through the app: the Start Menu's Stop
ReviewGlass.

## A check piped into a filter never stops the chain (2026-11-12)

`cargo clippy ... | grep ... | head` followed by `&& git commit && git push` committed
and pushed a clippy failure. The pipeline's status is `head`'s, and `head` always
succeeds. CI caught it; it was fixed in the next commit. The same afternoon, a scratch
command meant as a placeholder ran a real probe (WM_ENDSESSION) and closed the owner's
running ReviewGlass.

Lesson: a gate is run on its own and its exit code read before anything is committed.
A probe that acts on the owner's app is never typed as a placeholder.

## Put a crash's time next to the system's own log before fixing it (2026-11-11)

The shutdown abort ("cannot move state from Destroyed") was fixed on 8.10.2026 on a
guess: our background threads were asking a dead event loop for work, so they were
taught to stop. It came back twice. Windows' System log gave the answer: each panic fell
on the second Windows logged a shutdown from the Start menu (event 1074). The
trigger was Windows ending the session, and the message came from Windows, not from us.
tao answers WM_ENDSESSION by destroying its loop and then keeps pumping messages.

Sending WM_ENDSESSION to the running app's "Tao Thread Event Target" window reproduced
the panic line exactly, in a second, without a shutdown. The same probe then showed the
fix working.

Lesson: a crash log's timestamp is a question to put to the system's own logs before
reading the code. Fix only what a reproduction shows.

## A lock held across a window call waits for the main thread forever (2026-10-08)

The glass's picture was made click-through from the rider thread. It read the
picture's rectangle under a lock and, still holding it, asked the glass window for its
place. A Tauri window's getters wait for the main thread. The main thread, meanwhile,
was in a synchronous command setting that same rectangle, waiting for the lock. Neither
moved. On the owner's first afternoon with it, the app hung: the glass froze on a
Claude pane, the window under it could not be clicked, and Print Screen met a hung
app. The stall log showed it at once - every main-thread probe timed out, "main
ms=>10000" - and nothing else did, since a hang leaves no panic. Lessons:
- Never hold a lock across a call that may wait for another thread, and on Windows
  every window call from a background thread may. Copy the value out first.
- A command that takes a lock a background thread also takes runs off the main thread
  (`async`).
- In Rust, a guard taken in a `match` scrutinee lives until the end of the match.

## A control the user can see beats a rule the app infers (2026-09-30)

After a lock, the glass centred itself, and the owner, who had put it somewhere, saw it
jump. The first answer was a rule: a drag the user started marks the glass as placed,
and a placed glass is not centred (`adr.rg.029`). The next morning it still jumped.
The rule covered the centring and not Fit's widening, and the owner could not tell when
the app thought the glass was "placed". What they asked for was a button: put the glass
where it should be, press Lock here, and it stays until the open lock beside it. It
was right the first time it shipped, after two amendments to the geometry
(`adr.rg.030`). Lesson: when the user has to guess what the app inferred, give them the
switch instead. A rule hidden behind a drag is the keystroke nobody was told about in
another form.

## The application you read changes under you (2026-09-30)

A click in the Claude app's sidebar spread the glass over the whole screen. The app had
begun naming its main window's page after the active session ("<title> - Claude
Code"), where it had always said "Claude". The lock's walk up from the click reached the
page, took it for a session's window of its own, and locked the glass to the whole
window. A read-only UI Automation listing of the app's windows showed it in a minute.
Lesson: what ReviewGlass reads from another application is that application's to
change, without notice. When the glass misbehaves after an app update, read what the app
exposes now before reading ReviewGlass's code. Guard every reading with a second check
that does not depend on the same text: here, a page click in the window that already
holds the locked pane keeps the lock.

## A sampled check misses a small change (2026-09-29)

The owner's stutter, the text in the glass lagging behind the input, was put down to
load. The stall log, which times every stage of the picture, showed every stage fast.
The real number was elsewhere: frames arrived thirty times a second and only a fraction
were published. The skip-if-unchanged hash read one byte in 250 of the crop. A typed
character changes about a hundred bytes and about half the time missed every sampled
one, so the frame was skipped as unchanged until a later change happened to touch a
sample. Lesson: a check that says "nothing changed" must be able to see the smallest
change the user cares about, here one character. A sample is a guess about where the
change will be. And measure the throughput, not only the latency: published against
arrived said what no timing could.

## A hidden webview is not an idle one (2026-09-28)

The halo's ring breathes with a CSS animation. With the halo switched off its window was
hidden — and its page went on animating at the display's rate, keeping the WebView2 GPU
process and the browser process busy for a window nobody could see; the hidden glass
went on asking for frames thirty times a second. Together about 12 % of a core, all day,
found only when the owner's stalls sent us measuring (the stalls themselves were the
sessions' own tools). Lesson: hiding a window stops nothing in its page; every page that
animates or polls must be told it is hidden and stop.

## A hold released by what it holds never releases (2026-09-28)

A window of another application over the box was to hold the glass. The hold kept the
box where it was, and the covering test looked at the box. On the owner's first lock the
box still sat where the click had been, on the pane's bottom edge, and reached over the
taskbar: covered, so held; held, so it never moved into the pane; never moved, so still
covered. The glass stayed stuck, and a box half off the screen was cropped and drawn
stretched. Every unit test had passed, because each part was right alone. Lesson: when a
state stops the thing that would end it, the loop is closed — let the covered state stop
only the picture, and let the box keep moving; and move a box onto the screen rather than
cutting it, so a picture is never stretched to fill a glass.

## A proposal has to be checked against what the tool is for (2026-09-28)

The glass was placed over the neighbouring pane at that pane's size. It looked controlled
and it was built, reviewed and decided — and at 200 % it read half a pane, because two
panes of one size hold text of one size and a magnifier at the same size magnifies
nothing more. The owner saw it in a minute. Lesson: before building a layout for the
glass, compute the reading area it gives: the glass is the pane times the zoom, or it is
not a magnifier.

## A reader that deletes what it reads cannot look back (2026-09-27)

The Diff tab was to pick up "the hour before the start" from the spool, where the hook
keeps its events for an hour. Every unit test passed, and the first restart on the
owner's machine showed "No edit yet" while four sessions were at work: the instance
before it had read — and, by design, deleted — every event the moment it appeared, so
the hour the new instance looked back on was empty. The look-back and the consume were
each right on their own and wrong together; the test that would have caught it is the
one the live check was: a restart with a running predecessor. Events now stay for the
hook's prune and the reader remembers the names it has read. Lesson: when a feature
reads history, check who else consumes that history — including your own previous
process.

## One shared cap across many producers starves the quiet one (2026-09-27)

The Diff tab kept the 30 newest files across every session. With one session that was a
generous window; with four at work it was nine minutes. The owner's file left the list
while its session's desktop card still showed it, and a cap that looked like a UI detail
turned out to decide whose work was visible. Every agent's scratch and memory files took
slots too. Lesson: when several sources share a buffer, cap per source (and set aside
what is not the work), or the busiest source decides what the others may show.

## Git's hunk header names the function above the hunk, not the one the change is in (2026-09-23)

The explain service sends the declaration around a change, and took it first from the
text git prints after a hunk header's second `@@`. On the first live run the change sat in
`main()` and the prompt said "Inside: def collect(folder):". Git's function context is the
last line matching its funcname pattern before the hunk's first line - here the blank line
above `def main():`, whose last declaration above was `collect`. Unit tests had passed,
because they asked whether the header was parsed, not whether the header was right about
the change. Lesson: a field that sounds like the answer is evidence only about what its
producer measured; git measured the hunk's start, not the change's. The working copy,
read upward from the first changed line, is the source; git's context is the fallback.

## A crash that leaves no trace is a crash nobody can fix — and Tauri's windows come before its setup (2026-09-23)

The first launch of a fresh build died a second after start. Windows Error Reporting
said 0xc0000409 in reviewglass.exe and nothing more: the release build aborts on a
panic and its stderr goes nowhere. The build agent's readiness probe had been calling
the dock's state command at that moment, so the probe looked guilty. A panic hook that
appends one line to `~/.reviewglass/panic.log` went in first; then the crash was
reproduced on purpose, five warm launches in a row, and all five logged the same line:
"state() called before manage() for config::Store", on the main thread — four of them
before the probe had made a single call. The probe was innocent. Tauri creates the
windows declared in `tauri.conf.json` before `setup` runs, creating a WebView2 pumps
messages while it waits, and a page already loaded (quick when WebView2 is warm, as it
is right after a quit) has its commands served in that gap; state managed in `setup`
was not there yet, and a command reaching it through `app.state()` panicked. It had
been possible since the first build and only a warm start made it likely. Lessons: a
release build must leave a trace of how it died before anything else is debugged; a
suspect found at the scene is not the cause until the cause is read; and state is
managed on the builder, before any window can exist.

## A packaged app's children write to an AppData nobody else can see (2026-09-18)

The Diff tab worked in every check the build agent ran and showed nothing for the
owner. The hook had fired, the event file was there — from the agent's shell — and the
owner's app, launched from its shortcut, read an empty directory at the same path. The
Claude desktop app is a packaged (MSIX) application, and Windows virtualises AppData
for a packaged process and every child it starts: the Desktop Code tab's sessions, the
hooks and collectors they run, and the build agent's own shell all wrote
`%APPDATA%\ReviewGlass` into `%LOCALAPPDATA%\Packages\Claude_…\LocalCache\Roaming`,
while an app started from Explorer read the real `Roaming`, where the directory did
not exist. The app's own config directory escaped only because the real app had
created it first: virtualisation merges what exists and redirects what is new. Lesson:
anything the desktop app's sessions must share with a process outside the package
lives under the profile root (`~/.reviewglass`, `~/.claude`), never under AppData —
and a check that passes only from the agent's own shell has proved the mechanism, not
the delivery. The spool moved to `~/.reviewglass/spool`; the one new thing the check
must do from now on is launch the app the way the owner does.

## A neighbouring channel inherits a measurement it never had (2026-09-18)

The P0 spike measured that `statusLine` does not run in the Desktop Code tab, and the
topology diagram drew the PostToolUse hook in the same "CLI sessions only" bracket —
two collectors, side by side, one measured and one assumed. The assumption lived
through four sessions and would have sent P4 looking for a second trigger on the
primary surface (the transcript's tool records, against the rule that only session
state is read from a transcript). One `Write` with the hook configured settled it in a
minute: the hook fires in the Desktop Code tab. Lesson: when a diagram groups two
things, ask which of them the measurement was actually about; a result about one
channel says nothing about the channel drawn next to it. And the P0 rule "a session
runs the status line that existed when it started" did not carry over either — the
hook fired in a session that was already running when it was configured.

## A verification that takes the mouse is an interruption (2026-09-17)

The release-build checks drive the app from outside: they launch it, move the cursor
with `SetCursorPos`, show the glass and the dock, and pick menu items by keyboard —
30 to 60 seconds each, several times in an evening. The owner was at the same machine,
in the middle of settings in a browser, and could not even reach the window's close
button until the run was stopped. Lesson: a live check is run at most once per change
and only after asking whether it is a good moment; everything that can be verified
without the screen — the replay tests on the recordings, the unit tests — comes first,
and a weak live assertion is fixed in the script, not re-run on the owner's mouse.

## A held value is not a confirmation: the wait must outlast the hold (2026-09-17)

The lock now holds a lost column for two seconds, and Fit waits before widening the
glass to a suspect column. Drafted with both at two seconds, the replay of the first
recording showed the 1497 px top-strip reading widening the glass anyway: the reading
had been lost, the lock was holding it, and the wait expired while the hold was still
supplying it. Lesson: when one mechanism holds a value and another waits for that
value to persist, the wait must be longer than the hold, or the hold confirms itself.
Fit's widen-wait is three seconds against a two-second hold.

## Ask the recording where a reading came from before tuning the reader (2026-09-17)

The glass leapt to 2252 px twice in the recording, on a 1497 px "column". It was easy
to read as the detector's 70 % rule being too loose (1497 is 58 % of the screen). The
cursor positions in the same lines said the readings came at y below 110 — the
owner's trips to the dock and the tab strip — where the band is a quarter title bar and
the sidebar's gutter is uniform in only 75 % of its slices, under the 80 % a plain
gutter needs, so sidebar and chat merged. Lesson: a log that carries the input's
context (here the cursor) turns a threshold question into a mechanism, and the fix
lands in the right place — the wait on a wide column, not a looser or a tighter rule
that would have moved the problem.

## A symptom can be the visible half of a bug you have not seen (2026-09-17)

"The still keeps the menu in the picture" read as a capture problem: freeze the frame
from before the menu. It was two bugs. The glass page assigned the canvas size on every
state change, and assigning a size wipes a canvas; a following glass repaints within a
frame, a still gets no frame, so the wipe was always refilled by the last frame still
pending in the engine — the one with the menu in it. Holding the picture while the menu
is open took that pending frame away and the wipe showed itself: a black still. Lesson:
when a fix makes a *different* symptom appear in the same place, the first symptom was
being masked, not caused, by what the fix removed; look for the state change that
clears something only a frame can restore.

## The owner's mouse is live during a test from outside (2026-09-17)

A verification script moved the cursor with `SetCursorPos`, read the lens's window rect,
and found the lens hundreds of pixels from where the cursor had been put: the owner was
using the machine, and every cursor placement lasted well under a second. The first run
failed five checks that compared a read from before a menu with one from after it.
Lesson: from the agent's side, a check that involves the cursor compares two reads taken
in the *same* state (both while the menu is open, both after the pick), never a read
from before a state change with one from after it; and it records where the cursor
actually was at each read, so a failure says whose hand moved it.

## A build that works right after building is not a build that works (2026-09-13)

The glass's first `invoke` raced the core's `setup`: config windows are created before
`setup` runs, and a webview that is quick enough calls `glass_state` before the state
is managed. A freshly compiled exe is never quick — WebView2 and Defender see to that —
so every check made right after a build passed, and every launch from the Desktop
shortcut afterwards failed (3 of 3 measured). Lesson: verify on a *warm* second and
third launch, not on the first one after the build; and a first call to the core
retries and says why it is waiting, instead of leaving an empty state that looks like
"still loading".

## A release webview is not a black box: WebView2 remote debugging shows it (2026-09-13)

A CSP without `connect-src ipc: http://ipc.localhost` blocks Tauri's IPC over the custom
protocol; the JS side logs a warning and falls back to postMessage, and whether the
first calls survive depends on how many are in flight. In dev everything worked; the
release glass showed "Waiting for the first frame…" and nothing else, and the Rust side
had nothing to say because nothing ever reached it. What showed it in a minute, after an
hour of guessing: launch the release exe with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222 --remote-allow-origins=*"`,
read `http://127.0.0.1:9222/json`, and speak CDP over the page's websocket —
`Runtime.evaluate` for DOM state, `Runtime.enable` + `Log.enable` + `Page.reload` for
the console and CSP violations. Lesson: when a release build behaves differently from
dev and the Rust side sees nothing, look inside the webview first, and add
`connect-src ipc: http://ipc.localhost` to any CSP that names `default-src`.

## A window that is excluded from capture cannot be verified by capture — and a fresh binary is not running when its process is (2026-09-13)

Verifying the viewfinder from the build agent's side: `FindWindow` and `GetWindowRect`
show where the glass and the finder are and whether they are visible, but no screenshot
path — `CopyFromScreen`, `PrintWindow`, Windows.Graphics.Capture — shows what they
draw, because `WDA_EXCLUDEFROMCAPTURE` is exactly what they are set to. The first
read-back after a rebuild then said the finder was hidden and the glass unfitted, and an
hour went into a bug that did not exist: a freshly built exe takes over ten seconds to
show its first frame (WebView2 start-up plus Defender scanning a new binary), and the
windows were read eight seconds after launch. The rider and the halo were already up,
which made the state look settled. Lesson: verify geometry by reading window rects back,
verify pixels by asking the owner, and wait for the first frame — not for a timer —
before reading anything. A debug line written to a file under `%TEMP%` was what
finally showed the pipeline whole; `eprintln!` reaches nowhere from a
`windows_subsystem = "windows"` release build.

## A merge command does not wait for CI unless the branch says so (2026-09-13)

`gh pr merge` on the Atlas repo went through with the model guard red: the branch has
no required check, and the guard had a real finding — a decision id renumbered is, to
the guard, a decision lost. Lesson: read `gh pr checks` before merging, every time, and
treat a rename of a model id as a retirement that `model/retired.json` records first.

## Persisting a derived size as the setting it was derived from shrinks the window on every restart (2026-09-12)

`glass_set_view` stored the canvas size — the picture area — as the window's size, and
the canvas is smaller than the window by the border and, from session 1 onward, the
title bar. Every restart and every mode switch set the window to the canvas size, which
made the next canvas smaller still. Measured: a 900×340 window had drifted to 632×352
before anyone noticed. Lesson: a value that is *computed from* a setting is never
written back *as* that setting. The window size is stored only when the user resizes,
from the window's own inner size, into the slot of the current mode (adr.rg.013).

## An optimisation keyed on "did the screen change" is wrong when the question moved (2026-09-12)

The dirty-region skip — no crop when the compositor reports nothing dirty inside the
source rectangle — took idle CPU from 14 % to 1.35 % of a core. It was also wrong
whenever the rectangle itself moved: nothing on screen had changed, so nothing was
dirty, and the crop was skipped although the rectangle now covered different pixels.
The lens "vibrated" and follow mode lagged behind the cursor. Lesson: a skip that reads
"the input did not change" must include every input, and the rectangle's position is
one. The skip now applies only while the rectangle is where it was.

## A hideable window without a fixed point becomes two processes (2026-09-12)

Both windows could be hidden and nothing showed the app was still running. The user
"closed" it, it kept running, a second launch started a second copy, and two instances
were measured alive at once. Lesson: the moment a window can hide, the app needs a place
it is always visible from and a rule that a second launch is not a second copy. Tray
icon and single instance (adr.rg.015). The installer inherits the rule.

## A value from a shell command is not a value until the shell is known (2026-09-11)

The spec described the collectors as scripts and, in the same breath, warned that
Windows runs status-line commands through Git Bash when installed and PowerShell
otherwise, and that Git Bash eats unquoted backslashes. A script would have had to be
written for a shell it could not know it was running in. Lesson: when a document warns
about the fragility of its own choice, the warning is the design input. Native binaries
(adr.rg.010).

## "Every field may be absent" does not cover a field that is present and the wrong shape (2026-09-11)

`context_window.current_usage` is an object of token counts where the spec described a
number. With a plain `Option<u64>` the one mismatched field failed the whole payload,
so the panel lost the session, the model, the cost and the account quota over a field
nothing reads. Lesson: optional fields survive an absence and do nothing about a type
change, and the second is the one that actually happens between versions of someone
else's product. Every field is parsed leniently (adr.rg.011), and the collector reports a
parse failure under `REVIEWGLASS_DEBUG` so a quiet failure is not mistaken for a quiet
machine.

## A payload with no surface marker is not evidence about the surface (2026-09-11)

The P0 spike's first reading said `statusLine` fires in the Desktop Code tab. It does
not. The sessions in the log were terminal CLI sessions, assumed to be Desktop ones
because a Desktop tab had been opened; the statusLine payload carries no marker, and on
2.1.268 both surfaces write transcripts to the same place with the same
`scratchpad_dir`. The transcript's `entrypoint` field is the only thing that separates
them, and it settled the question the other way. Lesson: before reading a measurement
as being about X, check that something in the measurement says X. Recorded in
`atlas_record_decision` as `disagreed`, with the wrong first reading as a signal.

## A session only runs the status line that existed when it started (2026-09-11)

The spike was configured while this Desktop session was open, and this session never
ran it, though it produced dozens of assistant messages afterwards. Settings are read
at session start. Lesson for the installer: say plainly that running sessions are
unaffected until restarted, or the user will conclude the installation failed.

## A shell script that prints nothing blanks the user's status line (2026-09-11)

`statusLine` is a single-value setting; ReviewGlass takes it over entirely. The
collector must print a line on every path, including an empty stdin and a payload it
cannot parse — a fixed minimal line beats a blank one. Contract rule in
`rg.statusline-collector`.
