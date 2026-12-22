import { build, type Plugin } from "esbuild";
import { gzipSync } from "node:zlib";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";

// Most visits never need the source finder, so it stays compressed until then.
const compressed: Plugin = {
  name: "gzip",
  setup(bundler) {
    bundler.onLoad(
      { filter: /\.wasm$/, namespace: "file" },
      ({ path, suffix }) =>
        suffix === "?gzip"
          ? {
              contents: gzipSync(readFileSync(path), { level: 9 }),
              loader: "binary",
            }
          : undefined,
    );
  },
};

const bundle = async (entry: string) => {
  const result = (
    await build({
      entryPoints: [entry],
      write: false,
      bundle: true,
      minify: true,
      format: "iife",
      loader: { ".qed": "text", ".wasm": "binary", ".woff2": "dataurl" },
      plugins: [compressed],
      define: { "import.meta.url": '"file:///unused"' },
    })
  ).outputFiles[0];
  if (!result) throw Error("No bundle for " + entry);
  return result.text;
};

const page = readFileSync("index.html", "utf8");
const worker = await bundle("worker.ts");
const finder = await bundle("sources-worker.ts");
const css = await bundle("style.css");
const script = (await bundle("studio.ts"))
  .replaceAll("WORKER_SOURCE", () => JSON.stringify(worker))
  .replaceAll("SOURCE_FINDER", () => JSON.stringify(finder));
mkdirSync("dist", { recursive: true });
writeFileSync(
  "dist/index.html",
  page
    .replace("</head>", () => "<style>" + css + "</style></head>")
    .replace(
      "</body>",
      () =>
        "<script>" +
        script.replaceAll("</script", "<\\/script") +
        "</script></body>",
    ),
);
