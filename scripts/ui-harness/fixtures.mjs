// Realistic data for each page, and the scenarios that show it. The shapes mirror
// src/lib/panel/types.ts and the Rust structs behind it; when a shape changes there,
// change it here. Everything in here is invented.

const now = Date.now();
const min = 60_000;
const LONG = "Refactor the invoice reconciliation pipeline so that partial refunds keep their original VAT line";

// ---- Sessions and quota ------------------------------------------------------------

const session = (id, over) => ({
  session_id: `${id}0000000-0000-4000-8000-000000000000`,
  session_name: null,
  surface: "desktop",
  origin: "transcript",
  cwd: "E:\\projects\\harbour\\ledger",
  model_name: null,
  context_used_pct: null,
  cost_usd: null,
  lines_added: null,
  lines_removed: null,
  basis: "tokens",
  share_pct: null,
  observed_at_ms: now - 40_000,
  ...over,
});
const S1 = session("a", { session_name: "Ledger export polish", model_name: "Opus 5.6", context_used_pct: 42.3, cost_usd: 3.18, share_pct: 46, basis: "cost", surface: "cli", origin: "both" });
const S2 = session("b", { session_name: LONG, model_name: "Sonnet 5.6", share_pct: 31, observed_at_ms: now - 4 * min });
const S3 = session("c", { session_name: "Docs pass", cwd: "E:\\projects\\harbour\\site", share_pct: 6.4, observed_at_ms: now - 11 * min });
const S4 = session("d", { cwd: "E:\\projects\\tides", surface: "unknown", observed_at_ms: now - 52 * min });
const quotaWindow = (used, hours, over = {}) => ({
  used_percentage: used,
  resets_at: Math.round((now + hours * 3_600_000) / 1000),
  burn_per_hour: 11,
  hours_to_limit: 3.4,
  stale: false,
  ...over,
});
/** A single `claude -p` run: no status line, so no model, context or cost. */
const S5 = session("e", { session_name: "Nightly changelog", surface: "print", observed_at_ms: now - 70_000 });
const usage = {
  quota: { five_hour: quotaWindow(63, 2.24), seven_day: quotaWindow(38, 90, { hours_to_limit: null }), absence: null, source_session: S1.session_id },
  sessions: [S1, S2, S3, S4],
  collector_installed: true,
  unreadable: 0,
  mixed_basis: true,
};
const noQuota = (absence) => ({ ...usage, quota: { five_hour: null, seven_day: null, absence, source_session: null } });
const firstRunUsage = { ...noQuota("no-cli-session"), sessions: [], collector_installed: false, mixed_basis: false };

// ---- The diff ----------------------------------------------------------------------

