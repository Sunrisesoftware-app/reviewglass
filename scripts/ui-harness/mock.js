// The Tauri side of a page, for the harness: injected before any page script, so the
// built pages run in a plain browser. `invoke` answers from the scenario's fixture (put
// on `window.__HARNESS__` by shoot.mjs), events are fired by the scenario, and every
// call is recorded in `window.__CALLS__` so a check can ask what a control really does.
(() => {
  const h = window.__HARNESS__;
  const callbacks = new Map();
  const listeners = new Map(); // event name -> callback ids
  let next = 1;
  window.__CALLS__ = [];

  const win = { x: 0, y: 0 };
  const dpr = () => window.devicePixelRatio || 1;
  const size = () => ({
    width: Math.round(window.innerWidth * dpr()),
    height: Math.round(window.innerHeight * dpr()),
  });

  /** A picture for the glass: code-like lines at the size the page asked for. */
  let view = { w: 0, h: 0, zoom: 2 };
  let seq = 0;
  let stale = true; // the page asked for another size or zoom: the next poll gets a picture
  function frame() {
    const w = Math.max(2, Math.round(view.w / view.zoom));
    const ht = Math.max(2, Math.round(view.h / view.zoom));
    const c = new OffscreenCanvas(w, ht);
    const x = c.getContext("2d");
    x.fillStyle = h.pictureDark ? "#262624" : "#faf9f5";
    x.fillRect(0, 0, w, ht);
    x.fillStyle = h.pictureDark ? "#e8e6dc" : "#1f1e1d";
    x.font = "14px 'Segoe UI'";
    h.pictureText.forEach((t, i) => x.fillText(t, 12, 24 + i * 21));
    const px = x.getImageData(0, 0, w, ht).data;
    const out = new ArrayBuffer(16 + px.length);
    const d = new DataView(out);
    d.setBigUint64(0, BigInt(++seq), true);
    d.setUint32(8, w, true);
    d.setUint32(12, ht, true);
    new Uint8Array(out, 16).set(px);
    return out;
  }

  const builtin = {
    "plugin:event|listen": ({ event, handler }) => {
      if (!listeners.has(event)) listeners.set(event, new Set());
      listeners.get(event).add(handler);
      return handler;
    },
    "plugin:event|unlisten": ({ event, eventId }) => void listeners.get(event)?.delete(eventId),
    "plugin:event|emit": () => null,
    "plugin:window|inner_size": size,
    "plugin:window|outer_size": size,
    "plugin:window|outer_position": () => win,
    "plugin:window|set_position": () => null, // the harness's window never moves
    "plugin:window|set_size": () => null,
    glass_set_view: ({ widthPx, heightPx, zoom }) => {
      if (widthPx !== view.w || heightPx !== view.h || zoom !== view.zoom) stale = true;
      view = { w: widthPx, h: heightPx, zoom };
      return zoom;
    },
    glass_frame: ({ since }) => {
      if (h.noFrames) return new ArrayBuffer(16);
      if (!stale && since && since >= seq) return new ArrayBuffer(16);
      stale = false;
      return frame();
    },
  };

  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: h.label }, currentWebview: { label: h.label, windowLabel: h.label } },
    plugins: {},
    convertFileSrc: (p) => p,
    transformCallback: (cb) => {
      const id = next++;
      callbacks.set(id, cb);
      return id;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    invoke: async (cmd, args = {}) => {
      if (cmd !== "glass_frame") window.__CALLS__.push([cmd, args]);
      if (h.errors?.[cmd]) throw h.errors[cmd];
      if (cmd in h.replies) return structuredClone(h.replies[cmd]);
      if (cmd in builtin) return builtin[cmd](args);
      return null;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event, id) => listeners.get(event)?.delete(id),
  };
  /** Fire an event at the page, as the core would. */
  window.__EMIT__ = (event, payload) =>
    (listeners.get(event) ?? new Set()).forEach((id) => callbacks.get(id)?.({ event, id, payload }));
})();
