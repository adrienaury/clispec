<!--
The title and description of the PR become the commit message (squash merge).
The title follows Conventional Commits, with a lowercase subject: it becomes a
changelog entry. Example: `feat(dsl): add the description keyword`.
-->

## Purpose

<!--
What the PR changes, and why. Link to the issue if useful.
For a breaking change, end with a `BREAKING CHANGE: …` paragraph (without the
backquotes) that says how to migrate: it is copied into the changelog.
-->

## Checks

- [ ] The title follows Conventional Commits (types and scopes in CONTRIBUTING.md).
- [ ] A visible change to the DSL, the runner or the action is flagged (`feat`, `fix`, `!` and a `BREAKING CHANGE` paragraph for a breaking change).
- [ ] The example specs are still valid against the JSON Schema.
