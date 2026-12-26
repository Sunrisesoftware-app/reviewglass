// THIRD-PARTY-NOTICES.txt: whose code is inside the ReviewGlass that is distributed, and
// the licence texts that have to travel with it. The installer places the file beside
// the app, and Settings > About opens it.
//
//   pnpm notices          write the file again: after any dependency change. Needs
//                         `cargo install cargo-about --locked --features cli`, once
//   pnpm notices:check    build the pages and check the file against them and against
//                         Cargo.lock (CI and the release run this)
//   node scripts/notices.mjs --check
//                         the same without the build, in `pnpm check`: every crate, and
//                         the versions of the JavaScript packages already listed
//
// What ships is asked for, not guessed: `cargo tree` gives the crates of the Windows x64
// binaries with the project's features, and Vite says which packages' code it put in
// build/. The component lists in the file are what the check compares, so a check needs
// no cargo-about. `cargo about` picks each crate's licence, from the accepted list in
// scripts/notices/about.toml, and fails on one that is not there. Where it has only a
// licence's blank form, the crate's own file is used; a crate with neither stops the
// generation, so a notice never says "<copyright holders>".

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "THIRD-PARTY-NOTICES.txt");
const own = join(root, "scripts", "notices");
const config = join(own, "about.toml");
const manifest = join(root, "src-tauri", "Cargo.toml");
const TARGET = "x86_64-pc-windows-msvc";
const REGENERATE =
  "Run `pnpm notices` and commit THIRD-PARTY-NOTICES.txt with the dependency change.\n" +
  "(It needs cargo-about, once: cargo install cargo-about --locked --features cli)";