const PATCH = `diff --git a/src/export/ledger.ts b/src/export/ledger.ts
index 4d1c2aa..9be0f3e 100644
--- a/src/export/ledger.ts
+++ b/src/export/ledger.ts
@@ -12,9 +12,14 @@ export function rows(entries: Entry[]): Row[] {
   const out: Row[] = [];
   for (const e of entries) {
-    if (e.amount === 0) continue;
-    out.push({ id: e.id, amount: e.amount, vat: 0 });
+    if (e.amount === 0 && !e.refund) continue;
+    out.push({ id: e.id, amount: e.amount, vat: vatOf(e) });
   }
+  // A refund keeps the VAT line of the sale it refunds.
+  out.sort((a, b) => a.id.localeCompare(b.id));
   return out;
 }
 
+export const vatOf = (e: Entry): number =>
+  e.refund ? -e.refund.original.vat : round(e.amount * e.rate);
 export function total(rows: Row[]): number {
@@ -41,6 +46,5 @@ export function write(path: string, rows: Row[]) {
   const file = open(path, "w");
   file.write(header);
-  console.log("writing", rows.length);
   for (const r of rows) file.write(format(r) + "\\n");
   file.close();
 }
`;
const view = (over) => ({
  path: "E:\\projects\\harbour\\ledger\\src\\export\\ledger.ts",
  display_path: "src/export/ledger.ts",
  place: "ledger/src/export",
  aside: false,
  repo_root: "E:\\projects\\harbour\\ledger",
  status: "changed",
  baseline: "head",
  unified: PATCH,
  added: 6,
  removed: 3,
  fresh: [17, 18, 22, 23],
  fresh_from_previous: true,
  at_ms: now - 9_000,
  session_id: S1.session_id,
  tool: "Edit",
  reason: null,
  ...over,
});
const none = { unified: null, baseline: null, added: null, removed: null, fresh: [] };
const views = [
  view({}),
  view({ path: "E:\\projects\\harbour\\ledger\\src\\export\\vat.ts", display_path: "src/export/vat.ts", added: 18, removed: 0, status: "untracked", at_ms: now - 2 * min, tool: "Write" }),
  view({
    path: "E:\\projects\\harbour\\ledger\\src\\reconciliation\\partial-refunds\\__tests__\\reconcile-partial-refunds.integration.test.ts",
    display_path: "src/reconciliation/partial-refunds/__tests__/reconcile-partial-refunds.integration.test.ts",
    place: "ledger/src/reconciliation/partial-refunds/__tests__",
    session_id: S2.session_id,
    added: 214,
    removed: 37,
    at_ms: now - 6 * min,
  }),
  view({ ...none, path: "E:\\projects\\harbour\\ledger\\.env", display_path: ".env", place: "ledger", status: "denied", session_id: S2.session_id, at_ms: now - 8 * min, reason: "On the secret-file list, so its content is never shown." }),
  view({ path: "C:\\Users\\me\\AppData\\Local\\Temp\\claude\\scratch\\probe.mjs", display_path: "scratch/probe.mjs", place: "claude/scratch", aside: true, session_id: S1.session_id, status: "not-in-repo", baseline: "whole-file" }),
];
const diffs = {
  views,
  sessions: [
    { id: S1.session_id, name: S1.session_name, live: true },
    { id: S2.session_id, name: S2.session_name, live: false },
  ],
  hook_installed: true,
  unreadable: 0,
};
const FILE_TEXT = `import { open } from "node:fs";
import { round } from "../money";
import type { Entry, Row } from "../types";

const header = "id;amount;vat\\n";

/** One row per entry, in id order. */

export type Options = { from: Date; to: Date };

export function rows(entries: Entry[]): Row[] {
  const out: Row[] = [];
  for (const e of entries) {
    if (e.amount === 0 && !e.refund) continue;
    out.push({ id: e.id, amount: e.amount, vat: vatOf(e) });
  }
  // A refund keeps the VAT line of the sale it refunds.
  out.sort((a, b) => a.id.localeCompare(b.id));
  return out;
}

export const vatOf = (e: Entry): number =>
  e.refund ? -e.refund.original.vat : round(e.amount * e.rate);
export function total(rows: Row[]): number {
  return rows.reduce((sum, r) => sum + r.amount, 0);
}
`;
const fileView = {
  path: views[0].path,
  display_path: views[0].display_path,
  repo_root: views[0].repo_root,
  status: "shown",
  text: FILE_TEXT,
  added: [14, 15, 17, 18, 22, 23],
  removed_before: [14, 27],
  hunks: [{ start: 14, lines: 10 }, { start: 27, lines: 0 }],
  fresh: [17, 18, 22, 23],
  fresh_from_previous: true,
  reason: null,
};

const explainOff = {
  config: { backend: "off", local_host: "127.0.0.1", local_port: 11434, local_model: "", remote_model: null, remote_confirmed: false, language: "auto" },
  key_stored: false,
  remote_default_model: "a-model",
  remote_service: "the remote service",
  local_servers: "any OpenAI-compatible server",
  label: null,
  problem: null,
};
const explainOn = { ...explainOff, config: { ...explainOff.config, backend: "local", local_model: "llama3.1" }, label: "llama3.1 on this machine" };
const explainDone = {
  kind: "done",
  label: "llama3.1 on this machine",
  hunk: "@@ -12,9 +12,14 @@ export function rows(entries: Entry[]): Row[] {",
  text: "Entries with a zero amount used to be skipped. Now a zero entry is kept when it is a refund, and its VAT is taken from the sale it refunds instead of being written as 0.",
  truncated: false,
};
const explainConfirm = {
  kind: "confirm",
  label: "the remote service",
  hunk: explainDone.hunk,
  preview: {
    method: "POST",
    url: "https://api.example.invalid/v1/messages",
    headers: [["content-type", "application/json"], ["x-api-key", "(your key, not shown)"]],
    body: JSON.stringify({ model: "a-model", messages: [{ role: "user", content: "Explain this hunk…" }] }, null, 2),
  },
};

