#!/bin/sh
# Build package/christmas-tree/christmas-tree.wasm and christmas-tree.zip.
set -e
cd "$(dirname "$0")"
docker build -q -t christmas-tree-build - < Dockerfile
docker run --rm -v "$PWD":/src -w /src -e CARGO_HOME=/src/target/cargo-home -e OWNER="$(id -u):$(id -g)" christmas-tree-build sh -c '
  trap "chown -R $OWNER /src/target /src/package /src/Cargo.lock" EXIT
  cargo build --release --lib --target wasm32-unknown-unknown &&
  wasm-tools component new target/wasm32-unknown-unknown/release/christmas_tree.wasm -o package/christmas-tree/christmas-tree.wasm'
rm -f christmas-tree.zip
(cd package && python3 -m zipfile -c ../christmas-tree.zip christmas-tree/plugin.json christmas-tree/christmas-tree.wasm)
solidcraft-cli plugin check christmas-tree.zip
