<script lang="ts">
  // Glass window (rg.glass-window): frameless, transparent, always on top.
  //
  // The Rust engine hands over the source pixels at 1:1; this canvas draws them at the
  // chosen zoom. Polling is adaptive: ~30 fps while frames change, ~5 fps once a frozen
  // source has been static, so an idle glass costs almost nothing.
  //
  // Three modes. Follow: the window stays put and the source rides the cursor. Lens: the
  // window itself rides the cursor at its own smaller size. Frozen: a still — the
  // picture stops updating so a captured instruction survives the user switching to
  // another application underneath it; drag the still wherever it should live.
  //
  // The controls live in a title bar that is always there, like any other window's:
  // the first hands-on session found a bar that comes and goes more confusing than a
  // strip of chrome above the picture. In the lens the cursor is always at the window's
  // centre, so the title bar's buttons cannot be reached by mouse; there it shows what
  // the keys and the right button do instead. Every control also has a keyboard, wheel
  // or right-click equivalent.
  //
  // Pane lock and Fit (adr.rg.017): the engine detects the column under the cursor
  // from pixels. Locked, Follow tracks the cursor vertically only; Fit lets this
  // window's width follow the column at the current zoom, capped at the monitor. The
  // finder window frames the source rectangle on screen so a wrong guess is visible.
  //
  // The frame (adr.rg.026): inside the Claude app a click on a Code pane locks the
  // glass to it. The bar names the locked pane, offers the release, says when another
  // window covers the box (the glass holds), and over the app with nothing locked says
  // that a click would lock — the affordance with the mechanism.
  //
  // A pane locked from none centres the glass on the screen at Fit's width, so the
  // reading area is the whole pane, magnified (adr.rg.027 as amended 28.9.2026: a glass
  // the neighbouring pane's size read half a pane at 200 %, and the lens is the point).
  // A lock that moves between panes leaves the glass where it is; only Fit's width
  // follows. "Lock here" on the bar (adr.rg.030) keeps the glass where it is - no
  // centring, no drag or resize; Fit's width grows and shrinks around the centre it
  // was locked at - until the open lock beside it is pressed, and across restarts: a lock is lost and found again
  // whenever the glass is hidden, in Still, or Claude redraws the pane, so the
  // centring came at what looked like random moments, and the owner asked for a
  // control of their own rather than a rule.
  //
  // A tab hangs below the glass's bottom-right corner, outside it, with a move
  // handle and a hide button, so the glass is moved or put away without the pointer
  // crossing the picture. The window is that much taller and the core cuts it to the
  // glass and the tab. The arrow keys move the lock to the neighbouring pane.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
  import Icon from "$lib/Icon.svelte";
  import { press } from "$lib/press";

  type GlassState = {
    visible: boolean;
    zoom: number;
    frozen: boolean;
    lens: boolean;
    halo: boolean;
    ui_scale: number;
    pane_lock: boolean;
    pane_fit: boolean;
    pinned: boolean;
    see_through: boolean;
    see_through_pct: number;
    fit_max_pct: number;
    pane_width: number | null;
    build: string;
    hotkey_toggle: string;
    follow_log: boolean;
    follow_log_path: string | null;
    follow_log_since: number | null;
    follow_log_lines: number;
    config: "loaded" | "fresh" | "reset-corrupt";
  };

  const win = getCurrentWindow();
  const HEADER = 16;
  const ACTIVE_MS = 1000 / 30;
  const IDLE_MS = 1000 / 5;
  const IDLE_AFTER = 20; // unchanged polls before dropping to the idle rate
  const HIDDEN_MS = 1000; // the poll while the glass is hidden
  const ZOOM_MIN = 1.5;
  const ZOOM_MAX = 4.0;
  const ZOOM_STEP = 0.25;
  const SIZE_STEP = 1.25; // one press grows or shrinks the window by a quarter
  const FIT_MIN_WIDTH = 480; // narrower than this the bar itself would not fit
  const FIT_MARGIN = 40; // kept free at the monitor's edges when fitting
  const FIT_SLACK = 16; // a pane that changed by less does not move the window
  const FIT_SHRINK_AFTER = 2000; // ms a narrower reading must hold before the glass narrows
  const FIT_WIDE_COLUMN = 0.5; // a column wider than this share of the screen is suspect (a toolbar band read as one column) …
  const FIT_WIDEN_WAIT = 3000; // … and widening to it waits this long: longer than the lock holds a lost column (2 s), so a reading that only persisted through a hold never widens the glass
  const BORDER_CSS = 3; // the glass's border, per side, in CSS px
  const TAB_CSS = 30; // the tab below the glass's corner, CSS px at bar size 100 %

  let canvas: HTMLCanvasElement;
  let pictureEl = $state<HTMLElement | null>(null);
  let tabEl = $state<HTMLElement | null>(null);
  let zoom = $state(2); // in effect
  let userZoom = $state(2); // the setting; the fit may show less, never more
  const zoomDerived = $derived(Math.abs(zoom - userZoom) > 0.001);
  let frozen = $state(false);
  let lens = $state(false);
  /** The glass is shown. Hidden, it asks for a frame once a second, not thirty times:
   *  a hidden glass has no picture to show (28.9.2026). */
  let shown = $state(false);
  let halo = $state(true);
  let uiScale = $state(1);
  let paneLock = $state(true);
  let paneFit = $state(true);
  let paneWidth = $state<number | null>(null);
  /** See-through under the pointer (adr.rg.035): the setting, its level in percent, and
   *  whether the pointer is over the picture now (the core says so as it makes the
   *  picture click-through). */
  let seeThrough = $state(true);
  let seePct = $state(45);
  /** The widest glass Fit makes, percent of the screen width (adr.rg.036); 100: none. */
  let fitMaxPct = $state(60);
  let through = $state(false);
  type FrameStatus = {
    locked: boolean;
    title: string | null;
    own_window: boolean;
    covered_by: string | null;
    in_app: boolean;
    note: string | null;
  };
  let frame = $state<FrameStatus>({
    locked: false,
    title: null,
    own_window: false,
    covered_by: null,
    in_app: false,
    note: null,
  });
  let build = $state("");
  let hotkey = $state("");
  /** The diff window (adr.rg.028) is open: its button is lit. */
  let diffOpen = $state(false);
  let followLog = $state(false);

  // The measurement log (Settings, Measurements): Fit's side of the story, so the
  // detector's readings and the glass's reaction to them read in one file.
  function mlog(line: string) {
    if (followLog) void invoke("glass_log", { line });
  }
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let haveFrame = $state(false);
  type ModeName = "follow" | "lens" | "still";
  const mode = $derived<ModeName>(lens ? "lens" : frozen ? "still" : "follow");
  /** The picture lets the screen show through now (adr.rg.035). */
  const see = $derived(seeThrough && through && mode === "follow");
  /** The tab's height in CSS px: none in the lens, which rides the cursor. */
  const tabH = $derived(lens ? 0 : Math.round(TAB_CSS * uiScale));
  // The bar reflows when the mode or the column value changes: keep the picture area's
  // reported size in step. Not before the saved state is in: a report sent earlier
  // would write the defaults over the settings.
  let ready = $state(false);
  $effect(() => {
    void mode;
    void paneLock;
    void paneWidth;
    void frame.locked;
    void frame.covered_by;
    void frame.in_app;
    void frame.note;
    if (ready) void relayout();
  });

  async function setHalo(next: boolean) {
    halo = next;
    await invoke("glass_set_halo", { halo: next });
  }

  async function setPaneLock(next: boolean) {
    paneLock = next;
    if (!next) paneWidth = null;
    await invoke("glass_set_pane_lock", { lock: next });
  }

  async function setPaneFit(next: boolean) {
    paneFit = next;
    await invoke("glass_set_pane_fit", { fit: next });
    if (next) await fitToPane();
  }

  // Resize this window so the pane fills it at the current zoom. When even the lowest
  // zoom that still fits the monitor is above the minimum, the zoom comes down to it:
  // Fit promises the whole line, not the number on the zoom control.
  //
  // Widen at once, narrow reluctantly: a wider reading means a line was being cut,
  // a narrower one is as likely a band with short lines as a narrower column, and a
  // glass that breathes with every row is tiring (the owner's word). A narrower
  // reading has to hold for FIT_SHRINK_AFTER before the window follows it. One
  // exception to "at once": a column wider than half the screen is more often a
  // toolbar band read as a column than a column (the first recording: 1497 px at the
  // top of the screen, twice, and the glass leapt to 2252 px), so that waits too, and
  // longer than the lock holds a lost column.
  let fitting = false;
  let waitTimer: ReturnType<typeof setTimeout> | undefined;
  let waitDue = false;
  async function fitToPane() {
    if (fitting) return;
    if (!paneFit || !paneLock || mode !== "follow" || !paneWidth) {
      mlog(`fit skip pinned=${pinned ? 1 : 0} fit=${paneFit ? 1 : 0} lock=${paneLock ? 1 : 0} mode=${mode} pane=${paneWidth ?? "none"} zoomBack=${zoomDerived ? 1 : 0}`);
      if (zoomDerived) {
        zoom = userZoom; // no column to fit: the user's own zoom is back
        await reportView();
      }
      return;
    }
    fitting = true;
    try {
      const scale = dpr();
      const border = Math.round(BORDER_CSS * 2 * scale);
      const maxW = Math.round(screen.availWidth * scale) - FIT_MARGIN;
      let z = userZoom;
      let want = Math.round(paneWidth * z) + border;
      // The widest glass the user allows (adr.rg.036): a column wider than that at the
      // user's zoom keeps the zoom, and the box follows the pointer along the column.
      const capW = Math.round(screen.availWidth * scale * (fitMaxPct / 100));
      if (fitMaxPct < 100 && want > capW) {
        want = capW;
      } else if (want > maxW) {
        z = Math.max(ZOOM_MIN, Math.floor((maxW - border) / paneWidth / ZOOM_STEP) * ZOOM_STEP);
        want = Math.round(paneWidth * z) + border;
      }
      want = Math.max(FIT_MIN_WIDTH, Math.min(maxW, want));
      const size = await win.innerSize();
      const zoomChanged = Math.abs(z - zoom) > 0.001;
      // A pane locked by a click is read from the app, exact to the pixel: the glass
      // follows it at once and to the pixel, so the reading area is the pane's width
      // edge to edge (the owner, 30.9.2026: a box short of the pane's edges is broken).
      // The waits and the slack are for the pixel detector's readings.
      const exact = frame.locked;
      const slack = exact ? 1 : FIT_SLACK;
      const facts = `fit pane=${paneWidth} z=${z} want=${want} size=${size.width} max=${maxW} cap=${fitMaxPct} exact=${exact ? 1 : 0}`;
      const narrower = want < size.width - slack;
      const wideColumn =
        want > size.width + slack && paneWidth > Math.round(screen.availWidth * scale) * FIT_WIDE_COLUMN;
      if ((narrower || wideColumn) && !waitDue && !exact) {
        // Wait and see whether it holds.
        const wait = narrower ? FIT_SHRINK_AFTER : FIT_WIDEN_WAIT;
        mlog(`${facts} -> ${narrower ? "shrink-wait" : "widen-wait"} ${wait}ms`);
        clearTimeout(waitTimer);
        waitTimer = setTimeout(() => {
          waitDue = true;
          void fitToPane().finally(() => (waitDue = false));
        }, wait);
        return;
      }
      clearTimeout(waitTimer);
      zoom = z;
      mlog(
        `${facts} -> ${Math.abs(want - size.width) > slack ? (want > size.width ? "widen" : "shrink") : "none"}${waitDue ? " after-wait" : ""}${zoomChanged ? " zoom-changed" : ""}`,
      );
      if (Math.abs(want - size.width) > slack) {
        // Keep the window on its monitor: a glass that grew past the right edge would
        // show its picture off screen.
        const pos = await win.outerPosition();
        // availLeft is non-standard but every Chromium ships it: the monitor's left
        // edge in the virtual desktop, CSS px.
        const availLeft = (screen as Screen & { availLeft?: number }).availLeft ?? 0;
        const left = Math.round(availLeft * scale);
        const right = left + Math.round(screen.availWidth * scale);
        // Locked here, the glass widens and narrows around the centre it was locked at
        // and does not otherwise move (adr.rg.030 as amended); unlocked, its left edge
        // stays.
        const from = pinned && pinCentre !== null ? Math.round(pinCentre - want / 2) : pos.x;
        const x = Math.max(left, Math.min(from, right - want - Math.round(FIT_MARGIN / 2)));
        if (x !== pos.x) await win.setPosition(new PhysicalPosition(x, pos.y));
        await win.setSize(new PhysicalSize(want, size.height)); // onResized reports the view
      } else if (zoomChanged) {
        await reportView();
      }
    } finally {
      fitting = false;
    }
  }

  // A pane locked from none: centre the glass on the screen once Fit has its width. The
  // pane's width reaches the glass on the next frame poll (glass:pane); when it was
  // already the same no event comes, so a timer centres anyway.
  let centrePending = false;
  /** Locked here (adr.rg.030): the glass keeps its place and size until unlocked. */
  let pinned = $state(false);
  /** The horizontal centre the glass was locked at, physical px: Fit's width grows and
   *  shrinks around it, so a pane change never moves a glass locked here. */
  let pinCentre: number | null = null;
  /** A drag, unless the glass is locked here; then the bar says why nothing moves. */
  function dragWindow() {
    if (pinned) {
      pinnedNotice();
      return;
    }
    void win.startDragging();
  }
  let pinnedNoticeTimer: ReturnType<typeof setTimeout> | undefined;
  function pinnedNotice() {
    notice = "Locked here — press the open lock on the bar to move or resize the glass";
    clearTimeout(pinnedNoticeTimer);
    pinnedNoticeTimer = setTimeout(() => (notice = null), 3000);
  }
  async function setPinned(next: boolean) {
    if (pinned === next) return;
    pinned = next;
    const p = await win.outerPosition();
    const s = await win.innerSize();
    pinCentre = next ? p.x + s.width / 2 : null;
    mlog(`pinned ${next ? 1 : 0} ${p.x},${p.y} ${s.width}x${s.height}`);
    await invoke("glass_set_pinned", { pinned: next, x: p.x, y: p.y, width: s.width, height: s.height });
    await fitToPane();
  }
  let centreTimer: ReturnType<typeof setTimeout> | undefined;
  function onFrameStatus(next: FrameStatus) {
    const was = frame.locked;
    frame = next;
    if (!was && next.locked && mode === "follow") {
      centrePending = true;
      clearTimeout(centreTimer);
      centreTimer = setTimeout(() => void centreNow(), 250);
    }
  }

  async function centreNow() {
    if (!centrePending) return;
    centrePending = false;
    clearTimeout(centreTimer);
    // A lock is the user's act: Fit applies at once, without its waits.
    waitDue = true;
    try {
      await fitToPane();
    } finally {
      waitDue = false;
    }
    if (pinned) {
      mlog("centre skipped: locked here");
      return;
    }
    const scale = dpr();
    const s = screen as Screen & { availLeft?: number; availTop?: number };
    const size = await win.outerSize();
    const x = Math.round((s.availLeft ?? 0) * scale + (screen.availWidth * scale - size.width) / 2);
    const y = Math.round((s.availTop ?? 0) * scale + (screen.availHeight * scale - size.height) / 2);
    mlog(`centre on lock ${x},${y} ${size.width}x${size.height}`);
    await win.setPosition(new PhysicalPosition(x, y));
  }

  // The chrome grows in steps, picked from a menu. The glass exists because things
  // are too small to read; its own bar must not be one of them. The bar wraps to a
  // second row when its buttons no longer fit the window, so a larger size never
  // pushes a control out of sight.
  function uiScaleMenu() {
    void invoke("glass_ui_scale_menu");
  }

  // After a state change that can reflow the bar (its size, a toggle appearing), the
  // picture area may have changed height: re-measure once the DOM has settled.
  async function relayout() {
    await tick();
    await reportView();
  }

  function setMode(next: ModeName) {
    if (next === mode) return;
    if (next === "lens") void setLens(true);
    else if (next === "still") void setFrozen(true);
    else if (lens) void setLens(false);
    else void setFrozen(false);
  }

  let seq = 0;
  let unchanged = 0;
  let stopped = false;
  let offscreen: OffscreenCanvas | null = null;

  // The stall log (src-tauri/src/stall.rs): the page's side of a stutter. A frame
  // poll's round trip (the core's main thread serves it), a poll timer that fired late
  // (this page was busy), a slow draw, and a minute's summary — only while the glass is
  // shown, since a hidden page's timers are throttled on purpose. Timings and sizes
  // only.
  const STALL_RTT_MS = 100;
  const STALL_LATE_MS = 100;
  const STALL_DRAW_MS = 30;
  const STALL_LONGTASK_MS = 100;
  let pollDue = 0;
  let minute = { polls: 0, frames: 0, bytes: 0, rttMax: 0, lateMax: 0, drawMax: 0 };
  function stallNote(kind: string, fields: string) {
    invoke("stall_note", { kind, fields }).catch(() => {});
  }

  function dpr() {
    return window.devicePixelRatio || 1;
  }

  /** `invoke` hands back a Uint8Array on some platforms and an ArrayBuffer on others. */
  function asArrayBuffer(v: unknown): ArrayBuffer {
    if (v instanceof ArrayBuffer) return v;
    if (ArrayBuffer.isView(v)) {
      const view = v as ArrayBufferView;
      return view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength) as ArrayBuffer;
    }
    if (Array.isArray(v)) return new Uint8Array(v).buffer;
    throw new TypeError(`unexpected frame payload: ${Object.prototype.toString.call(v)}`);
  }

  async function reportView() {
    const w = Math.max(2, Math.round(canvas.clientWidth * dpr()));
    const h = Math.max(2, Math.round(canvas.clientHeight * dpr()));
    if (canvas.width !== w || canvas.height !== h) {
      // Assigning a size wipes the canvas, and a still gets no frame to refill it:
      // size it only when the picture area really changed, and put the last picture
      // back at the new size.
      canvas.width = w;
      canvas.height = h;
      repaint();
    }
    zoom = await invoke<number>("glass_set_view", {
      widthPx: w,
      heightPx: h,
      zoom,
      derived: zoomDerived,
    });
    reportPicture();
    // The tab's size, for the window's shape and the next placement beside a pane.
    await tick();
    const t = tabEl?.getBoundingClientRect();
    void invoke("glass_set_shape", {
      tabW: t ? Math.round(t.width * dpr()) : 0,
      tabH: t ? Math.round(t.height * dpr()) : 0,
    });
  }

  /** The picture's rectangle in the window, physical px: the area that lets the mouse
   *  through in Follow (adr.rg.033) and lets the screen show through (adr.rg.035). */
  function reportPicture() {
    const pr = pictureEl?.getBoundingClientRect();
    if (!pr) return;
    const k = dpr();
    void invoke("glass_set_picture", {
      x: Math.round(pr.left * k),
      y: Math.round(pr.top * k),
      w: Math.round(pr.width * k),
      h: Math.round(pr.height * k),
    });
  }

  /** The last frame, scaled onto the canvas. A still is redrawn from here whenever the
   *  canvas is resized, since no new frame will arrive to do it. */
  function repaint() {
    if (!offscreen) return;
    const ctx = canvas.getContext("2d")!;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(offscreen, 0, 0, canvas.width, canvas.height);
  }

  function draw(w: number, h: number, rgba: Uint8ClampedArray<ArrayBuffer>) {
    if (!offscreen || offscreen.width !== w || offscreen.height !== h) {
      offscreen = new OffscreenCanvas(w, h);
    }
    const octx = offscreen.getContext("2d")!;
    octx.putImageData(new ImageData(rgba, w, h), 0, 0);
    repaint();
    haveFrame = true;
  }

  async function poll() {
    if (stopped) return;
    let delay = ACTIVE_MS;
    const watching = shown;
    const started = performance.now();
    if (watching && pollDue > 0) {
      const late = started - pollDue;
      minute.lateMax = Math.max(minute.lateMax, late);
      if (late >= STALL_LATE_MS) stallNote("js-late", `ms=${Math.round(late)}`);
    }
    try {
      const buf = asArrayBuffer(await invoke("glass_frame", { since: seq }));
      const rtt = performance.now() - started;
      if (watching) {
        minute.polls++;
        minute.bytes += buf.byteLength;
        minute.rttMax = Math.max(minute.rttMax, rtt);
        if (rtt >= STALL_RTT_MS) stallNote("js-rtt", `ms=${Math.round(rtt)} bytes=${buf.byteLength}`);
      }
      if (buf.byteLength >= HEADER) {
        const view = new DataView(buf);
        const newSeq = Number(view.getBigUint64(0, true));
        const w = view.getUint32(8, true);
        const h = view.getUint32(12, true);
        if (w > 0 && h > 0 && buf.byteLength >= HEADER + w * h * 4) {
          seq = newSeq;
          unchanged = 0;
          const d0 = performance.now();
          draw(w, h, new Uint8ClampedArray(buf, HEADER, w * h * 4));
          const drew = performance.now() - d0;
          if (watching) {
            minute.frames++;
            minute.drawMax = Math.max(minute.drawMax, drew);
            if (drew >= STALL_DRAW_MS) stallNote("js-draw", `ms=${Math.round(drew)} size=${w}x${h}`);
          }
        } else {
          unchanged++;
        }
      }
      error = null;
      // While following the cursor the source moves even when the screen does not, so
      // stay at the active rate; only a frozen static source is truly idle, and a
      // hidden glass has nothing to show.
      if (frozen && unchanged >= IDLE_AFTER) delay = IDLE_MS;
      if (!shown) delay = HIDDEN_MS;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      delay = IDLE_MS;
    }
    pollDue = performance.now() + delay;
    setTimeout(poll, delay);
  }

  async function setZoom(next: number) {
    if (frozen) return; // a still has fixed pixels; zoom returns when it resumes
    userZoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(next / ZOOM_STEP) * ZOOM_STEP));
    zoom = userZoom;
    await reportView();
    await fitToPane(); // the same pane at a new zoom is a new width
  }

  async function setFrozen(next: boolean) {
    frozen = next;
    if (next) lens = false;
    await invoke("glass_set_frozen", { frozen: next });
  }

  // The lens rides on the cursor and passes clicks through, so once it is on, its own
  // bar cannot switch it off; the hotkey and the tray can, and the badge says so.
  async function setLens(next: boolean) {
    lens = next;
    if (next) frozen = false;
    await invoke("glass_set_lens", { lens: next });
  }

  // While the pointer is on the bar or the tab the source holds still, so reaching for a
  // control never swaps the picture. The picture itself lets the mouse through in Follow
  // and is never darkened (adr.rg.033): the window behind it can be clicked and dragged
  // from, and the core makes the area click-through from the rectangle `reportView`
  // sends it.
  function setHover(next: boolean) {
    // In the lens the pointer is always over the glass; holding the source there would
    // freeze the lens, so the hold applies to the parked glass only.
    void invoke("glass_set_hovered", { hovered: next && !lens });
  }

  async function resizeBy(factor: number) {
    if (pinned) {
      pinnedNotice();
      return;
    }
    const s = await win.innerSize();
    const w = Math.round(Math.min(4000, Math.max(160, s.width * factor)));
    const h = Math.round(Math.min(2000, Math.max(60, s.height * factor)));
    await win.setSize(new PhysicalSize(w, h));
    await reportView();
  }

  async function onwheel(e: WheelEvent) {
    e.preventDefault();
    if (frozen) return; // a still neither scrolls nor zooms
    await setZoom(zoom + (e.deltaY < 0 ? ZOOM_STEP : -ZOOM_STEP));
  }

  function oncontextmenu(e: MouseEvent) {
    e.preventDefault();
    void invoke("glass_menu");
  }

  // The title bar and the picture both drag the window: the title bar because that is
  // where every other window is dragged, the picture because a still is a thing one
  // grabs and moves. The second press of a double-click (which freezes) does not drag.
  // Counted here: `detail` on a pointerdown is the click count in some WebView2
  // versions and 0 in others, and a check on it stopped the bar dragging (12.11.2026).
  let lastPress = { at: 0, x: 0, y: 0 };
  const DOUBLE_MS = 500;
  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    const second =
      e.timeStamp - lastPress.at < DOUBLE_MS &&
      Math.abs(e.screenX - lastPress.x) < 6 &&
      Math.abs(e.screenY - lastPress.y) < 6;
    lastPress = { at: second ? 0 : e.timeStamp, x: e.screenX, y: e.screenY };
    if (!second) dragWindow();
  }

  function ondblclick() {
    void setFrozen(!frozen);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "f" || e.key === "F") void setFrozen(!frozen);
    else if (e.key === "l" || e.key === "L") void setLens(!lens);
    else if (e.key === "Escape") void invoke("glass_hide");
    else if (e.key === "+" || e.key === "=") void setZoom(zoom + ZOOM_STEP);
    else if (e.key === "-" || e.key === "_") void setZoom(zoom - ZOOM_STEP);
    else if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && mode === "follow") {
      e.preventDefault();
      void invoke("frame_step", { forward: e.key === "ArrowRight" });
    }
  }

  // Grips resize the window: a frameless transparent window has no system border.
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
    if (pinned) {
      pinnedNotice();
      return;
    }
    void win.startResizeDragging(dir);
  }

  onMount(() => {
    const unlisten: (() => void)[] = [];
    let saveTimer: ReturnType<typeof setTimeout> | undefined;
    const savePosition = () => {
      if (lens) return; // the lens moves every few ms; its position is not a setting
      clearTimeout(saveTimer);
      saveTimer = setTimeout(async () => {
        const p = await win.outerPosition();
        await invoke("glass_save_position", { x: p.x, y: p.y });
      }, 400);
    };

    // The webview can be up before the core has registered its state (the windows
    // in tauri.conf.json are created before setup runs), and the first invoke is
    // then rejected. Ask again until it answers, and say so meanwhile rather than
    // sit on "waiting for the first frame" forever.
    async function stateWhenReady(): Promise<GlassState> {
      for (let attempt = 0; ; attempt++) {
        try {
          return await invoke<GlassState>("glass_state");
        } catch (e) {
          if (stopped) throw e;
          if (attempt >= 4) error = `The app core is not answering yet (${e instanceof Error ? e.message : String(e)})`;
          await new Promise((r) => setTimeout(r, 250));
        }
      }
    }

    (async () => {
      const s = await stateWhenReady();
      error = null;
      zoom = s.zoom;
      userZoom = s.zoom;
      shown = s.visible;
      frozen = s.frozen;
      lens = s.lens;
      halo = s.halo;
      uiScale = s.ui_scale;
      paneLock = s.pane_lock;
      paneFit = s.pane_fit;
      pinned = s.pinned;
      seeThrough = s.see_through;
      seePct = s.see_through_pct;
      fitMaxPct = s.fit_max_pct;
      paneWidth = s.pane_width;
      build = s.build;
      hotkey = s.hotkey_toggle;
      followLog = s.follow_log;
      if (s.config === "reset-corrupt") {
        notice = "Settings were unreadable; defaults are in effect (the old file is kept as config.json.bak).";
        setTimeout(() => (notice = null), 8000);
      }
      await reportView();
      if (pinned) {
        // Locked here before the restart: the centre it was locked at, from the place
        // and size stored with the lock.
        const p = await win.outerPosition();
        const sz = await win.innerSize();
        pinCentre = p.x + sz.width / 2;
      }
      unlisten.push(await win.onMoved(savePosition));
      unlisten.push(
        // The menu's "Centre on the screen" (offered only while not locked here).
        await listen("glass:centre", () => {
          if (pinned) return;
          centrePending = true;
          void centreNow();
        }),
      );
      unlisten.push(
        await win.onResized(async () => {
          await reportView();
          const s = await win.innerSize();
          mlog(`resized ${s.width}x${s.height}`);
          await invoke("glass_save_size", { width: s.width, height: s.height });
        }),
      );
      unlisten.push(
        await listen<number>("glass:zoom", (ev) => void setZoom(zoom + ev.payload)),
      );
      unlisten.push(
        await listen<GlassState>("glass:state", (ev) => {
          shown = ev.payload.visible;
          zoom = ev.payload.zoom;
          if (!zoomDerived) userZoom = zoom;
          frozen = ev.payload.frozen;
          lens = ev.payload.lens;
          halo = ev.payload.halo;
          uiScale = ev.payload.ui_scale;
          paneLock = ev.payload.pane_lock;
          paneFit = ev.payload.pane_fit;
          seeThrough = ev.payload.see_through;
          seePct = ev.payload.see_through_pct;
          const maxChanged = fitMaxPct !== ev.payload.fit_max_pct;
          fitMaxPct = ev.payload.fit_max_pct;
          if (maxChanged) void fitToPane();
          paneWidth = ev.payload.pane_width;
          followLog = ev.payload.follow_log;
          hotkey = ev.payload.hotkey_toggle;
          void relayout();
        }),
      );
      frame = await invoke<FrameStatus>("frame_state");
      diffOpen = await invoke<boolean>("diffwin_is_open");
      unlisten.push(await listen<boolean>("diffwin:open", (ev) => (diffOpen = ev.payload)));
      unlisten.push(await listen<boolean>("glass:through", (ev) => (through = ev.payload)));
      // The picture's area is what lets the mouse through: re-sent whenever it changes
      // (the bar wrapping to a second row moves it), not only when the window does.
      if (pictureEl) {
        const ro = new ResizeObserver(() => reportPicture());
        ro.observe(pictureEl);
        unlisten.push(() => ro.disconnect());
      }
      unlisten.push(await listen<FrameStatus>("frame:status", (ev) => onFrameStatus(ev.payload)));
      unlisten.push(
        await listen<{ width: number | null }>("glass:pane", (ev) => {
          paneWidth = ev.payload.width;
          if (centrePending) void centreNow();
          else void fitToPane();
        }),
      );
      ready = true;
      void poll();
    })();

    // Long tasks on this page (a garbage collection shows here as one), and the
    // minute's summary with the heap, while the glass is shown.
    let longtasks: PerformanceObserver | null = null;
    try {
      longtasks = new PerformanceObserver((list) => {
        if (!shown) return;
        for (const e of list.getEntries()) {
          if (e.duration >= STALL_LONGTASK_MS) stallNote("js-longtask", `ms=${Math.round(e.duration)}`);
        }
      });
      longtasks.observe({ type: "longtask", buffered: false });
    } catch {
      longtasks = null; // not offered by this engine: the other figures still come
    }
    const minuteTimer = setInterval(() => {
      if (minute.polls > 0) {
        const heap = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
        const mb = (n: number) => (n / 1048576).toFixed(1);
        stallNote(
          "js-minute",
          `polls=${minute.polls} frames=${minute.frames} mb=${mb(minute.bytes)} rtt_max=${Math.round(minute.rttMax)} ` +
            `late_max=${Math.round(minute.lateMax)} draw_max=${Math.round(minute.drawMax)}` +
            (heap ? ` heap_mb=${mb(heap.usedJSHeapSize)}` : ""),
        );
      }
      minute = { polls: 0, frames: 0, bytes: 0, rttMax: 0, lateMax: 0, drawMax: 0 };
    }, 60_000);

    return () => {
      stopped = true;
      longtasks?.disconnect();
      clearInterval(minuteTimer);
      unlisten.forEach((u) => u());
    };
  });
