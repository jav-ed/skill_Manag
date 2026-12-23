#!/usr/bin/env bash
# Build and pack the download of one version: `just package v0.1.0`. The release workflow runs the same.
# Writes target/release-assets/skillmirror-X.Y.Z-linux-x86_64.tar.gz and SHA256SUMS.
set -euo pipefail

fail() { printf 'package_Release: %s\n' "$1" >&2; exit 1; }

tag="${1-}"
[[ $# == 1 && "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "expected one tag such as v0.1.0, got '$*'."
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

version="$(cargo metadata --locked --no-deps --format-version 1 \
    | jq -er '.packages[] | select(.name == "skillmirror") | .version')"
[[ "$tag" == "v$version" ]] || fail "tag $tag does not match version $version in Cargo.toml."
[[ "$(uname -sm)" == 'Linux x86_64' ]] || fail "this builds on Linux x86_64 only, not on $(uname -sm)."
cargo about --version >/dev/null 2>&1 \
    || fail "cargo-about is missing. Run: cargo install cargo-about --version 0.9.2 --locked --features cli"

target=x86_64-unknown-linux-gnu
name="skillmirror-$version-linux-x86_64"
out=target/release-assets
rm -rf -- "$out"
mkdir -p "$out/$name"

# Without the web view, like a plain `just install`.
cargo build --locked --profile dist --target "$target" --target-dir target -p skillmirror
cp "target/$target/dist/skillmirror" LICENSE README.md "$out/$name/"

# The libraries in the binary require their licence texts to travel with it.
cargo about generate --locked --fail -c Code/Release/about.toml -m Crates/Cli/Cargo.toml \
    -o "$out/$name/THIRD_PARTY_LICENSES.txt" Code/Release/notices.hbs

tar -C "$out" -czf "$out/$name.tar.gz" "$name"
rm -rf -- "${out:?}/$name"
(cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS)

# Unpack it again and start the program, so a broken archive never gets published.
check="$(mktemp -d)"
trap 'rm -rf -- "$check"' EXIT
(cd "$out" && sha256sum --check --quiet SHA256SUMS)
tar -C "$check" -xzf "$out/$name.tar.gz"
got="$("$check/$name/skillmirror" --version)"
[[ "$got" == "skillmirror $version" ]] || fail "the packed binary says '$got', expected 'skillmirror $version'."
echo "$out/$name.tar.gz ($(du -h "$out/$name.tar.gz" | cut -f1))"
