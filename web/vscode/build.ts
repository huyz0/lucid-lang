// Bundles the extension, the page with the diagrams and the tests, and copies
// the examples that people can start from.
import { build, type BuildOptions } from "esbuild";
import { cpSync, rmSync } from "node:fs";
import { resolve } from "node:path";

rmSync("dist", { recursive: true, force: true });
const common: BuildOptions = {
  bundle: true,
  minify: true,
  logLevel: "warning",
};
const node: BuildOptions = {
  ...common,
  platform: "node",
  format: "cjs",
  external: ["vscode", "mocha"],
};
await Promise.all([
  build({
    ...node,
    entryPoints: ["src/extension.ts"],
    outfile: "dist/extension.cjs",
  }),
  build({
    ...common,
    entryPoints: ["src/page.tsx"],
    outfile: "dist/page.js",
    // The components come from their source. They must use the same React as
    // the page, not one that is installed beside them.
    alias: Object.fromEntries(
      ["react", "react-dom", "@dagrejs/dagre"].map((name) => [
        name,
        resolve("node_modules", name),
      ]),
    ),
    jsx: "automatic",
    define: { "process.env.NODE_ENV": '"production"' },
  }),
  build({
    ...node,
    minify: false,
    entryPoints: ["test/suite.ts"],
    outfile: "dist/test/suite.cjs",
  }),
]);
for (const name of ["transfer", "crossing", "request_reply", "lock"]) {
  cpSync(`../../examples/${name}.qed`, `dist/examples/${name}.qed`);
}
