# Handoff: current state

*The Rust workspace as built: crate layout, how a write flows through the engine, the invariants that keep user data safe, the command surface, measured numbers, tool availability and known gaps. Open it before changing code. Why a design was chosen is in the decision record; this file says what exists.*

## Workspace

Cargo virtual workspace, edition 2024, `rust-version = 1.89` (it was 1.88 until 2026-10-08, when `just msrv` showed that `serde-saphyr` 1.3 needs 1.89), resolver 3, strict `[workspace.lints]` in the root `Cargo.toml` (`unsafe_code` forbidden; clippy `all` denied, `pedantic` warned; `unwrap_used`, `expect_used`, `indexing_slicing`, `let_underscore_must_use`, `print_stdout` denied; `unreachable_pub` warned). Tests may unwrap (`cfg_attr(test, allow(...))`), `Crates/Cli/src/output` is the only place allowed to print.

| Crate | Package | Role |
|---|---|---|
| `Crates/Core` | `skillmirror-core` | Engine. Synchronous, terminal-free, no async (`just check-deps` fails if `tokio` enters its tree). |
| `Crates/Cli` | `skillmirror` | The binary. clap derive, plain and `--json` output, exit codes, PTY tests. |
| `Crates/Tui` | `skillmirror-tui` | The interactive interface. Public API is only `run(Launch)`, `Launch`, `TuiError`. |
| `Crates/Web` | `skillmirror-web` | The views that open in a browser: the static report (`render_report`, `maud`) and the local server (`skillmirror web`, `axum` + `tokio`) behind the cargo feature `server`, which the Cli turns on by default (feature `web`; `cargo build --no-default-features -p skillmirror` leaves it out and `just check-features` keeps that build working). `build.rs` embeds the files of `assets/ui/` with `include_bytes!`. |
| `Ui/` | not a crate | The web interface: Astro shell, Solid views, `lucide-solid`, Motion; built with node 22.12 or newer (`Code/Development/Web/build_Ui.sh`), built files committed in `Crates/Web/assets/ui/` so `cargo build` and `cargo install` need no node. Meets Rust only in the JSON API (`Docs/Architecture/web_Api.md`, pinned by `Crates/Web/src/server/tests/read.rs`) and in those files. |
| `Crates/Testkit` | `skillmirror-testkit` | `World`: throwaway vault (git repo), scan root with projects and an isolated `HOME`/XDG environment. |

### Core modules (`Crates/Core/src`)

| Module | What it does |
|---|---|
| `config/` | Vault pointer file (stored as bytes), `<vault>/config.yaml` (`VaultConfig`: `root`, `mandatory`, `exclude_dirs`, `exclude_paths`, `profiles` with `extends`/`groups`/`skills`/`exclude`; `deny_unknown_fields`; validated whenever read), `Settings` (precedence flag > env `SKILLMIRROR_VAULT`/`SKILLMIRROR_ROOT` > pointer/vault config; legacy `SKILL_MANAG_*` variables are a hard error), `save_config` (edits the YAML text in place), `migrate` (old pointer file to new), `Dirs` (XDG directories). |
| `vault/` | `discover`: a skill is a folder containing `SKILL.md`, the folders above it are its groups (any depth since 2026-10-15, no cap and no `TooDeep`); names unique vault-wide; a group may not share a name with a skill. `read_files`: one `git ls-files -z --stage` spawn for the whole vault. |
| `scan/` | Parallel walk with the `ignore` crate over the canonical root; finds `.agents/skills`; prune list and `exclude_*`; `first_link_above` (refuses symlinked `.agents`/`skills`); non-UTF-8 names and leftover `.stage-*`/`.trash-*` folders become issues, not silent skips. |
| `plan/` | Per target: compare size, then bytes, then mode; remember a destination `Snapshot` (length, mode, mtime per entry). Errors per target (`SkillFileNotTracked`, `SkillFolderIsLink`, ...) never stop the others. |
| `apply/` | Writes the plan with a bounded rayon pool. See "How a write flows". |
| `agents/` | The AGENTS.md of a project (contract Q57 to Q64): `text.rs` (`<vault>/project-files/AGENTS.md` or the built-in rules in `builtin.md`), `seed.rs` (writes the built-in text into the vault, never over a file), `block.rs` (markers, the closing note, FNV-1a checksum over text and note, finding the block), `inspect.rs` (the state of a file), `plan.rs` (`plan_agents`, `refuse_missing_skills`, the diff), `apply.rs` (stage, swap, compare, keep the old file), `error.rs`. Core stays synchronous. |
| `backup/` | Backup store (`Backups`, `Run`, `Entry`; an entry about a single file has `Subject::Agents`, see `file_entry.rs` and `undo_file.rs`) and `undo`. Every writing command keeps what it replaces or removes in `<state>/backups/<run-id>/<n>/`; `undo` is itself a run, so a second `undo` redoes it. Contract Q34. |
| `ops/` | What front ends call: `Workspace::open/scan`, `plan_sync`, `plan_push`, `plan_install` (add/init), `delete` (takes an optional backup `Run`), `installed`, `status`, `diff`, `doctor`, `bridge`, `resolve` (names, groups, profiles to skills). |
| `events.rs` | `Observer` callback with `Event::{ScanFinished, TargetDone}`; the CLI, the TUI and a future web view share it. |
| `error.rs` | `Error` (one variant per module) and the `Hint` trait (a second line telling the user what to do). |

