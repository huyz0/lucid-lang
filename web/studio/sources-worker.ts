import bytes from "./pkg/qedo_wasm_sources_bg.wasm?gzip";
import init, { Repository } from "./pkg/qedo_wasm_sources.js";

/** The files of a repository first, then texts and questions in any order. */
export type FinderInput =
  | { files: string[]; links: string[] }
  | { path: string; text: string }
  | { path: string; error: string }
  | { model: string; source: string };
export type FinderOutput = { answer: string } | { failed: string };

const send = (output: FinderOutput) => {
  postMessage(output);
};
async function load(files: string[], links: string[]) {
  const stream = new Blob([bytes])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  await init({ module_or_path: new Response(stream).arrayBuffer() });
  return new Repository(files, links);
}
let loading: Promise<Repository> | undefined;
async function handle(data: FinderInput) {
  if ("files" in data) {
    loading = load(data.files, data.links);
    await loading;
    return;
  }
  const repository = await loading;
  if (!repository) throw Error("No repository");
  if ("text" in data) repository.provide(data.path, data.text);
  else if ("error" in data) repository.unavailable(data.path, data.error);
  else send({ answer: repository.bindings(data.model, data.source) });
}
onmessage = ({ data }: MessageEvent<FinderInput>) => {
  handle(data).catch((error: unknown) => {
    send({ failed: error instanceof Error ? error.message : String(error) });
  });
};
