<script lang="ts">
  // The dock (rg.dock-window, adr.rg.018): the control panel and the fixed point. A
  // strip in a screen corner, present at every start while the glass starts hidden.
  // One button per glass mode: a click switches the glass on in that mode, a click on
  // the lit button switches it off, so the lit button always says whether the glass
  // is on and how. Beside them the account gauge in miniature — the same account-wide
  // figure as the panel (adr.rg.007), never a per-session one — and the drawer button.
  // Dragged anywhere, the dock snaps to the nearest corner.
  //
  // The panel is the dock's drawer, in this same window (adr.rg.020): the ▤ button
  // unfolds it under the strip (over it, in a bottom corner) at its remembered size,
  // with the tabs — Sessions, Diff, Settings — in the drawer's first row. The Rust
  // side sizes the window; this page lays out whichever way the corner says. The
  // drawer's free corner is a handle: dragging it resizes the window with the
  // snapped corner fixed, and the size is remembered (adr.rg.021).
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Sessions from "$lib/panel/Sessions.svelte";
  import Diff from "$lib/panel/Diff.svelte";
  import Settings from "$lib/panel/Settings.svelte";
  import type { UsageView } from "$lib/panel/types";
  import { follow, followSaw, type FollowSaw, type FollowStatus } from "$lib/panel/selection.svelte";

  type GlassState = {
    visible: boolean;
    frozen: boolean;
    lens: boolean;
    build: string;
    hotkey_toggle: string;
  };
  type Corner = "top-left" | "top-right" | "bottom-left" | "bottom-right";
  type DockView = {
    open: boolean;
    corner: Corner;
    drawer_width: number;
    drawer_height: number;
    drawer_tab: string;
  };
  type ModeName = "follow" | "lens" | "still";
  type Tab = "sessions" | "diff" | "settings";
  const TABS: { id: Tab; label: string }[] = [
    { id: "sessions", label: "Sessions" },
    { id: "diff", label: "Diff" },
    { id: "settings", label: "Settings" },
  ];

  const win = getCurrentWindow();
  const USAGE_CLOSED = 5000;
  const USAGE_OPEN = 2000;

  let visible = $state(false);
  let frozen = $state(false);
  let lens = $state(false);
  let build = $state("");
  let hotkey = $state("");
  let usage = $state<UsageView | null | undefined>(undefined); // undefined: not asked yet
  let failure = $state<string | null>(null);
  let now = $state(Date.now());
  let open = $state(false);
  let corner = $state<Corner>("top-left");
  let tab = $state<Tab>("sessions");
  const mode = $derived<ModeName>(lens ? "lens" : frozen ? "still" : "follow");
  const lit = $derived<ModeName | null>(visible ? mode : null);
  const five = $derived(usage?.quota.five_hour ?? null);
  const bottom = $derived(corner === "bottom-left" || corner === "bottom-right");
  const right = $derived(corner === "top-right" || corner === "bottom-right");
  /** The handle's glyph points into the free corner it sits in. */
  const grip = $derived(bottom ? (right ? "◤" : "◥") : right ? "◣" : "◢");

  /** The drawer's free corner: the OS resizes from there, the snapped corner stays. */
  function startResize(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const direction = bottom
      ? right
        ? "NorthWest"
        : "NorthEast"
      : right
        ? "SouthWest"
        : "SouthEast";
    void win.startResizeDragging(direction);
  }

  // The glass hangs from these three buttons: the lit one is the glass's mode, and a
  // click on it is the way off.
  function press(next: ModeName) {
    void invoke("dock_activate", { mode: lit === next ? "off" : next });
  }

  function applyDock(d: DockView) {
    open = d.open;
    corner = d.corner;
    if (d.drawer_tab === "sessions" || d.drawer_tab === "diff" || d.drawer_tab === "settings") tab = d.drawer_tab;
  }

  async function toggleDrawer() {
    try {
      applyDock(await invoke<DockView>("dock_drawer", { open: !open }));
      if (open) void refreshUsage();
    } catch {
      // The core is not answering yet.
    }
  }

  function pick(next: Tab) {
    tab = next;
    void invoke("dock_set_tab", { tab: next });
  }

  // The drawer's own picture (adr.rg.025): the drawer as it stands — the strip left out —
  // on the clipboard and in Pictures\ReviewGlass, so a diff can be pasted into a
  // conversation. The note beside the button says where it went and fades.
  type Picture = { path: string | null; copied: boolean; problem: string | null };
  let drawerEl = $state<HTMLElement | null>(null);
  let shot = $state<{ busy: boolean; note: string | null; bad: boolean; path: string | null }>({
    busy: false,
    note: null,
    bad: false,
    path: null,
  });
  let shotTimer: ReturnType<typeof setTimeout> | undefined;

  async function takePicture() {
    if (!drawerEl || shot.busy) return;
    const r = drawerEl.getBoundingClientRect();
    shot = { busy: true, note: null, bad: false, path: null };
    try {
      const p = await invoke<Picture>("dock_picture", {
        crop: { x: r.left, y: r.top, width: r.width, height: r.height, page_width: window.innerWidth },
      });
      const name = p.path?.split(/[\\/]/).pop() ?? null;
      shot = {
        busy: false,
        bad: !p.copied,
        path: p.path,
        note: p.copied
          ? `Copied — paste with Ctrl+V${name ? ` · saved as ${name}` : ""}`
          : name
            ? `Saved as ${name}, not copied (${p.problem})`
            : `No picture: ${p.problem}`,
      };
    } catch (e) {
      shot = { busy: false, bad: true, path: null, note: `No picture: ${e instanceof Error ? e.message : String(e)}` };
    }
    clearTimeout(shotTimer);
    shotTimer = setTimeout(() => (shot.note = null), 10000);
  }

  function pct(v: number): string {
    return `${v < 10 ? v.toFixed(1) : Math.round(v)}%`;
  }

  function untilReset(w: { resets_at: number | null }): string | null {
    if (w.resets_at === null) return null;
    const ms = w.resets_at * 1000 - now;
    if (ms <= 0) return null;
    const h = Math.floor(ms / 3_600_000);
    const m = Math.round((ms % 3_600_000) / 60_000);
    return h > 0 ? `${h} h ${m} min` : `${m} min`;
  }

  function severity(v: number): "" | "warn" | "bad" {
    return v >= 90 ? "bad" : v >= 75 ? "warn" : "";
  }

  async function refreshUsage() {
    try {
      usage = await invoke<UsageView | null>("panel_usage");
      failure = null;
      now = Date.now();
    } catch (e) {
      // The core is not answering yet; the next tick asks again. The Sessions tab
      // says so meanwhile.
      failure = e instanceof Error ? e.message : String(e);
    }
  }

  function oncontextmenu(e: MouseEvent) {
    e.preventDefault();
    void invoke("dock_menu");
  }

  function startDrag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    void win.startDragging();
  }

  // A button must not also drag the strip.
  function control(e: Event, run: () => void) {
    e.stopPropagation();
    e.preventDefault();
    run();
  }

  onMount(() => {
    const unlisten: (() => void)[] = [];
    let snapTimer: ReturnType<typeof setTimeout> | undefined;
    let resizeTimer: ReturnType<typeof setTimeout> | undefined;
    let usageTimer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;

    // The usage poll: brisk while the drawer is open, unhurried while it is a strip.
    const schedule = () => {
      clearTimeout(usageTimer);
      usageTimer = setTimeout(async () => {
        if (stopped) return;
        await refreshUsage();
        schedule();
      }, open ? USAGE_OPEN : USAGE_CLOSED);
    };

    (async () => {
      // The first call can land before the core has registered its state; ask again.
      for (let attempt = 0; !stopped; attempt++) {
        try {
          const s = await invoke<GlassState>("glass_state");
          visible = s.visible;
          frozen = s.frozen;
          lens = s.lens;
          build = s.build;
          hotkey = s.hotkey_toggle;
          applyDock(await invoke<DockView>("dock_state"));
          break;
        } catch {
          await new Promise((r) => setTimeout(r, 250));
          if (attempt > 40) break;
        }
      }
      unlisten.push(
        await listen<GlassState>("glass:state", (ev) => {
          visible = ev.payload.visible;
          frozen = ev.payload.frozen;
          lens = ev.payload.lens;
          build = ev.payload.build;
          hotkey = ev.payload.hotkey_toggle;
        }),
      );
      // The drawer opened from the tray or the glass, or the dock changed corner.
      unlisten.push(
        await listen<DockView>("dock:state", (ev) => {
          const was = open;
          applyDock(ev.payload);
          if (open && !was) {
            void refreshUsage();
            schedule();
          }
        }),
      );
      // Follow chooses the session (adr.rg.022): the Code pane under the glass names
      // its session, and the Sessions and Diff tabs follow the choice. Listened for
      // here, where the page lives as long as the app, not in a tab that may be closed.
      try {
        Object.assign(follow, await invoke<FollowStatus>("follow_session_state"));
        if (follow.saw) followSaw(follow.saw);
      } catch {
        // The core is not answering yet; the next sighting arrives as an event anyway.
      }
      unlisten.push(await listen<FollowSaw>("follow:session", (ev) => followSaw(ev.payload)));
      // Dragged: once the drag has settled, snap to the nearest corner.
      unlisten.push(
        await win.onMoved(() => {
          clearTimeout(snapTimer);
          snapTimer = setTimeout(() => void invoke("dock_snap"), 350);
        }),
      );
      // Resized by hand (adr.rg.021): once the drag has settled, the core remembers
      // the size and keeps the corner. The core ignores this while the drawer is
      // closed, so the strip's own resize on close is harmless.
      unlisten.push(
        await win.onResized(() => {
          if (!open) return;
          clearTimeout(resizeTimer);
          resizeTimer = setTimeout(() => void invoke("dock_drawer_resized"), 300);
        }),
      );
      await refreshUsage();
      schedule();
    })();
    const clock = setInterval(() => (now = Date.now()), 30_000);

    return () => {
      stopped = true;
      clearTimeout(usageTimer);
      clearTimeout(resizeTimer);
      clearInterval(clock);
      unlisten.forEach((u) => u());
    };
  });