### How a write flows

1. `Workspace::open` discovers the vault and reads the git file list; `scan` finds the targets.
2. `plan_*` builds a `Plan`: one entry per target with `Create`, `Update` or `Unchanged` and the snapshot of what is there now.
3. `apply` stages each changed skill in `<project>/.agents/.stage-<run>-<index>` (outside `skills/`, so no agent ever lists a half-built copy), copying the git-tracked source files with their permission bits.
4. New skill: `renameat2(NOREPLACE)`. Existing skill: `renameat2(EXCHANGE)`, then the old copy (now at the stage path) is compared with the snapshot. If someone changed it in between, the exchange is undone and the target fails with `DestinationChanged`, so a concurrent edit survives.
5. The old copy is deleted. If that fails the skill is still correct and the problem is reported as a `Leftover` warning with the path.
6. `delete` renames the folder to `<project>/.agents/.trash-<run>-<index>` first (one atomic step out of `skills/`), then removes it.
7. A failing target never stops the others. Exit code 4 reports a partial run.

No `fsync` is called: the writes are crash-safe (a killed process leaves no half skill) but not power-loss-safe. This is documented in the doc comment of `apply` and accepted because the skills are git-tracked copies that the next sync restores.

### Safety invariants (each has tests; keep them)

- Never write through a symlink: `.agents` or `.agents/skills` being a link is a hard error for plan, apply and delete (contract Q33). A symlinked skill folder can still be removed with `delete --project` (only the link goes).
- Skill names are one plain path component (`validate_name`): no separators, no leading dot, never empty. The Go tool removed `.agents` for `delete ..`.
- A skill whose `SKILL.md` or any listed file is not tracked by git is a hard error and nothing of it is copied; tracked symlinks and gitlinks are refused.
- An update that finds the destination changed after planning fails that target and restores the previous state (`DestinationChanged`).
- A failed create in a new project gives back the directories this run made for it only when every target of that project failed (apply creates `skills/` once per project before the pool starts).
- Config files are validated on read even when a flag overrides the value (contract Q32); a malformed `config.yaml` is never replaced silently.
- `save_config` edits only the keys it owns, follows a symlinked config, keeps CRLF and a BOM; comments inside the replaced list go with the old items.

## Command surface

Global options on every command: `--vault <DIR>`, `--root <DIR>`. No subcommand: opens the TUI when stdin and stdout are terminals, otherwise prints the help to stderr and exits 2.

