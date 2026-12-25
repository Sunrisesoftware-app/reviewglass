// Runs inside the page (shoot.mjs sends its source). Measures, on what is really
// rendered: the smallest text, hit targets, text and control-edge contrast on the
// painted ground, content cut without a tooltip, and controls with no name.
export const audit = () => {
  const problems = [];
  const pairs = new Map();
  const rgba = (c) => {
    // Computed colours come as rgb(), rgba() or color(srgb …).
    const n = (c.match(/-?[\d.]+(e-?\d+)?/g) ?? []).map(Number);
    if (c.startsWith("color(")) return { r: n[0] * 255, g: n[1] * 255, b: n[2] * 255, a: n[3] ?? 1 };
    return { r: n[0] ?? 0, g: n[1] ?? 0, b: n[2] ?? 0, a: n[3] ?? 1 };
  };
  const over = (f, b) => ({ r: f.r * f.a + b.r * (1 - f.a), g: f.g * f.a + b.g * (1 - f.a), b: f.b * f.a + b.b * (1 - f.a), a: 1 });
  const lum = ({ r, g, b }) => {
    const [x, y, z] = [r, g, b].map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * x + 0.7152 * y + 0.0722 * z;
  };
  const ratio = (a, b) => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  const hex = (c) => "#" + [c.r, c.g, c.b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
  const chain = (el) => {
    const list = [];
    for (let e = el; e; e = e.parentElement) list.push(e);
    return list;
  };
  /** The colour painted behind an element's text (its own ground included). */
  const ground = (el) =>
    chain(el).reverse().reduce((b, e) => over(rgba(getComputedStyle(e).backgroundColor), b), { r: 255, g: 255, b: 255, a: 1 });
  const opacity = (el) => chain(el).reduce((o, e) => o * Number(getComputedStyle(e).opacity), 1);
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 1 && r.height > 1 && el.checkVisibility({ visibilityProperty: true });
  };
  const name = (el) => {
    const cls = typeof el.className === "string" ? el.className.replace(/\bs(velte)?-\S+/g, "").trim().split(/\s+/)[0] : "";
    return `${el.tagName.toLowerCase()}${cls ? "." + cls : ""} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 32)}"`;
  };
  const seen = new Set();
  const say = (key, text) => {
    if (seen.has(key)) return;
    seen.add(key);
    problems.push(text);
  };
  const note = (kind, fg, bg, el, least) => {
    const v = ratio(fg, bg);
    const key = `${kind} ${hex(fg)} on ${hex(bg)}`;
    if (!pairs.has(key)) pairs.set(key, { ratio: v, where: name(el) });
    if (v < least) say(key, `contrast ${v.toFixed(2)} < ${least}: ${key}, ${name(el)}`);
  };

  const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = texts.nextNode(); n; n = texts.nextNode()) {
    const el = n.parentElement;
    if (!n.textContent.trim() || !el || /^(SCRIPT|STYLE|OPTION)$/.test(el.tagName) || !visible(el)) continue;
    const cs = getComputedStyle(el);
    const px = parseFloat(cs.fontSize);
    if (px < 12.99) say(`font ${px} ${el.className}`, `text ${px}px: ${name(el)}`);
    const bg = ground(el);
    const fg = rgba(cs.color);
    fg.a *= opacity(el);
    if (!el.closest("[disabled],[aria-disabled=true]")) note("text", over(fg, bg), bg, el, 4.5);
    // Cut without a way to read the rest.
    if (cs.textOverflow === "ellipsis" && el.scrollWidth > el.clientWidth + 1 && !el.closest("[title]")) say(`cut ${el.className}`, `cut with no tooltip: ${name(el)}`);
  }

  const W = window.innerWidth;
  const H = window.innerHeight;
  for (const el of document.querySelectorAll("button, input, select, a[href], [role=button]")) {
    if (!visible(el)) continue;
    const r = el.getBoundingClientRect();
    const inline = el.matches(".link") || el.tagName === "TR";
    // A labelled box is as big as its label.
    const hit = el.closest("label")?.getBoundingClientRect() ?? r;
    if (!inline && (hit.width < 23.9 || hit.height < 23.9)) say(`size ${name(el)}`, `hit target ${Math.round(hit.width)}x${Math.round(hit.height)}: ${name(el)}`);
    const words = el.getAttribute("aria-label") || el.textContent.trim() || el.closest("label")?.textContent.trim();
    if (!words) say(`name ${el.outerHTML.slice(0, 60)}`, `no name: ${el.outerHTML.slice(0, 80)}`);
    const scrolls = chain(el).some((e) => /auto|scroll/.test(getComputedStyle(e).overflowY + getComputedStyle(e).overflowX));
    if (!scrolls && (r.right > W + 1 || r.bottom > H + 1 || r.left < -1 || r.top < -1)) say(`out ${name(el)}`, `outside the window: ${name(el)} at ${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}x${Math.round(r.height)}`);
    // An icon's strokes, and the edge of a boxed control.
    const cs = getComputedStyle(el);
    const behind = ground(el.parentElement ?? el);
    if (!el.disabled && el.getAttribute("aria-disabled") !== "true") {
      if (el.querySelector("svg")) {
        const fg = rgba(cs.color);
        fg.a *= opacity(el);
        note("icon", over(fg, ground(el)), ground(el), el, 3);
      }
      const edge = rgba(cs.borderTopColor);
      if (parseFloat(cs.borderTopWidth) > 0 && cs.borderTopStyle !== "none" && edge.a > 0) note("edge", over(edge, behind), behind, el, 3);
    }
  }
  for (const el of document.querySelectorAll("body *")) {
    if (!visible(el)) continue;
    const cs = getComputedStyle(el);
    if (cs.animationName !== "none" && cs.animationIterationCount === "infinite") say(`anim ${el.className}`, `runs for ever: animation on ${name(el)}`);
    if (/hidden|clip/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 2 && cs.textOverflow !== "ellipsis" && !el.closest("svg")) say(`over ${el.className}`, `content wider than its box: ${name(el)} ${el.scrollWidth} > ${el.clientWidth}`);
  }
  return { problems, pairs: [...pairs] };
};
