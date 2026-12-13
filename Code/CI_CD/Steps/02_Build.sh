#!/bin/bash
# Build the locked optimized binary and verify its operator-facing CLI.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$SCRIPT_DIR/../Lib/runtime.sh"

ci_prepare_rust
ci_require_value CI_BINARY_NAME
ci_require_value CI_TARGET_CPU
cd "$CI_PROJECT_DIR"

ci_heading "Build Rust release binary for $CI_TARGET_CPU"
# An inherited RUSTFLAGS would replace the encoded flags, so the level is set here only.
unset RUSTFLAGS
export CARGO_ENCODED_RUSTFLAGS="-C"$'\x1f'"target-cpu=$CI_TARGET_CPU"
ci_rust cargo build --locked --release

BINARY="$CI_PROJECT_DIR/target/release/$CI_BINARY_NAME"
if [[ ! -x "$BINARY" ]]; then
  echo "Cargo reported success but the configured executable is missing at $BINARY. Confirm CI_BINARY_NAME matches the Cargo binary target." >&2
  exit 1
fi

# The binary runs on a host with an older glibc than the runner: the highest GLIBC_x.y symbol it needs must not pass the host's.
ci_require_command objdump
ci_require_value CI_TARGET_GLIBC
needed="$(objdump -T "$BINARY" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -1)"
if [[ -n "$needed" && "$(printf '%s\n%s\n' "$needed" "$CI_TARGET_GLIBC" | sort -V | tail -1)" != "$CI_TARGET_GLIBC" ]]; then
  echo "The binary needs glibc $needed but the host has $CI_TARGET_GLIBC (CI_TARGET_GLIBC). It would not start there." >&2
  exit 1
fi
echo "glibc: the binary needs ${needed:-none} at most; the host has $CI_TARGET_GLIBC."

"$BINARY" --version
"$BINARY" --help >/dev/null
echo "Release binary built and its version/help commands succeeded: $BINARY"
