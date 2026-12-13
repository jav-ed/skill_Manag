#!/bin/bash
# Run every non-mutating Rust quality gate before a release build.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$SCRIPT_DIR/../Lib/runtime.sh"

ci_prepare_rust
cd "$CI_PROJECT_DIR"

ci_heading "Rust quality gate"
echo "Repository: $CI_PROJECT_DIR"
echo "Checks: rustfmt, every test of the workspace with every feature, the build without the web view, Clippy with warnings denied"

ci_rust cargo fmt --all -- --check
# The workspace has four crates and the CLI is only its default member: a bare `cargo test` would skip the other three.
ci_rust cargo test --workspace --all-features --locked
ci_rust cargo test -p skillmirror --test web_off --locked
ci_rust cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

echo "Quality gate passed. No source file, test, format, or Clippy failure was ignored."
