#!/bin/sh
# Builds the checker and the source finder for the browser, into pkg/.
# It needs clang, since the source finder has C parsers.
set -eu
cd "$(dirname "$0")/../.."
wasm=target/wasm32-unknown-unknown/release
cargo build --release --locked -p qedo-wasm-viz --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir web/studio/pkg "$wasm/qedo_wasm_viz.wasm"

# The parsers include a few C headers that this target does not have. The crate
# tree-sitter-language has them, but the parsers' build scripts do not look there.
headers=$(cargo metadata --format-version 1 --locked |
  node -e '
    const { dirname, join } = require("node:path");
    const { packages } = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    const { manifest_path: at } = packages.find((p) => p.name === "tree-sitter-language");
    console.log(join(dirname(at), "wasm", "include"));')
CFLAGS_wasm32_unknown_unknown="-I$headers" \
  cargo build --release --locked -p qedo-wasm-sources --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir web/studio/pkg "$wasm/qedo_wasm_sources.wasm"
