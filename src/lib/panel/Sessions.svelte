<script lang="ts">
  // Sessions tab: one shared quota gauge above, N relative shares below.
  //
  // The two are deliberately not the same thing and are not drawn as though they were
  // (adr.rg.007). The gauge is one account-wide figure that every session reports
  // identically; the shares are a derived ranking in a different unit. There is no
  // single blended number anywhere on this screen, because there is no honest one.
  import type { UsageView, SessionAttribution, QuotaWindow } from "./types";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "$lib/Icon.svelte";
  import { pct, severity, untilReset } from "./quota";
  import { selection, choose, follow, type FollowStatus } from "./selection.svelte";

  /** The switch: Follow chooses the session under the glass (adr.rg.022). */
  async function setFollow(on: boolean) {
    try {
      Object.assign(follow, await invoke<FollowStatus>("follow_session_set", { on }));
    } catch {
      follow.on = !on;
    }
  }

  /** The switch's status line refreshed while this tab is open: active or not, reads. */
  $effect(() => {
    const t = setInterval(async () => {
      try {
        const s = await invoke<FollowStatus>("follow_session_state");
        follow.on = s.on;
        follow.active = s.active;
        follow.reads = s.reads;
        follow.last_read_ms = s.last_read_ms;
        follow.unavailable = s.unavailable;
      } catch {
        // The core is not answering; the line keeps what it last knew.
      }
    }, 2000);
    return () => clearInterval(t);
  });

  let {
    usage,
    failure,
    openSettings,
  }: { usage: UsageView | null; failure: string | null; openSettings: () => void } = $props();

  /** Whether Claude Code's settings run ReviewGlass's status line, the gauge's only
   *  source; null until read. Without it "start a CLI session" would be advice that does
   *  not work, so an absent gauge says to connect first. Read when the tab opens:
   *  connecting happens on another tab. */
  let wired = $state<boolean | null>(null);
  $effect(() => {
    invoke<{
      status_line: { kind: string };
      disable_all_hooks: boolean;
      collectors: { name: string; installed: boolean }[];
    }>("integration_state")
      .then((i) => {
        wired =
          i.status_line.kind === "ours" &&
          !i.disable_all_hooks &&
          i.collectors.some((c) => c.name.includes("statusline") && c.installed);
      })
      .catch(() => (wired = null));
  });
  /** A status line has reached ReviewGlass from a running session. */
  const reporting = $derived((usage?.sessions ?? []).some((s) => s.origin !== "transcript"));
  const printing = $derived((usage?.sessions ?? []).some((s) => s.surface === "print"));

  /** The chosen session is not in the table now (ended, or its record aged out). */
  const chosenUnlisted = $derived(
    selection.session !== null &&
      !(usage?.sessions ?? []).some((s) => s.session_id === selection.session),
  );

  /** The two account windows as rows, skipping whichever is absent. */
  const windows = $derived(
    (
      [
        { name: "5-hour", w: usage?.quota.five_hour ?? null },
        { name: "7-day", w: usage?.quota.seven_day ?? null },
      ] satisfies { name: string; w: QuotaWindow | null }[]
    ).filter((r): r is { name: string; w: QuotaWindow } => r.w !== null),
  );

  function estimate(w: QuotaWindow): string | null {
    if (w.hours_to_limit === null) return null;
    const h = w.hours_to_limit;
    const text = h >= 1 ? `${h.toFixed(1)} h` : `${Math.round(h * 60)} min`;
    return `Limit in about ${text} (estimate)`;
  }

  function label(s: SessionAttribution): string {
    if (s.session_name) return s.session_name;
    const dir = s.cwd?.split(/[\\/]/).filter(Boolean).pop();
    return dir ?? s.session_id.slice(0, 8);
  }

  const SURFACE: Record<string, string> = {
    desktop: "Desktop",
    cli: "CLI",
    print: "claude -p",
    unknown: "Surface unknown",
  };

  /** The row's second line: where it runs, its model, its folder; only what is known. */
  function about(s: SessionAttribution): string {
    const folder = s.session_name ? s.cwd?.split(/[\\/]/).filter(Boolean).pop() : null;
    return [SURFACE[s.surface], s.model_name, folder].filter(Boolean).join(" · ");
  }

  /** The row in full, for what its columns cut or a narrow drawer leaves out. */
  function tooltip(s: SessionAttribution): string {
    const cost = s.cost_usd !== null ? `Cost $${s.cost_usd.toFixed(2)}` : null;
    return [label(s), about(s), s.cwd, cost].filter(Boolean).join("\n");
  }

  /** What Follow sees, in one line. */
  const followLine = $derived(
    !follow.on
      ? "Off: the choice is yours alone."
      : follow.unavailable
        ? `Not available: ${follow.unavailable}`
        : !follow.active
          ? "Works while the glass is in Follow."
          : follow.saw?.session_id
            ? `On “${follow.saw.title}”.`
            : follow.saw
              ? `Sees “${follow.saw.title}”, which is not in the table.`
              : "Move the glass over a Code pane.",
  );

  function ago(ms: number): string {
    const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (s < 60) return `${s} s ago`;
    const m = Math.round(s / 60);
    return m < 60 ? `${m} min ago` : `${Math.round(m / 60)} h ago`;
  }
