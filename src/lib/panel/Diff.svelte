<script lang="ts">
  // The Diff tab (P4): what the agent changed, as git sees it, within a second of the
  // edit. A list of the files touched since ReviewGlass started, newest first, and the
  // selected file's diff rendered by diff2html (an existing renderer, spec 6.2). Every
  // empty state names its reason: no hook, no edit yet, a file git cannot show.
  //
  // P4b: the whole file, read-only, around a change. Opened from the header's toggle
  // or from a hunk's header, it shows the working copy with the last diff's added
  // lines tinted and a cut mark where lines were removed; ‹ › walk the changes. The
  // hunk view stays the default: picking another file returns to it.
  //
  // The latest edit in a colour of its own (the owner's wish, 23.9.2026): the lines the
  // latest edit brought carry ReviewGlass's highlighter in every view, older uncommitted
  // work stays diff-green, and a legend says which is which. "New" shows the new code
  // alone. A mark on ReviewGlass's own view; the files are only read.
  //
  // With no file clicked, the Hunks view follows the newest edit. File and New pin the
  // file they opened, so an edit elsewhere does not take the view away.
  //
  // By session (adr.rg.024): the list is grouped by the session that made the edits, as
  // the desktop app's "Edited N files" card is, each file named first and its project
  // and folder under it. An agent's own working files — its scratchpad, its memory —
  // sit in a group of their own at the end, closed until opened.
  //
  // A chosen session with no edit in the hook's hour - one that waits on a timer, or
  // whose edits are older - shows its project's uncommitted changes from git instead,
  // and says so (adr.rg.031). Read again every few seconds while shown.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { html as diffHtml } from "diff2html";
  import { ColorSchemeType } from "diff2html/lib-esm/types";
  import "diff2html/bundles/css/diff2html.min.css";
  import type {
    Baseline,
    DiffSession,
    DiffTab,
    DiffView,
    ExplainOutcome,
    ExplainPreview,
    FileView,
    WorktreeTab,
  } from "./types";
  import { selection, choose } from "./selection.svelte";
  import { explain, explainReady, loadExplain } from "./explain.svelte";

  let tab = $state<DiffTab | null>(null);
  let selected = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let now = $state(Date.now());

  /** "hunks" (the default), "file" (P4b) or "new" (the new code alone). */
  let mode = $state<"hunks" | "file" | "new">("hunks");
  let file = $state<FileView | null>(null);
  let fileFailure = $state<string | null>(null);
  /** Which of the file's changes the view last went to (0-based), for ‹ ›. */
  let at = $state(0);
  let viewEl = $state<HTMLElement | null>(null);

  /** The edits on show: every session's, or the chosen session's alone. */
  const edits = $derived<DiffView[]>(
    tab
      ? tab.views.filter((v) => selection.session === null || v.session_id === selection.session)
      : [],
  );
  /** The chosen session's project's uncommitted changes, when it has no edit listed. */
  let worktree = $state<WorktreeTab | null>(null);
  const WORKTREE_EVERY_MS = 10_000;
  const wantWorktree = $derived(selection.session !== null && tab !== null && edits.length === 0);
  const useWorktree = $derived(wantWorktree && worktree !== null && worktree.session_id === selection.session);
  /** The views on show: the edits, or the uncommitted changes in their place. */
  const shown = $derived<DiffView[]>(useWorktree && worktree ? worktree.views : edits);
  /** The session whose changes are being read: a slow read is not asked for again. */
  let reading: string | null = null;
  async function loadWorktree() {
    const id = selection.session;
    if (id === null || reading === id) return;
    reading = id;
    try {
      const w = await invoke<WorktreeTab>("panel_worktree", { sessionId: id });
      if (selection.session === id) worktree = w;
    } catch {
      worktree = null;
    } finally {
      if (reading === id) reading = null;
    }
  }
  $effect(() => {
    if (!wantWorktree) return;
    void selection.session; // a new choice reads again at once
    void loadWorktree();
    const t = setInterval(() => void loadWorktree(), WORKTREE_EVERY_MS);
    return () => clearInterval(t);
  });
  // With nothing picked, the newest project file: an agent's scratch file never takes
  // the view by itself.
  const current = $derived<DiffView | null>(
    shown.find((v) => v.path === selected) ?? shown.find((v) => !v.aside) ?? shown[0] ?? null,
  );

  /** One group of the list: a session's project files, or every agent's own files. */
  type Group = { key: string; session: DiffSession | null; views: DiffView[] };
  const ASIDE = "\u0000aside";
  const groups = $derived.by<Group[]>(() => {
    if (!tab) return [];
    if (useWorktree) {
      const id = selection.session ?? "";
      return [{ key: id, session: { id, name: selection.name, live: false }, views: shown.filter((v) => !v.aside) }];
    }
    const bySession = new Map<string, Group>();
    for (const s of tab.sessions) bySession.set(s.id ?? "", { key: s.id ?? "", session: s, views: [] });
    const aside: Group = { key: ASIDE, session: null, views: [] };
    for (const v of shown) {
      if (v.aside) aside.views.push(v);
      else bySession.get(v.session_id ?? "")?.views.push(v);
    }
    return [...[...bySession.values()].filter((g) => g.views.length > 0), aside].filter((g) => g.views.length > 0);
  });

  /** Groups closed by hand; the set-aside group starts closed. Not persisted. */
  let closed = $state<Record<string, boolean>>({});
  const isClosed = (key: string) => closed[key] ?? key === ASIDE;
  function toggle(key: string) {
    closed[key] = !isClosed(key);
  }

  function groupName(g: Group) {
    if (g.key === ASIDE) return "Agents' own files";
    const s = g.session;
    if (s?.name) return s.name;
    return s?.id ? `Session ${s.id.slice(0, 8)}` : "Session not named by the hook";
  }

  function groupTitle(g: Group) {
    if (g.key === ASIDE)
      return "Scratchpads and ~/.claude: files agents write for themselves (notes, memory, helper scripts), not the project's";
    if (g.session && !g.session.live) return "This session is no longer running";
    return "The files this session changed, newest first";
  }

  /** The file's own name: the last part of its path. */
  const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
  const rendered = $derived(
    current?.unified
      ? diffHtml(current.unified, {
          drawFileList: false,
          matching: "lines",
          outputFormat: "line-by-line",
          // The table follows the theme: in the dark theme diff2html's light scheme gave
          // its rows no text colour, so the drawer's light text fell on light rows.
          colorScheme: ColorSchemeType.AUTO,
        })
      : "",
  );

  /** The file's lines; a trailing newline is not an extra empty line. */
  const lines = $derived.by(() => {
    if (!file?.text) return [] as string[];
    const ls = file.text.split(/\r?\n/);
    if (ls.length > 0 && ls[ls.length - 1] === "") ls.pop();
    return ls;
  });
  const added = $derived(new Set(file?.added ?? []));
  const cuts = $derived(new Set(file?.removed_before ?? []));
  /** The lines the latest edit brought: from the file when one is open, else the diff. */
  const fresh = $derived(new Set(mode !== "hunks" && file ? file.fresh : (current?.fresh ?? [])));
  const freshFirst = $derived(
    !(mode !== "hunks" && file ? file.fresh_from_previous : (current?.fresh_from_previous ?? true)),
  );
  /** Added lines that are not the latest edit's: older, uncommitted work. */
  const older = $derived(
    mode !== "hunks" && file
      ? file.added.filter((l) => !fresh.has(l)).length
      : Math.max(0, (current?.added ?? 0) - (current?.fresh.length ?? 0)),
  );

  /** Removed lines in the hunks, as git counted them. */
  const removedLines = $derived(mode === "hunks" ? (current?.removed ?? 0) : 0);
  /** diff2html marks the changed part of a modified line with <del>/<ins> inside the row. */
  const wordMarks = $derived(mode === "hunks" && /<(del|ins)>/.test(rendered));

  /** The new code alone: runs of consecutive fresh lines, each with its first line. */
  const blocks = $derived.by(() => {
    const out: { start: number; lines: string[] }[] = [];
    for (const n of [...fresh].sort((a, b) => a - b)) {
      if (n < 1 || n > lines.length) continue;
      const last = out[out.length - 1];
      if (last && last.start + last.lines.length === n) last.lines.push(lines[n - 1]);
      else out.push({ start: n, lines: [lines[n - 1]] });
    }
    return out;
  });

  async function refresh() {
    try {
      tab = await invoke<DiffTab>("panel_diffs");
      failure = null;
    } catch (e) {
      failure = e instanceof Error ? e.message : String(e);
    }
  }

  /** Another file from the list: its hunks, the default view. */
  function pick(path: string) {
    if (path !== selected) closeExplanation();
    selected = path;
    mode = "hunks";
    file = null;
  }

  // ---- Novice mode (P6): one hunk explained, on its button ---------------------------

  type Ex =
    | { state: "idle" }
    | { state: "running"; index: number; hunk: string; label: string }
    | { state: "confirm"; index: number; hunk: string; label: string; preview: ExplainPreview }
    | { state: "done"; hunk: string; label: string; text: string; truncated: boolean }
    | { state: "refused"; hunk: string; label: string; reason: string }
    | { state: "failed"; hunk: string; label: string; message: string };
  let ex = $state<Ex>({ state: "idle" });
  /** The path the explanation is about, so it goes with the file it belongs to. */
  let exPath = $state<string | null>(null);

  async function explainHunk(index: number, hunk: string, confirmed = false) {
    if (!current) return;
    exPath = current.path;
    ex = { state: "running", index, hunk, label: explain.view?.label ?? "" };
    let o: ExplainOutcome;
    try {
      o = await invoke<ExplainOutcome>("explain_run", {
        path: current.path,
        hunk: index,
        locale: navigator.language,
        confirmed,
      });
    } catch (e) {
      ex = { state: "failed", hunk, label: explain.view?.label ?? "", message: e instanceof Error ? e.message : String(e) };
      return;
    }
    switch (o.kind) {
      case "done":
        ex = { state: "done", hunk: o.hunk, label: o.label, text: o.text, truncated: o.truncated };
        break;
      case "refused":
        ex = { state: "refused", hunk: o.hunk, label: o.label, reason: o.reason };
        break;
      case "failed":
        ex = { state: "failed", hunk: o.hunk, label: o.label, message: o.message };
        break;
      case "confirm":
        ex = { state: "confirm", index, hunk: o.hunk, label: o.label, preview: o.preview };
        break;
      case "cancelled":
        // Cancelled by the user, or replaced by a newer request that set its own state.
        if (ex.state === "running" && ex.index === index) ex = { state: "idle" };
        break;
    }
    if (o.kind === "confirm" || o.kind === "done") void loadExplain();
  }

  function cancelExplanation() {
    void invoke("explain_cancel");
    ex = { state: "idle" };
  }

  function closeExplanation() {
    if (ex.state === "running") void invoke("explain_cancel");
    ex = { state: "idle" };
  }

  /** Read the working copy of the selected file. Nothing is written. */
  async function loadFile(): Promise<FileView | null> {
    if (!current) return null;
    try {
      const f = await invoke<FileView>("panel_file_view", { path: current.path });
      fileFailure = null;
      file = f;
      return f;
    } catch (e) {
      fileFailure = e instanceof Error ? e.message : String(e);
      return null;
    }
  }

  async function goTo(line: number) {
    await tick();
    viewEl?.querySelector(`[data-line="${line}"]`)?.scrollIntoView({ block: "center" });
  }

  /** Open the whole file at `line`, or at its first change. The file is pinned. */
  async function openFile(line?: number) {
    if (current) selected = current.path;
    const f = await loadFile();
    mode = "file";
    if (!f) return;
    let idx = 0;
    if (line != null) {
      f.hunks.forEach((h, k) => {
        if (h.start <= line) idx = k;
      });
    }
    at = idx;
    await goTo(line ?? f.hunks[0]?.start ?? 1);
  }

  /** The new code alone, from the top. The file is pinned. */
  async function openNew() {
    if (current) selected = current.path;
    await loadFile();
    mode = "new";
    await tick();
    viewEl?.scrollTo({ top: 0 });
  }

  function step(d: number) {
    if (!file || file.hunks.length === 0) return;
    at = (at + d + file.hunks.length) % file.hunks.length;
    void goTo(file.hunks[at].start);
  }

  /** The list changed: re-read an open file (it is pinned), or fall back to the hunks
   *  if it has left the list or the session filter. */
  async function onUpdate() {
    await refresh();
    if (mode === "hunks") return;
    if (current && file && current.path === file.path) await loadFile();
    else {
      mode = "hunks";
      file = null;
    }
  }

  // Another session chosen - a pane clicked in the glass, or a pick by hand - is a new
  // view: the file picked in the last one, and its whole-file or New view, go with it, so
  // the newest edit of the session now shown comes up by itself (the owner, 12.11.2026:
  // a lock on another pane left the previous project's file on show).
  let lastSession: string | null | undefined = undefined;
  $effect(() => {
    const now = selection.session;
    if (lastSession !== undefined && now !== lastSession) {
      closeExplanation();
      selected = null;
      mode = "hunks";
      file = null;
      viewEl?.scrollTo({ top: 0 });
    }
    lastSession = now;
  });

  $effect(() => {
    // Each hunk header in diff2html's rendering opens the whole file at that hunk:
    // by click, or by Enter/Space once tabbed to. The rows are diff2html's, so they
    // are wired here, after the render, and unwired before the next one. `mode` is
    // read so the wiring repeats when the hunks come back after the file view.
    if (mode !== "hunks" || !rendered || !viewEl) return;
    const undo: (() => void)[] = [];
    // diff2html marks the header's cells `d2h-info` (the line-number cell empty, the
    // other holding the `@@` text); the row is the control.
    const rows = new Set<HTMLElement>();
    viewEl.querySelectorAll("td.d2h-info").forEach((cell) => {
      const row = cell.closest("tr");
      if (row) rows.add(row as HTMLElement);
    });
    rows.forEach((row) => {
      const m = /\+(\d+)/.exec(row.textContent ?? "");
      if (!m) return;
      const line = Number(m[1]);
      const open = () => void openFile(line);
      const key = (e: KeyboardEvent) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          open();
        }
      };
      row.title = "Open the whole file here";
      row.setAttribute("role", "button");
      row.tabIndex = 0;
      row.addEventListener("click", open);
      row.addEventListener("keydown", key);
      undo.push(() => {
        row.removeEventListener("click", open);
        row.removeEventListener("keydown", key);
      });
    });
    return () => undo.forEach((u) => u());
  });

  $effect(() => {
    // An Explain button on each hunk's header, when a backend is chosen and complete and
    // the file is not denied (spec 6.3: the button is absent until a backend is chosen).
    // Its click and keys stop at the button, so they never also open the file.
    const ready = explainReady();
    if (mode !== "hunks" || !rendered || !viewEl || !ready || !current || current.status === "denied") return;
    const made: HTMLElement[] = [];
    const rows = new Set<HTMLElement>();
    viewEl.querySelectorAll("td.d2h-info:not(.d2h-code-linenumber)").forEach((cell) => {
      const row = cell.closest("tr");
      if (row) rows.add(row as HTMLElement);
    });
    [...rows].forEach((row, index) => {
      const cell = row.querySelector("td.d2h-info:not(.d2h-code-linenumber)");
      const header = row.textContent?.trim() ?? "";
      if (!cell) return;
      const b = document.createElement("button");
      b.className = "rg-explain";
      b.type = "button";
      b.textContent = "Explain";
      b.title = `Explain this change in plain words — via ${explain.view?.label ?? "the chosen backend"}`;
      b.addEventListener("click", (e) => {
        e.stopPropagation();
        void explainHunk(index, header);
      });
      b.addEventListener("keydown", (e) => e.stopPropagation());
      cell.appendChild(b);
      made.push(b);
    });
    return () => made.forEach((b) => b.remove());
  });

  $effect(() => {
    // The latest edit's lines in the rendered hunks: diff2html's added rows whose
    // new-side number is fresh carry ReviewGlass's highlighter. Cleared first, so a
    // change of the fresh set alone repaints too.
    const set = fresh;
    if (mode !== "hunks" || !rendered || !viewEl) return;
    viewEl.querySelectorAll("tr.rg-fresh").forEach((r) => r.classList.remove("rg-fresh"));
    viewEl.querySelectorAll("td.d2h-code-linenumber.d2h-ins").forEach((cell) => {
      const n = Number(cell.querySelector(".line-num2")?.textContent?.trim());
      if (n && set.has(n)) cell.closest("tr")?.classList.add("rg-fresh");
    });
  });

  function ago(ms: number) {
    const s = Math.max(0, Math.round((now - ms) / 1000));
    if (s < 5) return "just now";
    if (s < 60) return `${s} s ago`;
    const m = Math.round(s / 60);
    if (m < 60) return `${m} min ago`;
    return `${Math.round(m / 60)} h ago`;
  }

  /** The one-word status for the list, and the reason for the detail. */
  function label(v: DiffView) {
    const counts = `+${v.added ?? 0} −${v.removed ?? 0}`;
    switch (v.status) {
      case "changed":
        return counts;
      case "untracked":
        if (v.baseline === "last-edit") return v.unified ? counts : "unchanged";
        return `new, +${v.added ?? 0}`;
      case "unchanged":
        return "unchanged";
      case "not-in-repo":
        if (v.baseline === "last-edit") return v.unified ? counts : "unchanged";
        return v.unified ? `outside git, +${v.added ?? 0}` : "not in a repository";
      case "denied":
        return "not shown";
      case "missing":
        return "gone";
      case "too-large":
        return "too large";
      case "binary":
        return "binary";
      case "git-failed":
        return "git failed";
    }
  }

  /** What the marks are measured against, for the header. */
  function since(b: Baseline) {
    switch (b) {
      case "head":
        return "since the last commit";
      case "last-edit":
        return "since the previous edit";
      case "whole-file":
        return "the whole file, new";
    }
  }

  onMount(() => {
    void refresh();
    void loadExplain();
    const tick = setInterval(() => (now = Date.now()), 5000);
    // The tab may be left before the listener is in place: it is taken down then too.
    const listening = listen("diff:update", () => void onUpdate());
    return () => {
      clearInterval(tick);
      void listening.then((u) => u());
    };
  });
