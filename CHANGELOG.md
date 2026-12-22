# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://github.com/adrienaury/clispec/compare/v0.4.3...v0.5.0) - 2026-12-22

### Added

- *(runner)* [**breaking**] Require a varies: random value to change ([#44](https://github.com/adrienaury/clispec/pull/44)). A variable declared `varies: random` must take at least two different values over the runs of the test (20 at most). If the value is in fact fixed, write it in the template or remove `varies`.
- *(runner)* [**breaking**] Detect a result that depends on the time zone of the host ([#47](https://github.com/adrienaury/clispec/pull/47)). A test whose result depends on the time zone of the host now fails. Make the output independent of the time zone, or declare `TZ` in `given.env`.

## [0.4.3](https://github.com/adrienaury/clispec/compare/v0.4.2...v0.4.3) - 2026-12-22

### Added

- *(runner)* Add clispec schema to print the JSON Schema ([#43](https://github.com/adrienaury/clispec/pull/43))

## [0.4.2](https://github.com/adrienaury/clispec/compare/v0.4.1...v0.4.2) - 2026-12-22

### Changed

- *(runner)* Error messages say what is wrong, then what to write; a YAML error shows the line and the position ([#37](https://github.com/adrienaury/clispec/pull/37))

### Fixed

- *(runner)* Refuse a variable domain with unbalanced parentheses, such as `a)|(b`: it was accepted, and no longer had to match the whole value ([#37](https://github.com/adrienaury/clispec/pull/37))

## [0.4.1](https://github.com/adrienaury/clispec/compare/v0.4.0...v0.4.1) - 2026-12-22

### Added

- *(runner)* Show the context of a failure, and add `--trace` ([#32](https://github.com/adrienaury/clispec/pull/32))
- *(runner)* Everything clispec displays is now in English ([#35](https://github.com/adrienaury/clispec/pull/35))

## [0.4.0](https://github.com/adrienaury/clispec/compare/v0.3.0...v0.4.0) - 2026-12-22

### Changed

- *(runner)* An unstable value first asks to make the output deterministic, before suggesting an exception ([#27](https://github.com/adrienaury/clispec/pull/27))

### Removed

- *(dsl)* [**breaking**] `contains` as an expectation for `stdout`, `stderr` and `then.files`: write the whole output, with `template` and `vars` for the free parts, or remove it from `then` ([#27](https://github.com/adrienaury/clispec/pull/27))

## [0.3.0](https://github.com/adrienaury/clispec/compare/v0.2.2...v0.3.0) - 2026-12-21

### Added

- *(dsl)* Templates and variables (`template`, `vars`) for values the spec cannot write ([#16](https://github.com/adrienaury/clispec/pull/16))
- *(dsl)* Uncontrolled boundaries: `given.uncontrolled` (`random`, `clock`) with a reason, referenced by `varies`, counted in the report ([#24](https://github.com/adrienaury/clispec/pull/24))
- *(runner)* `--strict` and `--allow` to refuse these exceptions, with `run` and `validate` ([#24](https://github.com/adrienaury/clispec/pull/24))

### Changed

- *(runner)* [**breaking**] An output checked by `contains` must be stable from one run to the next; if it varies, use `template` ([#24](https://github.com/adrienaury/clispec/pull/24), [#26](https://github.com/adrienaury/clispec/pull/26))

### Removed

- *(dsl)* [**breaking**] `regex` as an expectation for `stdout`, `stderr` and `then.files`: replace it with `template` and `vars` ([#26](https://github.com/adrienaury/clispec/pull/26))

### Fixed

- *(runner)* Pass `SystemRoot` to the CLI on Windows ([#23](https://github.com/adrienaury/clispec/pull/23))

## [0.2.2](https://github.com/adrienaury/clispec/compare/v0.2.1...v0.2.2) - 2026-12-20

### Added

- *(runner)* Add a Markdown summary of the tests for the job page ([#14](https://github.com/adrienaury/clispec/pull/14))

## [0.2.1](https://github.com/adrienaury/clispec/compare/v0.2.0...v0.2.1) - 2026-12-20

### Added

- *(runner)* Add `--runs` to `run` and `next` to detect unstable tests ([#10](https://github.com/adrienaury/clispec/pull/10))
- *(skills)* Add the clispec skill for coding agents ([#12](https://github.com/adrienaury/clispec/pull/12))
- *(runner)* Add the JUnit report and the GitHub action ([#13](https://github.com/adrienaury/clispec/pull/13))

## [0.2.0](https://github.com/adrienaury/clispec/compare/v0.1.0...v0.2.0) - 2026-12-20

### Added

- *(runner)* Add `clispec fill` ([#4](https://github.com/adrienaury/clispec/pull/4))
- *(dsl)* [**breaking**] `when` contains only the arguments of the CLI under test (`when: [--seed, "1"]`); the CLI is given by `--cli`, which replaces `--bin` ([#7](https://github.com/adrienaury/clispec/pull/7))

### Security

- *(runner)* The CLI under test no longer receives any variable from the host (including `PATH`), only those in `given.env`, and a link in `then.files` that leaves the test directory is no longer read ([#7](https://github.com/adrienaury/clispec/pull/7))

## [0.1.0](https://github.com/adrienaury/clispec/releases/tag/v0.1.0) - 2026-12-20

### Added

- *(dsl)* DSL to specify a CLI: a test describes an initial state (`given`: stdin, files, environment), a command (`when`) and expectations (`then`: exit code, stdout, stderr, files). Exact comparison by default, with `contains` and `regex`; specs are ordered by their file tree ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(schema)* JSON Schema of the `*.clispec.yaml` format ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(examples)* Example specs for PIMO, grouped by theme in implementation order ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(runner)* `clispec` runner: `validate` checks the format, `run` runs the tests in path order (temporary directory, empty environment, diff of the differences, `--bin`, `--timeout`), `next` shows the next test to make pass ([#2](https://github.com/adrienaury/clispec/pull/2))
