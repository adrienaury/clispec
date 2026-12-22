---
max_turns: 40
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
append_system_prompt: |
  Environment: shell commands cannot write to the project directory; create and edit its
  files with the Write and Edit tools. Shell commands can write under /tmp/claude, which
  is kept between calls. `cargo` builds into /tmp/claude/target.
---

J'ai besoin de spécifier un petit outil en ligne de commande, `wcl`, qui compte les lignes, les mots et les caractères (octets) de son entrée standard ou d'un fichier passé en argument, un peu comme `wc`. Options : `-l` (lignes), `-w` (mots), `-c` (caractères) ; sans option, il affiche les trois. Il n'existe pas encore. Écris sa spec clispec dans `spec/`. Je ne serai pas disponible pour répondre à tes questions : fais des choix raisonnables et liste-les à la fin. L'outil clispec est disponible : `clispec`.
