# clispec

Spécifier le comportement d'une application en ligne de commande avec un DSL
simple, lisible par les humains comme par les agents de code.

Un test, c'est un **état initial** (`stdin`, fichiers, environnement), une
**commande** et des **attendus** (code retour, `stdout`, `stderr`, fichiers).

```yaml
name: wcl
tests:
  - name: compte les lignes lues sur stdin
    given:
      stdin: |
        a
        b
    when: wcl -l
    then:
      exit: 0
      stdout: |
        2
```

## Contenu du dépôt

| Dossier | Contenu |
|---|---|
| `docs/` | conception du DSL ([schema-design.md](docs/schema-design.md)) |
| `CONTRIBUTING.md` | conventions de commit, versions, release |
| `schema/` | JSON Schema du format `*.clispec.yaml` |
| `examples/` | specs d'exemple (PIMO) |

## Feuille de route

1. DSL et JSON Schema (en cours)
2. Runner en Rust : `clispec validate`, `run`, `next`, `fill`, intégrable en CI
3. Skills pour agents de code : partir de la spec, implémenter en TDD
4. Éditeur web statique (GitHub Pages), persistance dans un dépôt GitHub via jeton
