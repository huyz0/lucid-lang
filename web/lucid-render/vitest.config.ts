import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // Test against the renderer's source, so no build is needed first.
  resolve: {
    alias: { "@lucid-lang/react": fileURLToPath(new URL("../lucid-react/src/index.ts", import.meta.url)) },
  },
  test: {
    globals: true,
    environment: "node",
    include: ["test/**/*.test.{ts,tsx}"],
    coverage: {
      provider: "v8",
      include: ["src/**"],
      // The two-line entry point; CI runs the built command instead.
      exclude: ["src/bin.ts"],
      reporter: ["text-summary", "text"],
      thresholds: { lines: 95, statements: 95, functions: 95, branches: 90 },
    },
  },
});
