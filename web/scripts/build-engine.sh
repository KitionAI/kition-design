#!/bin/sh
# Builds the Design engine (bindings/wasm) to WebAssembly into public/engine (or $DESIGN_ENGINE_OUT),
# where the editor loads it from its own package. Needs wasm-pack, and a C compiler for wasm32
# (Homebrew's llvm clang on macOS) for the engine's C dependencies.
set -eu
web="$(cd "$(dirname "$0")/.." && pwd)"
repo="$(cd "$web/.." && pwd)"
out="${DESIGN_ENGINE_OUT:-$web/public/engine}"
if toolchain="$(rustc --print sysroot 2>/dev/null)" && [ -d "$toolchain/lib" ]; then
  export DYLD_FALLBACK_LIBRARY_PATH="$toolchain/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
fi
if [ -z "${CC_wasm32_unknown_unknown:-}" ] && command -v brew >/dev/null 2>&1 && [ -x "$(brew --prefix llvm 2>/dev/null)/bin/clang" ]; then
  export CC_wasm32_unknown_unknown="$(brew --prefix llvm)/bin/clang"
fi
# wasm-pack runs cargo inside the crate's folder: keep the target directory absolute.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target}"
cd "$repo"
wasm-pack build bindings/wasm --target web --release --no-typescript --out-dir "$out"
rm -f "$out/.gitignore" "$out/package.json"
# The files the kit brings that are not in the engine (kit.json `resources`), and their lock, where a
# page reads them that no host keeps them for: Inter, and Droid Sans Fallback and Nanum Gothic, which
# the engine asks for once a design has Chinese or Japanese text, or Korean text.
node "${KITION_SDK_DIR:-$repo/../kition-sdk}/tools/resources.mjs" folder --kit "$repo" --out "$web/public"
