// Runs the app on Windows while the code lives in WSL.
//
// Vite stays in WSL, where file watching works; Windows reaches it through WSL's localhost forwarding.
// The Rust part is built in WSL too, for Windows, with cargo-xwin; only the finished program is copied to
// %LOCALAPPDATA%\depesche-dev and started there. A change to a Rust source rebuilds and restarts the app.
//
// One-time setup:
//   sudo apt install -y clang lld llvm
//   cargo install --locked cargo-xwin
//   rustup target add x86_64-pc-windows-msvc
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, watch } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";

const PROJECT = join(import.meta.dirname, "..");
const WATCHED_FOLDERS = ["apps", "crates"];
const DEV_URL = "http://127.0.0.1:1420";
const TARGET = "x86_64-pc-windows-msvc";
/** Lets the app run beside the installed one, with accounts of its own. */
const CONFIG = { identifier: "dev.abstractflo.mailapp" };
const EXECUTABLE = "depesche-desktop.exe";
const SETTLE_MS = 300;

const POWERSHELL = ["-NoProfile", "-NonInteractive", "-Command"];
const quote = (text) => `'${text.replaceAll("'", "''")}'`;

const localAppData = execFileSync("powershell.exe", [...POWERSHELL, "$env:LOCALAPPDATA"], { cwd: "/mnt/c", encoding: "utf8" }).trim();
const windowsFolder = `${localAppData}\\depesche-dev`;
const installFolder = execFileSync("wslpath", ["-u", windowsFolder], { encoding: "utf8" }).trim();

let vite;
/** The running app: its Windows process id and whether this script is the one ending it. */
let app;
let closing = false;

function log(message) {
  console.log(`[dev] ${message}`);
}

function finished(child) {
  return new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", (code) => resolve(code ?? 1));
  });
}

async function startVite() {
  vite = spawn(join(PROJECT, "node_modules/.bin/vite"), { cwd: PROJECT, stdio: "inherit" });
  vite.once("exit", () => close(1));
  while (!closing) {
    const ready = await fetch(DEV_URL).then((response) => response.ok, () => false);
    if (ready) return;
    await sleep(100);
  }
}

async function build() {
  const cargo = spawn("cargo", ["xwin", "build", "--target", TARGET, "--package", "depesche-desktop"], { cwd: PROJECT, stdio: "inherit", env: { ...process.env, TAURI_CONFIG: JSON.stringify(CONFIG) } });
  return (await finished(cargo)) === 0;
}

function copyToWindows() {
  mkdirSync(installFolder, { recursive: true });
  copyFileSync(join(PROJECT, "target", TARGET, "debug", EXECUTABLE), join(installFolder, EXECUTABLE));
}

async function startApp() {
  const executable = `${windowsFolder}\\${EXECUTABLE}`;
  const script = `$app = Start-Process -FilePath ${quote(executable)} -NoNewWindow -PassThru; "pid:$($app.Id)"; $app.WaitForExit()`;
  const host = spawn("powershell.exe", [...POWERSHELL, script], { cwd: installFolder, stdio: ["ignore", "pipe", "inherit"] });
  const started = { pid: undefined, stopping: false, exited: finished(host) };
  app = started;
  started.exited.then(() => {
    if (!started.stopping) close(0);
  });
  await new Promise((resolve) => {
    started.exited.then(resolve);
    createInterface({ input: host.stdout }).on("line", (line) => {
      const pid = /^pid:(\d+)/.exec(line)?.[1];
      if (!pid) return console.log(line);
      started.pid = pid;
      resolve();
    });
  });
}

async function stopApp() {
  const running = app;
  app = undefined;
  if (!running?.pid) return;
  running.stopping = true;
  try {
    execFileSync("taskkill.exe", ["/F", "/T", "/PID", running.pid], { cwd: "/mnt/c", stdio: "ignore" });
  } catch {
    // it had already ended
  }
  await running.exited;
}

async function restart() {
  try {
    if (!(await build())) return log("Build failed, waiting for the next change");
    if (closing) return;
    await stopApp(); // Windows locks the file of a running program
    copyToWindows();
    await startApp();
    log("App runs on Windows");
  } catch (error) {
    log(`Start failed, waiting for the next change: ${error.message}`);
  }
}

/** Runs restart() after changes have settled, one at a time, and once more for changes made meanwhile. */
function watchSources() {
  let timer;
  let queue = restart();
  const changed = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      queue = queue.then(restart);
    }, SETTLE_MS);
  };
  for (const folder of WATCHED_FOLDERS) {
    watch(join(PROJECT, folder), { recursive: true }, (_event, file) => {
      if (!file?.startsWith("desktop/gen")) changed();
    });
  }
  watch(PROJECT, (_event, file) => {
    if (file === "Cargo.toml") changed();
  });
}

async function close(code) {
  if (closing) return;
  closing = true;
  await stopApp();
  vite?.kill();
  process.exit(code);
}

process.on("SIGINT", () => close(0));
process.on("SIGTERM", () => close(0));

await startVite();
watchSources();
