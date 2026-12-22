# Implementing a CLI from its clispec specs

Goal: make all the specs pass, one by one, in order, by writing code that implements
**the behavior described**, not the test cases. Read [dsl.md](dsl.md) first.

## The rules of the contract

The spec is authoritative. These rules follow:

- **Never modify a spec to make a test pass.** If a test seems wrong, ambiguous or
  contradictory to you, stop and ask the user, quoting the test. They can fix the
  spec; you only do so with their explicit agreement.
- **A test can contradict the spec without contradicting another test**: its expected
  output may go against the `description` of the file or against a test in another
  file (for example bytes here, characters there). Before generalizing from a test,
  check that it is consistent with the rest; if not, report it instead of choosing
  silently.
- **Implement the behavior, not the examples.** Code that recognizes the inputs of the
  tests and returns their outputs passes the spec but builds nothing. Generalize: the
  test "counts 2 lines" asks to count lines.
- **Do not use `clispec fill` on your own.** Filling an expectation amounts to
  declaring the current output correct: that is the user's decision. Leave the tests
  "to fill" as they are and report them.
- **A template variable (`{{name}}`) is not a wildcard.** Its value must respect its
  domain, be the same wherever it appears in the test, and stay the same from one run
  to the next, unless it references an uncontrolled boundary with `varies` (clispec
  runs these tests at least twice). An ignored seed gets noticed, and so does
  a constant where the spec declares `varies: random`: draw a real random value.
- **Nothing is inherited from the environment.** The CLI only receives `given.env`,
  without `PATH`, `HOME` or `TMPDIR`. Do not make the behavior depend on these
  variables, unless the spec declares them.

## The TDD loop

1. **Locate** the directory of the specs (often `spec/`), the language and how the
   project is built. Check that `clispec` is installed (if not, see SKILL.md).
2. **Validate**: `clispec validate spec/`. If a spec is invalid, report it: it is not
   for you to rewrite it.
3. **Build**, then ask for the next test:

   ```sh
   clispec next spec/ --cli <path-to-the-binary>
   ```

   The command shows the first failing test, with the command that was run and the
   diff between expected and actual. The specs are ordered from the simplest to the
   most advanced: follow that order. If the cause is not clear, run it again with
   `--trace`: environment, outputs and files written by the CLI.
4. **Make this test pass** with the simplest change that implements the behavior in
   general. Read the `name` of the test and the `description` of the file again: they
   state the intent.
5. **Rebuild and rerun** `clispec next`. If a test that was green turns red, fix the
   regression before moving on.
6. **Repeat** until `All tests pass`.
7. **Check stability**: `clispec run spec/ --cli <binary> --runs 5` (if
   `clispec run --help` does not list it, run `clispec run` several times). An unstable
   test points to non-deterministic behavior (iteration order, date, unseeded
   randomness): fix it, or report it if the spec does not say which order is expected.

Refactor when the code calls for it, always with green specs before and after.

## Reading a failure

```
  ✗ a missing file is reported
      $ tool -c missing.yml
      exit: expected 1, got 0
      stderr (unchecked):
        | warning: missing.yml ignored
```

- `exit: expected X, got Y`: exit code.
- `stderr (unchecked):`: end of an output the test does not check; the cause is often
  there.
- `stdout: differs from expected` followed by a diff (`-` expected, `+` actual): watch
  out for newlines ("No newline at end of file").
- `file F: missing` / `should not exist` / diff: output files.
- `cannot run`: the binary passed to `--cli` cannot be started.
- `timed out`: the CLI is probably waiting on stdin or looping.
- `unstable value`: the CLI depends on the clock, on randomness or on an iteration
  order that the spec does not declare. Make the output deterministic, or ask the user;
  do not add the exception yourself.

## Report

At the end, or if you stop: number of green tests out of the total, tests still "to
fill", questions asked or pending about the spec, and any unstable tests.