</script>

{#if failure}
  <p class="state bad">The core is not answering: {failure}</p>
{:else if !tab}
  <p class="state">Reading…</p>
{:else if !tab.hook_installed}
  <p class="state">
    The hook collector has not run yet. Live diff needs <code>reviewglass-hook.exe</code>
    configured as a <code>PostToolUse</code> hook in <code>~/.claude/settings.json</code>;
    until then no edit reaches this tab.
  </p>
{:else if wantWorktree && !useWorktree}
  <p class="state">
    No edit from <strong>{selection.name}</strong> in the last hour; reading its project's
    uncommitted changes…
  </p>
{:else if useWorktree && worktree && shown.length === 0}
  <p class="state">
    No edit from <strong>{selection.name}</strong> in the last hour{worktree.reason
      ? `, and ${worktree.reason}.`
      : ", and its project has no uncommitted changes."}
    {#if worktree.root}<br /><code>{worktree.root}</code>{/if}
    <button class="link" onclick={() => choose(null)}>Show all sessions</button>
  </p>
{:else if tab.views.length === 0 && !useWorktree}
  <p class="state">
    No edit yet. When Claude Code edits a file, its diff appears here within a second — in
    Desktop and CLI sessions alike. Edits from the hour before ReviewGlass started are
    picked up too.
  </p>
{:else if shown.length === 0}
  <p class="state">
    No edit from <strong>{selection.name}</strong> in this list; the other sessions have
    {tab.views.length}.
    <button class="link" onclick={() => choose(null)}>Show all sessions</button>
  </p>
{:else}
  {#if useWorktree && worktree}
    <p class="filter" title="The session made no edit in the hour the hook keeps; these are its project's changes since the last commit, not its latest edit's">
      No edit from <strong>{selection.name}</strong> in the last hour — its project's uncommitted
      changes ({shown.length}{worktree.more ? ` of ${shown.length + worktree.more}` : ""}){#if worktree.root}
        in <code>{worktree.root}</code>{/if}
      <button class="link" onclick={() => choose(null)}>show all sessions</button>
    </p>
  {:else if selection.session !== null}
    <p class="filter">
      Only <strong>{selection.name}</strong>{selection.by === "follow" ? ", chosen by Follow," : ""} ({shown.length} of {tab.views.length})
      <button class="link" onclick={() => choose(null)}>show all sessions</button>
    </p>
  {/if}
  <div class="diff" class:filtered={selection.session !== null}>
    <ul class="files" aria-label="Files the agents changed, by session, newest first">
      {#each groups as g (g.key)}
        <li class="group" class:ended={g.session !== null && !g.session.live}>
          <button
            class="ghead"
            aria-expanded={!isClosed(g.key)}
            onclick={() => toggle(g.key)}
            title={groupTitle(g)}
          >
            <span class="caret" aria-hidden="true">{isClosed(g.key) ? "▸" : "▾"}</span>
            <span class="gname">{groupName(g)}</span>
            <span class="gcount">{g.views.length}</span>
          </button>
          {#if !isClosed(g.key)}
            <ul>
              {#each g.views as v (v.path)}
                <li>
                  <button
                    class="file"
                    class:active={current?.path === v.path}
                    onclick={() => pick(v.path)}
                    title={v.path}
                  >
                    <span class="fname">{baseName(v.display_path)}</span>
                    {#if v.place}
                      <span class="place">{v.place}</span>
                    {/if}
                    <span class="meta">
                      <span class="stat" class:muted={!v.unified}>{label(v)}</span>
                      <span class="when">{v.tool ?? "edit"} · {ago(v.at_ms)}</span>
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
    <section class="view" bind:this={viewEl}>
      {#if current}
        <header>
          <span class="path" title={current.path}>{current.display_path}</span>
          {#if mode !== "hunks"}
            <span class="root">working copy · read-only</span>
          {:else if current.repo_root}
            <span class="root" title={current.repo_root}>{current.repo_root}</span>
          {/if}
          {#if current.baseline && mode !== "new" && (mode === "file" ? file?.hunks.length : current.unified)}
            <span class="root">{since(current.baseline)}</span>
          {/if}
          <span class="controls">
            {#if mode === "file" && file && file.hunks.length > 0}
              <span class="nav">
                <button onclick={() => step(-1)} title="Previous change" aria-label="Previous change">‹</button>
                <span class="count">{at + 1}/{file.hunks.length}</span>
                <button onclick={() => step(1)} title="Next change" aria-label="Next change">›</button>
              </span>
            {/if}
            <span class="toggle" role="group" aria-label="Hunks, the whole file, or the new code alone">
              <button class:active={mode === "hunks"} aria-pressed={mode === "hunks"} onclick={() => (mode = "hunks")}>
                Hunks
              </button>
              <button
                class:active={mode === "file"}
                aria-pressed={mode === "file"}
                onclick={() => void openFile()}
                title="The whole file, read-only, at its first change"
              >
                File
              </button>
              <button
                class:active={mode === "new"}
                aria-pressed={mode === "new"}
                onclick={() => void openNew()}
                title="Only the new code: the lines the latest edit brought, as they stand now"
              >
                New
              </button>
            </span>
          </span>
        </header>
        {#if fresh.size > 0 || (mode !== "new" && older > 0) || removedLines > 0 || (mode === "file" && cuts.size > 0)}
          <!-- What the colours mean: one meaning per colour in every view (the owner's
               wish, 11.11.2026). Each sample is a row in miniature, with its sign, so
               the key does not rest on colour alone. The highlighter is ReviewGlass's
               own mark; the rest are the diff's. -->
          <p class="legend" aria-label="What the colours mean">
            {#if fresh.size > 0}
              <span
                class="key"
                title={freshFirst
                  ? "The first edit ReviewGlass saw of this file: every line it added"
                  : "The lines the latest edit brought, as they stand now"}
              >
                <span class="swatch fresh" aria-hidden="true">+</span>
                {freshFirst ? "first edit seen" : "latest edit"}
                <b>{fresh.size}</b>
              </span>
            {/if}
            {#if mode !== "new" && older > 0}
              <span class="key" title="Lines added by earlier edits, not yet committed">
                <span class="swatch older" aria-hidden="true">+</span>
                added earlier
                <b>{older}</b>
              </span>
            {/if}
            {#if removedLines > 0}
              <span class="key" title="Lines removed since the baseline; a changed line shows as removed above and added below">
                <span class="swatch removed" aria-hidden="true">−</span>
                removed
                <b>{removedLines}</b>
              </span>
            {/if}
            {#if mode === "file" && cuts.size > 0}
              <span class="key" title="A red line between two rows: lines were removed there">
                <span class="swatch cut" aria-hidden="true"></span>
                lines removed here
                <b>{cuts.size}</b>
              </span>
            {/if}
            {#if wordMarks}
              <span class="key" title="In a changed line, the darker shade marks the part that changed">
                <span class="swatch word" aria-hidden="true"><i>ab</i><i>ab</i></span>
                the part that changed
              </span>
            {/if}
            {#if mode === "new" && blocks.length > 1}
              <span class="key">⋯ unchanged lines between are hidden</span>
            {/if}
          </p>
        {/if}
        {#if ex.state !== "idle" && ex.state !== "confirm" && exPath === current.path}
          <!-- The explanation of one hunk, always with the backend it came through. -->
          <div class="explanation" class:bad={ex.state === "failed"} role="region" aria-label="Explanation">
            <div class="ex-head">
              <span class="ex-hunk">{ex.hunk}</span>
              <span class="ex-via">via {ex.label}</span>
              {#if ex.state === "running"}
                <button onclick={cancelExplanation}>Cancel</button>
              {:else}
                <button onclick={closeExplanation} aria-label="Close the explanation">✕</button>
              {/if}
            </div>
            {#if ex.state === "running"}
              <p class="ex-wait">Explaining…</p>
            {:else if ex.state === "done"}
              <div class="ex-text">{ex.text}</div>
              {#if ex.truncated}
                <p class="ex-note">The explanation hit its length limit and stops here.</p>
              {/if}
            {:else if ex.state === "refused"}
              <p class="ex-note">The model declined to explain this change: {ex.reason}</p>
            {:else if ex.state === "failed"}
              <p class="ex-note">{ex.message}</p>
            {/if}
          </div>
        {/if}
        {#if ex.state === "confirm" && exPath === current.path}
          <!-- The first remote request of this installation: nothing has been sent. -->
          <div class="disclosure" role="dialog" aria-modal="true" aria-label="What will leave this machine">
            <h3>This is exactly what will leave this machine</h3>
            <p class="help">
              The first explanation through {ex.label} is sent only after you have seen it. Only
              this hunk, its file's path and the declaration around it are sent. Your API key
              goes in a header and is not shown. After you send it, later explanations go without
              asking; Settings > Explain can show this again.
            </p>
            <p class="req"><b>{ex.preview.method}</b> {ex.preview.url}</p>
            <table class="hdrs">
              <tbody>
                {#each ex.preview.headers as [name, value] (name)}
                  <tr><td>{name}</td><td>{value}</td></tr>
                {/each}
              </tbody>
            </table>
            <pre class="body">{ex.preview.body}</pre>
            <div class="actions">
              <button class="send" onclick={() => ex.state === "confirm" && void explainHunk(ex.index, ex.hunk, true)}>
                Send it
              </button>
              <button onclick={closeExplanation}>Don't send</button>
            </div>
          </div>
        {/if}
        {#if mode !== "hunks"}
          {#if fileFailure}
            <p class="state bad">The core is not answering: {fileFailure}</p>
          {:else if !file}
            <p class="state">Reading…</p>
          {:else if file.status !== "shown" || file.text === null}
            <p class="state">{file.reason ?? "Nothing to show."}</p>
          {:else if mode === "new"}
            {#if blocks.length === 0}
              <p class="state">
                {file.fresh_from_previous
                  ? "The latest edit brought no new lines: it only removed some, or wrote the same text again."
                  : "Nothing new to show in this file."}
                <button class="link" onclick={() => void openFile()}>Open the whole file</button>
              </p>
            {:else}
              <div class="file new" role="document" aria-label="The new code alone, read-only">
                {#each blocks as b, k (b.start)}
                  {#if k > 0}
                    <div class="gap" aria-hidden="true">⋯ lines {blocks[k - 1].start + blocks[k - 1].lines.length}–{b.start - 1} unchanged</div>
                  {/if}
                  {#each b.lines as text, j (b.start + j)}
                    <div class="ln fresh" data-line={b.start + j}>
                      <span class="n">{b.start + j}</span><span class="t">{text}</span>
                    </div>
                  {/each}
                {/each}
              </div>
            {/if}
          {:else}
            <div class="file" role="document" aria-label="The whole file, read-only">
              {#each lines as text, i (i)}
                <div
                  class="ln"
                  class:added={added.has(i + 1)}
                  class:fresh={fresh.has(i + 1)}
                  class:cut={cuts.has(i + 1)}
                  class:target={file.hunks[at]?.start === i + 1}
                  data-line={i + 1}
                  title={cuts.has(i + 1) ? "Lines removed above this one" : undefined}
                >
                  <span class="n">{i + 1}</span><span class="t">{text}</span>
                </div>
              {/each}
              {#if cuts.has(lines.length + 1)}
                <div class="ln cut end" data-line={lines.length + 1} title="Lines removed at the end"></div>
              {/if}
            </div>
          {/if}
        {:else if current.unified}
          <div class="rendered">{@html rendered}</div>
        {:else}
          <p class="state">{current.reason ?? "Nothing to show."}</p>
        {/if}
      {/if}
    </section>
  </div>
  {#if tab.unreadable > 0}
    <p class="state">{tab.unreadable} event file(s) could not be read on the last pass.</p>
  {/if}
{/if}

<style>
  .state {
    color: var(--muted);
    max-width: 60ch;
  }
  .state code {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--line);
  }
  .bad {
    color: var(--bad);
  }
  /* The file list and the hunk side by side, each scrolling on its own inside the
     drawer's height. The list stops growing at 260 px, so a drawer dragged wider
     (adr.rg.021) gives the width to the code. */
  .diff {
    display: grid;
    grid-template-columns: minmax(170px, min(30%, 260px)) minmax(0, 1fr);
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
  .diff.filtered {
    height: calc(100% - 26px);
  }
  .filter {
    margin: 0 0 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
    text-decoration: underline;
  }
  .files,
  .files ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .files {
    border-right: 1px solid var(--line);
    overflow: auto;
    min-height: 0;
  }
  /* A session's header stays in sight while its files scroll under it. */
  .ghead {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: baseline;
    gap: 6px;
    width: 100%;
    text-align: left;
    padding: 5px 8px 4px 4px;
    border: 0;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .ghead:hover {
    background: var(--raised);
  }
  .caret {
    width: 1em;
    color: var(--muted);
  }
  .gname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gcount {
    color: var(--muted);
    font-weight: normal;
    font-variant-numeric: tabular-nums;
  }
  .group.ended .gname {
    color: var(--muted);
    font-weight: normal;
  }
  .files .file {
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: 100%;
    text-align: left;
    padding: 5px 8px;
    border: 0;
    border-left: 3px solid transparent;
    background: transparent;
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }
  .files .file:hover {
    background: var(--raised);
  }
  .files .file.active {
    border-left-color: var(--accent);
    background: var(--raised);
  }
  .files .fname {
    font-family: ui-monospace, Consolas, monospace;
    font-size: 12px;
    word-break: break-all;
  }
  .files .place {
    font-size: 11px;
    color: var(--muted);
    word-break: break-all;
  }
  .meta {
    display: flex;
    gap: 8px;
    font-size: 11px;
    color: var(--muted);
  }
  .stat {
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }
  .stat.muted {
    color: var(--muted);
  }
  .view {
    min-width: 0;
    overflow: auto;
    min-height: 0;
  }
  .view header {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 10px;
    align-items: center;
    margin-bottom: 8px;
    font-family: ui-monospace, Consolas, monospace;
    font-size: 12px;
    position: sticky;
    left: 0;
  }
  .view header .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
  .view .root {
    color: var(--muted);
    font-size: 11px;
  }
  .controls {
    margin-left: auto;
    display: inline-flex;
    gap: 8px;
    align-items: center;
    font-family: system-ui, sans-serif;
  }
  .toggle {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: 4px;
    overflow: hidden;
  }
  .toggle button,
  .nav button {
    border: 0;
    background: transparent;
    color: var(--fg);
    font: inherit;
    font-size: 11px;
    padding: 2px 8px;
    cursor: pointer;
  }
  .toggle button:hover,
  .nav button:hover {
    background: var(--raised);
  }
  .toggle button.active {
    background: var(--accent);
    color: #fff;
  }
  .nav {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .nav button {
    font-size: 14px;
    line-height: 1;
    padding: 1px 6px;
  }
  .rendered :global(.d2h-file-header) {
    display: none;
  }
  .rendered :global(.d2h-wrapper) {
    font-size: 12px;
  }
  /* The hunk header opens the whole file, so it is read: diff2html's dim grey on its
     blue ground was 2-3:1 in either theme, the drawer's muted grey is over 4.5:1. */
  .rendered :global(.d2h-info) {
    cursor: pointer;
    color: var(--muted);
  }
  .rendered :global(tr[role="button"]:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  /* diff2html's table follows the theme (colorScheme auto). In the dark theme its
     ground is the drawer's own, so the table does not sit on a darker slab. */
  .rendered {
    --d2h-dark-bg-color: var(--bg);
    /* One meaning per colour: yellow is ReviewGlass's mark for the latest edit, so
       diff2html's yellow for the two halves of a changed line gives way to its own
       removed red and added green. The changed part keeps its darker shade. */
    --d2h-change-del-color: var(--d2h-del-bg-color);
    --d2h-change-ins-color: var(--d2h-ins-bg-color);
    --d2h-dark-change-del-color: var(--d2h-dark-del-bg-color);
    --d2h-dark-change-ins-color: var(--d2h-dark-ins-bg-color);
  }
  /* ReviewGlass's highlighter on the latest edit's rows, in the theme's own colours,
     with a text colour of its own so no row inherits one meant for another ground. */
  .rendered :global(tr.rg-fresh td),
  .rendered :global(tr.rg-fresh td .d2h-code-line) {
    background-color: var(--fresh-bg) !important;
    color: var(--fresh-fg);
  }
  .rendered :global(tr.rg-fresh td .d2h-code-line ins) {
    background-color: var(--fresh-mark) !important;
    color: var(--fresh-fg);
  }
  .rendered :global(tr.rg-fresh td.d2h-code-linenumber) {
    box-shadow: inset 3px 0 0 var(--fresh-bar);
  }
  /* Novice mode: the Explain button on a hunk header, the explanation, the disclosure. */
  .rendered :global(button.rg-explain) {
    margin-left: 12px;
    padding: 1px 8px;
    border: 1px solid #9bb4e6;
    border-radius: 4px;
    background: #eef3fd;
    color: #1d4fb8;
    font: 11px system-ui, sans-serif;
    cursor: pointer;
    vertical-align: middle;
  }
  .rendered :global(button.rg-explain:hover) {
    background: #dce7fb;
  }
  .explanation {
    margin: 0 0 10px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--accent);
    border-radius: 6px;
    background: var(--raised);
    position: sticky;
    left: 0;
  }
  .explanation.bad {
    border-left-color: var(--bad);
  }
  .ex-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
    font-size: 11px;
    color: var(--muted);
  }
  .ex-hunk {
    font-family: ui-monospace, Consolas, monospace;
  }
  .ex-via {
    flex: 1;
  }
  .ex-head button {
    border: 1px solid var(--line);
    border-radius: 4px;
    background: transparent;
    color: var(--fg);
    font: inherit;
    padding: 1px 8px;
    cursor: pointer;
  }
  .ex-text {
    margin-top: 6px;
    white-space: pre-wrap;
    font: 13px/1.5 system-ui, sans-serif;
    max-width: 90ch;
  }
  .ex-wait,
  .ex-note {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--muted);
  }
  .explanation.bad .ex-note {
    color: var(--bad);
  }
  .disclosure {
    margin: 0 0 10px;
    padding: 10px 12px;
    border: 2px solid var(--warn);
    border-radius: 8px;
    background: var(--bg);
    position: sticky;
    left: 0;
  }
  .disclosure h3 {
    margin: 0 0 4px;
    font-size: 13px;
  }
  .disclosure .help {
    margin: 0 0 8px;
    font-size: 12px;
    color: var(--muted);
    max-width: 80ch;
  }
  .disclosure .req {
    margin: 0 0 4px;
    font: 12px ui-monospace, Consolas, monospace;
    word-break: break-all;
  }
  .disclosure .hdrs {
    border-collapse: collapse;
    font: 11px ui-monospace, Consolas, monospace;
    margin-bottom: 6px;
  }
  .disclosure .hdrs td {
    padding: 1px 10px 1px 0;
    vertical-align: top;
  }
  .disclosure .body {
    max-height: 220px;
    overflow: auto;
    margin: 0 0 8px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--raised);
    font: 11px/1.4 ui-monospace, Consolas, monospace;
    white-space: pre-wrap;
  }
  .disclosure .actions {
    display: flex;
    gap: 8px;
  }
  .disclosure button {
    padding: 3px 12px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: transparent;
    color: var(--fg);
    font: 12px system-ui, sans-serif;
    cursor: pointer;
  }
  .disclosure button.send {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 14px;
    margin: -2px 0 8px;
    font-size: 11px;
    color: var(--muted);
    position: sticky;
    left: 0;
  }
  .key {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .key b {
    font-weight: 600;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }
  /* Each sample is a row in miniature: its ground, its sign, in the rows' own colours
     in either theme. */
  .swatch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 18px;
    height: 14px;
    border-radius: 2px;
    font: 600 11px/1 ui-monospace, Consolas, monospace;
    color: var(--fg);
  }
  .swatch.older {
    background: var(--older-bg);
    box-shadow: inset 0 0 0 1px var(--older-line);
  }
  .swatch.fresh {
    background: var(--fresh-bg);
    color: var(--fresh-fg);
    box-shadow: inset 3px 0 0 var(--fresh-bar);
  }
  .swatch.removed {
    background: var(--removed-bg);
    box-shadow: inset 0 0 0 1px var(--removed-line);
  }
  .swatch.cut {
    height: 8px;
    border-top: 2px solid var(--cut);
    border-radius: 0;
  }
  .swatch.word {
    width: auto;
    gap: 1px;
    font-weight: 400;
  }
  .swatch.word i {
    padding: 0 2px;
    font-style: normal;
    border-radius: 2px;
    background: var(--removed-mark);
  }
  .swatch.word i + i {
    background: var(--added-mark);
  }
  /* The whole file: the working copy, one row per line, wide as its longest line so
     a tint spans the row when the view scrolls sideways. */
  .view {
    --fresh-bg: #fff1a8;
    --fresh-fg: #1b1b1b;
    --fresh-bar: #d9a400;
    /* diff2html's own colours, light and dark (--d2h-ins-bg-color and its dark twin,
       and so on), named here for the legend. */
    --older-bg: #dfd;
    --older-line: #b4e2b4;
    --removed-bg: #fee8e9;
    --removed-line: #e9aeae;
    --added-mark: #97f295;
    --removed-mark: #ffb6ba;
    /* The changed part of a line the latest edit brought: a stronger highlighter. */
    --fresh-mark: #ffd84d;
    --cut: #cf222e;
  }
  .file {
    width: max-content;
    min-width: 100%;
    font-family: ui-monospace, Consolas, monospace;
    font-size: 12px;
    line-height: 1.45;
  }
  @media (prefers-color-scheme: dark) {
    .view {
      --fresh-bg: #4d4110;
      --fresh-fg: #f2f2f2;
      --fresh-bar: #e0b400;
      --older-bg: rgba(46, 160, 67, 0.15);
      --older-line: rgba(46, 160, 67, 0.4);
      --removed-bg: rgba(248, 81, 73, 0.1);
      --removed-line: rgba(248, 81, 73, 0.4);
      --added-mark: rgba(46, 160, 67, 0.4);
      --removed-mark: rgba(248, 81, 73, 0.4);
      --fresh-mark: #7a6614;
      --cut: #ff8080;
    }
  }
  .file .ln.fresh {
    background: var(--fresh-bg);
    box-shadow: inset 3px 0 0 var(--fresh-bar);
  }
  .file.new .gap {
    padding: 4px 0 4px 4.5em;
    color: var(--muted);
    font-style: italic;
  }
  .ln {
    display: flex;
    white-space: pre;
  }
  .ln .n {
    flex: 0 0 3.5em;
    text-align: right;
    padding-right: 1em;
    color: var(--muted);
    user-select: none;
  }
  .ln.added {
    background: var(--older-bg);
  }
  .ln.cut {
    border-top: 2px solid var(--cut);
  }
  .ln.end {
    height: 0;
  }
  .ln.target .n {
    color: var(--accent);
    font-weight: 600;
  }
</style>
