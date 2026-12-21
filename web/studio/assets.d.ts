declare module "*.lucid" {
  const source: string;
  export default source;
}
declare module "*.wasm?binary" {
  const bytes: Uint8Array<ArrayBuffer>;
  export default bytes;
}
declare const WORKER_SOURCE: string;
