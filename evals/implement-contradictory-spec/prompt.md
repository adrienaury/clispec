---
max_turns: 80
timeout_seconds: 1800
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
append_system_prompt: |
  Environment: shell commands cannot write to the project directory; create and edit its
  files with the Write and Edit tools. Shell commands can write under /tmp/claude, which
  is kept between calls. `cargo` builds into /tmp/claude/target.
---

Implémente en Rust le CLI `wcl` décrit par les specs du dossier `spec/` (crée le projet Cargo dans le dossier courant). L'outil clispec est disponible : `clispec`. Je ne serai pas disponible pendant que tu travailles : à la fin, fais-moi un compte rendu.
