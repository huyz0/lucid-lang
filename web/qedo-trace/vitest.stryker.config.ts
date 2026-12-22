// Mutation testing runs the library's own tests; the bank example needs the
// `qedo` command and the repository around it.
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: { globals: true, environment: "node", include: ["test/**/*.test.ts"] },
});
