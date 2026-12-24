import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react()],
  // a test build (`scripts/test-build.ps1`) shows what is only tried yet: the games
  define: { __TEST_BUILD__: JSON.stringify(!!process.env.HUBDECK_TEST_BUILD) },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available; 1460, not the template's
  //    1420, which other Tauri apps on the same computer use (docs/KNOWLEDGE.md)
  server: {
    port: 1460,
    strictPort: true,
    host: host || false,
    // the changelog of the repository is read by "What's new"
    fs: { allow: [".."] },
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1461,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
