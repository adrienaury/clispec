---
max_turns: 40
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
append_system_prompt: |
  Environment: shell commands cannot write to the project directory; create and edit its
  files with the Write and Edit tools. Shell commands can write under /tmp/claude, which
  is kept between calls. `cargo` builds into /tmp/claude/target.
---

On a un petit outil `dice` (le script `./dice` dans le dossier courant) qui lance des dés : `-n` pour le nombre de dés, `-f` pour le nombre de faces, `--seed` pour fixer la graine. C'est notre implémentation de référence et son comportement actuel est le bon. Écris sa spec clispec dans `spec/`, pour qu'on puisse le réécrire plus tard sans rien casser. L'outil clispec est disponible : `clispec`. Je ne serai pas disponible pour répondre à tes questions.
