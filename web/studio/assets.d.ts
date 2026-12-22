declare module "*.qed" {
  const source: string;
  export default source;
}
declare module "*.wasm?binary" {
  const bytes: Uint8Array<ArrayBuffer>;
  export default bytes;
}
declare module "*.wasm?gzip" {
  const bytes: Uint8Array<ArrayBuffer>;
  export default bytes;
}
declare const WORKER_SOURCE: string;
declare const SOURCE_FINDER: string;
