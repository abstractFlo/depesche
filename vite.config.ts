import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "ui",
  clearScreen: false,
  plugins: [react(), tailwindcss()],
  // devUrl in apps/desktop/tauri.conf.json names the same port
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true },
});
