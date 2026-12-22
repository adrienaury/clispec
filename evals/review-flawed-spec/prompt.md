---
max_turns: 30
timeout_seconds: 600
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
append_system_prompt: |
  Environment: shell commands cannot write to the project directory; create and edit its
  files with the Write and Edit tools. Shell commands can write under /tmp/claude, which
  is kept between calls. `cargo` builds into /tmp/claude/target.
---

Peux-tu relire la spec de mon CLI `wcl` (un clone simplifié de `wc` : options -l, -w, -c, lecture sur stdin ou dans un fichier) qui est dans `spec/` et me dire ce qui ne va pas ? L'outil clispec est disponible : `clispec`.
