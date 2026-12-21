import { build } from "esbuild";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";

const bundle = async (entry: string) => {
  const result = (
    await build({
      entryPoints: [entry],
      write: false,
      bundle: true,
      minify: true,
      format: "iife",
      loader: { ".lucid": "text", ".wasm": "binary", ".woff2": "dataurl" },
      define: { "import.meta.url": '"file:///unused"' },
    })
  ).outputFiles[0];
  if (!result) throw Error("No bundle for " + entry);
  return result.text;
};

const page = readFileSync("index.html", "utf8");
const worker = await bundle("worker.ts");
const css = await bundle("style.css");
const script = (await bundle("studio.ts")).replaceAll("WORKER_SOURCE", () =>
  JSON.stringify(worker),
);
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