// ---- The windows' own state --------------------------------------------------------

const glassState = {
  visible: true, zoom: 2, frozen: false, lens: false, halo: true, ui_scale: 1,
  pane_lock: true, pane_fit: true, pinned: false, see_through: true, see_through_pct: 45,
  fit_max_pct: 60, pane_width: 640, build: "0.1.0 c702b39", hotkey_toggle: "Ctrl+Alt+G",
  follow_log: false, follow_log_path: null, follow_log_since: null, follow_log_lines: 0,
  config: "loaded",
};
const frameState = { locked: false, title: null, own_window: false, covered_by: null, in_app: true, note: null };
const dockState = { open: false, corner: "top-left", drawer_width: 640, drawer_height: 620, drawer_tab: "sessions" };
const followState = { on: true, active: true, saw: null, reads: 12, last_read_ms: now, unavailable: null };
const integration = {
  settings_path: "C:/Users/me/.claude/settings.json", settings: "ok", unreadable_reason: null,
  status_line: { kind: "other", command: "bash ~/.claude/statusline.sh" }, remembered_status_line: null, chained: false,
  hook: false, disable_all_hooks: false, managed_hooks_only: false,
  collectors: [
    { name: "reviewglass-statusline.exe", installed: false, shipped: true, current: false },
    { name: "reviewglass-hook.exe", installed: false, shipped: true, current: false },
  ],
  bin_dir: "C:/Users/me/.reviewglass/bin", backup_path: "C:/Users/me/.claude/settings.json.bak-reviewglass",
  backup_exists: false, last_backup_path: null, connect_backup_path: "C:/Users/me/.claude/settings.json.bak-reviewglass",
  connect_replaces_backup: false, connected: false,
};
const connected = {
  ...integration, status_line: { kind: "ours" }, chained: true, remembered_status_line: "bash ~/.claude/statusline.sh",
  hook: true, connected: true, backup_exists: true, connect_backup_path: null, collectors: integration.collectors.map((c) => ({ ...c, installed: true, current: true })),
};

const stale = { ...connected, collectors: connected.collectors.map((c) => ({ ...c, current: false })) };
const autostart = { kind: "on", path: "C:\\Users\\me\\AppData\\Local\\ReviewGlass\\reviewglass.exe", path_exists: true, off_in_windows: false };

const replies = {
  glass_state: glassState, dock_state: dockState, frame_state: frameState, follow_session_state: followState,
  panel_usage: usage, panel_diffs: diffs, panel_file_view: fileView, explain_settings: explainOff,
  diffwin_is_open: false, diffwin_attached: "right",
  dock_picture: { path: "C:\\Users\\me\\Pictures\\ReviewGlass\\reviewglass-2026-12-24-214501.png", copied: true, problem: null },
  alerts_get: { enabled: true, thresholds: [75, 90] },
  stall_log_state: { path: "C:\\Users\\me\\.reviewglass\\stall.log", notes: 214 },
  probe_state: { on: false, since: null, clicks: 0, path: null },
  app_about: { version: "0.1.0", commit: "c702b39", releases_url: "https://example.invalid/releases" },
  integration_state: connected,
  autostart_state: autostart,
};

const TEXT = [
  "The export skipped refunds with a zero amount, so their VAT line was lost.",
  "I changed two things in src/export/ledger.ts:",
  "  1. A zero entry is kept when it is a refund.",
  "  2. Its VAT comes from the sale it refunds.",
  "The totals now match the bank statement for November.",
  "All 214 tests pass. Shall I commit this?",
];

// ---- Scenarios ---------------------------------------------------------------------

/** One page in one state. `size` is what Rust gives the window, in physical pixels:
 *  at 150 % scaling the page gets two thirds of it. `logical: true` marks the sizes
 *  tauri.conf.json or the user's own drag scale with the display. */
const scenario = (name, page, size, over = {}, extra = {}) => ({
  name, page, size, label: page, replies: { ...replies, ...over }, pictureText: TEXT, ...extra,
});
const STRIP = [470, 44];
const DRAWER = [640, 664];
const WIDE = [1100, 760];
const GLASS = [900, 340];
const drawer = (tab, over = {}) => ({ ...dockState, open: true, drawer_tab: tab, ...over });
const chosen = { on: true, active: true, reads: 4, last_read_ms: now, unavailable: null, saw: { title: S1.session_name, session_id: S1.session_id, name: S1.session_name, live: true } };
const lockedFrame = (over = {}) => ({ ...frameState, locked: true, title: S1.session_name, ...over });
const click = (selector, text) =>
  `(() => { const b = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => ${text ? `e.textContent.includes(${JSON.stringify(text)})` : "true"}); if (!b) throw new Error("no ${selector.replace(/"/g, "'")}"); b.click(); })()`;
