import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";
import { fileURLToPath } from "node:url";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;
const __dirname = path.dirname(fileURLToPath(import.meta.url));

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
  // Vite 8's rolldown resolves scoped Fluent UI packages to their .d.ts type
  // declarations (via the top-level "typings" field) instead of the JS entry
  // point from "exports", then fails validating internal imports. Alias exact
  // package specifiers to the JS entry point, and subpath specifiers to the
  // package directory so nested imports (e.g. /lib/providers) still resolve.
  // @emotion/hash is aliased to a local shim because it ships TypeScript
  // source only and its node_modules files are inaccessible under OneDrive.
  resolve: {
    alias: [
      {
        find: /^@fluentui\/react-([\w-]+)$/,
        replacement: path.resolve(
          __dirname,
          "node_modules/@fluentui/react-$1/lib/index.js",
        ),
      },
      {
        find: /^@fluentui\/react-([\w-]+)\/(.+)$/,
        replacement: path.resolve(
          __dirname,
          "node_modules/@fluentui/react-$1/$2",
        ),
      },
      {
        find: /^@emotion\/hash$/,
        replacement: path.resolve(__dirname, "src/lib/emotion-hash.ts"),
      },
    ],
  },
}));
