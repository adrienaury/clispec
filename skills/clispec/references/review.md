# Reviewing a clispec spec

Goal: find what would prevent the CLI from being implemented correctly from the spec
alone — format errors, ambiguities, omissions, contradictions — and suggest fixes.
Read [dsl.md](dsl.md) first.

Do not modify the files during the review: produce a report, then apply the fixes the
user accepts. The spec is a contract; it is up to them to decide.

## 1. Format

Run `clispec validate <directory>`. An invalid spec runs no test: these errors come
first in the report.

## 2. What to look for

**Ambiguities** (the same spec text allows several implementations):
- a `template` with a domain that is too broad (`.+`), or a variable that covers a
  fixed text, where the output is predictable;
- a boundary declared (`uncontrolled`) to hide a defect of the CLI, such as an
  unstable order of lines: the spec must require an order;
- a channel absent from `then` although it matters: a success without `stderr: ""`, an
  error without `stdout: ""`;
- a file written by the CLI but not checked, or a file that should not exist and is
  not declared `null`;
- no exit code on an error case;
- an output order that is not specified although it could vary (lines from a
  dictionary, file traversal).

**Omissions** (behaviors the spec does not cover): go through the systematic cases of
[write.md](write.md), section 4, for each feature.

**Contradictions**: two tests that require incompatible things, or conventions that
change from one file to another (exit codes, format of error messages).

**Organization**:
- `00-basics` present and first;
- one aspect per file, numbered in tens, ordered from simple to complex;
- test names that describe a behavior;
- `description` present.

**Departures from the vision**:
- a test that chains several runs, or depends on another test;
- a need for a shell or another program (often visible in the names or descriptions);
- an implicit dependency on the host environment: if the CLI needs `PATH`, `HOME` or
  `TMPDIR`, the spec must declare them in `given.env`;
- a local time or date in an output: the spec must declare `TZ` in `given.env`, or
  expect UTC;
- `TZ` declared in a test whose result does not depend on the time zone: it hides a
  CLI that uses the local time by mistake;
- an exception (`given.uncontrolled`) whose reason is not convincing: the time, or a
  draw with no security implications, should rather be an input of the CLI.

**Expectations to fill**: list the remaining empty `stdout:`/`stderr:`.

## 3. If an implementation exists

- `clispec run <directory> --cli <binary>`: each failure is either a defect of the CLI
  or a defect of the spec. Report it without presuming.
- `clispec run <directory> --cli <binary> --runs 10`: an unstable test reveals an
  ambiguous spec or a non-deterministic CLI. Either way, a decision is needed.

## 4. Proving an ambiguity

An ambiguity is more convincing with an example. When possible, write an
implementation that is deliberately wrong but passes the spec (a small script in a
separate directory, never in the spec), and show it: "a `wcl` that prints `lines: 20`
passes the test, because the `.*` domain accepts it". After the fix, the same
implementation must fail.

The script run by `--cli` must be executable and must not depend on `PATH`: use an
absolute path in its shebang (`#!/bin/sh`, `#!/usr/bin/python3`).

## 5. Report

Rank the points from the most blocking to the least serious, each with the file, the
test, the problem in one sentence and a suggested fix in YAML:

```
## Blocking
- 10-masking/00-constant.clispec.yaml, "replaces the value": `then.exit`
  is "0" (text) → invalid spec. Fix: `exit: 0`.

## Ambiguities
- …

## Omissions
- …

## Remarks
- …
```

End with a question: which fixes should be applied?
