import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Relative paths, so the built page works from any folder or host; the
// renderer comes from source, so edits show up without a build.
export default defineConfig({
  base: "./",
  plugins: [react()],
  resolve: {
    alias: { "@lucid-lang/react": fileURLToPath(new URL("../lucid-react/src/index.ts", import.meta.url)) },
  },
  build: { chunkSizeWarningLimit: 2000 },
});
