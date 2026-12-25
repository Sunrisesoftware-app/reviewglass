<script lang="ts">
  // Start with Windows. The Run key is the truth: the state is read from it when Settings
  // is shown and again when the drawer gets the focus back, because the user may have
  // just changed it in Windows' own Startup apps list.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Autostart = {
    kind: "off" | "on" | "other-copy" | "off-in-windows";
    path: string | null;
    path_exists: boolean;
    off_in_windows: boolean;
  };

  let auto = $state<Autostart | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function load() {
    if (busy) return;
    try {
      const now = await invoke<Autostart>("autostart_state");
      // A change begun while this was read has the newer answer.
      if (busy) return;
      auto = now;
      error = null;
    } catch (e) {
      auto = null;
      error = message(e);
    }
  }

  async function set(on: boolean, box?: HTMLInputElement) {
    busy = true;
    error = null;
    try {
      auto = await invoke<Autostart>("autostart_set", { on });
    } catch (e) {
      error = message(e);
      // The click has moved the box already; put it back to what the registry says.
      if (box) box.checked = !on;
    } finally {
      busy = false;
    }
  }

  async function openWindowsSettings() {
    error = null;
    try {
      await invoke("autostart_open_windows_settings");
    } catch (e) {
      error = message(e);
    }
  }

  onMount(() => void load());
</script>

<svelte:window onfocus={() => void load()} />

<h2>Start with Windows</h2>
<label class="row">
  <input
    type="checkbox"
    checked={auto !== null && auto.kind !== "off"}
    disabled={busy || !auto}
    onchange={(e) => void set(e.currentTarget.checked, e.currentTarget)}
  />
  Start ReviewGlass when I sign in to Windows
</label>
<p class="help">
  Only the dock and the tray icon appear; the glass stays off until you switch it on.
</p>
{#if auto}
  <p class="now" role="status">
    {#if auto.kind === "off"}
      Off. ReviewGlass starts only when you start it.
    {:else if auto.kind === "on"}
      On. Windows starts this ReviewGlass, <code>{auto.path}</code>.
    {:else if auto.kind === "off-in-windows"}
      <b>On here, but switched off in Windows</b>, so it does not start. Switch ReviewGlass on
      in Windows Settings &gt; Apps &gt; Startup, or in Task Manager's Startup apps.
    {:else}
      <b>On, but for another copy of ReviewGlass</b>:
      <code>{auto.path || "(no program named)"}</code>{auto.path_exists
        ? "."
        : ", which is no longer there, so nothing starts."}
      {#if auto.off_in_windows}
        ReviewGlass is also switched off in Windows Settings &gt; Apps &gt; Startup.
      {/if}
    {/if}
  </p>
  {#if auto.kind === "other-copy" || auto.off_in_windows}
    <div class="actions">
      {#if auto.kind === "other-copy"}
        <button onclick={() => void set(true)} disabled={busy}>Use this copy</button>
      {/if}
      {#if auto.off_in_windows}
        <button onclick={() => void openWindowsSettings()}>Open Windows' Startup apps</button>
      {/if}
    </div>
  {/if}
{:else if !error}
  <p class="now">Reading Windows' startup list…</p>
{/if}
{#if error}
  <p class="bad">{error}</p>
{/if}

<style>
  /* The neighbouring sections' look (Settings.svelte); Svelte scopes styles per file. */
  h2 {
    margin: 0 0 4px;
    font-size: 14px;
    font-weight: 600;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }
  .help,
  .now {
    margin: 0 0 12px;
    max-width: 60ch;
    color: var(--muted);
  }
  .now b {
    color: var(--fg);
  }
  code {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--line);
    word-break: break-all;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 12px;
  }
  .actions button {
    padding: 4px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }
  .actions button:hover {
    border-color: var(--accent);
  }
  .bad {
    color: var(--bad);
  }
</style>