const read = (p) => readFileSync(p, "utf8").replace(/\r\n?/g, "\n");
const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(command, args) {
  try {
    return execFileSync(command, args, {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 1 << 28,
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (e) {
    if (e.code === "ENOENT") fail(`${command} is not installed or not on PATH.\n${REGENERATE}`);
    fail(`${command} ${args[0]} failed:\n${e.stderr || e.message}`);
  }
}

// ---- What ships ----------------------------------------------------------------------

/** The crates in the three binaries, "name version", without ReviewGlass itself. */
function crates(edges) {
  const text = run("cargo", [
    "tree", "--manifest-path", manifest, "--locked", "--target", TARGET,
    "--edges", edges, "--prefix", "none", "--format", "{p}",
  ]);
  const found = new Set();
  for (const line of text.split("\n")) {
    const m = line.match(/^(\S+) v(\S+)/);
    if (m && m[1] !== "reviewglass") found.add(`${m[1]} ${m[2]}`);
  }
  return found;
}

/** The npm package a bundled module belongs to: its folder, or null for our own code. */
function packageDir(id) {
  // Vite's and Rolldown's small helpers are written into the bundle under made-up names.
  if (id.startsWith("\0vite/")) return join(root, "node_modules", "vite");
  if (id.startsWith("\0rolldown/")) {
    const vite = join(root, "node_modules", ".pnpm");
    const dir = readdirSync(vite).find((d) => d.startsWith("rolldown@"));
    if (!dir) fail("rolldown's helper is in the bundle, but its package was not found.");
    return join(vite, dir, "node_modules", "rolldown");
  }
  const path = id.replace(/^\0/, "").replace(/\\/g, "/").split("?")[0];
  const at = path.lastIndexOf("/node_modules/");
  if (at < 0) return null;
  const parts = path.slice(at + "/node_modules/".length).split("/");
  const name = parts[0].startsWith("@") ? parts.slice(0, 2) : parts.slice(0, 1);
  return join(path.slice(0, at), "node_modules", ...name);
}

/** Build the pages (into build/, as `pnpm build` does) and note whose code went in. */
async function bundled() {
  const { createBuilder } = await import("vite");
  const dirs = new Set();
  let pages = false;
  const recorder = {
    name: "reviewglass-notices",
    sharedDuringBuild: true,
    generateBundle(_options, bundle) {
      if (this.environment.name !== "client") return; // the server build is not shipped
      pages = true;
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        for (const [id, module] of Object.entries(chunk.modules)) {
          // A module shaken out entirely is not there; a style sheet always reads as 0.
          if (module.renderedLength === 0 && !/\.css(\?|$)/.test(id)) continue;
          const dir = packageDir(id);
          if (dir) dirs.add(dir);
        }
      }
    },
  };
  const builder = await createBuilder({ root, logLevel: "error", plugins: [recorder] });
  await builder.buildApp();
  if (!pages || dirs.size === 0) fail("The build reported no pages: has Vite's client build changed its name?");
  const found = new Map();
  for (const dir of dirs) {
    const p = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    found.set(`${p.name} ${p.version}`, { dir, name: p.name, version: p.version, license: p.license });
  }
  return found;
}

// ---- The check -----------------------------------------------------------------------

const RUST = "RUST CRATES";
const JS = "JAVASCRIPT PACKAGES";

/** The "name version" entries under a heading of the file. */
function listed(text, heading) {
  const part = text.split(`\n${heading}\n`)[1];
  if (!part) return new Set();
  const found = new Set();
  for (const line of part.split("\n====")[0].split("\n")) {
    const m = line.match(/^ {2}(\S+) (\d\S*) {2,}\S/);
    if (m) found.add(`${m[1]} ${m[2]}`);
  }
  return found;
}

function differences(what, now, then) {
  const added = [...now].filter((x) => !then.has(x)).sort(byName);
  const gone = [...then].filter((x) => !now.has(x)).sort(byName);
  return [
    ...added.map((x) => `  ships, not in the file: ${x} (${what})`),
    ...gone.map((x) => `  in the file, does not ship: ${x} (${what})`),
  ];
}

async function check(withBuild) {
  if (!existsSync(out)) fail(`THIRD-PARTY-NOTICES.txt is missing.\n${REGENERATE}`);
  const text = read(out);
  const problems = differences("Rust", crates("normal"), listed(text, RUST));
  const js = listed(text, JS);
  if (withBuild) {
    problems.push(...differences("JavaScript", new Set((await bundled()).keys()), js));
  } else {
    // Without a build: a listed package the lockfile no longer has at that version.
    const lock = read(join(root, "pnpm-lock.yaml"));
    for (const x of js) {
      const at = x.replace(" ", "@");
      if (!lock.includes(`\n  ${at}:\n`) && !lock.includes(`\n  '${at}':\n`))
        problems.push(`  in the file, not in pnpm-lock.yaml: ${x} (JavaScript)`);
    }
    if (js.size === 0) problems.push("  the file lists no JavaScript packages");
  }
  if (problems.length)
    fail(`THIRD-PARTY-NOTICES.txt does not match what ReviewGlass ships:\n${problems.join("\n")}\n${REGENERATE}`);
  console.log(`third-party notices match (${listed(text, RUST).size} crates, ${js.size} packages)`);
}

// ---- The generation ------------------------------------------------------------------

/** What each licence's own text says, to find it among a package's files. */
const SAYS = {
  MIT: /Permission is hereby granted, free of\s+charge/,
  "Apache-2.0": /TERMS AND CONDITIONS FOR USE, REPRODUCTION/,
  "BSD-3-Clause": /Redistribution and use in source and binary forms/,
  "Unicode-3.0": /UNICODE LICENSE V3/,
  Zlib: /provided 'as-is', without any express or implied/,
  "MPL-2.0": /Mozilla Public License/,
};
const LICENCE_FILE = /^(un)?licen[sc]e|^copying/i;

function licenceFile(dir, id) {
  const texts = readdirSync(dir)
    .filter((f) => LICENCE_FILE.test(f) && !/third.?party|\.spdx$/i.test(f))
    .map((f) => read(join(dir, f)))
    .filter((t) => SAYS[id]?.test(t));
  // The file that is this licence alone, before one that holds several.
  return texts.sort((a, b) => a.length - b.length)[0] ?? null;
}

/** Crates published without their licence file: the text from their repository. */
const FROM_REPOSITORY = {
  "webview2-com": "webview2-rs.txt",
  "webview2-com-macros": "webview2-rs.txt",
  "webview2-com-sys": "webview2-rs.txt",
};
/** Published from one repository, one licence file: the sibling crate carries it. */
const FROM_SIBLING = { "alloc-stdlib": "alloc-no-stdlib" };

/** The licences to use from an SPDX expression: all of an AND, the first accepted of an OR. */
function choose(expression, accepted) {
  const all = [];
  for (const part of String(expression).replace(/[()]/g, "").split(/\s+AND\s+/)) {
    const offered = part.split(/\s+OR\s+|\//).map((s) => s.trim());
    const pick = accepted.find((a) => offered.includes(a));
    if (!pick) return null;
    all.push(pick);
  }
  return all;
}

const RULE = "=".repeat(80);
const THIN = "-".repeat(80);
const trimmed = (t) => t.split("\n").map((l) => l.trimEnd()).join("\n").replace(/^\n+|\n+$/g, "");

function wrap(items, width = 78) {
  const lines = [""];
  for (const item of items) {
    const last = lines[lines.length - 1];
    if (last && last.length + item.length + 2 > width) lines.push(item);
    else lines[lines.length - 1] = last ? `${last}, ${item}` : item;
  }
  return lines.join(",\n");
}

async function generate() {
  const ships = crates("normal");
  const linked = crates("normal,no-proc-macro");

  // cargo-about: which licence each crate is used under, and its text.
  const json = join(tmpdir(), `reviewglass-notices-${process.pid}.json`);
  run("cargo-about", [
    "generate", "--config", config, "--manifest-path", manifest, "--locked", "--fail",
    "--format", "json", "--output-file", json,
  ]);
  const about = JSON.parse(readFileSync(json, "utf8"));
  rmSync(json);
  const accepted = [...read(config).split("accepted = [")[1].split("\n]")[0].matchAll(/^\s*"([^"]+)"/gm)].map((m) => m[1]);

  const rows = new Map(); // "name version" -> { ids, url }
  const texts = new Map(); // id + text without its spacing -> { id, text, users }
  const extras = [];
  const add = (id, text, user) => {
    const key = `${id}\n${text.replace(/\s+/g, " ").trim()}`;
    if (!texts.has(key)) texts.set(key, { id, text: trimmed(text), users: new Set() });
    texts.get(key).users.add(user);
  };

  const dirs = new Map(about.crates.map((c) => [c.package.name, dirname(c.package.manifest_path)]));
  for (const licence of about.licenses) {
    for (const { crate } of licence.used_by) {
      const user = `${crate.name} ${crate.version}`;
      if (!ships.has(user)) continue; // ReviewGlass itself, or a crate cargo does not build
      const dir = dirname(crate.manifest_path);
      let id = licence.id;
      let text = licence.source_path ? licence.text : licenceFile(dir, id);
      if (!text && !/\bAND\b/.test(crate.license)) {
        // It offers a choice and carries the text of another one it offers: use that one.
        const other = accepted.find((a) => crate.license.split(/\s+OR\s+|\//).includes(a) && licenceFile(dir, a));
        if (other) [id, text] = [other, licenceFile(dir, other)];
        // Apache-2.0's text names nobody, so any copy will do; the crate's own COPYING,
        // which does, is among the further notices.
        else if (/Apache-2\.0/.test(crate.license) && !FROM_REPOSITORY[crate.name])
          [id, text] = ["Apache-2.0", read(join(root, "LICENSE"))];
      }
      if (!text && FROM_REPOSITORY[crate.name]) text = read(join(own, FROM_REPOSITORY[crate.name]));
      if (!text && FROM_SIBLING[crate.name]) text = licenceFile(dirs.get(FROM_SIBLING[crate.name]), id);
      // MPL-2.0's text names nobody either.
      if (!text && id === "MPL-2.0") text = licence.text;
      if (!text || /<year>|<copyright holders>|<owner>/.test(text))
        fail(`${user} is published without its ${id} text. Take it from its repository into scripts/notices/ and name it in FROM_REPOSITORY.`);
      const row = rows.get(user) ?? { ids: new Set(), url: `https://crates.io/crates/${crate.name}/${crate.version}` };
      row.ids.add(id);
      rows.set(user, row);
      add(id, text, user);
    }
  }
  // cargo-about resolves features by itself and leaves out a crate or two that only
  // macros use; cargo's word on what is built is the one that counts.
  const missing = [...ships].filter((x) => !rows.has(x));
  if (missing.length) {
    const metadata = JSON.parse(run("cargo", [
      "metadata", "--manifest-path", manifest, "--locked", "--format-version", "1", "--filter-platform", TARGET,
    ]));
    for (const user of missing) {
      const c = metadata.packages.find((p) => `${p.name} ${p.version}` === user);
      const ids = c && choose(c.license, accepted);
      if (!ids) fail(`${user} is under "${c?.license}", which scripts/notices/about.toml does not accept.`);
      rows.set(user, { ids: new Set(ids), url: `https://crates.io/crates/${c.name}/${c.version}` });
      for (const id of ids) {
        const text = licenceFile(dirname(c.manifest_path), id);
        if (!text) fail(`${user} carries no ${id} text.`);
        add(id, text, user);
      }
    }
  }

  // Notices the crates carry beside their licence, for code they took from elsewhere.
  for (const { package: c } of about.crates) {
    const user = `${c.name} ${c.version}`;
    if (!ships.has(user)) continue;
    const dir = dirname(c.manifest_path);
    for (const f of readdirSync(dir).filter((f) => /^(notice|copyright)|third.?party/i.test(f) || (/^copying/i.test(f) && !Object.values(SAYS).some((r) => r.test(read(join(dir, f)))))))
      extras.push({ title: `${user}, its ${f}`, text: trimmed(read(join(dir, f))) });
  }

  // The bundle's packages.
  const js = new Map();
  for (const [user, p] of [...(await bundled())].sort(([a], [b]) => byName(a, b))) {
    const ids = choose(p.license, accepted);
    if (!ids) fail(`${user} is under "${p.license}", which scripts/notices/about.toml does not accept.`);
    js.set(user, { ids: new Set(ids), url: `https://www.npmjs.com/package/${p.name}/v/${p.version}` });
    for (const id of ids) {
      let text = licenceFile(p.dir, id);
      if (!text) fail(`${user} carries no ${id} text.`);
      // Vite's file goes on to the packages inside Vite the tool, which are not shipped.
      if (p.name === "vite") text = text.split("\n# Licenses of bundled dependencies")[0];
      add(id, text, `${user} (JavaScript)`);
    }
  }

  const table = (map) => {
    const names = [...map.keys()].sort(byName);
    const w = Math.max(...names.map((n) => n.length));
    return names.map((n) => {
      const ids = [...map.get(n).ids].sort((a, b) => accepted.indexOf(a) - accepted.indexOf(b)).join(" AND ");
      return `  ${n.padEnd(w)}  ${(ids + (map === rows && !linked.has(n) ? " *" : "")).padEnd(20)}  ${map.get(n).url}`;
    });
  };
  const count = (map) => {
    const n = {};
    for (const { ids } of map.values()) for (const id of ids) n[id] = (n[id] ?? 0) + 1;
    return accepted.filter((a) => n[a]).map((a) => `${a} ${n[a]}`).join(", ");
  };
  const mpl = [...rows].filter(([, r]) => r.ids.has("MPL-2.0")).map(([n]) => n).sort(byName);

  const sections = accepted.flatMap((id) =>
    [...texts.values()]
      .filter((t) => t.id === id)
      .map((t) => ({ ...t, users: [...t.users].sort(byName) }))
      .sort((a, b) => b.users.length - a.users.length || byName(a.users[0], b.users[0]))
      .map((t) => [RULE, `${id}, used by:`, wrap(t.users), THIN, "", t.text, ""].join("\n")),
  );

  const doc = [
    "REVIEWGLASS: THIRD-PARTY NOTICES",
    "",
    "ReviewGlass is licensed under the Apache License, Version 2.0 (the LICENSE file).",
    "The programs in its package also contain the work of others. This file names it and",
    "carries the licence texts and copyright notices that go with it.",
    "",
    "Made by scripts/notices.mjs; do not edit it by hand.",
    "",
    "What is inside",
    "  - reviewglass.exe, reviewglass-statusline.exe and reviewglass-hook.exe are compiled",
    "    from the Rust crates listed below, with the Rust standard library.",
    "  - The windows' pages, inside reviewglass.exe, contain the JavaScript packages listed",
    "    below.",
    "  - Microsoft's WebView2 loader is linked into reviewglass.exe. The WebView2 runtime",
    "    is not in the package: Windows 11 has it, and where it is missing the installer",
    "    fetches it from Microsoft, under Microsoft's own terms.",
    "  - The installer and the uninstaller are made with NSIS (https://nsis.sourceforge.io),",
    "    unmodified: zlib/libpng licence, and the Common Public License 1.0 for its LZMA",
    "    module, whose authors expressly permit linking it with other code. Its source is",
    "    at that address. They use Tauri's plug-in nsis_tauri_utils.",
    "  - The icons and the logo are ReviewGlass's own, and no fonts are included.",
    "",
    "Licences",
    `  Rust crates: ${count(rows)}.`,
    `  JavaScript packages: ${count(js)}.`,
    "  Where a component offers a choice of licences, the one named is the one used.",
    "",
    "Source code",
    "  Every component is used as published, and its source is at the address beside it.",
    `  That includes the ones under the Mozilla Public License 2.0${mpl.length ? ":" : " (none)."}`,
    ...(mpl.length ? wrap(mpl, 74).split("\n").map((l) => `  ${l}`) : []),
    "",
    RULE,
    RUST,
    "",
    "  * runs while ReviewGlass is compiled (a macro, or a part of one); listed because",
    "    code it writes can end up in the programs.",
    "",
    ...table(rows),
    "",
    RULE,
    JS,
    "",
    ...table(js),
    "",
    RULE,
    "LICENCE TEXTS",
    "",
    ...sections,
    RULE,
    "The Rust standard library (https://github.com/rust-lang/rust)",
    THIN,
    "",
    trimmed(read(join(own, "rust-std.txt"))),
    "",
    RULE,
    "Microsoft WebView2 loader (https://www.nuget.org/packages/Microsoft.Web.WebView2)",
    THIN,
    "",
    trimmed(read(join(own, "webview2-loader.txt"))),
    "",
    RULE,
    "nsis_tauri_utils, in the installer (https://github.com/tauri-apps/nsis-tauri-utils)",
    THIN,
    "",
    trimmed(read(join(own, "nsis-tauri-utils.txt"))),
    "",
    RULE,
    "FURTHER NOTICES THE COMPONENTS CARRY",
    "",
    ...extras.sort((a, b) => byName(a.title, b.title)).flatMap((e) => [RULE, e.title, THIN, "", e.text, ""]),
  ].join("\n");
  writeFileSync(out, doc);
  console.log(`THIRD-PARTY-NOTICES.txt: ${rows.size} crates (${linked.size} linked; ${count(rows)}), ${js.size} packages (${count(js)})`);
}

const args = process.argv.slice(2);
if (args.includes("--check")) await check(args.includes("--build"));
else await generate();