| Command | Does |
|---|---|
| `sync [SKILL]... [--group P] [--profile N] [--project DIR] [--dry-run] [--check] [-y] [--json] [--all]` | Update the skills a project already has (opt-in rule: never adds one); the scope words limit it (contract Q51) |
| `push [SKILL]... [--project DIR] [same flags]` | Install the `mandatory` skills into every project that has a skills directory; a named skill must be mandatory |
| `list [--json]` | Every installed skill folder |
| `delete <NAME> [--project DIR] [--dry-run] [-y] [--json]` | Remove one skill from one or all projects |
| `skills [--group PATH] [--json]` | The vault's skills grouped by folder |
| `info SKILL [--json]` | One skill from every side: group, description, copied and untracked files, profiles, and its state in each project (contract Q52) |
| `new NAME [--group P] [--description T] [--dry-run] [--json]` | Create a skill in the vault from a template, staged in git, never committed (contract Q53) |
| `adopt NAME --from PROJECT [--group P] [--dry-run] [--json]` | Copy a project's skill folder into the vault, staged, never committed (Q53) |
| `vault init DIR [--root DIR] [--use] [--dry-run] [--json]` | Make a new vault (git repository plus `config.yaml`) and the default-vault pointer when there is none (Q53) |
| `config show [--json]`, `config path`, `config root DIR [--dry-run]` | The settings and where each came from; the config path; set `root:` (contract Q54) |
| `mandatory list`, `mandatory add SKILL...`, `mandatory remove SKILL...` | Show or edit the mandatory list without rewriting the rest of `config.yaml` (Q54) |
| `doctor [--json]` | Read-only health check of the machine, configuration, vault, skill headers and scan root; exit 0 / 1 warnings / 3 errors (contract Q43) |
| `web [--allow-write] [--port N] [--open] [--idle-timeout M]` | Serves the views live on 127.0.0.1 behind a one-time link; with `--allow-write` sync, push and undo from the browser, each with its plan first (contract Q56) |
| `report [-o FILE] [--open]` | Writes one self-contained HTML report: matrix, vault tree, skill cards with diffs, filter, dark mode (contract Q50) |
| `bridge [--dry-run] [--yes] [--all] [--json]` | Links `.claude/skills` to `../.agents/skills` in every project where the vault config lists `targets: [claude]`; never replaces anything; `add` and `init` do it for their project (contract Q44) |
| `diff [SKILL] [--project DIR] [--stat] [--json]` | Read-only: the lines a sync would bring in and take away, per file (contract Q42) |
| `status [SKILL]... [--group P] [--profile N] [--project DIR] [--all] [--json]` | Read-only: how every project stands against the vault (differs from the vault, mandatory missing, not in the vault, failed); exit like `--check` (contract Q41) |
| `add [SKILL]... [--group P] [--profile N] [--project DIR] [--dry-run] [-y] [--json]` | Install skills, groups or profiles into an existing project |
| `init <DIR> [SKILL]... [--group] [--profile] [--no-git] [--no-scaffold] [--no-mandatory] [--no-agents-md] ...` | Create a project directory (git repository on `main`, mandatory skills plus a selection, AGENTS.md, doc-start scaffold; Q70) |
| `agents status [--project DIR] [--all] [--json]` | Read-only: the AGENTS.md of every project (current, outdated, edited, missing, no block, broken, problem); exit 1 when any is not current, 4 for a file it cannot use (contract Q57 to Q59) |
| `agents seed [--dry-run] [--json]` | Writes the built-in text to `<vault>/project-files/AGENTS.md` so it can be edited; stops with 3 when the file is there (contract Q63). `status` then says in one line how many blocks are behind, and `doctor` checks the text (Q64) |
| `agents sync [--project DIR] [--force] [--dry-run] [--diff] [-y] [--all] [--json]` | Rewrites the autogenerated block where the text changed; an edited block stops that project unless `--force`; backup run of kind `agents` |
| `agents add [--project DIR] [--dry-run] [--diff] [-y] [--json]` | Makes the file, or puts the block in front of a file that has none; never overwrites (Q59) |
| `undo [RUN] [--project DIR] [--skill NAME] [--dry-run] [-y] [--json]` | Bring a run back (default: the newest); undoing is a run too, so a second `undo` redoes it |
| `history [--json]` | The runs in the backup store, newest first |
| `migrate [--retire]` | Copy the old tool's vault pointer to this tool |
| `completions <shell>` | Shell completions |
| `tui` | The interactive interface |

Exit codes: `0` clean, `1` drift found by `--check`, `2` usage error (also: writing without `--yes` and without a terminal), `3` hard error, `4` partial failure. Writing commands ask for confirmation in a terminal; without a terminal they require `--yes` or refuse.

## Web server

`skillmirror web`: tokio multi-thread runtime (2 workers) under a synchronous `serve()`; binds `127.0.0.1` only; prints a link with a one-time token that the first request trades for an `HttpOnly; SameSite=Strict` cookie. Every request passes `guard::check`: cookie, `Host` equal to `127.0.0.1:<port>` or `localhost:<port>` (a page on a rebound name is refused), `Origin` and `Sec-Fetch-Site` from the same site, and for a change `Content-Type: application/json` plus `X-Skillmirror: 1`; bodies are limited to 64 KB; there is no CORS; the CSP forbids inline script and style (a test walks every built page, the browser check fails on a violation). Read endpoints are GETs over `ops::*`; `--allow-write` unlocks `plan`, `apply` and `undo-plan`. A plan is built from the disk now, kept 15 minutes (8 at most), taken out when applied (single use), and the job runs exactly that plan through `spawn_blocking` (the engine is synchronous), one job at a time (a second `apply` while one runs is refused). The server ends on Ctrl-C (the handler is registered before the link is printed, so an immediate Ctrl-C is a clean exit 0) or after `--idle-timeout` minutes (default 120) without a request. The security list and the reasons are in `Docs/Architecture/front_Ends.md`; the guards were proved by mutation (`Code/Development/Gate/check_Mutation.sh`).

## TUI

