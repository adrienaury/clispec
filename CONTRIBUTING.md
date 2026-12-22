# Contributing to clispec

## Repository layout

| Directory | Contents | Commit scope |
|---|---|---|
| `docs/` | design of the DSL | `dsl` |
| `schema/` | JSON Schema of the `*.clispec.yaml` format | `schema` |
| `examples/` | example specs | `examples` |
| `runner/` | the runner, in Rust, and its specs | `runner` |
| `skills/` | skill for coding agents (Claude Code plugin: `.claude-plugin/`) | `skills` |
| `evals/` | evals of the skill: run them with `evals/run.sh` | `skills` |
| `editor/` (planned) | static web editor | `editor` |

## Environment

The toolchain is pinned in `rust-toolchain.toml`: `rustup` installs it
automatically the first time `cargo` is called. The minimum supported version
(MSRV) is the `rust-version` of `Cargo.toml`, checked by the CI.

The Cargo package is at the root of the repository and its sources are in
`runner/`. This way, release-plz takes every commit into account, including those
that only touch the DSL, the schema or the examples.

Before opening a PR:

```sh
cargo fmt --all
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo deny --all-features check   # if cargo-deny is installed
```

## Language

Everything clispec displays is in English (messages, help, reports, descriptions
in the JSON Schema and in the action), and so are the documentation, the skill,
the examples, the changelog, issues and pull requests. `README.fr.md` is the
French version of the README: a change to one is also made in the other.

Code comments, and the names of the tests in `runner/tests/specs/`, are still in
French.

## Tests

The behavior of clispec is itself specified with clispec, in
`runner/tests/specs/`. `cargo test` runs these specs with the compiled binary,
and checks that the specs in `examples/` are valid.

To test `run`, `next` and `fill`, these specs launch a nested `clispec run` on
`cli-factice` (`runner/tests/cli-factice/`), a small test CLI driven by its
arguments: `--stdout TEXT`, `--exit CODE`, `--write PATH TEXT`, `--env`,
`--random`, `--sleep`… It is a cargo `example`: `cargo test` compiles it, but
`cargo install` does not install it. `cargo test --test specs` and
`cargo test own_specs` do not recompile it: put the filter after `--`, as below.

Errors from libraries (`jsonschema`, YAML, `regex`, system) become text in
`runner/src/messages.rs`, and nowhere else. A message says what is wrong, then
what to write. When an obscure message shows up in real use, add a line there,
and a case to its tests.

No `PATH` is passed to the tests, and the path of `cli-factice` depends on the
machine: the specs write `__CLI_FACTICE__`, which the harness
(`runner/tests/specs.rs`) replaces with that path in a copy of the files. They
therefore cannot be run directly with `clispec run`.

```sh
cargo test -- own_specs                                      # clispec's own specs only
CLISPEC_BIN=target/release/clispec cargo test -- own_specs   # with another binary
```

## PR workflow

- `main` is protected: changes only reach it through a PR, with green checks.
- PRs are **squash-merged**: the **PR title** becomes the commit title, and its
  **description** becomes the commit body. The title is therefore what must follow
  the conventions below; the `pr-title` workflow checks it.

## Conventional Commits 1.0.0

Title format: `type(scope): subject`, with a lowercase subject and no final
period. The title becomes a changelog entry, and so does the `BREAKING CHANGE`
paragraph.

The types are those of the usual convention (`@commitlint/config-conventional`),
with no project-specific exception.

| Type       | Use                                         | Changelog section |
| ---------- | ------------------------------------------- | ----------------- |
| `feat`     | new feature                                 | Added             |
| `fix`      | bug fix                                     | Fixed             |
| `perf`     | performance                                 | Changed           |
| `refactor` | restructuring (removed from the changelog if invisible) | Changed |
| `test`     | tests only                                  | not published     |
| `docs`     | documentation only                          | not published     |
| `build`    | build, dependencies                         | not published     |
| `ci`       | continuous integration                      | not published     |
| `chore`    | maintenance                                 | not published     |
| `style`    | formatting, no change in meaning            | not published     |
| `revert`   | reverts a previous commit                   | not published     |

Scopes: `dsl`, `schema`, `runner`, `skills`, `editor`, `examples`, as well as
`security` and `deps`. The scope is optional.

A change to the DSL (new keyword, change of meaning) is a feature, not
documentation: `feat(dsl): …`, even if it only modifies `docs/` and `schema/`. It
also updates the reference of the skill (`skills/clispec/references/dsl.md`),
which agents read.

Special cases:

- **Security**: `fix(security): …` goes to the Security section.
- **Breaking change**: `!` after the type (`feat(dsl)!: …`), with a
  `BREAKING CHANGE: <description>` paragraph in the PR description, at the start
  of a line and without formatting. It is copied into the changelog, after the
  title: it says how to migrate.
- **Revert**: `revert: <title of the reverted commit>`. If the reverted commit was
  in the changelog, its entry is removed by hand in the release PR.
- **Removal**: a breaking change whose paragraph starts with
  `BREAKING CHANGE: removed …`; it goes to Removed.

The changelog is generated from the commits, then **reviewed and edited by hand**
in the release PR: it is written for humans.

## Versions (SemVer 2.0.0)

The whole monorepo shares a single version.

The public API includes:

- **the DSL**: its keywords, their meaning and the JSON Schema;
- **the runner**: commands, flags, exit codes, report formats (JUnit…);
- **the GitHub action**: its inputs and outputs.

**A spec that used to pass and now fails, with the same implementation, is a
breaking change.** So is a valid spec that becomes invalid.

In 0.x, a breaking change bumps the minor version.

## Release

No version is ever typed by hand. The changelog and the versions are managed by
[release-plz](https://release-plz.dev), as in kspectrum:

1. On each push to `main`, release-plz opens or updates the PR
   `chore: release vX.Y.Z` (version in `Cargo.toml`, `CHANGELOG.md`).
2. The changelog is reviewed and edited in that PR, which is then merged. As long
   as a version is not ready, the PR stays open and unmerged.
3. release-plz creates the tag `vX.Y.Z`, which triggers `release.yml`: checks of
   the version and the changelog, compilation of the targets, test suite run again
   on each binary, archives, `SHA256SUMS`, provenance attestation and GitHub
   release.

## Repository settings (administrators)

These settings are made in the GitHub interface; they are not versioned.

**Release GitHub App.** A tag or a PR created with `GITHUB_TOKEN` triggers no
workflow, hence a dedicated App (the one used by kspectrum is suitable):

1. Install the App on this repository, with read and write access to the
   *Contents* and *Pull requests* repository permissions.
2. Add the Actions secrets `RELEASE_APP_CLIENT_ID` (Client ID of the App) and
   `RELEASE_APP_PRIVATE_KEY` (contents of the private key).

**Branch rules (ruleset on `main`)**: PR required, required checks `ci` and
`pr-title`, linear history, no direct push and no force-push.

**Merging** (Settings → General → Pull Requests): squash only, with "Default
commit message" set to *Pull request title and description*. With *Pull request
title* alone, the `BREAKING CHANGE` paragraph is lost.

**Tags (ruleset on `v*`)**: creation, update and deletion restricted, with the
release App and the administrator role in the bypass list.

**Actions** (Settings → Actions → General): *Workflow permissions* read-only by
default; each workflow declares the permissions it needs.