</script>

<div class="dock" class:open class:bottom {oncontextmenu} role="toolbar" tabindex="-1" aria-label="ReviewGlass dock">
  <div class="strip">
    <button class="grab" title="Drag to another corner" aria-label="Move the dock" onpointerdown={startDrag}
      >✥</button
    >
    <!-- The RG mark is the one-click switch: the glass on as it last was, or off. The
         hotkey does the same from anywhere, and this is where it is said. -->
    <button
      class="name"
      class:on={visible}
      aria-pressed={visible}
      title={(visible ? "Glass off" : "Glass on") +
        (hotkey ? ` — ${hotkey} from anywhere` : "") +
        (build ? `\nReviewGlass build ${build}` : "")}
      onpointerdown={(e) => control(e, () => invoke("dock_activate", { mode: visible ? "off" : "last" }))}
      >RG</button
    >

    <div class="modes" role="group" aria-label="Glass">
      <button
        class="follow"
        class:on={lit === "follow"}
        aria-pressed={lit === "follow"}
        title={lit === "follow"
          ? "The glass is on, following the cursor — click to switch it off"
          : "Switch the glass on: it stays where it is and shows what is around the cursor"}
        onpointerdown={(e) => control(e, () => press("follow"))}>Follow</button
      >
      <button
        class="lens"
        class:on={lit === "lens"}
        aria-pressed={lit === "lens"}
        title={lit === "lens"
          ? "The lens is on the cursor — click to switch it off"
          : "Switch the lens on: the glass rides on the cursor"}
        onpointerdown={(e) => control(e, () => press("lens"))}>Lens</button
      >
      <button
        class="still"
        class:on={lit === "still"}
        aria-pressed={lit === "still"}
        title={lit === "still"
          ? "A still is on screen — click to switch it off"
          : visible
            ? "Keep what the glass shows as a still"
            : frozen
              ? "Bring the still back"
              : "Switch the glass on with a still of the place it last showed, as it is now"}
        onpointerdown={(e) => control(e, () => press("still"))}>Still</button
      >
    </div>

    <span class="sep"></span>

    <!-- The account gauge, or the reason there is none. Never a zero, never a dash. -->
    {#if five}
      <span
        class="gauge {severity(five.used_percentage)}"
        class:stale={five.stale}
        title={five.stale
          ? "5-hour window, account-wide — the reset time has passed with no fresher sample; this is the last figure seen"
          : "5-hour window, account-wide — the same figure in every session (from the panel)"}
      >
        <b>{pct(five.used_percentage)}</b>
        {#if untilReset(five)}<small>resets in {untilReset(five)}</small>{/if}
      </span>
    {:else if usage?.quota.absence === "no-cli-session"}
      <span class="gauge absent" title={"The quota reaches ReviewGlass only through a terminal claude session: run claude in any terminal and send it a message." + (usage.collector_installed ? "" : "\nNone has reported on this machine yet: check Settings › Claude Code.")}>no CLI session</span>
    {:else if usage?.quota.absence === "not-reported-yet"}
      <span class="gauge absent" title="A CLI session is running but has not reported a quota yet">not reported yet</span>
    {/if}

    <span class="spacer"></span>

    <button
      class="drawer-toggle"
      class:on={open}
      aria-pressed={open}
      aria-expanded={open}
      title={open ? "Close the drawer" : "Open the drawer: sessions, diff and settings"}
      aria-label={open ? "Close the drawer" : "Open the drawer"}
      onpointerdown={(e) => control(e, () => toggleDrawer())}>{open ? (bottom ? "▾" : "▴") : "▤"}</button
    >
    <!-- The way out, in sight (CLAUDE.md: ship the affordance with the mechanism). The
         menus and the tray still quit too; this is the one a user finds without being
         told. It quits for real: the glass, the drawer and the process. -->
    <button
      class="quit"
      title="Quit ReviewGlass"
      aria-label="Quit ReviewGlass"
      onpointerdown={(e) => control(e, () => invoke("app_quit"))}>✕</button
    >
  </div>

  {#if open}
    <div class="drawer" role="region" aria-label="Sessions, diff and settings" bind:this={drawerEl}>
      <nav aria-label="Drawer tabs">
        {#each TABS as t (t.id)}
          <button class:active={tab === t.id} onclick={() => pick(t.id)} aria-pressed={tab === t.id}>
            {t.label}
            {#if t.id === "sessions" && usage}<span class="count">{usage.sessions.length}</span>{/if}
          </button>
        {/each}
        {#if shot.note}
          {#if shot.path}
            <button
              class="shot-note"
              class:bad={shot.bad}
              title="Show the picture in its folder"
              onclick={() => shot.path && void invoke("picture_show", { path: shot.path })}>{shot.note}</button
            >
          {:else}
            <span class="shot-note" class:bad={shot.bad} role="status">{shot.note}</span>
          {/if}
        {/if}
        <button
          class="shoot"
          disabled={shot.busy}
          title="Copy a picture of the drawer to the clipboard, and save it in Pictures\ReviewGlass"
          aria-label="Copy a picture of the drawer"
          onclick={() => void takePicture()}>📷</button
        >
      </nav>
      <section>
        {#if tab === "sessions"}
          <Sessions usage={usage ?? null} {failure} openSettings={() => pick("settings")} />
        {:else if tab === "diff"}
          <Diff />
        {:else}
          <Settings />
        {/if}
      </section>
    </div>
    <button
      class="resize"
      class:right
      class:bottom
      title="Drag to resize the drawer"
      aria-label="Resize the drawer"
      onpointerdown={startResize}>{grip}</button
    >
  {/if}
</div>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  .dock {
    --follow: #ffc800;
    --lens: #ffffff;
    --still: #5ab4ff;
    --strip: #202020;
    /* The drawer's theme: the panel's variables, scoped here. */
    --bg: #ffffff;
    --fg: #1b1b1b;
    --muted: #6a6a6a;
    --line: #e0e0e0;
    --raised: #f6f6f6;
    --accent: #2f6feb;
    --warn: #b06000;
    --bad: #b32020;
    box-sizing: border-box;
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    border-radius: 8px;
    background: var(--strip);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.45);
    font: 12px system-ui, sans-serif;
    color: #eee;
    user-select: none;
    overflow: hidden;
  }
  @media (prefers-color-scheme: dark) {
    .dock {
      --bg: #1a1a1c;
      --fg: #ececec;
      --muted: #9a9a9a;
      --line: #333336;
      --raised: #232326;
      --accent: #6ba1ff;
      --warn: #e0a34a;
      --bad: #ff8080;
    }
  }
  /* In a bottom corner the strip is the drawer's bottom row: the drawer unfolds up. */
  .dock.bottom {
    flex-direction: column-reverse;
  }
  .strip {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 0.25em;
    flex: 0 0 42px;
    height: 42px;
    padding: 0 0.5em 0 0.3em;
  }
  .strip button {
    min-width: 1.85em;
    height: 1.9em;
    padding: 0 0.5em;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    font: inherit;
    line-height: 1;
    cursor: pointer;
  }
  .strip button:hover:not(.on) {
    background: rgba(255, 255, 255, 0.14);
  }
  .grab {
    cursor: move;
    opacity: 0.75;
    font-size: 1.1em;
    padding: 0 0.3em;
  }
  .name {
    font-weight: 700;
    letter-spacing: 0.04em;
    opacity: 0.85;
    margin-right: 0.35em;
    padding: 0 0.55em;
    border: 1px solid rgba(255, 255, 255, 0.25) !important;
  }
  .name.on {
    background: #eee;
    color: #111;
    opacity: 1;
  }
  .modes {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 7px;
    background: rgba(255, 255, 255, 0.08);
  }
  .modes button {
    padding: 0.15em 0.75em;
  }
  /* The lit button carries its mode's colour — the same colour as the glass's border,
     so the dock says at a glance what is on screen. */
  .modes button.follow.on {
    background: var(--follow);
    color: #111;
    font-weight: 600;
  }
  .modes button.lens.on {
    background: var(--lens);
    color: #111;
    font-weight: 600;
  }
  .modes button.still.on {
    background: var(--still);
    color: #111;
    font-weight: 600;
  }
  .sep {
    width: 1px;
    height: 1.3em;
    margin: 0 0.35em;
    background: rgba(255, 255, 255, 0.22);
  }
  .gauge {
    display: inline-flex;
    align-items: baseline;
    gap: 0.4em;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .gauge b {
    font-size: 1.15em;
  }
  .gauge small {
    opacity: 0.7;
  }
  .gauge.warn b {
    color: #ffb545;
  }
  .gauge.bad b {
    color: #ff6b6b;
  }
  .gauge.stale {
    opacity: 0.55;
  }
  .gauge.absent {
    opacity: 0.6;
    font-style: italic;
  }
  .spacer {
    flex: 1;
  }
  .drawer-toggle.on {
    background: rgba(255, 255, 255, 0.2);
  }
  .quit {
    margin-left: 0.15em;
    opacity: 0.6;
  }
  .quit:hover {
    opacity: 1;
    background: #b32020 !important;
    color: #fff;
  }

  /* The drawer: the panel, in the panel's own colours, under (or over) the strip. */
  .drawer {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    background: var(--bg);
    color: var(--fg);
    font: 13px/1.5 system-ui, sans-serif;
    user-select: text;
  }
  .dock:not(.bottom) .drawer {
    border-top: 1px solid rgba(255, 255, 255, 0.16);
  }
  .dock.bottom .drawer {
    border-bottom: 1px solid rgba(255, 255, 255, 0.16);
  }
  nav {
    display: flex;
    gap: 2px;
    padding: 8px 10px 0;
    border-bottom: 1px solid var(--line);
    flex: 0 0 auto;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border: 1px solid transparent;
    border-bottom: none;
    border-radius: 7px 7px 0 0;
    background: none;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
  }
  nav button:hover {
    color: var(--fg);
  }
  nav button.active {
    border-color: var(--line);
    background: var(--raised);
    color: var(--fg);
  }
  /* The camera sits at the row's far end; its note beside it, in the row, so nothing
     below moves when it appears. */
  nav .shoot {
    margin-left: auto;
    padding: 4px 10px;
    font-size: 15px;
  }
  /* Not dimmed while busy: the button is in the picture it is taking. */
  nav .shoot:disabled {
    cursor: progress;
  }
  nav .shot-note {
    margin-left: auto;
    align-self: center;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 0 4px;
    font-size: 12px;
    color: var(--muted);
  }
  nav .shot-note + .shoot {
    margin-left: 0;
  }
  nav button.shot-note {
    display: block;
    border: 0;
    text-decoration: underline dotted;
  }
  nav .shot-note.bad {
    color: var(--bad);
  }
  .count {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--line);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  section {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: 12px 14px;
  }
  /* The resize handle in the drawer's free corner (adr.rg.021): the corner away from
     the one the dock is snapped to. */
  .resize {
    position: absolute;
    right: 1px;
    bottom: 1px;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: 11px;
    line-height: 18px;
    text-align: center;
    opacity: 0.55;
    cursor: nwse-resize;
    z-index: 2;
  }
  .resize:hover {
    opacity: 1;
    color: var(--accent);
  }
  .resize.right {
    right: auto;
    left: 1px;
    cursor: nesw-resize;
  }
  .resize.bottom {
    bottom: auto;
    top: 1px;
    cursor: nesw-resize;
  }
  .resize.right.bottom {
    cursor: nwse-resize;
  }
</style>
