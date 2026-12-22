---
name: clispec
description: Specify, review and implement command-line applications (CLIs) with clispec, a YAML DSL (*.clispec.yaml files) that describes the expected behavior of a CLI — arguments, stdin, files and environment as input; exit code, stdout, stderr and files as output. Use this skill whenever a project contains *.clispec.yaml files or a directory of clispec specs, or when the user wants to write or complete the spec of a CLI, have a spec reviewed, or implement (or fix) a CLI from its specs, even if they do not say the word "clispec" ("specify the behavior of my command-line tool", "implement this CLI test-first from the specs", "what is missing from my spec?").
---

# clispec

clispec specifies the observable behavior of **a single CLI**. Each test isolates
**one run**: all the boundaries of the CLI are stubbed in `given` (arguments,
stdin, files, environment) and only its outputs are observed in `then` (exit code,
stdout, stderr, files). The spec describes what to build: a human or an agent must
be able to implement the CLI from it alone.

## Choosing the workflow

| The user wants to… | Read |
|---|---|
| write a spec, or add a part to one | [references/write.md](references/write.md) |
| have an existing spec reviewed | [references/review.md](references/review.md) |
| implement or fix the CLI from the specs | [references/implement.md](references/implement.md) |

Also read [references/dsl.md](references/dsl.md) before writing or modifying any
`*.clispec.yaml` file: the format is strict, and an invalid spec runs no test.

Talk to the user in their language, and write the names and descriptions of the
tests in the language of the project.

## The DSL in short

```yaml
name: Line count                   # name of the spec
description: Reading from stdin.   # optional: what it focuses on
tests:                             # from the simplest to the most complex
  - name: counts the lines read from stdin
    given:                         # initial state, fully described
      stdin: |
        a
        b
    when: [-l]                     # arguments of the CLI, one item per argument
    then:                          # expectations; what is not written is not checked
      exit: 0
      stdout: |
        2
      stderr: ""
```

Twenty keywords in all. A text value is compared **exactly**; the only alternative
is `template` (identical to a template, except for the `{{name}}` variables, for
values the spec cannot write).

## Organization of the specs

Specs live in a directory (by convention `spec/` at the root of the project). The
file tree carries the hierarchy and the order, without any keyword:

```
spec/
  00-basics.clispec.yaml      # no arguments, --help, --version, unknown option
  10-<theme>/
    00-<aspect>.clispec.yaml
    10-<aspect>.clispec.yaml
  20-<theme>/
    ...
```

A directory = a theme, a file = an aspect, a numeric prefix (in tens) = the
implementation order, from the simplest to the most advanced. The tests of a file
follow the same order.

## The `clispec` tool

```sh
clispec validate spec/                 # checks the format (runs nothing)
clispec run  spec/ --cli <binary>      # runs all the tests, in order
clispec next spec/ --cli <binary>      # shows only the first failing test
clispec next spec/ --cli <binary> --trace     # with the details of its run
clispec fill spec/ --cli <binary>      # writes the outputs of stdout:/stderr: left empty
clispec run  spec/ --cli <binary> --runs 10   # detects unstable tests
clispec schema                         # prints the JSON Schema of the format
```

`--cli` is a path (`target/debug/tool`, `./tool`) or a name looked up in the
`PATH`.

| Code | `validate` | `run`, `next` | `fill` |
|---|---|---|---|
| 0 | valid files | all tests pass | everything is filled, or nothing to fill |
| 1 | at least one invalid file | at least one test fails | at least one expectation refused |
| 2 | usage error, no file | same, or invalid spec (no test was run) | same |

`schema`, `--runs` and `--trace` only exist in recent versions: check that they are there
with `clispec --help` and `clispec run --help`. If `--runs` is missing, simply run `clispec run` several
times.

If `clispec` is not installed, download the binary of the latest release:
https://github.com/adrienaury/clispec/releases (archives for Linux x86_64 and
aarch64, Windows x86_64, with `SHA256SUMS`). For example on Linux x86_64:

```sh
curl -sSfL -o clispec.tar.gz \
  https://github.com/adrienaury/clispec/releases/latest/download/clispec-v<VERSION>-x86_64-unknown-linux-musl.tar.gz
```

The name of the archive contains the version: look at the releases page to find
it.

## What clispec does not do, on principle

- **No steps**: a sequence is tested step by step, the state produced by one (a
  file) being declared in the `given` of the next.
- **No shell**: `when` contains only arguments, never a pipe or a script, nor the
  name of another program.
- **No integration tests**: servers, databases and several programs working
  together belong to other tools.

If the user asks for one of these, explain why and suggest the equivalent clispec
form (separate tests, files in `given`…).
