# clispec DSL reference

Format of `*.clispec.yaml` files. `clispec schema` prints the official JSON
Schema, which `clispec validate` applies.

## The 20 keywords

| Level | Keyword | Value |
|---|---|---|
| file | `name` | text, required |
| file | `description` | text, optional |
| file | `tests` | non-empty list of tests |
| test | `name` | text, required: the behavior described |
| test | `given` | initial state (optional) |
| test | `when` | list of texts: the arguments (optional; if omitted, no arguments) |
| test | `then` | expectations (optional) |
| given | `stdin` | text |
| given | `files` | relative path → text content |
| given | `env` | name → value (text, number or boolean) |
| given | `uncontrolled` | `random` or `clock` → reason: a boundary the test does not control |
| then | `exit` | integer from 0 to 255 |
| then | `stdout` | expected text, or empty (to fill) |
| then | `stderr` | expected text, or empty (to fill) |
| then | `files` | relative path → expected text, or empty (the file must not exist) |
| value | `template` | `{ template: "…" }`: identical to the template, except for the `{{name}}` variables |
| then | `vars` | name → `{ regex: '…' }`: domain of each variable of the templates |
| variable | `regex` | domain: an expression that matches the whole value (Rust `regex` crate, no lookahead) |
| variable | `varies` | `random`, `clock` or a list: the value depends on these uncontrolled boundaries and may change from one run to the next; with `random`, it must |
| variable | `distinct` | `true`: a value different from that of any other `distinct` variable |

No other keyword is accepted: a typo (`expect:` instead of `then:`) makes the file
invalid.

## Comparison rules

- **Exact equality by default**, byte for byte. This is the form to prefer: it says
  precisely what the CLI must produce.
- **Final newline**: `|` keeps it, `|-` removes it, `""` is an empty output.
  `stdout: "3\n"` and the `|` block containing `3` are equivalent.
- **Unchecked**: a channel absent from `then` is not checked. Write `stderr: ""` to
  require an empty standard error.
- **No partial check**: `contains` and `regex` are not expectations. If the output
  is part of the contract, write it in full; otherwise, remove it from `then`. Name
  a free part with a template, for example `vars: { version: { regex: '[0-9.]+' } }`
  and `stdout: { template: "tool {{version}}\n" }`.
- **Files**: an empty `then.files.<path>` (`null`) requires that the file does not
  exist. A file that is not mentioned is not checked.

## `when`

- One item = one argument, passed as is, **without a shell**: no pipe, redirection,
  `$VAR` or glob.
- The name of the CLI is not in it: it is given at run time (`--cli`).
- **Every item is text**: a number is written in quotes (`"3"`), otherwise the spec
  is invalid. The same goes for `"true"`, `"null"`, `"1.0"`.
- A value that contains `:`, `#`, `{`, `[`, `,` or starts with `-` followed by a
  space goes in quotes: `[--mask, "name={constant: x}"]`.

```yaml
when: [--seed, "1", -c, masking.yml]
when: [--format=json, input.txt]
when: [--, -file-that-starts-with-a-dash]
```

## Execution environment

- Each test runs in an **empty temporary directory**, which is the current
  directory of the CLI. `given.files` creates the files there (intermediate
  directories are created).
- **Nothing is inherited from the host**: the CLI receives exactly `given.env`, not
  even `PATH`, `HOME` or `TMPDIR`. If the CLI needs them (to run a program by name,
  to write to a temporary directory), the spec declares them: they are boundaries
  like any other.
  The only exception, on Windows: `SystemRoot` is passed with its host value, unless
  `given.env` declares it (a foundation without which Node does not start).
- **The time zone must not come from the machine.** A test that passes is run again
  with two other values of `TZ`, and fails if its result changes (`depends on the
  time zone of the host`). Make the CLI write UTC, or declare `TZ` in `given.env`
  when it is an input of the behavior under test, never to save runs or to silence
  the failure: a CLI that uses the local time by mistake would then pass. Recent
  versions only.
- The paths in `files` are relative and stay inside the test directory (no absolute
  path, no `..`).

## YAML

- YAML 1.2: only `true`/`false` are booleans (`name: yes` is text).
- A duplicate key is an error.
- Anchors to share content between tests: `masking.yml: &conf |` then
  `masking.yml: *conf`.

## Templates and variables

For a value the spec cannot write (pseudo-random draw, generated identifier), its
properties are written with a template:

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

- The template covers the **whole output**, compared exactly outside the variables.
- In a template, `{{identifier}}` (letters, digits, `_`) is **always** a variable;
  `{{ x }}`, `{{.Name}}` or a lone `{{` remain text.
- Each variable is **declared** in `then.vars` with a `regex` domain, which applies
  to the whole value, and **used**: otherwise the spec is invalid.
- A variable has **a single value throughout the test** (stdout, stderr, files). Two
  different variables may have the same value, unless they are both
  `distinct: true`.
- The value is **stable from one run to the next**, unless the variable references
  an uncontrolled boundary (`varies`, below). `run` and `next` run a test at least
  twice when it has a stable variable.
- No variable is shared between tests.

## Uncontrolled boundaries

Every boundary is controlled by `given`, or declared uncontrolled with a reason:

```yaml
given:
  uncontrolled:
    random: "security token: a seed would be a flaw"
then:
  vars:
    token: { regex: "[A-Za-z0-9_-]{43}", varies: random }
  stdout: { template: "{{token}}\n" }
```

- Only two boundaries: `random` and `clock`. The reason is mandatory.
- `varies` references a declared boundary, or several: `varies: [clock, random]`. A
  boundary that is referenced but not declared, or declared but not used, makes the
  spec invalid. `varies: true` does not exist.
- A value that depends on `random` must change at least once: the test is run again
  until it does, and fails after 20 identical runs (`constant value`). Recent
  versions only.
- A boundary comes from outside. An order of lines that changes from one run to the
  next is a defect of the CLI: require a precise order, do not declare `random`.
- `run` and `validate` count these exceptions; `--strict` refuses them, except those
  accepted with `--allow <boundary>`.

## Expectations "to fill": reference vectors

`stdout:` or `stderr:` without a value (or `~`) means "value to fill".
`clispec run` reports the test as "to fill" without making it fail, and
`clispec fill` writes the actual output there (after checking that it is stable over
several runs). This is reserved for **reference vectors**: the exact values of a
generator with a fixed seed, when reproducibility across versions is part of the
contract. They go in a separate test, next to the template test that specifies the
behavior. A template is never "to fill".

## Complete example

```yaml
name: Constant mask
description: The simplest mask, without randomness.
tests:
  - name: replaces the value with a constant
    given:
      files:
        masking.yml: |
          version: "1"
          masking:
            - selector: { jsonpath: name }
              mask: { constant: Benjamin }
      stdin: |
        {"name":"Toto"}
    then:
      exit: 0
      stdout: |
        {"name":"Benjamin"}
      stderr: ""

  - name: a missing masking file is an error
    when: [-c, missing.yml]
    then:
      exit: 1
      stdout: ""
      stderr: "missing.yml: file not found\n"
      files:
        missing.yml:
```
