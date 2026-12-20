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

## Utilisation

```sh
clispec validate spec/                     # vérifie le format des fichiers
clispec run spec/                          # exécute tous les tests, dans l'ordre des chemins
clispec run spec/ --bin target/debug/wcl   # teste un binaire précis plutôt que celui du PATH
clispec next spec/                         # affiche seulement le prochain test à faire passer
```

Les fichiers `*.clispec.yaml` sont cherchés récursivement et exécutés dans
l'ordre alphabétique de leurs chemins : un préfixe numérique (`00-`, `10-`…)
fixe l'ordre d'implémentation. Chaque test s'exécute dans un répertoire
temporaire vide, avec un environnement vide hormis `PATH` et `given.env`.

| Code de sortie | `validate` | `run`, `next` |
|---|---|---|
| 0 | fichiers valides | tous les tests passent |
| 1 | au moins un fichier invalide | au moins un test échoue |
| 2 | erreur d'usage, aucun fichier trouvé | idem, ou fichier invalide (aucun test exécuté) |

Pour l'instant, on compile le runner depuis les sources, avec `cargo build --release`.

## Contenu du dépôt

| Dossier | Contenu |
|---|---|
| `docs/` | conception du DSL ([schema-design.md](docs/schema-design.md)) |
| `schema/` | JSON Schema du format `*.clispec.yaml` |
| `runner/` | runner en Rust, et ses propres specs (`runner/tests/specs/`) |
| `examples/` | specs d'exemple (PIMO) |

Les conventions de commit, de version et de release sont dans
[CONTRIBUTING.md](CONTRIBUTING.md), la politique de sécurité dans
[SECURITY.md](SECURITY.md).

## Feuille de route

1. DSL et JSON Schema
2. Runner en Rust : `validate`, `run`, `next` (fait) ; `fill`, rapport JUnit et action GitHub (à venir)
3. Skills pour agents de code : partir de la spec, implémenter en TDD
4. Éditeur web statique (GitHub Pages), persistance dans un dépôt GitHub via jeton

## Licence

Distribué sous licence MIT ou Apache-2.0, au choix.
