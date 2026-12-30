// Writes the TypeScript types of everything that crosses between Rust and the page.
import { execFileSync } from "node:child_process";
import { rmSync } from "node:fs";
import { join } from "node:path";

const project = join(import.meta.dirname, "..");
const target = join(project, "ui/src/core/bindings");

rmSync(target, { recursive: true, force: true });
execFileSync("cargo", ["test", "--quiet", "-p", "depesche-domain", "-p", "depesche-application", "--features", "typescript", "export_bindings"], {
  cwd: project,
  stdio: ["ignore", "ignore", "inherit"],
  env: { ...process.env, TS_RS_EXPORT_DIR: target, TS_RS_LARGE_INT: "number" },
});
