# Setup: Release process

How a version of `skillmirror` is published on GitHub. A pushed tag does the work: GitHub builds the Linux x86_64 binary on Ubuntu 22.04 (the oldest runner, so the binary also runs with an older glibc, 2.35 or newer), runs the tests, and publishes a GitHub Release. Nothing is built on our machines.

## What a release holds

- `skillmirror-X.Y.Z-linux-x86_64.tar.gz`: one folder with `skillmirror`, `LICENSE`, `README.md` and `THIRD_PARTY_LICENSES.txt`. The binary is the `dist` profile without the web view, like a plain `just install`.
- `SHA256SUMS`: the checksum of the archive.

`THIRD_PARTY_LICENSES.txt` holds the notices of the libraries in the binary, which their licences require. `cargo-about` writes it from `Code/Release/about.toml`; a library whose licence is not on that list stops the release.

## Cut a release

1. Raise `version` in `Cargo.toml`, run `cargo check` so `Cargo.lock` follows, and set `V=` in the README. Commit, push, and wait until `ci` is green.
2. Tag that commit and push the tag:

   ```sh
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

3. `release.yml` runs `just test` and `just package vX.Y.Z`, then publishes. It stops when the tag and `Cargo.toml` disagree, and when the unpacked binary does not start or reports another version.
4. Set the version on the install page of the docs site too.

`just package vX.Y.Z` does the same packing here, into `target/release-assets/`. It needs `jq` and `cargo-about` 0.9.2.

## Why not cargo-dist

The [distribution study](../Investigation/Rust_Stack/name_And_Distribution.md) planned cargo-dist. For one target a short script and workflow do the same, in the same shape as `refac` and `compressor`. cargo-dist is worth another look when there are more targets or installers.

## Watch

Ubuntu 22.04 runners are announced to retire on 2027-04-17. A newer runner raises the glibc the binary needs; say so in that release's notes and in the README.