</script>

<svelte:window {onkeydown} />

<div
  class="glass {mode}"
  class:see
  style="--ui: {uiScale}; --tab: {tabH}px; --see: {(100 - seePct) / 100}"
  role="presentation"
>
  <!-- The row's buttons never move: what the bar says about the pane has a place of its
       own at the end of them, as wide as the bar leaves it, and a control that comes and
       goes keeps its room. A bar that wrapped when a pane was locked also changed the
       picture's height under the reader's eyes. -->
  <header
    class="titlebar"
    class:lens
    {onpointerdown}
    {oncontextmenu}
    onpointerenter={() => setHover(true)}
    onpointerleave={() => setHover(false)}
    role="toolbar"
    tabindex="-1"
    aria-label="ReviewGlass"
  >
    <!-- Moved by the pointer only: the drag is the system's, so the keyboard skips it. -->
    <button
      class="rg-tool grab"
      tabindex="-1"
      title={pinned ? "Locked here — press the open lock to move the glass" : "Drag to move the glass"}
      aria-label="Move the glass"
      aria-disabled={pinned}
      onpointerdown={(e) => {
        if (e.button !== 0) return;
        e.stopPropagation();
        dragWindow();
      }}><Icon name="move" /></button
    >
    <span class="name" title={build ? `ReviewGlass build ${build} — version, commit; a + means uncommitted changes` : ""}
      >ReviewGlass{#if build}<span class="build">{build}</span>{/if}</span
    >

    {#if mode === "lens"}
      <span class="hint" title="Lens: double-click to keep as a still, right-click for options, L to leave">
        Lens — <b>double-click</b> to keep as a still · <b>right-click</b> for options ·
        <b>L</b> to leave
      </span>
    {:else}
      <!-- Lock here (adr.rg.030): the glass keeps this place and size until the open lock beside
           it is pressed; nothing the panes do moves it. Both forms hold their room. -->
      <span class="stack">
        <button
          class="rg-tool"
          class:away={pinned}
          title="Keep the glass exactly here and at this size: no centring, no widening, no moving, until you unlock it"
          aria-label="Lock the glass here"
          {...press(() => setPinned(true))}><Icon name="lock" /> Lock here</button
        >
        <span class="pinned" class:away={!pinned}>
          <span title="Locked here: this place and size stay, whichever pane is locked, and after a restart">Locked</span>
          <button
            class="rg-tool on"
            title="Unlock: the glass can be moved and resized again, and a pane lock may centre and widen it"
            aria-label="Unlock the glass's place"
            {...press(() => setPinned(false))}><Icon name="unlock" /></button
          >
        </span>
      </span>

      <div class="rg-modes" role="group" aria-label="Glass">
        <button
          class="rg-tool follow"
          class:on={mode === "follow"}
          data-label="Follow"
          aria-pressed={mode === "follow"}
          title="The glass stays here and shows what is around the cursor"
          {...press(() => setMode("follow"))}>Follow</button
        >
        <button
          class="rg-tool lens"
          data-label="Lens"
          aria-pressed="false"
          title="The glass rides on the cursor like a lens (L)"
          {...press(() => setMode("lens"))}>Lens</button
        >
        <button
          class="rg-tool still"
          class:on={mode === "still"}
          data-label="Still"
          aria-pressed={mode === "still"}
          title="Keep this picture as a still; drag it anywhere (F)"
          {...press(() => setMode("still"))}>Still</button
        >
      </div>

      <span class="rg-sep"></span>

      <span class="group">
        <button
          class="rg-tool"
          title={frozen
            ? "A still keeps its zoom — press Follow to change it"
            : zoom <= ZOOM_MIN
              ? `The zoom is at its lowest, ${ZOOM_MIN * 100} %`
              : "Zoom out (− or wheel down)"}
          aria-label="Zoom out"
          disabled={frozen || zoom <= ZOOM_MIN}
          {...press(() => setZoom(zoom - ZOOM_STEP))}><Icon name="minus" /></button
        >
        <span
          class="value"
          class:derived={zoomDerived}
          aria-live="polite"
          title={zoomDerived
            ? `Lowered from ${Math.round(userZoom * 100)} % so the whole column fits the screen (Fit)`
            : "Zoom"}>{Math.round(zoom * 100)}%{zoomDerived ? "↓" : ""}</span
        >
        <button
          class="rg-tool"
          title={frozen
            ? "A still keeps its zoom — press Follow to change it"
            : zoomDerived
              ? "The column would not fit the screen at a higher zoom (Fit is on)"
              : zoom >= ZOOM_MAX
                ? `The zoom is at its highest, ${ZOOM_MAX * 100} %`
                : "Zoom in (+ or wheel up)"}
          aria-label="Zoom in"
          disabled={frozen || zoom >= ZOOM_MAX || zoomDerived}
          {...press(() => setZoom(zoom + ZOOM_STEP))}><Icon name="plus" /></button
        >
      </span>

      <span class="rg-sep"></span>

      <span class="group">
        <button
          class="rg-tool"
          title={pinned ? "Locked here — press the open lock to resize the glass" : "Smaller glass"}
          aria-label="Smaller glass"
          disabled={pinned}
          {...press(() => resizeBy(1 / SIZE_STEP))}><Icon name="smaller" /></button
        >
        <button
          class="rg-tool"
          title={pinned ? "Locked here — press the open lock to resize the glass" : "Larger glass"}
          aria-label="Larger glass"
          disabled={pinned}
          {...press(() => resizeBy(SIZE_STEP))}><Icon name="larger" /></button
        >
      </span>

      <span class="rg-sep"></span>

      <span class="group">
        <button
          class="rg-tool"
          class:on={halo}
          title={halo ? "Cursor halo is on: a ring marks the pointer on screen" : "Show a ring around the pointer on screen"}
          aria-label="Cursor halo"
          aria-pressed={halo}
          {...press(() => setHalo(!halo))}><Icon name="halo" /></button
        >
        <button
          class="rg-tool"
          class:on={seeThrough}
          title={seeThrough
            ? `See-through is on: with the pointer over the picture, ${seePct} % of the screen behind shows through, so a control under the glass is found by sight (level in Settings › Glass)`
            : "See-through is off: the picture stays solid under the pointer"}
          aria-label="See-through under the pointer"
          aria-pressed={seeThrough}
          {...press(() => invoke("glass_set_see_through", { on: !seeThrough }))}><Icon name="see-through" /></button
        >
        <button
          class="rg-tool"
          title="Bar size ({Math.round(uiScale * 100)} %) — a menu of sizes"
          aria-label="Bar size"
          aria-haspopup="menu"
          {...press(uiScaleMenu)}>Aa</button
        >
      </span>

      <span class="rg-sep"></span>

      <span class="group">
        <button
          class="rg-tool"
          class:on={paneLock}
          title={paneLock
            ? "Column lock is on: the picture holds the column under the cursor and follows it up and down; the frame on screen shows the column"
            : "Lock the picture to the column under the cursor; a frame on screen shows what was found"}
          aria-label="Column lock"
          aria-pressed={paneLock}
          {...press(() => setPaneLock(!paneLock))}>Column</button
        >
        <button
          class="rg-tool"
          class:on={paneFit && paneLock}
          disabled={!paneLock}
          title={!paneLock
            ? "Fit needs the column lock — press Column first"
            : pinned
              ? paneFit
                ? "Fit is on: locked here, the glass widens and narrows around its centre to the locked pane's width at this zoom, and does not move"
                : "Let the glass locked here widen and narrow around its centre to the locked pane's width"
              : paneFit
                ? `Fit is on: the glass's width follows the column at this zoom, up to ${fitMaxPct} % of the screen (Settings › Glass); a wider column is read by moving the pointer along it`
                : "Let the glass's width follow the column at this zoom"}
          aria-label="Fit width to the column"
          aria-pressed={paneFit && paneLock}
          {...press(() => setPaneFit(!paneFit))}>Fit</button
        >
      </span>

      <button
        class="rg-tool"
        class:on={diffOpen}
        title={diffOpen
          ? "Close the diff window (Ctrl+Alt+D)"
          : "Open the diff window: the locked pane's session's changes, attached beside the glass where there is room (Ctrl+Alt+D)"}
        aria-label="Diff window"
        aria-pressed={diffOpen}
        {...press(() => invoke("diffwin_toggle"))}><Icon name="diff" /><span class="word">Diff</span></button
      >

      <!-- What the glass is reading, in words, and the window's own buttons: one piece,
           so a narrow bar wraps them together. Always here, empty or not. -->
      <span class="tail">
      <span class="status">
        {#if mode === "still"}
          <span class="pane" title="A still: this picture stays as it is until you press Follow (or F)">a still — Follow resumes</span>
        {:else if paneLock}
          {#if frame.locked}
            <!-- Locked to a pane by a click (adr.rg.026). -->
            <span
              class="pane"
              class:locked={!frame.covered_by}
              aria-live="polite"
              title={frame.covered_by
                ? `Holding the last picture: ${frame.covered_by} is in front of the locked pane`
                : `Locked to ${frame.own_window ? "the session window" : "the pane"}${frame.title ? ` "${frame.title}"` : ""}; the picture stays inside it. Click another pane, or press ← → (Ctrl+Alt+← → from anywhere), to move the lock`}
              >{frame.covered_by ? `held — ${frame.covered_by} in front` : (frame.title ?? "pane locked")}</span
            >
            <button
              class="rg-tool"
              title="Release the pane: the picture follows the cursor again until you click a pane"
              aria-label="Release the pane lock"
              {...press(() => invoke("frame_release"))}><Icon name="release" /><span class="word">Release</span></button
            >
          {:else if frame.note}
            <span class="pane" aria-live="polite" title={frame.note}>{frame.note}</span>
          {:else if frame.in_app}
            <span class="pane" title="Inside the Claude app the glass locks to a pane when you click it">click a pane to lock</span>
          {:else if paneWidth}
            <span class="pane" title="Width of the column under the cursor, in screen pixels">column {paneWidth} px</span>
          {:else}
            <span class="pane" title="No column boundaries were found around the cursor; the picture follows the cursor in both directions meanwhile"
              >no column here</span
            >
          {/if}
        {/if}
      </span>
      <span class="group">
        <button
          class="rg-tool"
          title="Open the drawer: sessions, diff and settings"
          aria-label="Open the drawer"
          {...press(() => invoke("panel_show"))}><Icon name="drawer" /></button
        >
        <button
          class="rg-tool"
          title="Hide the glass (Esc) — the dock{hotkey ? `, ${hotkey}` : ''} or the tray icon brings it back"
          aria-label="Hide the glass"
          {...press(() => invoke("glass_hide"))}><Icon name="hide" /></button
        >
        <button class="rg-tool quit" title="Quit ReviewGlass" aria-label="Quit ReviewGlass" {...press(() => invoke("app_quit"))}
          ><Icon name="close" /></button
        >
      </span>
      </span>
    {/if}
  </header>

  <div class="picture" bind:this={pictureEl} {onpointerdown} {ondblclick} {onwheel} {oncontextmenu} role="presentation">
    <canvas bind:this={canvas}></canvas>

    {#if error}
      <div class="overlay error">
        <span role="alert"
          ><b>No picture.</b> {error}. ReviewGlass keeps trying; if this stays, hide the glass and switch it on again
          from the dock.</span
        >
      </div>
    {:else if !haveFrame}
      <div class="overlay"><span>Waiting for the screen's first picture…</span></div>
    {/if}
    {#if notice}
      <div class="overlay notice" role="status">{notice}</div>
    {/if}
  </div>

  {#each GRIPS as [name, dir] (name)}
    <div class="grip {name}" role="presentation" onpointerdown={(e) => startResize(e, dir)}></div>
  {/each}
</div>

{#if !lens}
  <!-- Outside the glass, below its bottom-right corner (adr.rg.027): reaching for these
       never crosses the picture, so nothing dims or holds on the way. -->
  <div
    class="tab {mode}"
    style="--ui: {uiScale}; height: {tabH}px"
    role="toolbar"
    tabindex="-1"
    aria-label="Move or hide the glass"
    bind:this={tabEl}
    onpointerenter={() => setHover(true)}
    onpointerleave={() => setHover(false)}
  >
    <button
      class="rg-tool grab"
      tabindex="-1"
      title={pinned ? "Locked here — press the open lock on the bar to move the glass" : "Drag to move the glass"}
      aria-label="Move the glass"
      aria-disabled={pinned}
      onpointerdown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        dragWindow();
      }}><Icon name="move" /></button
    >
    <button
      class="rg-tool"
      title="Hide the glass — the dock brings it back"
      aria-label="Hide the glass"
      {...press(() => invoke("glass_hide"))}><Icon name="hide" /></button
    >
  </div>
{/if}

<style>
  /* One colour per mode, on the border and on the active mode button, so the state
     reads from across the room. */
  .glass,
  .tab {
    --mode: var(--follow);
    font: calc(var(--text) * var(--ui)) var(--sans);
    color: var(--fg);
    user-select: none;
  }
  .glass.lens {
    --mode: var(--lens);
  }
  .glass.still,
  .tab.still {
    --mode: var(--still);
  }
  .glass {
    position: relative;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    width: 100vw;
    height: calc(100vh - var(--tab, 0px));
    border: 3px solid var(--mode);
    border-radius: 6px;
    overflow: hidden;
    background: #161616;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.7);
    container-type: inline-size;
  }

  .titlebar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.1em;
    min-height: calc(32px * var(--ui));
    padding: 0.08em 0.3em;
    background: var(--chrome);
    border-bottom: 1px solid var(--line);
    cursor: move;
    flex: none;
  }
  .grab {
    cursor: move;
  }
  .name {
    margin-right: 0.5em;
    font-weight: 600;
    white-space: nowrap;
  }
  .build {
    display: none;
    margin-left: 0.5em;
    font-weight: 400;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  /* The words give way before the controls do: the build first (it is in the name's
     tooltip and in Settings), then the name, so the bar stays one row down to 900 px and
     the reader keeps the height. Then the rules between the groups. */
  @container (min-width: 1260px) {
    .build {
      display: inline;
    }
  }
  @container (max-width: 1000px) {
    .titlebar:not(.lens) .name,
    .titlebar .word {
      display: none;
    }
  }
  @container (max-width: 700px) {
    .titlebar .rg-sep {
      display: none;
    }
  }
  .hint {
    flex: 1 1 0;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .group {
    display: inline-flex;
    align-items: center;
    flex: none;
    gap: 0.1em;
  }
  /* Two forms of one control in one place, as wide as the wider. */
  .stack {
    display: inline-grid;
    flex: none;
    align-items: center;
    justify-items: start;
  }
  .stack > * {
    grid-area: 1 / 1;
  }
  .away {
    visibility: hidden;
  }
  .pinned {
    display: inline-flex;
    align-items: center;
    gap: 0.35em;
    padding-left: 0.45em;
    font-weight: 600;
    white-space: nowrap;
  }
  .value {
    min-width: 3.4em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .value.derived {
    color: var(--warn);
  }
  .tail {
    display: flex;
    align-items: center;
    flex: 1 1 13.6em;
    min-width: 0;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 0.3em;
    flex: 1 1 0;
    min-width: 0;
    height: var(--control-h);
    padding: 0 0.4em;
    font-variant-numeric: tabular-nums;
  }
  .pane {
    flex: 1;
    color: var(--muted);
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Locked to a pane: said at full strength, with the mode's colour beside it. */
  .pane.locked {
    padding-left: 0.5em;
    border-left: 3px solid var(--follow-edge);
    color: var(--fg);
    font-weight: 600;
  }

  .picture {
    position: relative;
    flex: 1;
    min-height: 0;
    background: rgba(0, 0, 0, 0.35);
    cursor: move;
  }
  .glass.lens .picture {
    cursor: default;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    transition: opacity 150ms ease;
  }
  /* See-through (adr.rg.035): with the pointer over the picture, the ground goes and the
     picture lets the screen behind show; the bar and the tab stay solid. */
  .glass {
    transition: background-color 150ms ease;
  }
  .picture {
    transition: background-color 150ms ease;
  }
  .glass.see {
    background-color: transparent;
  }
  .glass.see .picture {
    background-color: transparent;
  }
  .glass.see canvas {
    opacity: var(--see);
  }

  /* Words over the picture bring a dark ground of their own, whatever is under them. */
  .overlay {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 12px;
    color: #fff;
    line-height: var(--leading);
    text-align: center;
    pointer-events: none;
  }
  .overlay span {
    max-width: 60ch;
    padding: 6px 12px;
    border-radius: var(--radius);
    background: rgba(0, 0, 0, 0.85);
  }
  .overlay.error span {
    background: #7a1414;
  }
  .overlay.notice {
    inset: auto 0 0 0;
    padding: 6px 12px;
    background: rgba(0, 0, 0, 0.85);
  }

  /* The tab: hangs from the glass's bottom-right corner, outside it, in the mode's
     colour. The window around it is cut away, so it is all there is below the glass. */
  .tab {
    position: fixed;
    right: 0;
    bottom: 0;
    box-sizing: border-box;
    display: flex;
    align-items: stretch;
    gap: 2px;
    border: 3px solid var(--mode);
    border-top: 0;
    border-radius: 0 0 6px 6px;
    background: var(--chrome);
  }
  .tab .rg-tool {
    height: auto;
    min-width: 2.4em;
  }
  .grip {
    position: absolute;
  }
  /* The top edge and corners are thin strips on the border itself, so they never sit
     on a title-bar button; the bottom corners can afford to be generous. */
  .grip.n { top: 0; left: 10px; right: 10px; height: 4px; cursor: ns-resize; }
  .grip.s { bottom: 0; left: 10px; right: 10px; height: 6px; cursor: ns-resize; }
  .grip.w { left: 0; top: 10px; bottom: 10px; width: 4px; cursor: ew-resize; }
  .grip.e { right: 0; top: 10px; bottom: 10px; width: 4px; cursor: ew-resize; }
  .grip.nw { top: 0; left: 0; width: 10px; height: 4px; cursor: nwse-resize; }
  .grip.ne { top: 0; right: 0; width: 10px; height: 4px; cursor: nesw-resize; }
  .grip.se { bottom: 0; right: 0; width: 14px; height: 14px; cursor: nwse-resize; }
  .grip.sw { bottom: 0; left: 0; width: 14px; height: 14px; cursor: nesw-resize; }
</style>
