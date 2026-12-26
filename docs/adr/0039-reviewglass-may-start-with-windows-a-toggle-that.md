# ADR-0039: ReviewGlass may start with Windows: a toggle that is off by default, kept in the user's Run key and nowhere else

**Status:** Accepted
**Atlas id:** `adr.rg.039`
**Links:** `rg.panel-window` (Panel (the dock's drawer)), `rg.dock-window` (Dock), `rg.installer-integration` (Installer integration), `reviewglass`

> Rendered from the Atlas model (system `reviewglass`). The model is the source of
> truth; edit it there and run `node scripts/adr-from-model.mjs`.

---

## Context

A companion that has to be started by hand each morning is not in daily use. The owner decided on 25.12.2026 that Settings gets a toggle that starts ReviewGlass at sign-in. Windows has a per-user list for this (the Run key) and keeps the user's own switch for each entry beside it (StartupApproved, shown in Task Manager and in Settings > Apps > Startup). Several copies of ReviewGlass can exist on one machine, installed and built from source, and the entry can be changed by Windows, by another copy or by the uninstaller without the running app knowing.

## Decision

Settings > Start with Windows writes or removes one value, ReviewGlass, in HKCU\Software\Microsoft\Windows\CurrentVersion\Run: the quoted path of the running exe and --autostart. It is off until the user turns it on. The registry is the only record: the state is read when Settings is shown and when the drawer regains the focus, and it is never mirrored into the config file. Four states are named: off; on; on for another copy (its path, whether that file still exists, and Use this copy); on but switched off in Windows' own Startup apps, which ReviewGlass reads, explains and never overrides (a button opens that page). A start at sign-in is the same start as any other (adr.rg.018): the dock and the tray; the flag only leaves a line in the stall log. The uninstaller removes the value. Because the installer may uninstall an older version first without saying it is an upgrade, --remove-integration leaves a marker and --restore-integration puts the value back within the hour, as adr.rg.038 does for the connection.

## Consequences

ReviewGlass is there after sign-in without a step, for the users who ask for it. It writes to the registry for the first time: one value, on the user's click, with its undo in the same place. A moved or replaced copy is shown rather than failing silently, but only when Settings is opened. Uninstalling an installed copy also removes an entry that points at a source build, because Tauri's installer template deletes the value by name. Rejected: tauri-plugin-autostart (a dependency for three registry calls, and it cannot tell the other-copy and switched-off-in-Windows states apart); a Startup-folder shortcut (a file under AppData, which Windows virtualises for a packaged parent, adr.rg.019); a scheduled task (heavier, and absent from the Startup apps list where users look); mirroring the choice in config.json (a derived value that drifts from the truth); on by default or a question in the installer (the installer places files only, adr.rg.038); rewriting StartupApproved (it would override the user's own choice in Windows). Built 25.12.2026; the registry calls, the sign-in start and the installer path are checked live separately.
