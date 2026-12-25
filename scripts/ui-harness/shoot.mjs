// Renders ReviewGlass's pages without ReviewGlass: the built pages (`pnpm build`) served
// from disk, the Tauri calls answered by mock.js, headless Edge driven over its DevTools
// protocol. Writes one PNG per scenario, theme and display scale, and measures what the
// eye misses: text under 13 px, small hit targets, low contrast, clipped content, and
// controls that say or do nothing. See README.md. No dependency beyond Node and Edge.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { scenarios } from "./fixtures.mjs";
import { audit } from "./audit.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : fallback;
};
const build = resolve(arg("build", join(root, "build")));
const out = resolve(arg("out", join(tmpdir(), "reviewglass-ui")));
const only = arg("only", "");
const themes = arg("theme", "light,dark").split(",");
const scales = arg("scale", "1,1.5").split(",").map(Number);
const quiet = process.argv.includes("--no-audit");

if (!existsSync(join(build, "index.html"))) {
  console.error(`No built pages in ${build}: run "pnpm build" first.`);
  process.exit(1);
}
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".json": "application/json" };
const server = createServer((req, res) => {
  const path = normalize(join(build, decodeURIComponent(new URL(req.url, "http://x").pathname)));
  const file = path.startsWith(build) && extname(path) && existsSync(path) ? path : join(build, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;

const edge = [process.env["ProgramFiles(x86)"], process.env.ProgramFiles]
  .map((p) => join(p ?? "", "Microsoft/Edge/Application/msedge.exe"))
  .find((p) => existsSync(p));
if (!edge) throw new Error("Microsoft Edge was not found");
const profile = mkdtempSync(join(tmpdir(), "reviewglass-ui-edge-"));
const browser = spawn(edge, ["--headless=new", "--disable-gpu", "--no-first-run", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((ok, fail) => {
  let text = "";
  browser.stderr.on("data", (d) => {
    text += d;
    const m = /DevTools listening on (ws:\S+)/.exec(text);
    if (m) ok(m[1]);
  });
  browser.on("exit", () => fail(new Error(`Edge ended: ${text}`)));
});

const ws = new WebSocket(wsUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const waiting = new Map();
const errors = new Map(); // session -> what its page threw
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id) {
    const w = waiting.get(d.id);
    waiting.delete(d.id);
    if (d.error) w.fail(new Error(d.error.message));
    else w.ok(d.result);
  } else if (d.method === "Runtime.exceptionThrown") {
    errors.get(d.sessionId)?.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
  }
};
const send = (method, params = {}, sessionId) =>
  new Promise((ok, fail) => {
    waiting.set(++id, { ok, fail });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

mkdirSync(out, { recursive: true });
const mock = readFileSync(join(here, "mock.js"), "utf8");
/** One picture, and what the audit says about it. */
async function shoot({ s, theme, scale }) {
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const page = (m, p) => send(m, p, sessionId);
  const run = async (expression) => {
    const r = await page("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`${s.name}: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
    return r.result.value;
  };
  errors.set(sessionId, []);
  await page("Runtime.enable");
  await page("Page.enable");
  await page("Emulation.setFocusEmulationEnabled", { enabled: true }); // or no page has a focus ring
  // Rust sizes the windows in physical pixels, so a larger scale means a smaller page.
  await page("Emulation.setDeviceMetricsOverride", {
    width: Math.round(s.size[0] / scale), height: Math.round(s.size[1] / scale), deviceScaleFactor: scale, mobile: false,
  });
  await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
  await page("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
  const data = { ...s, pictureDark: theme === "dark" };
  await page("Page.addScriptToEvaluateOnNewDocument", { source: `window.__HARNESS__ = ${JSON.stringify(data)};\n${mock}` });
  await page("Page.navigate", { url: `${origin}/${s.page}` });
  // Settled: the page is up and has asked the core for nothing new for a moment. A busy
  // machine takes its time, so this waits for the page and not for the clock.
  for (let quietFor = 0, last = -1, tries = 0; quietFor < 5 && tries < 200; tries++) {
    await sleep(100);
    const n = await run(`document.readyState === "complete" && document.body?.querySelector("div div") ? (window.__CALLS__?.length ?? -1) : -1`).catch(() => -1);
    quietFor = n >= 0 && n === last ? quietFor + 1 : 0;
    last = n;
  }
  for (const [name, payload] of s.events ?? []) await run(`window.__EMIT__(${JSON.stringify(name)}, ${JSON.stringify(payload)})`);
  if (s.act) await run(s.act);
  if (s.ground) await run(`document.documentElement.style.cssText = "min-height: 100vh; background: linear-gradient(90deg, #fff 50%, #1f1f1e 50%)"`);
  await sleep(400);
  const { data: png } = await page("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, `${s.name}.${theme}.${scale * 100}.png`), Buffer.from(png, "base64"));
  /** A control answers a click and the Enter key, once each; an event moves nothing. */
  async function behaviour() {
    const said = [];
    const calls = (command) => run(`window.__CALLS__.filter(([c]) => c === ${JSON.stringify(command)}).length`);
    for (const [selector, command] of s.presses ?? []) {
      const [x, y] = await run(`(() => { const e = document.querySelector(${JSON.stringify(selector)}); e.focus(); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
      let before = await calls(command);
      const key = { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" };
      await page("Input.dispatchKeyEvent", { type: "keyDown", ...key });
      await page("Input.dispatchKeyEvent", { type: "keyUp", ...key });
      await sleep(60);
      if ((await calls(command)) !== before + 1) said.push(`Enter on ${selector} called ${command} ${(await calls(command)) - before} times`);
      before = await calls(command);
      for (const type of ["mousePressed", "mouseReleased"]) await page("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
      await sleep(60);
      if ((await calls(command)) !== before + 1) said.push(`a click on ${selector} called ${command} ${(await calls(command)) - before} times`);
    }
    for (const [expression, wanted] of s.equals ?? []) {
      const got = JSON.stringify(await run(expression));
      if (got !== JSON.stringify(wanted)) said.push(`${expression} is ${got}, not ${JSON.stringify(wanted)}`);
    }
    const rects = () =>
      run(`[...document.querySelectorAll("button, input")].filter((e) => e.checkVisibility({ visibilityProperty: true })).map((e) => [(e.closest(".tab") ? "tab: " : "") + (e.getAttribute("aria-label") ?? (e.textContent.trim() || e.type + " " + e.value)), ...["x", "y", "width"].map((k) => Math.round(e.getBoundingClientRect()[k]))])`);
    for (const [event, payload] of s.steady ?? []) {
      const before = new Map((await rects()).map(([n, ...r]) => [n, r.join()]));
      await run(`window.__EMIT__(${JSON.stringify(event)}, ${JSON.stringify(payload)})`);
      await sleep(120);
      for (const [n, ...r] of await rects()) if (before.has(n) && before.get(n) !== r.join()) said.push(`${event} moved "${n}" from ${before.get(n)} to ${r.join()}`);
    }
    return said;
  }
  let lines = [];
  if (!quiet) {
    const r = await run(`(${audit})()`);
    for (const [k, v] of r.pairs) if (!contrast[theme].has(k)) contrast[theme].set(k, v);
    lines = [...r.problems, ...(await behaviour()), ...errors.get(sessionId).map((e) => `script error: ${e.split("\n")[0]}`)];
  }
  await send("Target.closeTarget", { targetId });
  return lines;
}

let findings = 0;
const contrast = { light: new Map(), dark: new Map() };
try {
  const jobs = scenarios
    .filter((s) => s.name.includes(only))
    .flatMap((s) => themes.flatMap((theme) => scales.map((scale) => ({ s, theme, scale }))));
  const reports = new Map(); // printed in the scenarios' order, whatever finishes first
  const queue = [...jobs];
  const worker = async () => {
    for (let job = queue.shift(); job; job = queue.shift()) reports.set(job, await shoot(job));
  };
  await Promise.all(Array.from({ length: 6 }, worker));
  for (const job of jobs) {
    const lines = reports.get(job);
    findings += lines.length;
    if (lines.length) console.log(`${job.s.name} (${job.theme}, ${job.scale * 100} %)\n${lines.map((l) => `  - ${l}`).join("\n")}`);
  }
  if (process.argv.includes("--pairs")) {
    for (const theme of themes) {
      console.log(`\nContrast pairs seen, ${theme}:`);
      for (const [k, v] of [...contrast[theme]].sort((a, b) => a[1].ratio - b[1].ratio)) console.log(`  ${v.ratio.toFixed(2)}  ${k}  e.g. ${v.where}`);
    }
  }
  console.log(`\nPictures in ${out}${quiet ? "" : `; ${findings} finding(s)`}`);
} finally {
  await send("Browser.close").catch(() => {});
  ws.close();
  server.close();
  await sleep(500);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}
