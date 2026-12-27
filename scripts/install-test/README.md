# The install test

> **The rule: nothing here acts on a real machine, except the sandbox.** The scenarios stop
> ReviewGlass, uninstall it and clear profiles. Every function that does, or that looks for
> a real process, begins with `Assert-Allowed` (`lib.ps1`). It throws unless the Windows user
> is the sandbox's own, `WDAGUtilityAccount`. The one exception is the self-test: it may
> change files whose resolved paths are under its own temp folder, and nothing else: no
> process, program, registry or environment. A new function follows the rule, or
> `-SelfTest` fails.

Installs, upgrades and uninstalls ReviewGlass on a clean Windows 11 (Windows Sandbox, a
throwaway Windows in a window), checks what should be there after each step, and writes a
report. This PC's own ReviewGlass, Claude Code settings and registry are not touched.

```powershell
pwsh scripts/install-test/run.ps1 -Tag v0.2.1 -From v0.2.0
```

That tests the release v0.2.1, a draft too if `gh` is signed in as an owner, and the
upgrade to it from v0.2.0. It takes about two minutes (27.12.2026). Leave the sandbox's window alone while it
works, and use the rest of the PC as usual.

| Instead | What it tests |
|---|---|
| `run.ps1` | the newest installer built here by `pnpm tauri build`; without `-From`, no upgrade |
| `run.ps1 -Installer <file> -FromInstaller <older file>` | any two installers |
| `run.ps1 ... -NoNetwork` | the same without a network in the sandbox |
| `run.ps1 -StageOnly` | nothing: it makes the work folder and the `.wsb` file, to be opened by hand |
| `run.ps1 -SelfTest` | the test itself, without a sandbox |

`-Close Always` or `-Close Never` decides whether the sandbox closes at the end. By default
it closes after a pass and stays open after a failure.

## Enabling Windows Sandbox, once

It needs Windows 11 Pro, Enterprise or Education, and virtualization turned on in the
firmware (BIOS/UEFI).

1. Open PowerShell as administrator and run:

   ```powershell
   Enable-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -All
   ```

2. Restart Windows when it asks.
3. Open **Windows Sandbox** once from the Start Menu, let it update itself, and close it.

Without the feature `run.ps1` prints these steps and ends with exit code 2.

## Reading the report

`run.ps1` prints each step as it is done and then the path of `report.md`, under
`src-tauri/target/install-test/<time>/out/`. Beside it are `report.json`, `transcript.txt`
and `evidence/`: the logs, the settings files, the registry values and the file lists.

| Status | Meaning |
|---|---|
| pass | as expected |
| fail | not as expected; the report opens with these |
| known | not as expected, because the version tested is older than the fix, which the step names; not a failure |
| note | recorded, not judged |
| skip | not done, and why |

**Basis** says where an expectation came from. *Expected from source* was read from the code
and had never been seen on a machine when it was written. If such a step fails, check the
expectation first. *README* is a promise made to users. *Known* does not depend on
ReviewGlass's code.

Exit codes: 0 passed, 1 a check failed, 2 the test could not begin, 3 it did not finish.

## What it runs

| Steps | Scenario |
|---|---|
| G | the installer file: hash, version, icon, signature |
| W | whether the sandbox has the WebView2 runtime, and what the first install does about it |
| A | a silent install (`/S`, winget's switch): files, licences, shortcuts, uninstall entry, nothing elsewhere |
| B | the first start, a second start, Stop ReviewGlass (no quit line in the log), a later start, a quit (its line) |
| C | the Claude Code integration: connect, both collectors by hand, disconnect, connect again, an edit by hand between, and what the two copies of `settings.json` hold each time |
| D | Start with Windows: on, a start as at sign-in, switched off in Windows, another copy |
| U | the uninstaller's own window with ReviewGlass running: Cancel, which must change nothing, and later OK |
| F | a silent uninstall with ReviewGlass running and connected, and what it leaves; an install within the hour and one after two hours; an old marker; "Delete the application data" |
| M | an install by double click, every page left as offered |
| E1-E3 | with `-From`: an upgrade over the running older version, silent, "Uninstall before installing", and "Do not uninstall" |

## What it cannot check

- **SmartScreen.** It judges files downloaded by a browser; the sandbox gets a copy. Download
  the published installer once with a browser and run it.
- **A real sign-in.** Signing out ends the sandbox. The test runs the exact command line of
  the startup entry instead.
- **How it looks**: the tray icon, the windows, the installer's pictures. Use `-Close Never`.
- **The glass itself** over a Claude window, and a real Claude Code session.
- **An ordinary user's rights.** The sandbox's user is an administrator.
- **The tick box "Delete the application data"** in the uninstaller's window. Its switch,
  `/DELETEAPPDATA`, is tested instead.
- **The licence files opening** from Settings > About: that needs Notepad, which the sandbox
  may not have. The files themselves are checked.

## When the sandbox itself fails

- **WebView2 is there but not registered** (reported by others; the image of 27.12.2026 had
  it registered). Since September 2026 the image holds the
  runtime's files, Windows does not list it as installed, and Microsoft's own installer for
  it fails ([WebView2Feedback #5697](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5697)).
  ReviewGlass's installer then stops too. The test records this (`W.image`, `W.repair`),
  registers the runtime in the sandbox and goes on. In that case, how the installer handles a
  missing runtime is not proven.
- **The sandbox disappears, error 0x80370106.** Builds of late 2026 crash with a shared
  graphics card ([Windows-Sandbox #132](https://github.com/microsoft/Windows-Sandbox/issues/132)),
  so the test does not share it (`-VGpu` does). The report keeps the steps done before a crash.

## Changing it

`lib.ps1` holds the expectations and everything else that can run anywhere.
`in-sandbox.ps1` holds the scenarios. `pretend.ps1`
is a pretend machine that `-SelfTest` runs every scenario against, whole and broken in
chosen ways. Run `-SelfTest` in both `pwsh` and `powershell`, because the sandbox only has
Windows PowerShell 5.1. Keep the scripts in ASCII for the same reason.
