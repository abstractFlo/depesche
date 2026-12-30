// Builds the installer: target/installer/Depesche-Setup-<version>.exe. On Windows as is; on Linux with what dev-windows.mjs
// needs, and `apt install nsis`.
//
// Tauri's bundler makes a plain installer around the app. Depesche's own setup (apps/setup) carries that inside, shows its
// window and lets the plain one work unseen.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const PROJECT = join(import.meta.dirname, "..");
const TARGET = "x86_64-pc-windows-msvc";
const RELEASE = join(PROJECT, "target", TARGET, "release");
const isWindows = process.platform === "win32";

const run = (program, args, options) => execFileSync(program, args, { cwd: PROJECT, stdio: "inherit", ...options });

const [, version] = /^version = "(.+)"$/m.exec(readFileSync(join(PROJECT, "Cargo.toml"), "utf8")) ?? [];
if (!version) throw new Error("Cargo.toml names no version");

const tauri = join(PROJECT, "node_modules/@tauri-apps/cli/tauri.js");
run(process.execPath, [tauri, "build", "--target", TARGET, "--bundles", "nsis", ...(isWindows ? [] : ["--runner", "cargo-xwin"])], { cwd: join(PROJECT, "apps/desktop") });

const plain = join(RELEASE, "bundle/nsis", `Depesche_${version}_x64-setup.exe`);
run("cargo", [...(isWindows ? [] : ["xwin"]), "build", "--release", "--target", TARGET, "--package", "depesche-setup"], { env: { ...process.env, DEPESCHE_INSTALLER: plain } });

const folder = join(PROJECT, "target/installer");
mkdirSync(folder, { recursive: true });
const installer = join(folder, `Depesche-Setup-${version}.exe`);
copyFileSync(join(RELEASE, "depesche-setup.exe"), installer);
console.log(installer);
