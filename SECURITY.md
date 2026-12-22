# Security policy

## Supported versions

Only the latest published version receives security fixes.

## Reporting a vulnerability

Do not disclose a vulnerability in a public issue.

Use GitHub's private reporting: the repository's **Security** tab, then
**Report a vulnerability**. Describe the problem, the version concerned and, if
possible, a way to reproduce it (a minimal `*.clispec.yaml` spec).

## What counts as a vulnerability

`clispec run`, `next` and `fill` run the CLI given by `--cli`, with the arguments,
input, files and environment described by the specs. A spec cannot run any other
program. However, the CLI under test does what these inputs ask of it: only use
unknown specs to test a CLI whose behavior you know. This normal operation is not
a vulnerability.

The following, on the other hand, are considered vulnerabilities:

- a file written or read outside a test's temporary directory because of
  `given.files` or `then.files` (absolute path, `..`, symbolic link, including a
  link created by the CLI under test);
- an environment variable of the host passed to the CLI under test, which must
  only receive those in `given.env` (and `SystemRoot` on Windows, see the README);
- a temporary test directory left on disk after the run;
- a program other than the CLI given by `--cli` launched from a spec;
- a command executed by `clispec validate`, which must never run anything.
