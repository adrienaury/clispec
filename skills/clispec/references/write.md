# Writing a clispec spec

Goal: produce `*.clispec.yaml` files that describe the CLI precisely enough for a
human or an agent to implement it **from them alone**. Read [dsl.md](dsl.md) first.

## 1. Understand the CLI before writing

A spec goes wrong mostly through what it does not say. Before writing, establish
with the user (or from what they have already provided: README, `--help`, existing
implementation, tests of another tool):

- what the CLI does, in one sentence;
- its inputs: arguments and options, stdin, files read, environment variables;
- its outputs: stdout, stderr, files written;
- its **exit codes** and its **error messages**;
- what is deterministic and what is not (randomness, date, traversal order).

Ask questions in small groups, suggesting a default answer when it is obvious. Do
not get stuck on completeness: a first spec of the nominal cases, completed later,
is better than an interrogation.

If the CLI already exists, you can run it to observe its behavior, but a spec is not
a recording: ask yourself each time whether the observed behavior is **intended**.
An accidental behavior (random order, raw exception message) is a question to ask,
not a value to freeze.

## 2. Split into themes and aspects

Propose the file tree before writing the tests: it sets the order in which the CLI
will be implemented.

- `00-basics.clispec.yaml` first: launch without arguments, `--help`, `--version`,
  unknown option. These are the first tests an agent will make pass.
- Then one directory per functional theme (`10-<theme>/`), one file per aspect,
  numbered in tens so that files can be inserted without renumbering.
- One spec = one aspect. If a spec mixes two subjects, split it.

## 3. Write each test

- **One test = one behavior**, named with a sentence that describes it ("a missing
  file is reported on stderr"), not with an identifier.
- **From simple to complex** in each file: nominal case, variants, errors.
- **A complete `given`**: everything the CLI needs is in it. Nothing is inherited
  from the host, not even `PATH` (except `SystemRoot` on Windows, always passed).
- **Exact values**: write the whole expected output. If a part really varies, write a
  `template` (section 5), and first ask yourself whether it should vary. A `--help`
  or a message is also written in full, or is not checked.
- **Describe what the CLI must do**, not what it does: if its output order is
  unstable, require an order and let the test fail.
- **Also require what must be empty**: `stderr: ""` on success, `stdout: ""` on
  error, otherwise these channels are not checked.
- **Exact exit code**: `exit: 2`, not "non-zero". Choose a convention (for example 0
  success, 1 processing error, 2 usage error) and stick to it.
- **Files**: check the content of the files written, and `null` for those that must
  not exist (temporary file cleaned up, output not written on error).
- **A single run**: a sequence (export then import again) becomes two tests; the file
  produced by the first is written by hand in the `given` of the second.
- **YAML anchors** for a repeated configuration file (`&conf` / `*conf`).
- Add a **`description`** to each file: what the spec focuses on.

## 4. Cases to suggest systematically

For each feature, go through these and suggest those that apply:

- missing required argument, invalid value, unknown option;
- empty input (empty stdin, empty file);
- missing, unreadable or malformed input file;
- output file already present (overwritten? refused?);
- non-ASCII characters, very long lines, no final newline;
- combinations of mutually exclusive options.

## 5. Outputs that cannot be written by hand

A pseudo-random or generated value cannot be guessed: writing it exactly means
copying an implementation, not specifying it. First write its **properties** with a
`template` and its `vars` (see [dsl.md](dsl.md#templates-and-variables)):

- a variable **covers only what is free** (the time, the duration, the value drawn);
  everything else is written in the template, even a long log line;
- a precise **domain** for each variable (the list of possible values, the format of
  a UUID…): this is what guides the implementer;
- the **same variable** wherever the same value must reappear, including in a file
  produced;
- `distinct: true` if values must differ (unique identifiers);
- if the value changes from one run to the next, first ask the user whether the CLI
  should not expose an input that controls it (`--seed`, `SOURCE_DATE_EPOCH`…).
  Otherwise, declare the boundary in `given.uncontrolled` with **the reason given by
  the user**, and reference it: `varies: random`. For security randomness (key,
  token), this is the right answer: do not suggest a seed.

If reproducibility from one version to the next is part of the contract, add **a
separate test** of reference vectors, named as such, with an empty `stdout:`. Once a
reference implementation exists, `clispec fill` writes the actual output there, after
checking that it is stable. Tell the user which expectations remain to be filled.

## 6. Validate

Run `clispec validate spec/` and fix until all the files are valid.

If the CLI does not exist yet, you can check the consistency of the spec with a
throwaway prototype (a small script in a separate directory, with an absolute path in
its shebang since `PATH` is not passed): a spec that even a prototype cannot satisfy
contains a calculation error or a contradiction. Delete the prototype afterwards, or
tell the user where it is. If an implementation exists, also run
`clispec run spec/ --cli <binary>` and present the differences to the user as
questions: is the spec wrong, or the implementation?

## 7. Report

Summarize for the user: the file tree created, the number of tests per file, the
choices you made for them (exit codes, messages), and the points left open. List the
uncontrolled boundaries and their reasons.
