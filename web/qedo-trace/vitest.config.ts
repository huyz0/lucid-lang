import { defineConfig } from "vitest/config";

export default defineConfig({
  // Generated adapters import the package by its name.
  resolve: {
    alias: {
      "@qedo/trace/explore": new URL("./src/explore.ts", import.meta.url).pathname,
      "@qedo/trace": new URL("./src/index.ts", import.meta.url).pathname,
    },
  },
  test: {
    globals: true,
    environment: "node",
    include: ["test/**/*.test.ts", "examples/**/*.test.ts", "wallet/*.test.ts", "stand/*.test.ts", "desk/*.test.ts"],
    coverage: {
      provider: "v8",
      include: ["src/**"],
      reporter: ["text-summary", "text"],
      thresholds: { lines: 95, statements: 95, functions: 95, branches: 90 },
    },
  },
});
