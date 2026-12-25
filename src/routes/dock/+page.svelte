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
  import Icon from "$lib/Icon.svelte";
  import { press } from "$lib/press";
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

  // The strip's height is the closed window's own: 42 px, or less where Rust's physical
  // pixels make a smaller page (display scaling). Kept from the closed state, so the
  // strip does not change when the drawer opens under it.
  let pageHeight = $state(44);
  let stripHeight = $state(42);
  $effect(() => {
    if (pageHeight < 100) stripHeight = Math.min(42, pageHeight - 2);
  });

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
  function toggleMode(next: ModeName) {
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

  // The tab row is one stop for the keyboard; the arrows, Home and End move in it.
  let tabRow = $state<HTMLElement | null>(null);
  function onTabKey(e: KeyboardEvent) {
    const at = TABS.findIndex((t) => t.id === tab);
    const to =
      e.key === "ArrowRight" ? at + 1 : e.key === "ArrowLeft" ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? TABS.length - 1 : null;
    if (to === null) return;
    e.preventDefault();
    const next = (to + TABS.length) % TABS.length;
    pick(TABS[next].id);
    tabRow?.querySelectorAll<HTMLElement>("[role=tab]")[next]?.focus();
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
    // Rounded to the minute first: rounded last, 1 h 59.6 min read "1 h 60 min".
    const total = Math.round(ms / 60_000);
    const h = Math.floor(total / 60);
    const m = total % 60;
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

<svelte:window bind:innerHeight={pageHeight} />

<div
  class="dock"
  class:open
  class:bottom
  style="--strip-h: {stripHeight}px"
  {oncontextmenu}
  role="toolbar"
  tabindex="-1"
  aria-label="ReviewGlass dock"
>
  <div class="strip">
    <!-- Moved by the pointer only: the drag is the system's, so the keyboard skips it. -->
    <button
      class="rg-tool grab"
      tabindex="-1"
      title="Drag to another corner"
      aria-label="Move the dock"
      onpointerdown={startDrag}><Icon name="move" /></button
    >
    <!-- The RG mark is the one-click switch: the glass on as it last was, or off. The
         hotkey does the same from anywhere, and this is where it is said. -->
    <button
      class="rg-tool name"
      class:on={visible}
      aria-pressed={visible}
      aria-label={visible ? "RG: glass off" : "RG: glass on"}
      title={(visible ? "Glass off" : "Glass on") +
        (hotkey ? ` — ${hotkey} from anywhere` : "") +
        (build ? `\nReviewGlass build ${build}` : "")}
      {...press(() => invoke("dock_activate", { mode: visible ? "off" : "last" }))}>RG</button
    >

    <div class="rg-modes" role="group" aria-label="Glass">
      <button
        class="rg-tool follow"
        class:on={lit === "follow"}
        data-label="Follow"
        aria-pressed={lit === "follow"}
        title={lit === "follow"
          ? "The glass is on, following the cursor — click to switch it off"
          : "Switch the glass on: it stays where it is and shows what is around the cursor"}
        {...press(() => toggleMode("follow"))}>Follow</button
      >
      <button
        class="rg-tool lens"
        class:on={lit === "lens"}
        data-label="Lens"
        aria-pressed={lit === "lens"}
        title={lit === "lens"
          ? "The lens is on the cursor — click to switch it off"
          : "Switch the lens on: the glass rides on the cursor"}
        {...press(() => toggleMode("lens"))}>Lens</button
      >
      <button
        class="rg-tool still"
        class:on={lit === "still"}
        data-label="Still"
        aria-pressed={lit === "still"}
        title={lit === "still"
          ? "A still is on screen — click to switch it off"
          : visible
            ? "Keep what the glass shows as a still"
            : frozen
              ? "Bring the still back"
              : "Switch the glass on with a still of the place it last showed, as it is now"}
        {...press(() => toggleMode("still"))}>Still</button
      >
    </div>

    <span class="rg-sep"></span>

    <!-- The account gauge, or the reason there is none. Never a zero, never a dash. It
         takes the strip's free width, so a longer figure moves nothing beside it. -->
    <span class="gauge {five ? severity(five.used_percentage) : ''}">
      {#if five}
        {@const reset = untilReset(five)}
        <span
          class="cut"
          title={five.stale
            ? "5-hour quota, account-wide — the reset time has passed with no fresher sample; this is the last figure seen"
            : `5-hour quota, account-wide — the same figure in every session${reset ? `; resets in ${reset}` : ""}`}
        >
          {#if severity(five.used_percentage)}<span class="flag"><Icon name="warn" /></span>{/if}
          <b>{pct(five.used_percentage)}</b>
          {#if five.stale}<span class="more">last seen</span>{:else if reset}<span class="more">resets in {reset}</span>{/if}
        </span>
      {:else if usage?.quota.absence === "no-cli-session"}
        <span class="cut" title={"No quota to show: it reaches ReviewGlass only through a terminal claude session. Run claude in any terminal and send it a message, and the gauge appears." +
            (usage.collector_installed ? "" : "\nNone has reported on this machine yet: check Settings › Claude Code.")}
          >no CLI session</span
        >
      {:else if usage?.quota.absence === "not-reported-yet"}
        <span class="cut" title="A CLI session is running but has not reported its quota yet; it comes with the session's first answer"
          >quota not reported yet</span
        >
      {/if}
    </span>

    <button
      class="rg-tool"
      class:on={open}
      aria-expanded={open}
      title={open ? "Close the drawer" : "Open the drawer: sessions, diff and settings"}
      aria-label={open ? "Close the drawer" : "Open the drawer"}
      {...press(() => toggleDrawer())}><Icon name={open ? (bottom ? "down" : "up") : "drawer"} /></button
    >
    <!-- The way out, in sight (CLAUDE.md: ship the affordance with the mechanism). The
         menus and the tray still quit too; this is the one a user finds without being
         told. It quits for real: the glass, the drawer and the process. -->
    <button class="rg-tool quit" title="Quit ReviewGlass" aria-label="Quit ReviewGlass" {...press(() => invoke("app_quit"))}
      ><Icon name="close" /></button
    >
  </div>

  {#if open}
    <div class="drawer rg-surface" role="region" aria-label="Sessions, diff and settings" bind:this={drawerEl}>
      <nav class:bottom class:right aria-label="Drawer">
        <div class="tabs" role="tablist" aria-label="Drawer tabs" bind:this={tabRow}>
          {#each TABS as t (t.id)}
            <button
              role="tab"
              id="tab-{t.id}"
              aria-selected={tab === t.id}
              aria-controls="drawer-tab"
              tabindex={tab === t.id ? 0 : -1}
              onclick={() => pick(t.id)}
              onkeydown={onTabKey}
            >
              <span class="word" data-label={t.label}>{t.label}</span>
              {#if t.id === "sessions"}
                <!-- Its room is kept before the count is in, so no tab moves. -->
                <span class="count" class:none={!usage?.sessions.length}>{usage?.sessions.length || ""}</span>
              {/if}
            </button>
          {/each}
        </div>
        <span class="shot-note" class:bad={shot.bad} role="status">
          {#if shot.note && shot.path}
            <button class="rg-link" title="{shot.note} — show it in its folder" onclick={() => shot.path && void invoke("picture_show", { path: shot.path })}
              >{shot.note}</button
            >
          {:else if shot.note}
            <span title={shot.note}>{shot.note}</span>
          {/if}
        </span>
        <!-- Never dimmed while busy: the button is in the picture it is taking. -->
        <button
          class="rg-tool shoot"
          aria-busy={shot.busy}
          title="Copy a picture of the drawer to the clipboard, and save it in Pictures\ReviewGlass"
          aria-label="Copy a picture of the drawer"
          onclick={() => void takePicture()}><Icon name="camera" /></button
        >
      </nav>
      <div class="content" id="drawer-tab" role="tabpanel" aria-labelledby="tab-{tab}">
        {#if tab === "sessions"}
          <Sessions usage={usage ?? null} {failure} openSettings={() => pick("settings")} />
        {:else if tab === "diff"}
          <Diff onsettings={() => pick("settings")} />
        {:else}
          <Settings />
        {/if}
      </div>
    </div>
    <button
      class="resize"
      class:right
      class:bottom
      tabindex="-1"
      title="Drag to resize the drawer"
      aria-label="Resize the drawer"
      onpointerdown={startResize}><Icon name="grip" /></button
    >
  {/if}
</div>

<style>
  .dock {
    box-sizing: border-box;
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    border-radius: var(--radius-card);
    border: 1px solid var(--control);
    background: var(--chrome);
    color: var(--fg);
    font: var(--text) var(--sans);
    user-select: none;
    overflow: hidden;
    container-type: inline-size;
  }
  /* In a bottom corner the strip is the drawer's bottom row: the drawer unfolds up. */
  .dock.bottom {
    flex-direction: column-reverse;
  }
  .strip {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 1px;
    flex: 0 0 var(--strip-h);
    height: var(--strip-h);
    padding: 0 6px 0 4px;
    --control-h: min(28px, var(--strip-h));
  }
  .grab {
    cursor: move;
  }
  .name {
    margin: 0 4px 0 2px;
    border-color: var(--control);
    font-weight: 700;
    letter-spacing: 0.04em;
  }
  .name.on {
    background: var(--fg);
    border-color: var(--fg);
    color: var(--bg);
  }
  .gauge {
    flex: 1 1 0;
    min-width: 0;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
    color: var(--muted);
  }
  .gauge .cut {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .gauge b {
    font-size: var(--text-title);
    font-weight: 600;
    color: var(--fg);
  }
  .gauge .flag {
    display: inline-block;
    vertical-align: -0.25em;
  }
  .gauge.warn b,
  .gauge.warn .flag {
    color: var(--warn);
  }
  .gauge.bad b,
  .gauge.bad .flag {
    color: var(--bad);
  }
  /* A smaller strip (display scaling) keeps every control; the words beside the gauge
     go first, since its tooltip says them, then the gauge's own ground. */
  @container (max-width: 440px) {
    .gauge .more,
    .strip .rg-sep {
      display: none;
    }
    .strip {
      gap: 0;
      padding: 0 1px;
    }
    .strip :global(.rg-tool) {
      min-width: 24px;
      padding: 0 5px;
    }
  }
  /* At 200 % the way out still has to be inside the window. */
  @container (max-width: 260px) {
    .strip .name {
      margin: 0;
    }
    .strip :global(.rg-tool) {
      padding: 0 2px;
    }
  }

  /* The drawer: the panel under (or over) the strip. */
  .drawer {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    user-select: text;
  }
  .dock:not(.bottom) .drawer {
    border-top: 1px solid var(--line);
  }
  .dock.bottom .drawer {
    border-bottom: 1px solid var(--line);
  }
  nav {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: 0 0 auto;
    height: 40px;
    padding: 0 var(--s2);
    border-bottom: 1px solid var(--line);
    user-select: none;
  }
  /* In a bottom corner the resize handle sits in this row's end: room for it. */
  nav.bottom {
    padding-right: 28px;
  }
  nav.bottom.right {
    padding-right: var(--s2);
    padding-left: 28px;
  }
  .tabs {
    display: flex;
    flex: none;
    align-self: stretch;
  }
  .tabs button {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--fg);
    background: var(--raised);
  }
  .tabs button[aria-selected="true"] {
    color: var(--fg);
    font-weight: 600;
  }
  .tabs button[aria-selected="true"]::before {
    content: "";
    position: absolute;
    inset: auto var(--s3) 0;
    height: 3px;
    border-radius: 2px 2px 0 0;
    background: var(--accent);
  }
  .word {
    display: grid;
  }
  .word::after {
    content: attr(data-label);
    height: 0;
    overflow: hidden;
    visibility: hidden;
    font-weight: 600;
  }
  .count {
    min-width: 1.5em;
    box-sizing: border-box;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--raised);
    color: var(--muted);
    font-weight: 400;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .count.none {
    visibility: hidden;
  }
  /* The camera sits at the row's far end; its note beside it, in the row, so nothing
     moves when it appears. */
  .shot-note {
    flex: 1 1 0;
    min-width: 0;
    text-align: right;
    color: var(--muted);
  }
  .shot-note > * {
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: middle;
  }
  .shot-note.bad,
  .shot-note.bad > * {
    color: var(--bad);
  }
  .shoot[aria-busy="true"] {
    cursor: progress;
  }
  .content {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: var(--s3) var(--s3);
  }
  /* The resize handle in the drawer's free corner (adr.rg.021): the corner away from
     the one the dock is snapped to. The icon is drawn for the bottom right and turned. */
  .resize {
    position: absolute;
    right: 0;
    bottom: 0;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--muted);
    cursor: nwse-resize;
    z-index: 2;
  }
  .resize:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .resize.right {
    right: auto;
    left: 0;
    rotate: 90deg;
    cursor: nesw-resize;
  }
  .resize.bottom {
    bottom: auto;
    top: 0;
    rotate: -90deg;
    cursor: nesw-resize;
  }
  .resize.right.bottom {
    rotate: 180deg;
    cursor: nwse-resize;
  }
</style>
