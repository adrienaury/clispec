# clispec — Design of the DSL (draft v1, minimal version)

## Principle

A test is an **initial state**, the **arguments** passed to the CLI under test,
and **expectations**. Nothing more.

A suite of specs describes **a single CLI**, and each test isolates **one run**
of it: all the boundaries of the CLI are stubbed in `given`, its outputs observed
in `then`. The full vision is in the [README](../README.md#vision).

```yaml
name: wcl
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

## Keywords (the complete list: 20)

| Level | Keyword | Role |
|---|---|---|
| file | `name` | name of the spec |
| file | `description` | what this spec focuses on (optional) |
| file | `tests` | list of tests, from the simplest to the most complex |
| test | `name` | description of the behavior |
| test | `given` | initial state |
| test | `when` | arguments passed to the CLI under test (list; if omitted: no arguments) |
| test | `then` | expectations |
| given | `stdin` | standard input |
| given | `files` | files present before the run (path → content) |
| given | `env` | environment variables, the only ones the CLI receives |
| given | `uncontrolled` | uncontrolled boundaries: `random` or `clock` → reason |
| then | `exit` | exit code |
| then | `stdout` | standard output |
| then | `stderr` | standard error |
| then | `files` | files expected after the run (path → content) |
| value | `template` | the output is identical to the template, except for the `{{name}}` variables |
| then | `vars` | variables of the templates: name → domain |
| variable | `regex` | domain: an expression that must match the whole value |
| variable | `varies` | uncontrolled boundaries the value depends on; it may then change from one run to the next, and must if it depends on `random` |
| variable | `distinct` | the value differs from that of the other `distinct` variables |

## Rules

1. **A text value is compared exactly.** This is the normal case.
2. YAML blocks handle the final newline: `|` adds one, `|-` does not.
3. **What is not written in `then` is not checked.**
4. In `then.files`, `null` means "this file must not exist".
5. Each test runs in an empty temporary directory. Nothing is inherited from the
   host environment: the CLI receives exactly the variables in `env`, not even
   `PATH`. The only exception is the runtime foundation of Windows: `SystemRoot`
   is passed there with its host value, unless `env` declares it, because Winsock
   and the system random generator need it. To detect a hidden boundary, clispec
   also runs the test again with a `TZ` it adds itself (see
   [below](#hidden-boundaries-the-time-zone)).
6. `when` is the list of arguments of the CLI under test, one item per argument:
   `[--seed, "1", -c, masking.yml]`. The name of the CLI is not in it: it is given
   at launch (`--cli`). There is no shell, hence no pipe, no redirection and no
   variable expansion. Arguments are text: a number is written in quotes (`"1"`),
   otherwise the spec is invalid.
7. To share content between tests, use YAML anchors (`&name` / `*name`). No
   keyword is needed.
8. **An output is part of the contract, or it is not.** If it is, it is written in
   full: exact text, or a template whose every free part is named (the cause given
   by the system in an error message). If it is not, it is absent from `then`.
   There is no partial check.
9. YAML 1.2: only `true` and `false` are booleans (`name: yes` remains text), and
   a duplicate key is an error.

```yaml
then:
  exit: 2
  stdout: ""                       # must be empty
  stderr: "tool: missing.txt not found\n"
  files:
    out.txt: "2\n"
    tmp.lock: null                 # must not exist
```

## Organization and order of the specs

One spec per file, and each file focuses on one aspect. Hierarchy and order rely
on the **file tree**, not on keywords:

- **a directory = a theme** (masking, logs, cache…);
- **a file = an aspect** of the theme;
- **a numeric prefix sets the order**: paths are read in alphabetical order, and
  that order is the implementation order, from the simplest to the most advanced;
- **inside a file**, tests are also ordered from the simplest to the most complex.

```
spec/
  00-basics.clispec.yaml          # --help, unknown option, launch without arguments
  10-masking/
    00-constant.clispec.yaml
    20-random-choice.clispec.yaml
  20-logs/
    00-verbosity.clispec.yaml     # format of the logs on stderr depending on --verbosity
  30-cache/
    00-dump.clispec.yaml
```

Numbers go up in tens, so that a file can be inserted without renumbering
everything.

Each file has a `name` and an optional `description`: what this spec is for, what
it focuses on. With `description`, the DSL has **14 keywords**, and 20 with
templates (`template`, `vars`, `regex`, `varies`, `distinct`) and uncontrolled
boundaries (`uncontrolled`, see below).

For an agent working test-first, the rule is simple: **take the tests in order,
make the first failing one pass, repeat.** The runner supports it without adding
anything to the DSL:

- `clispec run spec/ --cli target/debug/pimo` runs everything in this order;
- `clispec run spec/20-logs/ --cli target/debug/pimo` runs a single theme;
- `clispec run spec/ --cli target/debug/pimo --runs 10` runs each test 10 times to
  detect unstable tests;
- `clispec next spec/ --cli target/debug/pimo` shows only the first failing test,
  with its diff: it is the next thing to implement. `--trace` adds the details of
  the run.

The context shown on a failure changes neither the verdict nor what the CLI
receives: what is not in `then` remains unchecked.

## Values the spec cannot write: templates and variables

### The problem

With a fixed seed, a `randomChoice: [Mickael, Mathieu, Marcel]` mask always gives
the same output. But **which one**? Only an implementation can tell: the value
depends on the generator, on how the seed is derived, on the order of the draws.
Written in the spec, `seed 1 → Mickael` is an **observation of an
implementation**, not a specification: nobody can implement the CLI from it.

A spec therefore distinguishes two kinds of values:

| Kind | Example | Who can write it? |
|---|---|---|
| **property** | each name comes from the list; the same input gives the same output; it is stable with a fixed seed | the author, before any code |
| **reference vector** | seed 1 + `name=1` → `Mickael` | a reference implementation (`clispec fill`) |

Properties are written with a **template** (`template`) and its **variables**
(`vars`). Reference vectors remain exact values.

### Templates

```yaml
- name: with a seed, masking is consistent and the cache holds the same values
  given:
    files:
      masking.yml: |
        version: "1"
        seed: 1
        masking:
          - selector: { jsonpath: name }
            mask: { randomChoice: [Mickael, Mathieu, Marcel] }
            cache: name
    stdin: |
      {"name":"Toto"}
      {"name":"Titi"}
      {"name":"Toto"}
  when: [--dump-cache, name=cache.jsonl]
  then:
    exit: 0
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
          {"key":"Titi","value":"{{titi}}"}
```

Rules:

1. **A template is compared exactly, except for its variables.** It covers the
   whole output, like an exact value. It can be used wherever a text value is
   expected: `stdout`, `stderr`, `then.files`.
2. **In a template, `{{identifier}}` is always a variable** (letters, digits and
   `_`, no spaces, does not start with a digit). Any other form remains text:
   `{{ }}`, `{{ name }}`, `{{.Name}}`, a lone `{{`. Writing a literal `{{name}}` in
   a template requires a variable with the domain `\{\{name\}\}`. That is the price
   of a syntax without escaping. Outside a template, `{{` has no special meaning.
3. **Each variable is declared in `then.vars`, with a `regex` domain.** A variable
   that is not declared, or declared but never used, makes the spec invalid. The
   domain applies to the whole value (it is anchored). A variable without a domain
   would let a CLI write anything: the domain is what guides the implementer.
   **A variable covers only what is free; everything else is written in the
   template.** A `.*` domain around an expected text is a `contains` in disguise:
   it hides what the CLI writes around it. YAML anchors avoid repeating a domain.
4. **A variable has a single value throughout the test**, in every output where it
   appears. Two different variables may have the same value: Toto and Titi may draw
   the same name.
5. **`distinct: true`**: all the variables of the test marked `distinct` have
   pairwise different values (generated identifiers, a mask that guarantees
   uniqueness).
6. **A value is stable from one run to the next**, unless it references with
   `varies` a boundary declared as uncontrolled (see
   [below](#uncontrolled-boundaries)). This follows directly from the principle:
   `given` stubs all the boundaries of the CLI, so the output has no reason to
   change.
7. **The scope is the test, hence one run.** No variable is shared between tests:
   "seed 1 and seed 2 give different results" compares two runs and cannot be
   written.

```yaml
given:
  uncontrolled:
    random: "identifiers unique across machines: a seed would create duplicates"
then:
  vars:
    id1: &id { regex: "[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}", varies: random, distinct: true }
    id2: *id
  stdout:
    template: |
      created {{id1}}
      created {{id2}}
```

### What the runner does

- `run` and `next` run a test **at least twice** when it has a variable without
  `varies`, and compare the bound values: rule 6 is thus checked by the default
  command. `--runs N` applies with this minimum of 2.
- On failure, the report names the variables, their two values and where each one
  was found (`stdout`, `stderr` or a file, with the line).
- A template is never "to fill": `fill` does not touch it.

The matcher backtracks over the segments of the template: literal text is compared
exactly, and each variable tries the splits compatible with its domain and with
the values already bound, including from one output to another (stdout, stderr,
then the files in the order of their paths).

### Reference vectors: `clispec fill`

When reproducibility across versions is part of the contract (a user who replays a
masking with the same seed expects the same result after an update), the exact
values become a spec in their own right, like the test vectors of an RFC. They are
written in **a separate test**, named as such, next to the template test that
remains the spec of the behavior:

```yaml
- name: reference vectors, seed 1
  given: { files: { masking.yml: *conf }, stdin: *input }
  then:
    stdout:      # filled by clispec fill
```

`clispec fill` runs the tests with an empty `stdout` or `stderr` expectation
(`stdout:`, `stdout: ~`) and writes the actual output there.

- Only the empty line is replaced: comments and formatting are kept in the rest of
  the file. An output of several lines is written as a literal block (`|`), an
  output of one line in quotes.
- Each test is run several times (`--runs`, 2 by default): if the output changes,
  nothing is filled.
- If the test already fails on its other expectations (for example `exit`),
  nothing is filled.
- The modified file is parsed again before being written: each value must give
  back exactly the actual output.

Files are not concerned: in `then.files`, an empty value means "this file must not
exist".

As long as an expectation is not filled, `clispec run` reports the test as
"to fill" without making it fail.

A reference vector never replaces the template: a reimplementation with another
generator would fail the vectors while respecting every property. The vectors only
say whether it is **identical** to the old one.

### Rejected alternatives

- **An existing templating language** (Jinja, Go, Mustache): they are made to
  produce text, not to recognize it. Only their familiar `{{ }}` delimiters are
  kept; their escapes (`{{ '{{' }}`, `{% raw %}`) are unreadable.
- **`regex` as an expectation** (accepted until 0.2): a template says the same
  thing, better. The variable part has a name and a domain, the rest is compared
  exactly, and a failure gives a diff. `regex` now only means the domain of a
  variable.
- **`contains`** (accepted until 0.3): it checks a text without saying what the
  rest is, and so avoids deciding whether the output is part of the contract. A
  real example: logs timestamped to the minute almost always passed, then failed
  when the minute changed between two runs. A template forces the author to see the
  time, to name it and to declare `clock`.
- **`regex` with named groups and backreferences**: no extra keyword, but
  unreadable on JSON, where every `{`, `"` and `.` must be escaped.
- **Imposing the algorithm of the generator**: only when compatibility requires
  it, and reference vectors already express that.
- **Statistical assertions** ("each name appears over 100 inputs"): unstable by
  nature.
- **Variables shared between tests**: they break isolation.

## Uncontrolled boundaries

**Every boundary is controlled by `given`, or declared uncontrolled with a
reason.** A value that cannot be reproduced can still be specified: "prints a
43-character base64url token" is a complete spec.

```yaml
- name: generates an API token
  given:
    uncontrolled:
      random: "security token: a seed would be a flaw"
  when: [token, new]
  then:
    vars:
      token: { regex: "[A-Za-z0-9_-]{43}", varies: random }
    stdout:
      template: |
        {{token}}
```

1. **The list of boundaries is closed**: `random` (unseeded randomness) and
   `clock`.
2. **The reason is mandatory.** It is meant for the reader: why does the spec not
   require this boundary to be an input?
3. **A variable that varies references its boundary**: `varies: random`, or a list
   when it depends on several (`varies: [clock, random]` for a ULID or a UUIDv7).
   Referencing an undeclared boundary makes the spec invalid, and so does declaring
   a boundary that is not used.
4. **A value that depends on `random` must change** at least once over the runs of
   the test. Otherwise, a token generator that always prints the same token would
   pass. `clock` requires nothing: two close runs may show the same time.
5. **`uncontrolled` describes the outside world, never a lack of determinism in
   the CLI.** An iteration order or internal concurrency does not come from
   outside: it is a defect, even when the language draws it at random. The spec
   requires an order, and the test fails as long as the CLI does not respect it.
6. **The declaration opens no access.** The CLI receives nothing more: it makes
   visible a gap that already exists. The isolation of the test is unchanged.

### When to make an exception?

- **Security randomness** (key, token, salt): the exception is the right answer.
  Offering a seed would be a flaw.
- **Other randomness** (draw, sample, masking): prefer a controlled input
  (`--seed`, an environment variable).
- **Clock**: prefer a controlled input, for example `SOURCE_DATE_EPOCH` in
  `given.env`. The `clock` exception is for CLIs that cannot accept one yet: the
  spec then only says what the date looks like.

### What the runner does with them

- `run` and `next` run a test again until each variable that depends on `random`
  has changed, and fail after **20 runs** without a change, whatever `--runs` says.
  The second run is almost always enough. With a small domain, the same value may
  come out several times in a row: at 20 runs, a fair coin toss is wrongly
  reported about twice in a million.
- Two limits are accepted. A heavily biased draw (one value 99% of the time) may
  be reported by mistake. With `varies: [clock, random]`, the clock alone can make
  the value change and hide constant randomness.
- `run`, its Markdown summary and `validate` count the exceptions, one per test
  and per boundary: `Uncontrolled boundaries: 2 (random: 1, clock: 1)`.
- `--strict` (`run` and `validate`) refuses them: a spec that declares any is
  invalid, and no test is run. `--allow random`, which can be repeated, accepts a
  boundary despite `--strict`.

### Rejected alternatives for boundaries

- **`unordered`** (comparing lines regardless of their order): it would
  accommodate a non-deterministic output instead of getting it fixed.
- **`varies: true`**: it says neither which boundary is not controlled, nor why.
- **`host`**: the name or the files of the machine do not vary from one run to the
  next, and accepting them would weaken isolation.
- **`network`**: out of scope for v1 (see below).

## Hidden boundaries: the time zone

An empty environment does not hide everything. Without `TZ`, a CLI reads the time
zone **of the machine**: a test that expects `06:00` passes in CI, in UTC, and
fails on a laptop in Paris. Running the test again on the same machine shows
nothing, so clispec changes what should not matter.

1. **A test that passes is run again with `TZ=Pacific/Kiritimati`, then
   `TZ=Pacific/Pago_Pago`.** Its result must stay the same: same verdict, same
   values for the variables without `varies`. The two zones are 25 hours apart, so
   their dates always differ: a local date is caught at any time of the day.
2. **A test that declares `TZ` in `given.env` controls this boundary** and is not
   run again. It is the fix when the time zone is an input of the CLI. Otherwise,
   the CLI should write UTC, or an offset it does not take from the machine.
   Declare `TZ` only when the time zone is an input of the behavior under test,
   never to save runs or to silence the failure: a CLI that uses the local time by
   mistake would then pass.
3. **It is the only exception to "the CLI receives exactly `given.env`"**, and it
   is for detection only. The first runs respect the rule, and nothing of the host
   is let in. A CLI that prints its whole environment sees this `TZ`: its test must
   declare it.
4. Before blaming the time zone, clispec alternates runs without and with `TZ`: a
   test that is unstable for another reason is reported as `unstable`.
5. `fill` does the same check, and refuses an output that changes.

What it does not detect: a CLI that ignores `TZ` (many Windows programs ask the
system directly), a zone name the CLI cannot resolve because no time zone database
is installed, and an output that `then` does not check.

### Rejected alternatives for the time zone

- **Setting `TZ=UTC` for every test**: the result would be the same everywhere, but
  the dependency would stay hidden, and the spec would not say it.
- **An option to turn the check on**: a hidden dependency would then stay hidden by
  default.

## Out of scope for v1

- Statistical properties of non-deterministic outputs: a template checks their
  shape, and that a random value changes (`varies`), not their distribution.
- Server processes and network exchanges. If they ever come into scope, it will be
  as a boundary stubbed declaratively in `given` (a fake server that answers X),
  never as a script.

## Excluded on principle

- **Multi-step scenarios.** A test isolates one run: each step is tested
  separately, the state produced by one being declared in the `given` of the next.
- **Shell, pipes and scripts in `when`**, which describe a pipeline and not the CLI
  under test. `when` contains only arguments: they cannot be expressed.
- **Programs other than the CLI under test**, and more broadly everything that
  belongs to integration testing.
