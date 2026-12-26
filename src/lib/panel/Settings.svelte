<script lang="ts">
  // Settings tab: what is set once first (the Claude Code connection, the start, the
  // glass, the alerts, Explain), then the measurements, folded, and About. The row of
  // names at the top jumps to a section. Shared looks are .rg-page and its parts in
  // theme.css.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { ExplainConfig, ExplainView } from "./types";
  import { explain, loadExplain } from "./explain.svelte";
  import Icon from "$lib/Icon.svelte";
  import Mark from "$lib/Mark.svelte";
  import StartWithWindows from "./StartWithWindows.svelte";

  type AlertConfig = { enabled: boolean; thresholds: number[] };

  let cfg = $state<AlertConfig | null>(null);
  let hotkey = $state("");
  let hotkeyDraft = $state("");
  let hotkeyError = $state<string | null>(null);
  let hotkeySaved = $state(false);
  let saving = $state(false);
  let testResult = $state<"idle" | "sent" | "failed">("idle");
  let testError = $state<string | null>(null);
  // The stall log (always on): where it is and how many lines this run has written.
  let stall = $state<{ path: string | null; notes: number } | null>(null);
  let stallError = $state<string | null>(null);
  async function loadStall() {
    try {
      stall = await invoke<{ path: string | null; notes: number }>("stall_log_state");
    } catch {
      stall = null;
    }
  }
  // The structure recorder (adr.rg.032): what other applications expose at a click, for
  // P9. Started and stopped here; it stops by itself after eight hours or 2000 clicks.
  type ProbeState = { on: boolean; since: number | null; clicks: number; path: string | null };
  let probe = $state<ProbeState>({ on: false, since: null, clicks: 0, path: null });
  let probeError = $state<string | null>(null);
  async function loadProbe() {
    try {
      probe = await invoke<ProbeState>("probe_state");
    } catch {
      /* the next look asks again */
    }
  }
  async function setProbe(on: boolean) {
    probeError = null;
    try {
      probe = await invoke<ProbeState>("probe_set", { on });
    } catch (e) {
      probeError = e instanceof Error ? e.message : String(e);
    }
  }
  async function showProbe() {
    probeError = null;
    try {
      await invoke("probe_show");
    } catch (e) {
      probeError = e instanceof Error ? e.message : String(e);
    }
  }
  // While recording, the time and the click count tick once a second.
  $effect(() => {
    if (!probe.on) return;
    const t = setInterval(() => {
      now = Math.floor(Date.now() / 1000);
      void loadProbe();
    }, 1000);
    return () => clearInterval(t);
  });

  async function showStall() {
    stallError = null;
    try {
      await invoke("stall_log_show");
    } catch (e) {
      stallError = e instanceof Error ? e.message : String(e);
    }
  }
  let now = $state(Math.floor(Date.now() / 1000));
  const probeElapsed = $derived(probe.on && probe.since ? Math.max(0, now - probe.since) : 0);

  function mmss(s: number) {
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  // See-through under the pointer (adr.rg.035): on/off (also a button on the glass's bar) and how much.
  let seeThrough = $state(true);
  let seePct = $state(45);
  // The widest glass Fit makes (adr.rg.036), percent of the screen width.
  let fitMax = $state(60);
  function setFitMax(pct: number) {
    void invoke("glass_set_fit_max", { pct });
  }
  function setSeeThrough(on: boolean | null, pct: number | null) {
    void invoke("glass_set_see_through", { on, pct });
  }
  onMount(() => {
    const listening = listen<{ see_through: boolean; see_through_pct: number; fit_max_pct: number }>("glass:state", (ev) => {
      seeThrough = ev.payload.see_through;
      seePct = ev.payload.see_through_pct;
      fitMax = ev.payload.fit_max_pct;
    });
    // The tab may be left before the listener is in place: it is taken down then too.
    return () => void listening.then((u) => u());
  });

  async function load() {
    cfg = await invoke<AlertConfig>("alerts_get");
    const s = await invoke<
      { hotkey_toggle: string; see_through: boolean; see_through_pct: number; fit_max_pct: number }
    >("glass_state");
    fitMax = s.fit_max_pct;
    seeThrough = s.see_through;
    seePct = s.see_through_pct;
    hotkey = s.hotkey_toggle;
    hotkeyDraft = hotkey;
    await loadStall();
    await loadProbe();
  }

  // The glass on/off shortcut. Applied on purpose, not on every keystroke: a half-typed
  // combination must not be registered.
  async function applyHotkey() {
    hotkeyError = null;
    hotkeySaved = false;
    try {
      hotkey = await invoke<string>("hotkey_set_toggle", { shortcut: hotkeyDraft });
      hotkeyDraft = hotkey;
      hotkeySaved = true;
    } catch (e) {
      hotkeyError = e instanceof Error ? e.message : String(e);
    }
  }

  async function save(next: AlertConfig) {
    saving = true;
    try {
      cfg = await invoke<AlertConfig>("alerts_set", {
        enabled: next.enabled,
        thresholds: next.thresholds,
      });
    } finally {
      saving = false;
    }
  }

  function setThreshold(i: number, value: number) {
    if (!cfg) return;
    const t = [...cfg.thresholds];
    t[i] = value;
    void save({ ...cfg, thresholds: t });
  }

  function removeThreshold(i: number) {
    if (!cfg) return;
    void save({ ...cfg, thresholds: cfg.thresholds.filter((_, j) => j !== i) });
  }

  function addThreshold() {
    if (!cfg) return;
    // Halfway between the highest existing threshold and 100, or 50 for an empty list;
    // whatever is chosen can be edited in place.
    const top = Math.max(0, ...cfg.thresholds);
    const next = cfg.thresholds.length === 0 ? 50 : Math.min(99, Math.round((top + 100) / 2));
    void save({ ...cfg, thresholds: [...cfg.thresholds, next] });
  }

  async function test() {
    testResult = "idle";
    testError = null;
    try {
      await invoke("alerts_test");
      testResult = "sent";
    } catch (e) {
      testResult = "failed";
      testError = e instanceof Error ? e.message : String(e);
    }
  }

  // ---- Novice mode (P6): which backend explains a hunk, if any ---------------------

  let exError = $state<string | null>(null);
  let keyDraft = $state("");
  let localCheck = $state<{ ok: boolean; text: string } | null>(null);
  let checking = $state(false);
  const ex = $derived(explain.view);

  async function saveExplain(patch: Partial<ExplainConfig>) {
    if (!explain.view) return;
    exError = null;
    try {
      explain.view = await invoke<ExplainView>("explain_set", {
        config: { ...explain.view.config, ...patch },
      });
    } catch (e) {
      exError = e instanceof Error ? e.message : String(e);
    }
  }

  async function storeKey() {
    exError = null;
    try {
      explain.view = await invoke<ExplainView>("explain_key_set", { key: keyDraft });
    } catch (e) {
      exError = e instanceof Error ? e.message : String(e);
    } finally {
      // The key leaves the page as soon as it is handed over.
      keyDraft = "";
    }
  }

  async function clearKey() {
    exError = null;
    try {
      explain.view = await invoke<ExplainView>("explain_key_clear");
    } catch (e) {
      exError = e instanceof Error ? e.message : String(e);
    }
  }

  async function resetConfirmation() {
    try {
      explain.view = await invoke<ExplainView>("explain_reset_confirmation");
    } catch (e) {
      exError = e instanceof Error ? e.message : String(e);
    }
  }

  async function checkLocal() {
    checking = true;
    localCheck = null;
    try {
      const models = await invoke<string[]>("explain_check_local");
      localCheck = {
        ok: true,
        text: models.length ? `Answering. Models: ${models.join(", ")}` : "Answering, but it lists no models.",
      };
    } catch (e) {
      localCheck = { ok: false, text: e instanceof Error ? e.message : String(e) };
    } finally {
      checking = false;
    }
  }

  // About (adr.rg.037): this build, and where newer ones are. ReviewGlass never asks the
  // network; the button hands a fixed address to the browser.
  let about = $state<{ version: string; commit: string; releases_url: string } | null>(null);
  let aboutError = $state<string | null>(null);
  async function loadAbout() {
    try {
      about = await invoke("app_about");
    } catch {
      about = null;
    }
  }
  async function openReleases() {
    aboutError = null;
    try {
      await invoke("about_open_releases");
    } catch (e) {
      aboutError = e instanceof Error ? e.message : String(e);
    }
  }
  /** The package's own files: Rust knows where they are, the page only says which. */
  async function openLicence(which: "own" | "third-party") {
    aboutError = null;
    try {
      await invoke("about_open_licence", { which });
    } catch (e) {
      aboutError = e instanceof Error ? e.message : String(e);
    }
  }

  // The Claude Code integration (adr.rg.038): the one place ReviewGlass writes into the
  // user's Claude Code settings, only on Connect, after showing what will change.
  type Collector = { name: string; installed: boolean; shipped: boolean; current: boolean };
  type StatusLine = { kind: "none" } | { kind: "ours" } | { kind: "other"; command: string };
  type Integration = {
    settings_path: string | null;
    settings: "absent" | "ok" | "unreadable";
    unreadable_reason: string | null;
    status_line: StatusLine;
    remembered_status_line: string | null;
    chained: boolean;
    hook: boolean;
    disable_all_hooks: boolean;
    managed_hooks_only: boolean;
    collectors: Collector[];
    bin_dir: string | null;
    backup_path: string | null;
    backup_exists: boolean;
    last_backup_path: string | null;
    connect_backup_path: string | null;
    connect_replaces_backup: boolean;
    connected: boolean;
  };
  let integ = $state<Integration | null>(null);
  /** Asked once: the page waits for it, so its first section does not grow under the eye. */
  let integAsked = $state(false);
  let integBusy = $state(false);
  let integError = $state<string | null>(null);
  let integDone = $state<string | null>(null);
  let keepMine = $state(true);
  async function loadIntegration() {
    try {
      integ = await invoke<Integration>("integration_state");
    } catch {
      integ = null;
    } finally {
      integAsked = true;
    }
  }
  async function connect() {
    integBusy = true;
    integError = null;
    integDone = null;
    try {
      integ = await invoke<Integration>("integration_connect", { existing: keepMine ? "chain" : "replace" });
      integDone =
        "Connected. Sessions already running keep the status line they started with until they are restarted; the live diff works in them at once.";
    } catch (e) {
      integError = e instanceof Error ? e.message : String(e);
    } finally {
      integBusy = false;
    }
  }
  async function disconnect() {
    integBusy = true;
    integError = null;
    integDone = null;
    try {
      integ = await invoke<Integration>("integration_disconnect");
      integDone = "Disconnected. ReviewGlass's entries are gone from your settings, and your own status line is back if you had one.";
    } catch (e) {
      integError = e instanceof Error ? e.message : String(e);
    } finally {
      integBusy = false;
    }
  }
  const otherLine = $derived(integ?.status_line.kind === "other" ? integ.status_line.command : null);
  const partly = $derived(
    !!integ && !integ.connected && (integ.status_line.kind === "ours" || integ.hook || integ.collectors.some((c) => c.installed)),
  );

  /** Connected, but the user's own settings keep Claude Code from running it. */
  const blocked = $derived(!!integ && integ.connected && (integ.disable_all_hooks || integ.managed_hooks_only));
  /** What is in place, opened by itself only when something in it needs a look. */
  const stale = $derived(!!integ && integ.collectors.some((c) => c.installed && c.shipped && !c.current));

  // The jump row. The measurements are folded, and open when they are jumped to or while
  // a recording runs.
  const SECTIONS = [
    { id: "claude-code", label: "Claude Code" },
    { id: "start", label: "Start" },
    { id: "glass", label: "Glass" },
    { id: "alerts", label: "Alerts" },
    { id: "explain", label: "Explain" },
    { id: "measurements", label: "Measurements" },
    { id: "about", label: "About" },
  ];
  let measuring = $state(false);
  let page = $state<HTMLElement | null>(null);
  async function jump(id: string) {
    if (id === "measurements") measuring = true;
    await tick();
    const section = page?.querySelector<HTMLElement>(`#set-${id}`);
    section?.scrollIntoView({ block: "start" });
    section?.focus({ preventScroll: true });
  }

  onMount(async () => {
    await load();
    if (probe.on) measuring = true;
  });
  onMount(() => void loadExplain());
  onMount(() => void loadAbout());
  onMount(() => void loadIntegration());
</script>

{#if !cfg || !integAsked}
  <p class="reading">Reading settings…</p>
{:else}
<div class="rg-page" bind:this={page}>
  <nav aria-label="Settings sections">
    {#each SECTIONS as s (s.id)}
      <button onclick={() => void jump(s.id)}>{s.label}</button>
    {/each}
  </nav>

  <section id="set-claude-code" tabindex="-1">
    <h2>Claude Code</h2>
    <p class="help">
      ReviewGlass learns about your sessions from two small programs Claude Code runs: one
      for the status line (the quota and each session's figures) and one after every edit
      (the live diff). They are set up in your Claude Code settings, and only here.
    </p>
    {#if !integ}
      <p class="bad">The Claude Code settings could not be read.</p>
      <div class="actions"><button class="rg-button" onclick={() => void loadIntegration()}>Refresh</button></div>
    {:else}
      <!-- The state in a mark, a word and a sentence; the colour only repeats it. -->
      <div class="link-state" class:good={integ.connected && !blocked} class:warn={partly || blocked} role="status">
        <Icon name={blocked || partly ? "warn" : integ.connected ? "check" : "off"} />
        <div>
          {#if blocked}
            <b>Connected, but held back by your settings</b>
            <span>What holds it back is said below.</span>
          {:else if integ.connected}
            <b>Connected</b>
            <span>Your sessions and their edits reach ReviewGlass.</span>
          {:else if partly}
            <b>Partly connected</b>
            <span>Some of it is missing; Connect completes it.</span>
          {:else}
            <b>Not connected</b>
            <span>The quota, the figures and the live diff stay empty until you connect.</span>
          {/if}
        </div>
      </div>
      <details open={!integ.connected || stale}>
        <summary>What is set up</summary>
        <ul>
          <li>
            Status line:
            {#if integ.status_line.kind === "ours"}
              ReviewGlass's{#if integ.chained}, showing your own <code>{integ.remembered_status_line}</code>{/if}
            {:else if integ.status_line.kind === "other"}
              your own, <code>{integ.status_line.command}</code>
            {:else}
              none
            {/if}
          </li>
          <li>After-edit hook: {integ.hook ? "ReviewGlass's is in place" : "not set"}</li>
          <li>
            Programs in <code>{integ.bin_dir}</code>:
            {#each integ.collectors as c, i (c.name)}
              {i > 0 ? " · " : ""}<code>{c.name}</code>
              {c.installed ? (c.current ? "current" : c.shipped ? "older than this ReviewGlass's" : "installed") : "not installed"}
            {/each}
          </li>
        </ul>
      </details>

      {#if integ.settings === "unreadable"}
        <p class="bad">
          <code>{integ.settings_path}</code>: {integ.unreadable_reason}. ReviewGlass will not write over
          it; fix the file or move it away first.
        </p>
      {/if}
      {#if integ.disable_all_hooks}
        <p class="bad">
          Your settings say <code>"disableAllHooks": true</code>: Claude Code runs neither the
          status line nor the hook, so ReviewGlass sees nothing until that is removed.
        </p>
      {/if}
      {#if integ.managed_hooks_only}
        <p class="bad">
          Your settings say <code>"allowManagedHooksOnly": true</code>: the after-edit hook
          does not run, so the live diff stays empty.
        </p>
      {/if}

      {#if !integ.connected && integ.settings !== "unreadable"}
        <div class="plan">
          <p><b>Connect will:</b></p>
          <ol>
            <li>copy the two programs into <code>{integ.bin_dir}</code>;</li>
            {#if integ.connect_backup_path}
              <li>
                keep your settings as they are now in <code>{integ.connect_backup_path}</code>{integ.connect_replaces_backup
                  ? ", in place of the earlier copy there"
                  : ""};
              </li>
            {/if}
            <li>
              add ReviewGlass's status line and after-edit hook to
              <code>{integ.settings_path}</code>{integ.settings === "absent" ? " (a new file)" : ""}, leaving
              everything else in it as it is.
            </li>
          </ol>
          {#if otherLine}
            <p class="help">You have a status line of your own, <code>{otherLine}</code>. Claude Code shows one:</p>
            <label class="rg-choice">
              <input type="radio" bind:group={keepMine} value={true} />
              <span><b>Keep showing mine</b>: ReviewGlass runs it and reads the figures beside it</span>
            </label>
            <label class="rg-choice">
              <input type="radio" bind:group={keepMine} value={false} />
              <span><b>Show ReviewGlass's instead</b>: mine is remembered and comes back on Disconnect</span>
            </label>
          {/if}
          <p class="help">
            Claude Code runs these only in folders you have trusted, the same as any hook.
            Sessions already running keep the status line they started with until you
            restart them; the live diff works in them at once.
          </p>
        </div>
      {/if}

      <div class="actions">
        {#if !integ.connected}
          <button class="rg-button primary" onclick={() => void connect()} disabled={integBusy || integ.settings === "unreadable"}>
            {integBusy ? "Connecting…" : "Connect"}
          </button>
        {/if}
        {#if integ.connected || partly}
          <button class="rg-button" onclick={() => void disconnect()} disabled={integBusy}>Disconnect</button>
        {/if}
        <button class="rg-button" onclick={() => void loadIntegration()} disabled={integBusy}>Refresh</button>
      </div>
      {#if integ.connected || partly}
        <p class="help">
          Disconnect removes exactly ReviewGlass's entries and puts back a status line of
          your own; the programs stay until ReviewGlass is uninstalled.
          {#if integ.backup_exists}Your settings from before Connect are in <code>{integ.backup_path}</code>.{/if}
          {#if integ.last_backup_path}Your settings from before ReviewGlass's last change are in <code>{integ.last_backup_path}</code>.{/if}
        </p>
      {/if}
      {#if integDone}
        <p class="ok" role="status">{integDone}</p>
      {/if}
      {#if integError}
        <p class="bad">{integError}</p>
      {/if}
    {/if}
  </section>

  <section id="set-start" tabindex="-1"><StartWithWindows /></section>

  <section id="set-glass" tabindex="-1">
    <h2>Glass</h2>
    <h3 class="first">Glass shortcut</h3>
    <p class="help">
      Switches the glass on (as it last was) and off, from any application, like the
      <b>RG</b> button on the dock. Modifiers and a key, e.g. <code>Ctrl+Alt+G</code>,
      <code>Ctrl+Shift+Space</code>, <code>F9</code>. A combination another application
      already holds cannot be taken, and the old one stays.
    </p>
    <div class="actions">
      <input
        class="rg-field shortcut"
        type="text"
        value={hotkeyDraft}
        aria-label="Glass shortcut"
        spellcheck="false"
        oninput={(e) => (hotkeyDraft = e.currentTarget.value)}
        onkeydown={(e) => e.key === "Enter" && applyHotkey()}
      />
      <button class="rg-button" onclick={applyHotkey} disabled={hotkeyDraft.trim() === hotkey}>Apply</button>
      {#if hotkeySaved}
        <span class="ok" role="status">Now {hotkey}.</span>
      {:else if hotkeyError}
        <span class="bad" role="alert">{hotkeyError}</span>
      {/if}
    </div>

    <h3>See-through</h3>
    <label class="rg-choice">
      <input
        type="checkbox"
        checked={seeThrough}
        onchange={(e) => setSeeThrough(e.currentTarget.checked, null)}
      />
      See-through under the pointer
    </label>
    <p class="help">
      With the pointer over the glass's picture, the screen behind it shows through, so a
      button, a menu or a window's corner under the glass is found by sight while the same
      place shows larger in the glass. The picture is solid again as soon as the pointer
      leaves it. The see-through button on the glass's bar, a half-filled circle, switches
      this too.
    </p>
    <div class="range">
      <input
        type="range"
        min="25"
        max="75"
        step="5"
        value={seePct}
        disabled={!seeThrough}
        aria-label="How much of the screen shows through, percent"
        oninput={(e) => (seePct = Number(e.currentTarget.value))}
        onchange={(e) => setSeeThrough(null, Number(e.currentTarget.value))}
      />
      <span>{seePct} % shows through</span>
    </div>

    <h3>Widest glass with Fit</h3>
    <p class="help">
      Fit makes the glass the column's width times the zoom. A column wider than this keeps
      the zoom, and the glass follows the pointer along it, as in a narrow pane. A session
      in a window of its own is read by its message column.
    </p>
    <div class="range">
      <input
        type="range"
        min="40"
        max="100"
        step="5"
        value={fitMax}
        aria-label="Widest glass with Fit, percent of the screen width"
        oninput={(e) => (fitMax = Number(e.currentTarget.value))}
        onchange={(e) => setFitMax(Number(e.currentTarget.value))}
      />
      <span>{fitMax >= 100 ? "no limit" : `${fitMax} % of the screen`}</span>
    </div>
  </section>

  <section id="set-alerts" tabindex="-1">
    <h2>Quota alerts</h2>
    <p class="help">
      A Windows notification when the account's 5-hour or 7-day window crosses a threshold.
      Each threshold fires once per window and re-arms when the window resets. Alerts need
      the quota, which reaches ReviewGlass only through a terminal <code>claude</code>
      session.
    </p>

    <label class="rg-choice">
      <input
        type="checkbox"
        checked={cfg.enabled}
        disabled={saving}
        onchange={(e) => save({ ...cfg!, enabled: e.currentTarget.checked })}
      />
      <span>Notify me when a window crosses a threshold</span>
    </label>

    <div class="actions">
      {#each cfg.thresholds as t, i (i)}
        <div class="threshold">
          <input
            class="rg-field"
            type="number"
            min="1"
            max="99"
            step="1"
            value={t}
            disabled={saving}
            aria-label="Threshold {i + 1}, percent"
            onchange={(e) => setThreshold(i, Number(e.currentTarget.value))}
          />
          %
          <button
            class="rg-tool"
            title="Remove this threshold"
            aria-label="Remove threshold {t}%"
            disabled={saving}
            onclick={() => removeThreshold(i)}><Icon name="close" /></button
          >
        </div>
      {/each}
      <button class="rg-button" disabled={saving || cfg.thresholds.length >= 6} onclick={addThreshold}>
        Add a threshold
      </button>
    </div>
    {#if cfg.thresholds.length === 0}
      <p class="help">No thresholds: nothing will fire. Add one, or turn alerts off to say so.</p>
    {/if}

    <div class="actions">
      <button class="rg-button" onclick={test}>Show a test notification</button>
      {#if testResult === "sent"}
        <span class="ok">Sent. If nothing appeared, check Windows notification settings for ReviewGlass.</span>
      {:else if testResult === "failed"}
        <span class="bad">Could not show it: {testError}</span>
      {/if}
    </div>
  </section>

  <section id="set-explain" tabindex="-1">
    <h2>Explain</h2>
    <p class="help">
      A plain-language explanation of one change, from an <b>Explain</b> button on that change
      in the Diff tab. Off unless you choose a backend: nothing is sent anywhere before that.
      Only the change itself, its file's path and the declaration around it are sent — never
      the whole file, the repository or the conversation — and files on the secret-file
      denylist are never explained.
    </p>
    {#if !ex}
      <p class="help">{explain.error ? `The core is not answering: ${explain.error}` : "Reading…"}</p>
    {:else}
      <div role="radiogroup" aria-label="Explain backend">
        <label class="rg-choice">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "off"} onchange={() => saveExplain({ backend: "off" })} />
          <span><b>Off</b> — no Explain buttons, nothing sent</span>
        </label>
        <label class="rg-choice">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "local"} onchange={() => saveExplain({ backend: "local" })} />
          <span><b>Local</b> — a model server on this machine; nothing leaves the machine</span>
        </label>
        <label class="rg-choice">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "remote"} onchange={() => saveExplain({ backend: "remote" })} />
          <span><b>Remote</b> — {ex.remote_service} with your own API key; the change leaves the machine</span>
        </label>
      </div>

      {#if ex.config.backend === "local"}
        <div class="fields">
          <label>Host
            <input class="rg-field" type="text" value={ex.config.local_host} spellcheck="false"
              onchange={(e) => saveExplain({ local_host: e.currentTarget.value.trim() })} />
          </label>
          <label>Port
            <input class="rg-field" type="number" min="1" max="65535" value={ex.config.local_port}
              onchange={(e) => saveExplain({ local_port: Number(e.currentTarget.value) })} />
          </label>
          <label>Model
            <input class="rg-field" type="text" value={ex.config.local_model} placeholder="e.g. llama3.1" spellcheck="false"
              onchange={(e) => saveExplain({ local_model: e.currentTarget.value.trim() })} />
          </label>
        </div>
        <p class="help">
          Loopback only (127.0.0.1, ::1 or localhost). Known to work: {ex.local_servers}.
        </p>
        <div class="actions">
          <button class="rg-button" onclick={checkLocal} disabled={checking}>{checking ? "Checking…" : "Check the local server"}</button>
          {#if localCheck}
            <span class={localCheck.ok ? "ok" : "bad"}>{localCheck.text}</span>
          {/if}
        </div>
      {:else if ex.config.backend === "remote"}
        <div class="fields">
          <label>Model
            <input class="rg-field" type="text" value={ex.config.remote_model ?? ""} placeholder={ex.remote_default_model} spellcheck="false"
              onchange={(e) => saveExplain({ remote_model: e.currentTarget.value.trim() || null })} />
          </label>
        </div>
        <div class="actions">
          {#if ex.key_stored}
            <span class="ok">A key is stored in Windows Credential Manager.</span>
            <button class="rg-button" onclick={clearKey}>Remove the key</button>
          {:else}
            <input class="rg-field" type="password" autocomplete="off" spellcheck="false" placeholder="Your API key"
              aria-label="Your API key" value={keyDraft} oninput={(e) => (keyDraft = e.currentTarget.value)}
              onkeydown={(e) => e.key === "Enter" && keyDraft.trim() && storeKey()} />
            <button class="rg-button" onclick={storeKey} disabled={!keyDraft.trim()}>Store the key</button>
          {/if}
        </div>
        <p class="help">
          The key goes to Windows Credential Manager and nowhere else: not to the settings file,
          not to a log, and it is never shown again here. The first explanation shows exactly
          what will be sent and waits for your yes.
          {#if ex.config.remote_confirmed}
            You have accepted that. <button class="rg-link" onclick={resetConfirmation}>Show it again before the next one</button>
          {/if}
        </p>
      {/if}

      {#if ex.config.backend !== "off"}
        <div class="fields">
          <label>Language
            <select class="rg-field" value={ex.config.language} onchange={(e) => saveExplain({ language: e.currentTarget.value })}>
              <option value="auto">The system's ({navigator.language})</option>
              <option value="en">English</option>
              <option value="fi">Suomi</option>
              <option value="sv">Svenska</option>
            </select>
          </label>
        </div>
        {#if ex.problem}
          <p class="bad">{ex.problem}</p>
        {:else if ex.label}
          <p class="help">Ready: <b>{ex.label}</b>. Each hunk in the Diff tab now has an Explain button.</p>
        {/if}
      {/if}
      {#if exError}
        <p class="bad">{exError}</p>
      {/if}
    {/if}
  </section>

  <section id="set-measurements" tabindex="-1">
    <details class="fold" bind:open={measuring}>
      <summary>
        <h2>Measurements</h2>
        <span class="help">for finding faults: the stall log, a recorder of other applications</span>
        {#if probe.on}<span class="live"><span class="dot" aria-hidden="true"></span> Recording</span>{/if}
      </summary>
    <h3>Stall log</h3>
    <p class="help">
      Always on. When the glass's picture waits — the screen's frame arrives late, the copy
      from the GPU is slow, the core is busy, a window covers the box, or the glass's own
      page is busy — one line says which, with the local time, so a stutter you noticed
      can be found by its clock. Timings and sizes only — never pixels, never text. The
      file stays under 2 MB; an older part is kept as <code>stall.log.1</code>.
    </p>
    {#if stall?.path}
      <p class="help">
        <code>{stall.path}</code> · {stall.notes} {stall.notes === 1 ? "line" : "lines"} since
        ReviewGlass started
      </p>
      <div class="actions">
        <button class="rg-button" onclick={() => void showStall()}>Show in folder</button>
        <button class="rg-button" onclick={() => void loadStall()}>Refresh</button>
      </div>
    {:else}
      <p class="help">No home folder to write the log to; the stall log is off.</p>
    {/if}
    {#if stallError}
      <p class="bad">{stallError}</p>
    {/if}
    <h3>Other applications</h3>
    <p class="help">
      For the next phase - the glass in other applications - a recording of what they say
      about the place you click: the kind of element, its role, its class and its
      rectangle, and those of the elements around it. Never names, values or text, and
      never from a password manager. Clicks in ReviewGlass and the Claude app are not
      recorded. Each recording is its own file under <code>~/.reviewglass/measurements</code>;
      it stops with Stop, with the app, or by itself after eight hours or 2000 clicks.
    </p>
    <div class="actions">
      {#if probe.on}
        <button class="rg-button icon" onclick={() => setProbe(false)} aria-label="Stop recording other applications">
          <span class="square" aria-hidden="true"></span> Stop
        </button>
        <span class="live"><span class="dot" aria-hidden="true"></span> Recording {mmss(probeElapsed)} · {probe.clicks} {probe.clicks === 1 ? "click" : "clicks"}</span>
      {:else}
        <button class="rg-button icon" onclick={() => setProbe(true)} aria-label="Start recording other applications">
          <span class="dot" aria-hidden="true"></span> Record
        </button>
      {/if}
    </div>
    <p class="help">
      {#if probe.path}
        {probe.on ? "Writing to" : "Last recording:"} <code>{probe.path}</code>
        <button class="rg-link" onclick={() => void showProbe()}>Show in folder</button>
      {:else}
        No recording yet.
      {/if}
    </p>
    {#if probeError}
      <p class="bad">{probeError}</p>
    {/if}
    </details>
  </section>

  <section id="set-about" tabindex="-1">
    <h2>About</h2>
    <div class="about">
      <span class="mark"><Mark /></span>
      <div>
        <b>ReviewGlass{about ? ` ${about.version}` : ""}</b>
        {#if about}
          <span class="help" title="The commit this build was made from; a + means uncommitted changes">build {about.commit}</span>
        {/if}
      </div>
    </div>
    <p class="help">
      ReviewGlass never checks for updates itself and sends nothing about itself anywhere.
      New versions are published on GitHub: download the installer and run it over this
      one. Your settings and your Claude Code connection stay as they are.
    </p>
    <div class="actions">
      <button class="rg-button" onclick={() => void openReleases()} title={about?.releases_url ?? ""}>Open the releases page</button>
    </div>
    <p class="help licences">
      <span>Licences:</span>
      <button class="rg-link" onclick={() => void openLicence("own")} title="ReviewGlass's own licence, in your text editor">ReviewGlass (Apache-2.0)</button>
      <button class="rg-link" onclick={() => void openLicence("third-party")} title="The components ReviewGlass contains and their licence texts, in your text editor">Third-party licences</button>
    </p>
    {#if aboutError}
      <p class="bad">{aboutError}</p>
    {/if}
  </section>
</div>
{/if}

<style>
  .reading {
    color: var(--muted);
  }

  /* The jump row stays in sight while the page scrolls under it. */
  nav {
    position: sticky;
    top: calc(-1 * var(--s3)); /* over the drawer's own padding */
    z-index: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 0 2px;
    margin: calc(-1 * var(--s3)) calc(-1 * var(--s3)) var(--s3);
    padding: var(--s1);
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  nav button {
    height: 28px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }
  nav button:hover {
    background: var(--hover);
    color: var(--fg);
  }
  /* Two rows of names would cover too much of a small drawer: there it scrolls away. */
  @container (max-width: 560px) {
    nav {
      position: static;
    }
    section {
      scroll-margin-top: var(--s2);
    }
  }

  section {
    scroll-margin-top: 48px;
    outline: none;
  }
  section + section {
    margin-top: 20px;
    padding-top: var(--s4);
    border-top: 1px solid var(--line);
  }
  h3.first {
    margin-top: var(--s2);
  }

  .link-state {
    display: flex;
    gap: var(--s2);
    max-width: 76ch;
    box-sizing: border-box;
    margin: var(--s2) 0;
    padding: var(--s2) var(--s3);
    border: 1px solid var(--control);
    border-left-width: 4px;
    border-radius: var(--radius);
    background: var(--raised);
  }
  .link-state.good {
    border-color: var(--good);
  }
  .link-state.warn {
    border-color: var(--warn);
  }
  .link-state.good > :global(svg) {
    color: var(--good);
  }
  .link-state.warn > :global(svg) {
    color: var(--warn);
  }
  .link-state > :global(svg) {
    width: 20px;
    height: 20px;
  }
  .link-state b {
    display: block;
  }

  summary {
    min-height: 28px;
    align-content: center;
    cursor: pointer;
  }
  .fold > summary > h2 {
    display: inline;
    margin-right: var(--s2);
  }
  ul,
  ol {
    max-width: 76ch;
    margin: var(--s1) 0 var(--s2);
    padding-left: 20px;
  }
  ul {
    color: var(--muted);
  }
  .plan {
    max-width: 76ch;
    box-sizing: border-box;
    margin: var(--s2) 0;
    padding: var(--s2) var(--s3);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--raised);
  }

  .shortcut {
    width: 14em;
  }
  .range {
    display: flex;
    align-items: center;
    gap: var(--s3);
    font-variant-numeric: tabular-nums;
  }
  .range input {
    width: 220px;
    height: 28px;
    margin: 0;
    accent-color: var(--accent);
    cursor: pointer;
  }
  .threshold {
    display: flex;
    align-items: center;
    gap: var(--s1);
    margin-right: var(--s2);
  }
  .threshold input {
    width: 4.6em;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .fields {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2) var(--s3);
    margin: var(--s2) 0;
  }
  .fields label {
    display: grid;
    color: var(--muted);
  }
  .fields input[type="text"] {
    width: 16em;
  }
  .fields input[type="number"] {
    width: 7em;
  }
  input[type="password"] {
    width: 22em;
  }

  .icon {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
  }
  .dot,
  .square {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--bad);
  }
  .square {
    border-radius: 2px;
    background: var(--fg);
  }
  .live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--bad);
    font-variant-numeric: tabular-nums;
  }

  .about {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin: var(--s2) 0;
  }
  .about b {
    display: block;
    font-size: var(--text-title);
  }
  .licences {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--s3);
  }
  .mark {
    width: 56px;
    height: 56px;
  }
</style>