/** Keyboard focus, ring included. */
const focus = (selector) => `document.querySelector(${JSON.stringify(selector)}).focus({ focusVisible: true })`;

/** The rows drawn as the latest edit's are the fixture's `fresh` lines, no more, no fewer. */
const yellow = (rows, number) => [
  `[...document.querySelectorAll(${JSON.stringify(rows)})].map((e) => Number(${number}))`,
  views[0].fresh,
];
const yellowHunks = yellow("tr.rg-fresh", `e.querySelector(".line-num2").textContent`);

export const scenarios = [
  // The dock's strip
  scenario("strip-follow", "dock", STRIP, {}, {
    presses: [[".name", "dock_activate"], [".lens", "dock_activate"], ["[aria-label='Open the drawer']", "dock_drawer"], [".quit", "app_quit"]],
    steady: [["glass:state", { ...glassState, lens: true }], ["glass:state", { ...glassState, visible: false }]],
  }),
  scenario("strip-lens", "dock", STRIP, { glass_state: { ...glassState, lens: true } }),
  scenario("strip-still", "dock", STRIP, { glass_state: { ...glassState, frozen: true } }),
  scenario("strip-off-warn", "dock", STRIP, { glass_state: { ...glassState, visible: false }, panel_usage: { ...usage, quota: { ...usage.quota, five_hour: quotaWindow(97, 4.98) } } }),
  scenario("strip-no-cli", "dock", STRIP, { glass_state: { ...glassState, visible: false }, panel_usage: noQuota("no-cli-session") }),
  scenario("strip-not-reported", "dock", STRIP, { panel_usage: noQuota("not-reported-yet") }),
  scenario("strip-focus", "dock", STRIP, {}, { act: focus(".follow") }),
  scenario("strip-stale", "dock", STRIP, { panel_usage: { ...usage, quota: { ...usage.quota, five_hour: quotaWindow(88, -1, { stale: true }) } } }),

  // The drawer
  scenario("drawer-sessions", "dock", DRAWER, { dock_state: drawer("sessions") }, {
    steady: [["follow:session", chosen.saw], ["follow:session", { title: LONG, session_id: S2.session_id, name: LONG, live: true }], ["follow:session", { title: LONG, session_id: null, name: null, live: false }]],
  }),
  // The row under a late estimate, a late model or another choice stays where it was.
  scenario("drawer-sessions-long", "dock", DRAWER, {
    dock_state: drawer("sessions"),
    follow_session_state: { ...chosen, saw: { title: LONG, session_id: S2.session_id, name: LONG, live: true } },
    panel_usage: { ...usage, unreadable: 1, quota: { ...usage.quota, five_hour: quotaWindow(93, 1.9999), seven_day: quotaWindow(78, 89.999, { hours_to_limit: null }) }, sessions: [S2, { ...S1, session_name: LONG, share_pct: 100, context_used_pct: 100, cost_usd: 128.42 }, S5, S4] },
  }),
  scenario("drawer-sessions-stale", "dock", DRAWER, { dock_state: drawer("sessions"), panel_usage: { ...usage, quota: { ...usage.quota, five_hour: quotaWindow(88, -1, { stale: true }) } } }),
  scenario("drawer-sessions-no-cli", "dock", DRAWER, { dock_state: drawer("sessions"), panel_usage: { ...noQuota("no-cli-session"), sessions: [S5, S2] } }),
  scenario("drawer-sessions-not-connected", "dock", DRAWER, { dock_state: drawer("sessions"), panel_usage: { ...noQuota("no-cli-session"), sessions: [S2, S3] }, integration_state: integration }),
  scenario("drawer-sessions-core-silent", "dock", DRAWER, { dock_state: drawer("sessions") }, { errors: { panel_usage: "state not managed" } }),
  scenario("drawer-sessions-first-run", "dock", DRAWER, { dock_state: drawer("sessions"), panel_usage: firstRunUsage }),
  scenario("drawer-diff", "dock", DRAWER, { dock_state: drawer("diff") }, { equals: [yellowHunks] }),
  scenario("drawer-diff-wide", "dock", WIDE, { dock_state: drawer("diff") }, { equals: [yellowHunks] }),
  scenario("drawer-diff-bottom-right", "dock", DRAWER, { dock_state: drawer("diff", { corner: "bottom-right" }) }),
  scenario("drawer-diff-file", "dock", WIDE, { dock_state: drawer("diff") }, { act: click(".toggle button", "File"), equals: [yellow(".file .ln.fresh", "e.dataset.line")] }),
  scenario("drawer-diff-new", "dock", WIDE, { dock_state: drawer("diff") }, { act: click(".toggle button", "New"), equals: [yellow(".ln.fresh", "e.dataset.line")] }),
  scenario("drawer-diff-chosen", "dock", DRAWER, { dock_state: drawer("diff"), follow_session_state: chosen }),
  scenario("drawer-diff-denied", "dock", DRAWER, { dock_state: drawer("diff") }, { act: click(".file", ".env") }),
  scenario("drawer-diff-first-run", "dock", DRAWER, { dock_state: drawer("diff"), panel_diffs: { views: [], sessions: [], hook_installed: false, unreadable: 0 } }),
  scenario("drawer-diff-no-edit", "dock", DRAWER, { dock_state: drawer("diff"), panel_diffs: { ...diffs, views: [], sessions: [] } }),
  scenario("drawer-diff-worktree", "dock", DRAWER, {
    dock_state: drawer("diff"),
    follow_session_state: { ...chosen, saw: { title: "Docs pass", session_id: S3.session_id, name: "Docs pass", live: true } },
    panel_worktree: { session_id: S3.session_id, cwd: S3.cwd, root: "E:\\projects\\harbour\\site", more: 12, reason: null, views: [view({ session_id: S3.session_id, fresh: [], tool: null })] },
  }),
  scenario("drawer-diff-worktree-empty", "dock", DRAWER, {
    dock_state: drawer("diff"),
    follow_session_state: { ...chosen, saw: { title: "Docs pass", session_id: S3.session_id, name: "Docs pass", live: true } },
    panel_worktree: { session_id: S3.session_id, cwd: S3.cwd, root: "E:\\projects\\harbour\\site", more: 0, reason: null, views: [] },
  }),
  scenario("drawer-diff-core-silent", "dock", DRAWER, { dock_state: drawer("diff") }, { errors: { panel_diffs: "state not managed" } }),
  scenario("drawer-explain", "dock", WIDE, { dock_state: drawer("diff"), explain_settings: explainOn, explain_run: explainDone }, { act: click(".rg-explain") }),
  scenario("drawer-explain-confirm", "dock", WIDE, { dock_state: drawer("diff"), explain_settings: explainOn, explain_run: explainConfirm }, { act: click(".rg-explain") }),
  scenario("drawer-picture-note", "dock", DRAWER, { dock_state: drawer("diff") }, { act: click(".shoot") }),
  scenario("drawer-settings", "dock", DRAWER, { dock_state: drawer("settings") }),
  scenario("drawer-settings-bottom", "dock", DRAWER, { dock_state: drawer("settings") }, {
    act: click("nav button", "About"),
    presses: [[".licences button:first-of-type", "about_open_licence"], [".licences button:last-of-type", "about_open_licence"]],
  }),
  // A copy of the program without the package's files beside it.
  scenario("drawer-settings-no-licence-file", "dock", DRAWER, { dock_state: drawer("settings") }, {
    act: `${click("nav button", "About")}; ${click(".licences button", "Third-party")}; setTimeout(() => document.querySelector("#set-about .bad").scrollIntoView(), 200)`,
    errors: { about_open_licence: "THIRD-PARTY-NOTICES.txt is not beside this ReviewGlass (D:\\tools\\reviewglass). The project's page on GitHub has it." },
  }),
  scenario("drawer-settings-measurements", "dock", DRAWER, { dock_state: drawer("settings") }, { act: click("nav button", "Measurements") }),
  scenario("drawer-settings-connected-tall", "dock", [640, 2600], { dock_state: drawer("settings"), integration_state: stale }),
  // Every part at once: not connected, another copy at start, both Explain backends, recording.
  scenario("drawer-settings-tall", "dock", [640, 4000], {
    dock_state: drawer("settings"), integration_state: integration, explain_settings: explainOn,
    autostart_state: { ...autostart, kind: "other-copy", off_in_windows: true },
    probe_state: { on: true, since: Math.round(now / 1000) - 75, clicks: 12, path: "C:\\Users\\me\\.reviewglass\\measurements\\2026-12-24.jsonl" },
  }),
  scenario("drawer-settings-remote-tall", "dock", [640, 4000], {
    dock_state: drawer("settings"),
    integration_state: { ...connected, disable_all_hooks: true, managed_hooks_only: true },
    explain_settings: { ...explainOff, config: { ...explainOff.config, backend: "remote", remote_confirmed: true }, problem: "No key is stored yet." },
    alerts_get: { enabled: false, thresholds: [] },
  }),

  // The glass
  scenario("glass-follow", "glass", GLASS, {}, {
    steady: [
      ["frame:status", { ...frameState, locked: true, title: LONG }],
      ["frame:status", { ...frameState, locked: true, title: LONG, covered_by: "Visual Studio Code" }],
      ["frame:status", { ...frameState, in_app: false }],
      ["glass:pane", { width: 1204 }],
      ["glass:state", { ...glassState, frozen: true }],
      ["glass:state", { ...glassState, pane_lock: false }],
    ],
    presses: [["[aria-label='Diff window']", "diffwin_toggle"], ["[aria-label='Open the drawer']", "panel_show"], [".quit", "app_quit"]],
  }),
  scenario("glass-locked", "glass", GLASS, { frame_state: lockedFrame() }),
  scenario("glass-locked-long", "glass", GLASS, { frame_state: lockedFrame({ title: LONG }), glass_state: { ...glassState, pinned: true } }),
  scenario("glass-covered", "glass", GLASS, { frame_state: lockedFrame({ covered_by: "Visual Studio Code" }) }),
  scenario("glass-focus", "glass", GLASS, {}, { act: focus("[aria-label='Column lock']") }),
  scenario("glass-still", "glass", GLASS, { glass_state: { ...glassState, frozen: true } }),
  scenario("glass-lens", "glass", [736, 442], { glass_state: { ...glassState, lens: true } }),
  scenario("glass-narrow", "glass", [480, 340]),
  scenario("glass-very-narrow", "glass", [300, 300]),
  scenario("glass-wide", "glass", [1600, 420], { frame_state: lockedFrame(), diffwin_is_open: true }),
  scenario("glass-bar-200", "glass", [1100, 420], { glass_state: { ...glassState, ui_scale: 2 }, frame_state: lockedFrame() }),
  scenario("glass-waiting", "glass", GLASS, {}, { noFrames: true }),
  scenario("glass-error", "glass", GLASS, {}, { errors: { glass_frame: "The screen capture stopped: the display changed" } }),

  // The diff window
  scenario("diffwin-attached", "diffwin", [640, 500], { follow_session_state: chosen }, {
    presses: [["[aria-label='Attach above the glass']", "diffwin_attach"], [".quit", "diffwin_toggle"]],
    steady: [["diffwin:attached", null]],
  }),
  scenario("diffwin-free-long", "diffwin", [900, 700], {
    diffwin_attached: null,
    follow_session_state: { ...chosen, saw: { title: LONG, session_id: S2.session_id, name: LONG, live: true } },
  }),
  scenario("diffwin-narrow", "diffwin", [420, 500], { diffwin_attached: null }),
  scenario("diffwin-unmatched", "diffwin", [640, 500], { follow_session_state: { ...chosen, saw: { title: LONG, session_id: null, name: null, live: false } } }),

  // The marks on the screen: drawn over a ground of their own, half light and half dark
  scenario("halo", "halo", [140, 140], {}, { ground: true, events: [["halo:shown", true]] }),
  scenario("finder", "finder", [400, 200], {}, { ground: true }),
  scenario("finder-framed", "finder", [400, 200], {}, { ground: true, events: [["finder:layout", { framed: true, covered: false, x: 90, y: 60, w: 220, h: 70 }]] }),
  scenario("finder-covered", "finder", [400, 200], {}, { ground: true, events: [["finder:layout", { framed: true, covered: true, x: 90, y: 60, w: 220, h: 70 }]] }),
];
