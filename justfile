
# Build here, install on g12: `just g12 deploy` (Code/Just/g12.just).
mod g12 'Code/Just/g12.just'

default:
    @just --list

[doc('Delete all Scratch contents and recreate empty Agent_Tasks, Audit, Design, and Screenshots folders.')]
scratch-clean:
    bash Code/Development/Scratch/clean.sh

# Format every crate in place.
fmt:
    cargo fmt --all

# Fail when any crate is not formatted (used by check and CI).
fmt-check:
    cargo fmt --all -- --check

# Lint the whole workspace, all targets, with the web view built in; every warning is an error.
clippy:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Run all tests with nextest, the web view built in, then the doc tests (nextest does not run those).
# One run of the tests of a build without the web view: `cargo test -p skillmirror --test web_off`.
test:
    cargo nextest run --workspace --all-features --locked
    cargo nextest run -p skillmirror --test web_off --locked
    cargo test --doc --workspace --all-features --locked

# Fail when a Rust file has more than 300 code lines (tokei, see loc_gate.sh).
loc-gate:
    #!/usr/bin/env bash
    set -euo pipefail
    # Tracked plus not-yet-committed files; anything matched by .gitignore is skipped.
    files=()
    while IFS= read -r -d '' file; do
        if [ -f "$file" ]; then
            files+=("$file")
        fi
    done < <(git ls-files -z --cached --others --exclude-standard -- '*.rs')
    if [ "${#files[@]}" -eq 0 ]; then
        echo "loc-gate: git lists no .rs files, nothing to check" >&2
        exit 2
    fi
    bash Code/Development/Scripts/loc_gate.sh "${files[@]}"

# The optional parts stay optional: the report crate builds without its server, the command line with and without the `web` feature.
check-features:
    cargo check --locked -p skillmirror-web
    cargo check --locked -p skillmirror
    cargo check --locked -p skillmirror --features web

# Fail when skillmirror-core (normal dependencies, all features) pulls in tokio: core stays synchronous.
check-deps:
    #!/usr/bin/env bash
    set -uo pipefail
    # The package must resolve first, otherwise a typo in the name would look like a pass.
    if ! cargo tree --locked -p skillmirror-core --depth 0 >/dev/null; then
        echo "check-deps: cannot read the dependency tree of skillmirror-core (package missing or Cargo.lock out of date)" >&2
        exit 1
    fi
    err=$(mktemp)
    trap 'rm -f "$err"' EXIT
    # A tokio in the tree prints an inverted tree whose first line is "tokio v...". No tokio in the
    # tree makes cargo fail ("did not match any packages") or print nothing: both are a pass.
    if tree=$(cargo tree --locked -p skillmirror-core -e normal --all-features -i tokio 2>"$err"); then
        status=0
    else
        status=$?
    fi
    if printf '%s\n' "$tree" | grep -q '^tokio v'; then
        echo "check-deps: skillmirror-core depends on tokio, but core must stay synchronous. Reverse path:" >&2
        printf '%s\n' "$tree" >&2
        exit 1
    fi
    if [ "$status" -ne 0 ] && ! grep -q 'did not match any packages' "$err"; then
        echo "check-deps: 'cargo tree -i tokio' failed for an unexpected reason:" >&2
        cat "$err" >&2
        exit 1
    fi
    echo "check-deps: ok, skillmirror-core does not depend on tokio"

# Supply chain: advisories, licences, bans and sources (needs cargo-deny, see deny.toml).
deny:
    cargo deny --locked check

# Build the web interface (Ui/) and copy it to Crates/Web/assets/ui/ (needs node 22.12+); `just ui-check` fails when the committed copy is stale.
ui:
    bash Code/Development/Web/build_Ui.sh

ui-check:
    bash Code/Development/Web/build_Ui.sh --check

# Install the skillmirror binary from this checkout into ~/.cargo/bin, without the web view.
install:
    cargo install --path Crates/Cli --locked
    @echo "Tab completion is a separate one-time step: see 'Tab completion' in the README (one line in your shell startup file)."

# The same with the web view (`skillmirror web`) built in.
install-web:
    cargo install --path Crates/Cli --locked --features web
    @echo "Tab completion is a separate one-time step: see 'Tab completion' in the README (one line in your shell startup file)."

# Build and pack the download of a version, such as `just package v0.1.0` (the release workflow runs this too).
package tag:
    bash Code/Release/package_Release.sh {{tag}}

# The local gate before a commit: format, lint, tests, file size and the core-without-tokio rule.
check: fmt-check clippy test loc-gate check-deps check-features

# Compile against the declared minimum Rust version (run `rustup toolchain install 1.89` once).
msrv:
    rustup run 1.89 cargo check --locked --workspace --all-features

# Replay the 131 Go-oracle scenarios against a skillmirror binary and classify the differences (needs the oracle, see Code/Development/Parity/README.md; about 1 minute).
parity binary="target/debug/skillmirror":
    cargo build --locked -p skillmirror
    bash Code/Development/Parity/check_Parity.sh {{binary}}

# A shell in a fresh throwaway home with a vault and projects in different states (stage: lab or first-run); see Code/Development/World/README.md.
world stage="lab":
    cargo build --locked -p skillmirror
    SKILLMIRROR_BIN=target/debug/skillmirror bash Code/Development/World/enter_World.sh {{stage}}

# Build that world and check that the skillmirror binary reads every state as it was built to be read.
world-check binary="target/debug/skillmirror":
    cargo build --locked -p skillmirror
    bash Code/Development/World/check_World.sh {{binary}}
