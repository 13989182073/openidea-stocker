#!/usr/bin/env bash
# Build the Stocker OpenIDEA plugin (Rust -> wasm32-wasip2 component).
# Usage: ./build.sh
set -euo pipefail
cd "$(dirname "$0")"

TC="$PWD/toolchain"
PREFIX="$TC/rust"
CARGO_HOME_DIR="$TC/cargo-home"

if [ ! -x "$PREFIX/bin/cargo.exe" ] && [ ! -x "$PREFIX/bin/cargo" ]; then
  echo "Rust 工具链未安装。先运行：bash toolchain/setup.sh" >&2
  exit 1
fi

# Cargo config (absolute paths, so it is regenerated on every build and never committed).
mkdir -p "$CARGO_HOME_DIR"
if command -v cygpath >/dev/null 2>&1; then
  WIN_PREFIX="$(cygpath -m "$PREFIX")"
else
  WIN_PREFIX="$PREFIX"
fi
cat > "$CARGO_HOME_DIR/config.toml" <<CFG
[source.crates-io]
replace-with = "ustc"

[source.ustc]
registry = "sparse+https://mirrors.ustc.edu.cn/crates.io-index/"

[net]
git-fetch-with-cli = true

[target.x86_64-pc-windows-gnullvm]
linker = "$WIN_PREFIX/lib/rustlib/x86_64-pc-windows-gnullvm/bin/rust-lld.exe"
CFG

export CARGO_HOME="$CARGO_HOME_DIR"
export PATH="$PREFIX/bin:$PREFIX/lib/rustlib/x86_64-pc-windows-gnullvm/bin:$PATH"

echo "[1/3] Rust unit tests (mock host)"
cargo test --manifest-path rust/Cargo.toml

echo "[2/3] Build wasm32-wasip2 component"
cargo build --release --manifest-path rust/Cargo.toml --target wasm32-wasip2

WASM="rust/target/wasm32-wasip2/release/openidea_stocker.wasm"
if [ ! -f "$WASM" ]; then
  echo "expected $WASM, got:" >&2
  ls rust/target/wasm32-wasip2/release/*.wasm >&2 || true
  exit 1
fi

echo "[3/3] Install into the linked plugin folder"
mkdir -p plugin/dist
cp "$WASM" plugin/dist/.plugin.wasm.tmp
mv -f plugin/dist/.plugin.wasm.tmp plugin/dist/plugin.wasm
ls -lh plugin/dist/plugin.wasm
echo "完成。OpenIDEA 监听 plugin/ 目录，会自动重载。"