</script>

{#if failure}
  <div class="rg-empty" role="status">
    <h2>The sessions cannot be read</h2>
    <p>ReviewGlass's core is not answering: {failure}</p>
    <p>It is asked again every few seconds. If this stays, quit ReviewGlass and start it again.</p>
  </div>
{:else if !usage}
  <p class="note">Reading sessions…</p>
{:else}
  <!-- The shared account gauge. One figure for the whole account, borrowed from
       whichever CLI session reported it, and absent with a reason when none has. -->
  {#if windows.length > 0}
    <section class="quota" aria-label="Account quota">
      <div class="windows">
        {#each windows as { name, w } (name)}
          {@const level = severity(w.used_percentage)}
          {@const reset = untilReset(w, Date.now())}
          <div>
            <div class="head">
              <span>{name} window</span>
              <span class="figure {level}">
                {#if level}<Icon name="warn" />{/if}{pct(w.used_percentage)}
              </span>
            </div>
            <div class="bar" role="img" aria-label="{name} window at {pct(w.used_percentage)}">
              <div class="fill {level}" style="width: {Math.min(100, w.used_percentage)}%"></div>
            </div>
            <!-- Two lines, held whether or not both are known: an estimate that arrives
                 later moves nothing under it. -->
            <div class="sub">
              {#if w.stale}
                <div>Has reset since: this figure is not current.</div>
              {:else}
                {#if reset}<div>Resets in {reset}</div>{/if}
                {#if estimate(w)}<div title="If the use goes on at the current rate">{estimate(w)}</div>{/if}
              {/if}
            </div>
          </div>
        {/each}
      </div>
      <p class="note">
        One figure for the whole account, the same in every session{usage.quota.source_session
          ? "; reported by one CLI session."
          : "."}
      </p>
    </section>
  {:else if usage.quota.absence && wired === false && !reporting}
    <!-- No session can feed the gauge until the status line is set up (adr.rg.038). -->
    <div class="rg-empty">
      <h2>No quota to show: ReviewGlass's status line is not set up in Claude Code</h2>
      <p>
        The 5-hour and 7-day figures come from the status line of a terminal
        <code>claude</code> session. Connect it under <strong>Settings › Claude Code</strong>,
        then start <code>claude</code> in a terminal.
      </p>
      <button class="rg-button primary" onclick={openSettings}>Open Settings</button>
    </div>
  {:else if usage.quota.absence === "no-cli-session"}
    <!-- Actionable: statusLine does not run in the Desktop Code tab (adr.rg.003),
         so the account quota only reaches ReviewGlass through a terminal session. -->
    <div class="rg-empty">
      <h2>No quota to show: no CLI session is running</h2>
      <p>
        Desktop tabs do not report the 5-hour and 7-day figures; a terminal session does.
        Run <code>claude</code> in any terminal and send it a message: the gauge appears here
        after its first answer, for the whole account, and stays until that session has
        been quiet for ten minutes.
        {#if printing}A <code>claude -p</code> run does not count: it has no status line.{/if}
      </p>
    </div>
  {:else if usage.quota.absence === "not-reported-yet" && !reporting}
    <div class="rg-empty">
      <h2>No quota to show: the running CLI session has not reached ReviewGlass</h2>
      <p>
        It does after its next answer. If it was already running when ReviewGlass was
        connected, restart it: a session keeps the status line it started with.
      </p>
    </div>
  {:else if usage.quota.absence === "not-reported-yet"}
    <div class="rg-empty">
      <h2>No quota to show yet</h2>
      <p>
        A CLI session is running but has not reported a quota. It comes with the session's
        first answer, and only on a Claude Pro or Max account.
      </p>
    </div>
  {/if}

  {#if usage.sessions.length === 0}
    <div class="rg-empty">
      <h2>No live sessions</h2>
      <p>One appears here as soon as you send a message in Claude Code.</p>
    </div>
  {:else}
    <!-- A row is one large button: all sessions or one, and the Diff tab shows the edits
         of the choice. The columns are fixed, so no title and no figure moves another;
         every row has two lines whatever is known of it. -->
    <table>
      <thead>
        <tr>
          <th>Session</th>
          <th class="num context">Context</th>
          <th class="num cost">Cost</th>
          <th class="num share">Share</th>
          <th class="num seen">Seen</th>
        </tr>
      </thead>
      <tbody>
        <tr class:chosen={selection.session === null}>
          <td>
            <label class="pick">
              <input
                class="rg-check"
                type="radio"
                name="session-pick"
                value=""
                checked={selection.session === null}
                onchange={() => choose(null)}
              />
              <span class="label">All sessions</span>
            </label>
          </td>
          <td></td>
          <td class="cost"></td>
          <td></td>
          <td></td>
        </tr>
        {#each usage.sessions as s (s.session_id)}
          <tr class:chosen={selection.session === s.session_id}>
            <td>
              <label class="pick" title={tooltip(s)}>
                <input
                  class="rg-check"
                  type="radio"
                  name="session-pick"
                  value={s.session_id}
                  checked={selection.session === s.session_id}
                  onchange={() => choose(s.session_id, label(s))}
                />
                <span class="words">
                  <span class="label">{label(s)}</span>
                  <span class="dim">{about(s)}</span>
                </span>
              </label>
            </td>
            <!-- Every cell below is blank when its figure is absent. Never a zero. -->
            <td class="num">{s.context_used_pct !== null ? pct(s.context_used_pct) : ""}</td>
            <td class="num cost">{s.cost_usd !== null ? `$${s.cost_usd.toFixed(2)}` : ""}</td>
            <td class="num">
              {#if s.share_pct !== null}
                {pct(s.share_pct)}<span class="dim">of {s.basis === "cost" ? "cost" : "tokens"}</span>
              {/if}
            </td>
            <td class="num dim">{ago(s.observed_at_ms)}</td>
          </tr>
        {/each}
      </tbody>
    </table>

    <!-- One line whatever is chosen, so a choice made by Follow moves nothing under it. -->
    <div class="note choice">
      {#if selection.session === null}
        <span>The Diff tab shows every session's edits.</span>
      {:else if chosenUnlisted}
        <span title={selection.name}>Chosen, but not in the table now: <strong>{selection.name}</strong></span>
        <button class="rg-link" onclick={() => choose(null)}>Show all sessions</button>
      {:else}
        <span title={selection.name}
          >The Diff tab shows one session's edits{selection.by === "follow" ? ", chosen by Follow" : ""}:
          <strong>{selection.name}</strong></span
        >
      {/if}
    </div>

    <!-- Follow chooses the session: a visible switch, and a line saying what it sees. -->
    <label class="rg-choice">
      <input type="checkbox" checked={follow.on} onchange={(e) => void setFollow(e.currentTarget.checked)} />
      <span class="words">
        <span>Follow chooses the session under the glass</span>
        <span class="dim" title={followLine}>{followLine}</span>
      </span>
    </label>

    <p class="note">
      Share compares the sessions with each other; it is not a share of the quota.
      {#if usage.mixed_basis}
        Some shares are of cost and some of tokens: compare only those that say the same.
      {/if}
      {#if usage.sessions.some((s) => s.share_pct === null)}
        A session with no share has no cost to compare: only an interactive terminal
        session reports one.
      {/if}
    </p>
    {#if usage.sessions.some((s) => s.surface === "print")}
      <p class="note">
        <code>claude -p</code> is a single run that answers and ends. It has no status line,
        so its model, context and cost are not known and it cannot feed the quota gauge; the
        files it edits are on the Diff tab.
      </p>
    {/if}
  {/if}

  {#if usage.unreadable > 0}
    <p class="note warn">
      <Icon name="warn" />
      {usage.unreadable} session {usage.unreadable === 1 ? "record" : "records"} could not be
      read on this pass and {usage.unreadable === 1 ? "is" : "are"} missing from the table.
    </p>
  {/if}
{/if}

<style>
  .quota {
    margin-bottom: var(--s4);
  }
  .windows {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: var(--s2) 24px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .figure {
    display: inline-flex;
    align-items: center;
    gap: var(--s1);
    font-size: var(--text-figure);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .figure.warn {
    color: var(--warn);
  }
  .figure.bad {
    color: var(--bad);
  }
  .bar {
    height: 8px;
    margin: var(--s1) 0;
    border-radius: 4px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--accent);
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.bad {
    background: var(--bad);
  }
  .sub {
    min-height: 2lh;
    color: var(--muted);
  }

  table {
    width: 100%;
    table-layout: fixed;
    border-collapse: collapse;
  }
  .context {
    width: 60px;
  }
  .cost {
    width: 62px;
  }
  .share {
    width: 74px;
  }
  .seen {
    width: 82px;
  }
  /* A narrow drawer (display scaling) keeps the title readable: the cost goes to the
     row's tooltip. */
  @container (max-width: 480px) {
    .cost {
      display: none;
    }
    .context {
      width: 52px;
    }
    .share {
      width: 66px;
    }
    .seen {
      width: 74px;
    }
  }
  th,
  td {
    padding: 6px 4px;
    text-align: left;
    vertical-align: top;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
  }
  th {
    font-weight: 400;
    color: var(--muted);
  }
  td.num,
  th.num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  td .dim {
    display: block;
  }
  tbody tr {
    position: relative;
  }
  tbody tr:hover {
    background: var(--hover);
  }
  tbody tr.chosen {
    background: var(--raised);
  }
  .pick {
    display: flex;
    gap: var(--s2);
    min-height: 24px;
    cursor: pointer;
  }
  /* The label covers its whole row. */
  .pick::after {
    content: "";
    position: absolute;
    inset: 0;
  }
  .words {
    flex: 1 1 0;
    min-width: 0;
  }
  .words > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .label {
    font-weight: 600;
  }
  tr.chosen .label {
    color: var(--accent);
  }
  .dim {
    color: var(--muted);
  }
  .note {
    max-width: 72ch;
    margin: var(--s2) 0;
    color: var(--muted);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-height: 24px;
  }
  .choice span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .choice button {
    flex: none;
  }
  .note strong {
    color: var(--fg);
  }
  .note.warn {
    display: flex;
    gap: var(--s2);
    color: var(--warn);
  }
  .note code {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--line);
  }
</style>