ratatui 0.30 on the `termina` backend through `ratatui-termina` (crossterm 0.29 stalls on input bursts of about 1 KB, which a mouse sweep or a paste produces). Own input layer (`input.rs`, `binding.rs`, `hit.rs`), `tui-input` for text fields, `nucleo-matcher` for the fuzzy filter, an OSC 8 link via `CellDiffOption::ForcedWidth`. Background work (scan, plan, apply, delete, the wizard's look at a vault) runs in threads and reports over one mpsc channel; every report carries a job id and the app hears only the job its screen waits for (contract Q36); events are coalesced and the tick runs only while something animates. Screens: menu (one line per entry when two would not leave room for the text), work screens (agents: one row per project with the state of its AGENTS.md, then like sync; contract Q62; sync and push: select, plan, confirm with the files that would be removed and `v` for the changes side by side (Q49, Q72; `v` on a row of the list opens the same page for that skill), run, results; delete: select, confirm, run, results; the results page names the backup run; `i` lists the scan problems), list, skills (the vault's skills with a detail card, read-only; Q55), add and init (folder picker, name field, skill rows, plan, confirm, install, links; contract Q48), history (backup runs, undo question, results; Q47), setup wizard (vault and root with a folder picker, mandatory skills, save), help overlay. Mouse works everywhere. The app is tested by driving `App` with synthetic input against a `TestBackend` (insta snapshots in `Crates/Tui/src/tests/snapshots/`) and, for the real terminal path, with portable-pty and vt100 in `Crates/Cli/tests/interface.rs`.

## Numbers (measured on the user's real data, read-only)

- Real vault: 24 skills in the vault; the tree under the scan root holds 436 installed skill folders in 65 projects, the same count as the Go tool.
- Scan: about 0.7 s for the whole root with the Rust tool; the Go dry run took 4.8 to 7 s in the same comparison (13 s cold earlier, 1.5 s warm on a smaller tree). Plain `find` with the same pruning needs about 1.6 s, so the directory walk dominates; the Rust walk is parallel.
- Plan: comparing all 395 targets (the earlier measurement) took 38 ms; apply of all of them 274 ms with 8 threads.
- Timed again on 2026-10-08 with `hyperfine` (release build, warm cache, a synthetic tree of 60 projects with 420 installed skills in 840 folders, 40 vault skills, `node_modules` and deep source folders in every project; the container, not the user's machine): `sync --dry-run` 21 ms, `status` 22 ms, `list` 7 ms, `diff --stat` 98 ms, `report -o -` (everything, with diffs) 109 ms, peak memory 7 to 13 MB; the frozen Go tool's `--dry-run` on the same tree 882 ms and 15 MB, so about 40 times slower than the Rust dry run. The scan line, the events and the new commands cost nothing visible.

## Parity with the Go tool

131 oracle scenarios: 90 match, 41 expected divergences (each cites a contract Q-id), 0 unexpected, run on 2026-10-08 on the head of the merged work against that head's own build (`just parity`, about one minute; as root, which makes three read-only scenarios behave differently: as a normal user it was 87 / 44 / 0). Material: `Docs/Investigation/Parity_Oracle/` (setup, table, report) and `Code/Development/Parity/` (harness). The Go source is no longer in the tree; the harness rebuilds the oracle from commit `c7310f9` (reachable through `main`; the tag `go-oracle` is not pushed yet). Pitfall: `just parity` takes the binary path as an argument; a copy left in `Scratch/Oracle/` is stale after the next build, so pass `target/debug/skillmirror`.

## Tools

Used by `Code/Development/Gate/check_Gate.sh`: `cargo`, `just`, `tokei`, `jq`, `cargo-deny`, rustc 1.97 (default) and 1.99.0 (what CI runs; clippy lints differ between them), 1.89 for `just msrv`; also used: `cargo-nextest`, `hyperfine`, `cargo-insta`. For the web interface: node 22.12 or newer, and for the browser check Playwright with Chromium. CI (`.github/workflows/ci.yml`: fmt, clippy, test, loc-gate, check-deps, deny) runs on every push and pull request and was green on every commit up to the merge and on `main` after it; it does not run `just check-features`, `just ui-check` or the browser check yet (a person with the `workflows` permission must add them).

## Known gaps

The list of what is not done and not proved is in [handoff_Overview.md](handoff_Overview.md); this section is only the code-level leftovers.

- Review rounds 1 to 4 are fixed (see `Docs/Investigation/Review_Rounds/`, every status line says what was done and what was declined). Rounds 3 and 4 were self reviews; the backup and undo code and the web server have not had a fresh pair of eyes.
- No root-level `--dry-run` alias (the Go tool had `skill_Manag --dry-run`; the Rust tool uses `sync --dry-run`; decided: no alias).
- `exclude_dirs` in the user's vault config does not contain `Scratch`; where `Scratch/Oracle/` exists (the lead's container), its Go fixtures hold `.agents/skills` folders that a real sync would rewrite.
- No cancel flag for a running job (the terminal interface asks twice on Ctrl-C; the web interface cannot stop a job once started).
- The web server serves one user: one job at a time, no accounts, no TLS (loopback only). It is not meant to be exposed; `--port` does not change the bind address.
