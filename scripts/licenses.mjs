// Collects what ends up in the installer and the licences it comes with. Most of them allow passing the programs on only
// together with their text. vite.config.ts puts the list into the page, which shows it under "Über Depesche".
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";

const PROJECT = join(import.meta.dirname, "..");
const TEXTS = join(import.meta.dirname, "licenses");
const LICENSE_FILE = /^(licen[cs]es?|copying|notice|copyright|unlicense)([-_.]|$)/i;

/** Packages that leave out their text: here is the file with it, or a package with the same one. */
const MISSING_TEXTS = {
  "alloc-stdlib": "alloc-no-stdlib",
  selectors: "cssparser",
  "stop-token": "async-trait",
  "webview2-com": "webview2-com.txt",
  "webview2-com-sys": "webview2-com.txt",
};

/** What no list of packages names. */
const OTHERS = [
  { name: "Rust", license: "MIT OR Apache-2.0", url: "https://www.rust-lang.org", file: "rust.txt" },
  { name: "Microsoft Edge WebView2 Loader", license: "BSD-3-Clause", url: "https://developer.microsoft.com/microsoft-edge/webview2", file: "webview2-loader.txt" },
  { name: "NSIS", license: "Zlib AND bzip2-1.0.6 AND CPL-1.0", url: "https://nsis.sourceforge.io", file: "nsis.txt" },
];

/** Tools that leave some of their own code in the page. */
const PAGE_TOOLS = ["tailwindcss", "vite"];

const json = (file) => JSON.parse(readFileSync(file, "utf8"));

/** Vite's text goes on with those of its own tools, which stay out of the page. */
const ownPart = (text) => text.split("\n# Licenses of bundled dependencies")[0];

/** The licence texts in a folder, and in the folder for them that some packages have. */
function textsIn(folder) {
  const files = readdirSync(folder, { withFileTypes: true }).filter(({ name }) => LICENSE_FILE.test(name));
  return files.flatMap((file) => {
    const path = join(folder, file.name);
    return file.isDirectory() ? readdirSync(path).map((name) => readFileSync(join(path, name), "utf8")) : [readFileSync(path, "utf8")];
  });
}

function crates() {
  const output = execFileSync("cargo", ["metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], {
    cwd: PROJECT,
    encoding: "utf8",
    maxBuffer: 2 ** 28,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const { packages, resolve } = JSON.parse(output);
  const byId = new Map(packages.map((crate) => [crate.id, crate]));
  const dependencies = new Map(resolve.nodes.map(({ id, deps }) => [id, deps]));
  const isMacro = ({ targets }) => targets.some(({ kind }) => kind.includes("proc-macro"));

  const used = new Set();
  const use = (id) => {
    if (used.has(id) || isMacro(byId.get(id))) return;
    used.add(id);
    for (const { pkg, dep_kinds } of dependencies.get(id)) {
      // build.rs compiles the code of SQLCipher into the app; other build dependencies only run while building
      if (dep_kinds.some(({ kind }) => kind === null) || byId.get(pkg).name === "sqlcipher-src") use(pkg);
    }
  };
  for (const { id, name } of packages) if (name === "depesche-desktop" || name === "depesche-setup") use(id);

  const textsOf = ({ name, manifest_path }) => {
    const folder = dirname(manifest_path);
    return name === "sqlcipher-src" ? [...textsIn(folder), ...textsIn(join(folder, "sqlcipher"))] : textsIn(folder);
  };
  const foreign = [...used].map((id) => byId.get(id)).filter(({ source }) => source !== null);
  return foreign.map((crate) => ({
    name: crate.name === "sqlcipher-src" ? "SQLCipher, SQLite und LibTomCrypt" : crate.name,
    version: crate.version,
    license: crate.license,
    url: crate.repository ?? `https://crates.io/crates/${crate.name}`,
    texts: textsOf(packages.find(({ name }) => name === MISSING_TEXTS[crate.name]) ?? crate),
  }));
}

function npmPackages() {
  const found = new Map();
  const use = (name, from) => {
    // types are gone once the page is built
    if (name.startsWith("@types/") || name === "csstype") return;
    let parent = from;
    while (!existsSync(join(parent, "node_modules", name, "package.json"))) {
      // an optional one that is not installed
      if (dirname(parent) === parent) return;
      parent = dirname(parent);
    }
    const folder = realpathSync(join(parent, "node_modules", name));
    if (found.has(folder)) return;
    const { version, license, homepage, dependencies, peerDependencies } = json(join(folder, "package.json"));
    found.set(folder, { name, version, license, url: homepage ?? `https://www.npmjs.com/package/${name}`, texts: textsIn(folder).map(ownPart) });
    if (!PAGE_TOOLS.includes(name)) for (const other of Object.keys({ ...dependencies, ...peerDependencies })) use(other, folder);
  };
  for (const name of [...Object.keys(json(join(PROJECT, "package.json")).dependencies), ...PAGE_TOOLS]) use(name, PROJECT);
  return [...found.values()];
}

/** Everything used, and each licence text once: the `texts` of a package are their places in the list. */
export function licenses() {
  const ownText = (file) => readFileSync(join(TEXTS, file), "utf8");
  const others = OTHERS.map(({ file, ...other }) => ({ ...other, version: null, texts: [ownText(file)] }));

  const known = new Map();
  const placeOf = (text) => {
    const key = text.replace(/\s+/g, " ").trim();
    if (!known.has(key)) known.set(key, { place: known.size, text: text.replaceAll("\r\n", "\n").trim() });
    return known.get(key).place;
  };
  const packages = [...others, ...crates(), ...npmPackages()].map(({ texts, license, ...used }) => {
    const missing = MISSING_TEXTS[used.name];
    const found = missing?.endsWith(".txt") ? [ownText(missing)] : texts;
    const places = [...new Set(found.filter((text) => text.trim() !== "").map(placeOf))];
    if (!license || places.length === 0) throw new Error(`${used.name} ${used.version} comes without its licence. Add it to scripts/licenses.mjs.`);
    return { ...used, license: license.replace(/\s*\/\s*/g, " OR "), texts: places };
  });
  packages.sort((a, b) => a.name.localeCompare(b.name, "de", { sensitivity: "base" }));
  return { packages, texts: [...known.values()].map(({ text }) => text) };
}
