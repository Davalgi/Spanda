#!/usr/bin/env bash
# Golden path for LLVM native codegen (requires clang and spanda-cli with llvm feature).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SPANDA="${SPANDA_BIN:-$ROOT/target/release/spanda}"
OUT="${TMPDIR:-/tmp}/spanda-llvm-golden"

if ! command -v clang >/dev/null 2>&1; then
  echo "clang not found; skip LLVM golden path" >&2
  exit 0
fi

cargo build -p spanda --release --features llvm

for SOURCE in examples/hello_world.sd examples/showcase/autonomous_rover/rover.sd; do
  if [[ ! -f "$SOURCE" ]]; then
    echo "skip missing $SOURCE" >&2
    continue
  fi
  OUT_BIN="${OUT}-$(basename "${SOURCE%.sd}")"
  "$SPANDA" check "$SOURCE"
  "$SPANDA" llvm-ir "$SOURCE" --out "${OUT_BIN}.ll"
  "$SPANDA" compile-native "$SOURCE" --out "$OUT_BIN"
  test -x "$OUT_BIN"
  echo "✓ LLVM golden path: $SOURCE -> $OUT_BIN"
done

# Run dispatch: a plain run uses native; options native cannot honour force the interpreter.
SOURCE=examples/hello_world.sd
if [[ -f "$SOURCE" ]]; then
  "$SPANDA" run "$SOURCE" --json 2>/dev/null | grep -q '"runtime: native' \
    || { echo "✗ plain run did not use the native runtime" >&2; exit 1; }
  if SPANDA_QUIET=1 "$SPANDA" run "$SOURCE" --json --enforce-certify 2>/dev/null | grep -q '"runtime: native'; then
    echo "✗ --enforce-certify ran on native and skipped certification" >&2
    exit 1
  fi
  if SPANDA_QUIET=1 "$SPANDA" run "$SOURCE" --runtime native --enforce-certify >/dev/null 2>&1; then
    echo "✗ --runtime native --enforce-certify should fail, not skip certification" >&2
    exit 1
  fi
  echo "✓ LLVM run dispatch: native by default, interpreter when enforcement is requested"
fi
