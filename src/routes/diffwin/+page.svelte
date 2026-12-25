<script lang="ts">
  // The diff window (adr.rg.028): the Diff tab's view of one session in a frameless
  // window of its own. It shows the session of the pane locked by a click and follows
  // the lock (Follow's sighting, `follow:session`); with nothing locked, the drawer's
  // choice made by hand (`selection:changed`). Its title row names the session, moves
  // the window and closes it; its edges resize it.
  //
  // Attached to a side of the glass (adr.rg.034): four side buttons in the title row
  // attach it with one click, the lit one naming the side. A move or a resize the user
  // starts here is reported when it ends: dropped beside the glass it attaches to that
  // side (a resize of the free edge sets its thickness), dropped away from it it is
  // free and stays there. ReviewGlass's own placement is never reported.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Diff from "$lib/panel/Diff.svelte";
  import Icon, { type IconName } from "$lib/Icon.svelte";
  import { press } from "$lib/press";
  import { selection, follow, followSaw, type FollowSaw, type FollowStatus } from "$lib/panel/selection.svelte";

  const win = getCurrentWindow();

  /** A move or resize the user started: the geometry that follows is theirs to keep. */
  let byHand = false;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function saveSoon() {
    if (!byHand) return;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      byHand = false;
      const p = await win.outerPosition();
      const s = await win.outerSize();
      await invoke("diffwin_dropped", { x: p.x, y: p.y, width: s.width, height: s.height });
    }, 400);
  }

  type Side = "left" | "right" | "above" | "below";
  /** The side of the glass the window is attached to; null: free. */
  let attached = $state<Side | null>(null);
  const SIDES: { side: Side; icon: IconName; name: string }[] = [
    { side: "left", icon: "side-left", name: "left of" },
    { side: "right", icon: "side-right", name: "right of" },
    { side: "above", icon: "side-above", name: "above" },
    { side: "below", icon: "side-below", name: "below" },
  ];
  function attach(side: Side) {
    void invoke("diffwin_attach", { side });
  }

  function startMove(e: PointerEvent) {
    if (e.button !== 0) return;
    byHand = true;
    void win.startDragging();
  }

  const GRIPS = [
    ["n", "North"],
    ["s", "South"],
    ["e", "East"],
    ["w", "West"],
    ["ne", "NorthEast"],
    ["nw", "NorthWest"],
    ["se", "SouthEast"],
    ["sw", "SouthWest"],
  ] as const;

  function startResize(e: PointerEvent, dir: (typeof GRIPS)[number][1]) {
    if (e.button !== 0) return;
    e.stopPropagation();
    byHand = true;
    void win.startResizeDragging(dir);
  }

  function close() {
    void invoke("diffwin_toggle");
  }

  onMount(() => {
    const unlisten: (() => void)[] = [];
    void (async () => {
      // What Follow (or the lock) last saw, so the window opens on that session.
      try {
        const s = await invoke<FollowStatus>("follow_session_state");
        if (s.saw) followSaw(s.saw);
      } catch {
        // The core is not answering yet: the next sighting will do.
      }
      unlisten.push(await listen<FollowSaw>("follow:session", (ev) => followSaw(ev.payload)));
      unlisten.push(await listen<Side | null>("diffwin:attached", (ev) => (attached = ev.payload)));
      attached = await invoke<Side | null>("diffwin_attached");
      // A choice made by hand in the drawer. Set directly, not through choose(), which
      // would send it on again.
      unlisten.push(
        await listen<{ session: string | null; name: string | null }>("selection:changed", (ev) => {
          selection.session = ev.payload.session;
          selection.name = ev.payload.name;
          selection.by = "hand";
        }),
      );
      unlisten.push(await win.onMoved(saveSoon));
      unlisten.push(await win.onResized(saveSoon));
    })();
    return () => unlisten.forEach((u) => u());
  });
</script>

<div class="diffwin rg-surface">
  <header role="toolbar" aria-label="Diff window" tabindex="-1" onpointerdown={startMove}>
    <span
      class="title"
      title={`Diff — ${selection.name ?? "all sessions"}\nDrag to move the window; drop it beside the glass to attach it there`}
    >
      Diff{" — "}{#if selection.name}<b>{selection.name}</b>{:else}all sessions{/if}
    </span>
    {#if attached === null}
      <span class="hint" title="Free: this window stays where it is put. Drag it beside the glass, or press a side, to attach it"
        >free — drag beside the glass to attach</span
      >
    {/if}
    <span class="sides" role="group" aria-label="Attach to a side of the glass">
      {#each SIDES as s (s.side)}
        <button
          class="rg-tool"
          class:on={attached === s.side}
          aria-pressed={attached === s.side}
          title={attached === s.side
            ? `Attached ${s.name} the glass: it follows the glass's place and size`
            : `Attach ${s.name} the glass`}
          aria-label={`Attach ${s.name} the glass`}
          {...press(() => attach(s.side))}><Icon name={s.icon} /></button
        >
      {/each}
    </span>
    <button
      class="rg-tool quit"
      title="Close the diff window (Ctrl+Alt+D, or Diff on the glass's bar)"
      aria-label="Close the diff window"
      {...press(close)}><Icon name="close" /></button
    >
  </header>
  {#if follow.saw && !follow.saw.session_id}
    <p class="unmatched" role="status">
      The pane "{follow.saw.title}" names no session ReviewGlass can find (live, or in the
      last three days' transcripts), so the diff still shows {selection.name ? `"${selection.name}"` : "all sessions"}.
    </p>
  {/if}
  <section>
    <Diff />
  </section>
  {#each GRIPS as [name, dir] (name)}
    <div class="grip {name}" role="presentation" onpointerdown={(e) => startResize(e, dir)}></div>
  {/each}
</div>

<style>
  .diffwin {
    position: relative;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: 100vh;
    border: 1px solid var(--control);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: 0 0 auto;
    height: 38px;
    padding: 0 6px 0 var(--s3);
    border-bottom: 1px solid var(--line);
    background: var(--chrome);
    cursor: move;
    user-select: none;
  }
  .title {
    flex: 1 1 0;
    min-width: 6em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title b {
    font-weight: 600;
  }
  .hint {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  /* Without the room, the side buttons (none lit) and the tooltip say it. */
  @media (max-width: 560px) {
    .hint {
      display: none;
    }
  }
  @media (max-width: 300px) {
    header {
      gap: 0;
      padding: 0 4px;
    }
    .title {
      min-width: 0;
    }
  }
  .sides {
    display: flex;
    gap: 2px;
    flex: 0 0 auto;
  }
  .unmatched {
    margin: 0;
    padding: 6px var(--s3);
    color: var(--warn);
    border-bottom: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
  section {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: 10px var(--s3);
  }
  .grip {
    position: absolute;
  }
  .grip.n { top: 0; left: 10px; right: 10px; height: 4px; cursor: ns-resize; }
  .grip.s { bottom: 0; left: 10px; right: 10px; height: 6px; cursor: ns-resize; }
  .grip.w { left: 0; top: 10px; bottom: 10px; width: 5px; cursor: ew-resize; }
  .grip.e { right: 0; top: 10px; bottom: 10px; width: 5px; cursor: ew-resize; }
  .grip.nw { top: 0; left: 0; width: 10px; height: 4px; cursor: nwse-resize; }
  .grip.ne { top: 0; right: 0; width: 10px; height: 4px; cursor: nesw-resize; }
  .grip.se { bottom: 0; right: 0; width: 14px; height: 14px; cursor: nwse-resize; }
  .grip.sw { bottom: 0; left: 0; width: 14px; height: 14px; cursor: nesw-resize; }
</style>
