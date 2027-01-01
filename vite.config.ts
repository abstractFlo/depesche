import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { licenses } from "./scripts/licenses.mjs";

/** Gives the page the licences of everything used, always those of the versions it is built with. */
const licenseList: Plugin = {
  name: "licenses",
  resolveId: (id) => (id === "virtual:licenses" ? "\0licenses" : undefined),
  load: (id) => (id === "\0licenses" ? `export default JSON.parse(${JSON.stringify(JSON.stringify(licenses()))})` : undefined),
};

export default defineConfig({
  root: "ui",
  clearScreen: false,
  plugins: [react(), tailwindcss(), licenseList],
  // devUrl in apps/desktop/tauri.conf.json names the same port
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true },
});
