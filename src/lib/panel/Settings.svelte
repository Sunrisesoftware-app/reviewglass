<script lang="ts">
  // Settings tab. For now: the alert thresholds, and a way to see what an alert looks
  // like without burning 75 % of a window to find out.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { ExplainConfig, ExplainView } from "./types";
  import { explain, loadExplain } from "./explain.svelte";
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
  // The Follow measurement recorder (temporary tooling for tuning the column detector
  // and Fit together): Record starts a new file, Stop ends it, like any recorder.
  type LogState = {
    follow_log: boolean;
    follow_log_path: string | null;
    follow_log_since: number | null;
    follow_log_lines: number;
  };
  let rec = $state<LogState>({ follow_log: false, follow_log_path: null, follow_log_since: null, follow_log_lines: 0 });
  let recError = $state<string | null>(null);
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
  const elapsed = $derived(rec.follow_log && rec.follow_log_since ? Math.max(0, now - rec.follow_log_since) : 0);
  const probeElapsed = $derived(probe.on && probe.since ? Math.max(0, now - probe.since) : 0);

  function mmss(s: number) {
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  // See-through under the pointer (adr.rg.035): on/off (also the glass's ◐) and how much.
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
      { hotkey_toggle: string; see_through: boolean; see_through_pct: number; fit_max_pct: number } & LogState
    >("glass_state");
    fitMax = s.fit_max_pct;
    seeThrough = s.see_through;
    seePct = s.see_through_pct;
    hotkey = s.hotkey_toggle;
    hotkeyDraft = hotkey;
    rec = s;
    await loadStall();
    await loadProbe();
  }

  async function setRecording(on: boolean) {
    recError = null;
    try {
      rec = await invoke<LogState>("follow_log_set", { on });
    } catch (e) {
      recError = e instanceof Error ? e.message : String(e);
    }
  }

  // While recording, the elapsed time and the line count tick once a second.
  $effect(() => {
    if (!rec.follow_log) return;
    const t = setInterval(async () => {
      now = Math.floor(Date.now() / 1000);
      try {
        rec = await invoke<LogState>("glass_state");
      } catch {
        /* the next tick asks again */
      }
    }, 1000);
    return () => clearInterval(t);
  });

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
    connected: boolean;
  };
  let integ = $state<Integration | null>(null);
  let integBusy = $state(false);
  let integError = $state<string | null>(null);
  let integDone = $state<string | null>(null);
  let keepMine = $state(true);
  async function loadIntegration() {
    try {
      integ = await invoke<Integration>("integration_state");
    } catch {
      integ = null;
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

  onMount(load);
  onMount(() => void loadExplain());
  onMount(() => void loadAbout());
  onMount(() => void loadIntegration());
</script>

{#if !cfg}
  <p class="state">Reading settings…</p>
{:else}
  <section class="integration">
    <h2>Claude Code</h2>
    <p class="help">
      ReviewGlass learns about your sessions from two small programs Claude Code runs: one
      for the status line (the quota and each session's figures) and one after every edit
      (the live diff). They are set up in your Claude Code settings, and only here.
    </p>
    {#if !integ}
      <p class="help">Reading the Claude Code settings…</p>
    {:else}
      <p class="integ-state">
        {#if integ.connected}
          <span class="ok">● Connected</span>
        {:else if partly}
          <span class="warn">● Partly connected</span> — Connect completes it.
        {:else}
          <span class="muted">○ Not connected</span>
        {/if}
      </p>
      <ul class="integ-list">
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
        <div class="integ-plan">
          <p><b>Connect will:</b></p>
          <ol>
            <li>copy the two programs into <code>{integ.bin_dir}</code>;</li>
            {#if integ.settings === "ok"}
              <li>keep your settings as they are now in <code>{integ.backup_path}</code>;</li>
            {/if}
            <li>
              add ReviewGlass's status line and after-edit hook to
              <code>{integ.settings_path}</code>{integ.settings === "absent" ? " (a new file)" : ""}, leaving
              everything else in it as it is.
            </li>
          </ol>
          {#if otherLine}
            <p class="help">You have a status line of your own, <code>{otherLine}</code>. Claude Code shows one:</p>
            <label class="choice">
              <input type="radio" bind:group={keepMine} value={true} /> Keep showing mine (ReviewGlass runs
              it and reads the figures beside it)
            </label>
            <label class="choice">
              <input type="radio" bind:group={keepMine} value={false} /> Show ReviewGlass's instead (mine
              is remembered and comes back on Disconnect)
            </label>
          {/if}
          <p class="help">
            Claude Code runs these only in folders you have trusted, the same as any hook.
            Sessions already running keep the status line they started with until you
            restart them; the live diff works in them at once.
          </p>
        </div>
      {/if}

      <div class="test plain">
        {#if !integ.connected}
          <button onclick={() => void connect()} disabled={integBusy || integ.settings === "unreadable"}>
            {integBusy ? "Connecting…" : "Connect"}
          </button>
        {/if}
        {#if integ.connected || partly}
          <button onclick={() => void disconnect()} disabled={integBusy}>Disconnect</button>
        {/if}
        <button onclick={() => void loadIntegration()} disabled={integBusy}>Refresh</button>
      </div>
      {#if integ.connected || partly}
        <p class="help">
          Disconnect removes exactly ReviewGlass's entries and puts back a status line of
          your own; the programs stay until ReviewGlass is uninstalled.
          {#if integ.backup_exists}Your settings before the last change are in <code>{integ.backup_path}</code>.{/if}
        </p>
      {/if}
      {#if integDone}
        <p class="ok">{integDone}</p>
      {/if}
      {#if integError}
        <p class="bad">{integError}</p>
      {/if}
    {/if}
  </section>

  <section>
    <h2>Glass on / off</h2>
    <p class="help">
      The shortcut that switches the glass on (as it last was) and off, from any
      application — the same as the <b>RG</b> mark on the dock. Modifiers and a key, e.g.
      <code>Ctrl+Alt+G</code>, <code>Ctrl+Shift+Space</code>, <code>F9</code>. A combination
      another application already holds cannot be taken, and the old one stays.
    </p>
    <div class="hotkey">
      <input
        type="text"
        value={hotkeyDraft}
        aria-label="Glass on/off shortcut"
        spellcheck="false"
        oninput={(e) => (hotkeyDraft = e.currentTarget.value)}
        onkeydown={(e) => e.key === "Enter" && applyHotkey()}
      />
      <button onclick={applyHotkey} disabled={hotkeyDraft.trim() === hotkey}>Apply</button>
      {#if hotkeySaved}
        <span class="ok">Now {hotkey}.</span>
      {:else if hotkeyError}
        <span class="bad">{hotkeyError}</span>
      {/if}
    </div>
  </section>

  <section><StartWithWindows /></section>

  <section>
    <h2>Glass</h2>
    <label class="row">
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
      leaves it. The glass's <b>◐</b> switches this too.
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

  <section>
    <h2>Quota alerts</h2>
    <p class="help">
      A Windows notification when the account's 5-hour or 7-day window crosses a threshold.
      Each threshold fires once per window and re-arms when the window resets. Alerts need
      the quota, which reaches ReviewGlass only through a terminal <code>claude</code>
      session.
    </p>

    <label class="row">
      <input
        type="checkbox"
        checked={cfg.enabled}
        disabled={saving}
        onchange={(e) => save({ ...cfg!, enabled: e.currentTarget.checked })}
      />
      <span>Notify me when a window crosses a threshold</span>
    </label>

    <div class="thresholds" class:off={!cfg.enabled}>
      {#each cfg.thresholds as t, i (i)}
        <div class="threshold">
          <input
            type="number"
            min="1"
            max="99"
            step="1"
            value={t}
            disabled={saving}
            aria-label="Threshold {i + 1}, percent"
            onchange={(e) => setThreshold(i, Number(e.currentTarget.value))}
          />
          <span class="unit">%</span>
          <button
            class="remove"
            title="Remove this threshold"
            aria-label="Remove threshold {t}%"
            disabled={saving}
            onclick={() => removeThreshold(i)}>✕</button
          >
        </div>
      {/each}
      <button class="add" disabled={saving || cfg.thresholds.length >= 6} onclick={addThreshold}>
        + Add a threshold
      </button>
    </div>
    {#if cfg.thresholds.length === 0}
      <p class="help">No thresholds: nothing will fire. Add one, or turn alerts off to say so.</p>
    {/if}

    <div class="test">
      <button onclick={test}>Show a test notification</button>
      {#if testResult === "sent"}
        <span class="ok">Sent. If nothing appeared, check Windows notification settings for ReviewGlass.</span>
      {:else if testResult === "failed"}
        <span class="bad">Could not show it: {testError}</span>
      {/if}
    </div>
  </section>

  <section>
    <h2>Explain (novice mode)</h2>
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
      <div class="choice" role="radiogroup" aria-label="Explain backend">
        <label class="row">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "off"} onchange={() => saveExplain({ backend: "off" })} />
          <span><b>Off</b> — no Explain buttons, nothing sent</span>
        </label>
        <label class="row">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "local"} onchange={() => saveExplain({ backend: "local" })} />
          <span><b>Local</b> — a model server on this machine; nothing leaves the machine</span>
        </label>
        <label class="row">
          <input type="radio" name="ex-backend" checked={ex.config.backend === "remote"} onchange={() => saveExplain({ backend: "remote" })} />
          <span><b>Remote</b> — {ex.remote_service} with your own API key; the change leaves the machine</span>
        </label>
      </div>

      {#if ex.config.backend === "local"}
        <div class="fields">
          <label>Host
            <input type="text" value={ex.config.local_host} spellcheck="false"
              onchange={(e) => saveExplain({ local_host: e.currentTarget.value.trim() })} />
          </label>
          <label>Port
            <input type="number" min="1" max="65535" value={ex.config.local_port}
              onchange={(e) => saveExplain({ local_port: Number(e.currentTarget.value) })} />
          </label>
          <label>Model
            <input type="text" value={ex.config.local_model} placeholder="e.g. llama3.1" spellcheck="false"
              onchange={(e) => saveExplain({ local_model: e.currentTarget.value.trim() })} />
          </label>
        </div>
        <p class="help">
          Loopback only (127.0.0.1, ::1 or localhost). Known to work: {ex.local_servers}.
        </p>
        <div class="test">
          <button onclick={checkLocal} disabled={checking}>{checking ? "Checking…" : "Check the local server"}</button>
          {#if localCheck}
            <span class={localCheck.ok ? "ok" : "bad"}>{localCheck.text}</span>
          {/if}
        </div>
      {:else if ex.config.backend === "remote"}
        <div class="fields">
          <label>Model
            <input type="text" value={ex.config.remote_model ?? ""} placeholder={ex.remote_default_model} spellcheck="false"
              onchange={(e) => saveExplain({ remote_model: e.currentTarget.value.trim() || null })} />
          </label>
        </div>
        <div class="key">
          {#if ex.key_stored}
            <span class="ok">A key is stored in Windows Credential Manager.</span>
            <button onclick={clearKey}>Remove the key</button>
          {:else}
            <input type="password" autocomplete="off" spellcheck="false" placeholder="Your API key"
              aria-label="Your API key" value={keyDraft} oninput={(e) => (keyDraft = e.currentTarget.value)}
              onkeydown={(e) => e.key === "Enter" && keyDraft.trim() && storeKey()} />
            <button onclick={storeKey} disabled={!keyDraft.trim()}>Store the key</button>
          {/if}
        </div>
        <p class="help">
          The key goes to Windows Credential Manager and nowhere else: not to the settings file,
          not to a log, and it is never shown again here. The first explanation shows exactly
          what will be sent and waits for your yes.
          {#if ex.config.remote_confirmed}
            You have accepted that. <button class="link" onclick={resetConfirmation}>Show it again before the next one</button>
          {/if}
        </p>
      {/if}

      {#if ex.config.backend !== "off"}
        <div class="fields">
          <label>Language
            <select value={ex.config.language} onchange={(e) => saveExplain({ language: e.currentTarget.value })}>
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

  <section>
    <h2>Measurements</h2>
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
      <div class="test plain">
        <button onclick={() => void showStall()}>Show in folder</button>
        <button onclick={() => void loadStall()}>Refresh</button>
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
    <div class="record">
      {#if probe.on}
        <button class="stop" onclick={() => setProbe(false)} aria-label="Stop recording other applications">
          <span class="square" aria-hidden="true"></span> Stop
        </button>
        <span class="live"><span class="dot" aria-hidden="true"></span> Recording {mmss(probeElapsed)} · {probe.clicks} {probe.clicks === 1 ? "click" : "clicks"}</span>
      {:else}
        <button class="rec" onclick={() => setProbe(true)} aria-label="Start recording other applications">
          <span class="dot" aria-hidden="true"></span> Record
        </button>
      {/if}
    </div>
    <p class="help">
      {#if probe.path}
        {probe.on ? "Writing to" : "Last recording:"} <code>{probe.path}</code>
        <button class="link" onclick={() => void showProbe()}>Show in folder</button>
      {:else}
        No recording yet.
      {/if}
    </p>
    {#if probeError}
      <p class="bad">{probeError}</p>
    {/if}
    <h3>Follow recording</h3>
    <p class="help">
      A recording of what the column detector reads and what Fit does with it, for tuning
      the two together: the cursor, the column's edges, the source rectangle, the glass's
      size and zoom, and Fit's decisions. Structure only — never pixels, never text. Each
      recording is its own file under <code>%TEMP%</code>, named by its start time; a
      recording ends with Stop or with the app, and stops itself after 200 000 lines.
    </p>
    <div class="record">
      {#if rec.follow_log}
        <button class="stop" onclick={() => setRecording(false)} aria-label="Stop recording">
          <span class="square" aria-hidden="true"></span> Stop
        </button>
        <span class="live"><span class="dot" aria-hidden="true"></span> Recording {mmss(elapsed)} · {rec.follow_log_lines} lines</span>
      {:else}
        <button class="rec" onclick={() => setRecording(true)} aria-label="Start recording">
          <span class="dot" aria-hidden="true"></span> Record
        </button>
      {/if}
    </div>
    <p class="help">
      {#if rec.follow_log_path}
        {rec.follow_log ? "Writing to" : "Last recording:"} <code>{rec.follow_log_path}</code>
      {:else}
        No recording yet.
      {/if}
    </p>
    {#if recError}
      <p class="bad">{recError}</p>
    {/if}
  </section>

  <section>
    <h2>About</h2>
    {#if about}
      <p class="about-line">
        <b>ReviewGlass {about.version}</b>
        <span class="help" title="The commit this build was made from; a + means uncommitted changes">build {about.commit}</span>
      </p>
    {/if}
    <p class="help">
      ReviewGlass never checks for updates itself and sends nothing about itself anywhere.
      New versions are published on GitHub: download the installer and run it over this
      one. Your settings and your Claude Code connection stay as they are.
    </p>
    <div class="test plain">
      <button onclick={() => void openReleases()} title={about?.releases_url ?? ""}>Open the releases page</button>
    </div>
    {#if aboutError}
      <p class="bad">{aboutError}</p>
    {/if}
  </section>
{/if}

<style>
  section + section {
    margin-top: 22px;
  }
  .range {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .hotkey {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .hotkey input {
    width: 14em;
    font: inherit;
    padding: 3px 6px;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 14px;
    font-weight: 600;
  }
  .test.plain {
    padding-top: 0;
    border-top: none;
    margin-bottom: 12px;
  }
  h3 {
    margin: 12px 0 4px;
    font-size: 13px;
    font-weight: 600;
  }
  .help {
    margin: 0 0 12px;
    max-width: 60ch;
    color: var(--muted);
  }
  .integ-state {
    margin: 0 0 6px;
    font-weight: 600;
  }
  .integ-state .warn {
    color: var(--warn);
  }
  .integ-state .muted {
    color: var(--muted);
  }
  .integ-list {
    margin: 0 0 10px;
    padding-left: 18px;
    color: var(--muted);
    max-width: 60ch;
  }
  .integ-list li {
    margin: 2px 0;
  }
  .integ-list code,
  .integ-plan code {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--line);
    word-break: break-all;
  }
  .integ-plan {
    margin: 0 0 10px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    max-width: 60ch;
  }
  .integ-plan p,
  .integ-plan ol {
    margin: 4px 0;
  }
  .integ-plan ol {
    padding-left: 20px;
  }
  .choice {
    display: flex;
    gap: 6px;
    align-items: baseline;
    margin: 4px 0;
  }
  .about-line {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin: 0 0 8px;
  }
  .about-line .help {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .help code {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--line);
  }
  .state {
    color: var(--muted);
  }
  .choice {
    display: grid;
    gap: 4px;
    margin: 4px 0 8px;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    margin: 6px 0;
  }
  .fields label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .fields input[type="text"] {
    width: 16em;
  }
  .fields input[type="number"] {
    width: 6em;
  }
  .key {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 6px 0;
  }
  .key input {
    width: 22em;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }
  .thresholds {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
    transition: opacity 120ms;
  }
  .thresholds.off {
    opacity: 0.45;
  }
  .threshold {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px 4px 2px 6px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
  }
  .threshold input {
    width: 3.2em;
    border: 0;
    background: transparent;
    color: var(--fg);
    font: inherit;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .unit {
    color: var(--muted);
  }
  .remove {
    margin-left: 4px;
    border: 0;
    border-radius: 4px;
    padding: 0 5px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .remove:hover {
    background: var(--line);
    color: var(--fg);
  }
  .add,
  .test button {
    padding: 4px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }
  .add:hover,
  .test button:hover {
    border-color: var(--accent);
  }
  .add:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .test {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .ok {
    color: var(--muted);
  }
  .bad {
    color: var(--bad);
  }
  .record {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
  }
  .record button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }
  .record button:hover {
    border-color: var(--accent);
  }
  .dot {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #d23b3b;
  }
  .square {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: var(--fg);
  }
  .live {
    color: #d23b3b;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-variant-numeric: tabular-nums;
  }
</style>
