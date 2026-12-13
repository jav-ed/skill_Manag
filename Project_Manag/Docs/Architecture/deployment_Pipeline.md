# Building skillmirror and installing it on g12

The tool is built on the machine that works on it (javPc, the runner) and only the finished binary goes to the production server g12. g12 never runs `cargo`: it has 7.8 GiB of RAM and 4 cores that the live services share. This follows the `ci-cd` skill, page "Rust binary tool", and its page "Where builds run".

## The path

`just g12 deploy` runs three steps from `Code/CI_CD/Steps/`, the same scripts a Woodpecker pipeline would call:

| Step | What it does |
|------|--------------|
| `01_Quality.sh` | `cargo fmt --check`, every test of the workspace with every feature, the build without the web view (`web_off`), Clippy with `-D warnings` |
| `02_Build.sh` | release build for `x86-64-v3`, then refuses the binary when it needs a newer glibc than g12 has, then runs `--version` and `--help` |
| `03_Install.sh` | copies to `~/.local/bin/skillmirror.tmp-...` on g12, moves it into place in one step, runs `--version` there |

`just g12 status` prints the version installed on g12. All values live in `Code/CI_CD/Config/env.env`.

## Values and why

- **Toolchain 1.99.1**: the stable that javPc and GitHub CI use. The floor in `Cargo.toml` (1.89) is checked by `just msrv`, not by this path.
- **CPU level `x86-64-v3`** (chosen 2026-12-13): javPc supports up to v3, g12 up to v4. The runner must run the binary it built, so v3 is the highest level both share.
- **glibc `2.41`**: g12 runs Debian 13 with glibc 2.41, javPc has 2.44. The build step reads the highest `GLIBC_x.y` the binary needs (2.39 on 2026-12-13) and fails when it is above 2.41.
- **Install path `/home/javed/.local/bin/skillmirror`**: that folder is on the PATH of the user `javed` on g12.

The machine facts are read from the `remote-helper` skill, page "Hardware of the two machines". When either machine changes, read the levels again and change `env.env` and this page together.

## What is not here

There is no `.woodpecker.yml`: the install runs by hand with `just g12 deploy`, because the repository lives on GitHub and no Woodpecker pipeline watches it. The web view (`--features web`) is not part of the g12 build.
