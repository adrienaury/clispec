# clispec

*[Version française](README.fr.md)*

Specify the behavior of a command-line application with a simple DSL, readable
by humans and coding agents alike.

A test is an **initial state** (`stdin`, files, environment), the **arguments**
passed to the CLI under test, and **expectations** (exit code, `stdout`,
`stderr`, files).

```yaml
name: wc
tests:
  - name: counts the lines read from stdin
    given:
      stdin: |
        a
        b
    when: [-l]
    then:
      exit: 0
      stdout: |
        2
```

## Quick start

Download a binary (Linux x86_64 and aarch64, Windows x86_64) from the
[GitHub releases](https://github.com/adrienaury/clispec/releases), or build it
with Rust:

```sh
cargo install --git https://github.com/adrienaury/clispec --locked
```

Save the test above as `spec/wc.clispec.yaml`. On Linux, it runs against the
real `wc`:

```console
$ clispec run spec/ --cli wc
spec/wc.clispec.yaml — wc
  ✓ counts the lines read from stdin

1 passed, 0 failed, 0 to fill, 1 total
```

Expect `3` instead of `2`, and the failure shows the command and the diff:

```console
$ clispec run spec/ --cli wc
spec/wc.clispec.yaml — wc
  ✗ counts the lines read from stdin
      $ wc -l
      stdout: differs from expected
      --- expected
      +++ actual
      @@ -1 +1 @@
      -3
      +2

0 passed, 1 failed, 0 to fill, 1 total
To see the first failure in detail: clispec next spec/wc.clispec.yaml --cli wc --trace
```

## Vision

clispec specifies the observable behavior of **a single CLI**. It is not an
integration testing tool: to chain several programs, or to query a server or a
database, tools such as [venom](https://github.com/ovh/venom) already exist.

**A test isolates one run of the CLI.** All its boundaries are stubbed in
`given` (arguments, stdin, files, environment), and only its outputs are
observed in `then` (exit code, stdout, stderr, files).

Three principles follow:

- **One test, one run.** There are no steps. A sequence is tested step by step:
  the state produced by the first one (a cache file, for example) is the initial
  state of the second, declared in its `given`.
- **A test runs nothing but the CLI under test.** `when` contains only its
  arguments: no program name, no shell, no pipe, no script. The CLI is chosen at
  launch, with `--cli`.
- **The spec describes what to build.** A human or an agent must be able to
  implement the CLI from its specs alone.

Every change to clispec must pass this test: **does it describe the behavior of
the CLI under test, during one run?**

## Usage

```sh
clispec validate spec/                         # check that the files are well-formed
clispec run spec/ --cli target/debug/wcl       # run all tests, in path order
clispec next spec/ --cli target/debug/wcl      # show only the next test to make pass
clispec next spec/ --cli target/debug/wcl --trace   # same, with the details of its run
clispec fill spec/ --cli target/debug/wcl      # write the outputs of expectations left empty
clispec run spec/ --cli target/debug/wcl --runs 10   # run each test 10 times
clispec run spec/ --cli target/debug/wcl --junit report.xml    # JUnit report for CI
clispec run spec/ --cli target/debug/wcl --summary summary.md  # Markdown summary (appended to the file)
clispec schema                                 # print the JSON Schema of the spec format
```

`--cli` is the CLI under test: a path (`target/debug/wcl`, `./wcl`) or a bare
name, looked up in the `PATH` of the session that runs clispec (`wcl`). Each test
runs it with the arguments of its `when`, without a shell.

`*.clispec.yaml` files are searched recursively and run in alphabetical order of
their paths: a numeric prefix (`00-`, `10-`…) sets the implementation order.

| Exit code | `validate` | `run`, `next` | `fill` |
|---|---|---|---|
| 0 | valid files | all tests pass | everything is filled, or nothing to fill |
| 1 | at least one invalid file | at least one test fails | at least one expectation refused |
| 2 | usage error, no file found | same, or invalid file (no test was run) | same |

### Editor support

`clispec schema` prints the JSON Schema that matches the installed version.
Editors that rely on the YAML language server (VS Code with the YAML extension,
Neovim…) use it to complete keywords and report format errors. Save it next to
the specs:

```sh
clispec schema > spec/clispec.schema.json
```

then reference it from the first line of a spec in the same directory:

```yaml
# yaml-language-server: $schema=clispec.schema.json
```

### Isolation

Each test runs in an empty temporary directory, and **nothing is inherited from
the host environment**: the CLI under test receives exactly the variables in
`given.env`, not even `PATH`. If the CLI runs other programs by name or needs a
temporary directory, the spec declares `PATH`, `TMPDIR`… in `given.env`: they are
boundaries like any other.

The only exception is on Windows: `SystemRoot` is passed with its host value,
unless `given.env` declares it. Without it, many programs do not start (Node) or
cannot open a socket (Python).

The time zone is the one thing a CLI still reads from the machine. A test that
passes is therefore run again with two other time zones, added in `TZ`: if its
result changes, it fails (`depends on the time zone of the host`). Make the
output independent of the time zone, or declare `TZ` in `given.env`
([design](docs/schema-design.md#hidden-boundaries-the-time-zone)).

### Values the spec cannot write

When a value cannot be written in the spec (a pseudo-random draw, a generated
identifier), its **properties** are specified with a template: `template` compares
the output exactly, except for its `{{name}}` variables, declared in `then.vars`
with a domain. A variable has a single value throughout the test (stdout, stderr
and files), and that value is stable from one run to the next.

```yaml
then:
  vars:
    toto: &name { regex: "Mickael|Mathieu|Marcel" }
    titi: *name
  stdout:
    template: |
      {"name":"{{toto}}"}
      {"name":"{{titi}}"}
      {"name":"{{toto}}"}
  files:
    cache.jsonl:
      template: |
        {"key":"Toto","value":"{{toto}}"}
```

`run` and `next` run a test at least twice when it has a variable without
`varies`, to check this stability. The full design, including `distinct`, is in
[schema-design.md](docs/schema-design.md#values-the-spec-cannot-write-templates-and-variables).

### Uncontrolled boundaries

Some boundaries must not be controlled: giving a token generator a seed would be
a security flaw. They are declared in `given.uncontrolled`, with a reason, and
the variable that depends on them references them:

```yaml
given:
  uncontrolled:
    random: "security token: a seed would be a flaw"
when: [token, new]
then:
  vars:
    token: { regex: "[A-Za-z0-9_-]{43}", varies: random }
  stdout: { template: "{{token}}\n" }
```

A value that depends on `random` must change: the test is run again until it does,
and fails after 20 identical runs. A generator that always prints the same token
does not pass.

A boundary is something that comes from outside. Lines whose order changes
because the CLI iterates over a hash table are not one: that is a defect of the
CLI, and the spec requires an order.

The boundaries are `random` and `clock`. The report counts these exceptions, and
`--strict` (with `run` or `validate`) refuses them, except those accepted with
`--allow random`
([design](docs/schema-design.md#uncontrolled-boundaries)).

### Reference vectors

`clispec fill` is meant for **reference vectors**: the exact values of a
generator with a fixed seed, when reproducibility across versions is part of the
contract. They go in a separate test, next to the template test that remains the
spec of the behavior. Leave the expectation empty (`stdout:`): `fill` runs the
test and writes the actual output into the spec, leaving the rest of the file
untouched. It refuses if the output changes from one run to the next (`--runs`,
2 by default) or if the test already fails on its other expectations.

### Unstable tests

With `run` and `next`, `--runs N` runs each test N times (1 by default, at least
2 for a test with stable variables, and as many as needed, up to 20, to see a
random value change). A test fails if any run fails, and the
report says so (`unstable: failed 4 of 20 runs`). An unstable test reveals an
ambiguous spec or a non-deterministic CLI: either way, a decision is needed.

### Understanding a failure

A failure also shows the last 10 lines of the outputs the test does not check:
the cause is often there. `--trace`, with `run` or `next`, details the run:
environment, exit code, outputs, and the list of files in the test directory.
Everything shown is bounded, because an output can be huge; a file is only shown
through its diff with the expected content.

## Continuous integration

`clispec run --junit report.xml` also writes a JUnit XML report (one `testsuite`
per spec, one `testcase` per test, expectations to fill as `skipped`), which
GitLab and Jenkins can display.

`clispec run --summary summary.md` appends a Markdown summary to the file: a
table with one row per spec, then each failure with its command, its diff and an
excerpt of the unchecked outputs. On GitHub Actions, with
`--summary "$GITHUB_STEP_SUMMARY"`, it is displayed on the job page.

On GitHub Actions, the action in this repository downloads the clispec binary,
verifies its checksum and runs the specs:

```yaml
- run: cargo build --release
- uses: adrienaury/clispec@v0.4.0
  with:
    cli: target/release/wcl     # CLI under test
    specs: spec                 # spec files or directories (default: spec)
    junit: clispec-report.xml   # optional
    runs: "3"                   # optional: detects unstable tests
    summary: "true"             # default: summary on the job page
```

The action downloads the version of clispec that matches its tag (`@v0.4.0` →
clispec v0.4.0), or the one given in the `version` input. It works on Linux
(x86_64, ARM64) and Windows (x86_64) runners. The job fails if a test fails.

## Skill for coding agents

The repository is also a Claude Code plugin. Its `clispec` skill teaches
agents to write a spec, to review it, and to implement a CLI test-first from its
specs (the `clispec next` loop), without ever changing the spec to make a test
pass.

```
/plugin install clispec --marketplace adrienaury/clispec
```

With a version of Claude Code older than 2.1.275:
`/plugin marketplace add adrienaury/clispec`, then `/plugin install clispec@clispec`.

The skill is in [skills/clispec/](skills/clispec/): `SKILL.md`, and one reference
per workflow (`references/`). It follows the standard skill format (a `SKILL.md`
with its front matter) and can also be used by other agents.

## Repository contents

| Path | Contents |
|---|---|
| `docs/` | design of the DSL ([schema-design.md](docs/schema-design.md)) |
| `schema/` | JSON Schema of the `*.clispec.yaml` format |
| `runner/` | the runner, in Rust, and its own specs (`runner/tests/specs/`) |
| `skills/` | skill for coding agents (Claude Code plugin, `.claude-plugin/`) |
| `action.yml` | GitHub action (tested by the `action` CI job, with `.github/action-test/`) |
| `examples/` | example specs (PIMO, kspectrum) |

Commit, versioning and release conventions are in
[CONTRIBUTING.md](CONTRIBUTING.md), and the security policy is in
[SECURITY.md](SECURITY.md).

## Roadmap

1. DSL and JSON Schema
2. Runner in Rust: `validate`, `run`, `next`, `fill`, `--runs`, templates and variables, JUnit report, GitHub action
3. Skill for coding agents: write, review, implement test-first
4. Static web editor (GitHub Pages), storing specs in a GitHub repository with a token

## License

Licensed under either MIT or Apache-2.0, at your option.
