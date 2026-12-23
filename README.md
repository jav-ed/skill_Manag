<img src="Project_Manag/Docs/Brand/readme-opening-light.svg" width="100%" alt="skillmirror. One vault, every project in step: the skills coding, search and release stand in the vault and, the same, in three projects.">

# skillmirror

You write your AI agent skills once, in one Git folder. skillmirror keeps the copies in all your projects the same. A command-line tool with a full-screen interface, on Linux.

**[Documentation](https://skillmirror.javedab.com/docs)** · **[Install](#install)** · **[First run](https://skillmirror.javedab.com/docs/getting-started/first-run)** · **[Commands](https://skillmirror.javedab.com/docs/reference/commands)**

```bash
skillmirror sync --dry-run   # what would change, and where
skillmirror sync             # shows the plan, asks, then writes
```

## Why it exists

Agent skills live inside each project, in `.agents/skills/<name>/`. With several projects the same files are copied everywhere. Improve a skill in one place, and every other project is out of date. Links between the folders would help, but they break over SSH.

## How it works

```text
vault/                     your master copies, one Git folder
  coding/
  Web_Skills/astro/        folders can group skills

projects/
  web-shop/
    skillmirror.toml       the skills this project wants, tracked by Git
    .agents/skills/coding/ a real copy, made from the vault
```

- **The vault** holds every skill once.
- **Each project** names the skills it needs in a short list. After a fresh clone, `skillmirror install` brings them all.
- **`sync` updates only what a project already has.** It never adds a skill a project did not ask for.
- **Copies are real files,** swapped as a whole folder, so nothing old is left behind and they work over SSH.

## Install

For Linux on x86_64 (glibc 2.35 or newer, such as Ubuntu 22.04 or Debian 12), with Git:

```bash
V=0.1.0
curl -fLO https://github.com/jav-ed/skill_Manag/releases/download/v$V/skillmirror-$V-linux-x86_64.tar.gz
tar -xzf skillmirror-$V-linux-x86_64.tar.gz
install -Dm755 skillmirror-$V-linux-x86_64/skillmirror ~/.local/bin/skillmirror
skillmirror --version
```

If the shell does not find it, put `~/.local/bin` on your `PATH`. Checksums and other versions are on the [releases page](https://github.com/jav-ed/skill_Manag/releases).

Or build it yourself, with Rust 1.89 or newer. It takes a minute or two:

```bash
git clone https://github.com/jav-ed/skill_Manag.git
cd skill_Manag
cargo install --path Crates/Cli --locked
```

Then start with a vault and your first skill:

```bash
skillmirror vault init ~/skills --root ~/projects
skillmirror new my-skill
```

Tab completion, small machines and updating: [Install](https://skillmirror.javedab.com/docs/getting-started/install).

## What you will use

| You want to | Command |
|---|---|
| Open the full-screen interface | `skillmirror` |
| See what differs from the vault | `skillmirror status` |
| Read the changed lines first | `skillmirror diff` |
| Bring every project up to date | `skillmirror sync` |
| Give a project a new skill | `skillmirror add coding --project ~/projects/web-shop` |
| Make the skills after a clone | `skillmirror install` |
| Send an improvement back to the vault | `skillmirror promote coding` |
| Take back the last run | `skillmirror undo` |

It also starts new projects, keeps one shared `AGENTS.md` text current, checks a project in CI, and shows everything in the browser if you switch that on. The guides explain each one:

- [Start a project](https://skillmirror.javedab.com/docs/guides/start-a-project)
- [Keep projects in step](https://skillmirror.javedab.com/docs/guides/keep-projects-in-step)
- [Improve a skill inside a project](https://skillmirror.javedab.com/docs/guides/improve-a-skill-in-a-project)
- [One AGENTS.md for all projects](https://skillmirror.javedab.com/docs/guides/agents-md)
- [Scripts and CI](https://skillmirror.javedab.com/docs/guides/scripts-and-ci)

## Your files are safe

> [!NOTE]
> Every command that writes shows its plan and asks first. `--yes` skips the question.

- The old copy of a folder is kept before it is replaced or removed, and `skillmirror undo` brings it back.
- A folder that changed after the plan was made is not overwritten.
- Your skills stay on your computer. Nothing is committed for you.

More about it: [Safety and undo](https://skillmirror.javedab.com/docs/concepts/safety-and-undo).

## Development

```bash
just check         # format, clippy, tests, file size
just world         # a shell in a throwaway home with a vault and five projects
```

A clean build uses about 0.6 GB of disk: [build resources](Project_Manag/Docs/Setup/build_Resources.md). The [developer docs](Project_Manag/Docs/doc_Start.md) explain the architecture and the decisions behind it. The earlier version in Go is in the history at commit `c7310f9`.

## License

Open source under the [Islamic Software License, Copyleft (ISL-C) 1.2](LICENSE). You may use, change and share it, and changed versions stay open too. It does not allow harmful uses, so it is not on the OSI's list.

Shared as it is: it works for us and will inshallah work for you, but no support is promised.

Responsibility · [Inshallah](https://skillmirror.javedab.com/inshallah)

Created by [Zetun Web](https://zetunweb.com/en/)
