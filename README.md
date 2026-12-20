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
clispec fill spec/                         # écrit les sorties des attendus laissés vides
```

Les fichiers `*.clispec.yaml` sont cherchés récursivement et exécutés dans
l'ordre alphabétique de leurs chemins : un préfixe numérique (`00-`, `10-`…)
fixe l'ordre d'implémentation. Chaque test s'exécute dans un répertoire
temporaire vide, avec un environnement vide hormis `PATH` et `given.env`.

`clispec fill` sert aux sorties qu'on ne peut pas écrire à la main, comme celles
d'un générateur pseudo-aléatoire à graine fixée. On laisse l'attendu vide
(`stdout:`), `fill` exécute le test et écrit la sortie obtenue dans la spec, sans
toucher au reste du fichier. Il refuse si la sortie change d'une exécution à
l'autre (`--runs`, 2 par défaut) ou si le test échoue déjà sur ses autres attendus.

| Code de sortie | `validate` | `run`, `next` | `fill` |
|---|---|---|---|
| 0 | fichiers valides | tous les tests passent | tout est rempli, ou rien à remplir |
| 1 | au moins un fichier invalide | au moins un test échoue | au moins un attendu refusé |
| 2 | erreur d'usage, aucun fichier trouvé | idem, ou fichier invalide (aucun test exécuté) | idem |

Les binaires (Linux x86_64 et aarch64, Windows) sont publiés dans les
[releases GitHub](https://github.com/adrienaury/clispec/releases).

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
2. Runner en Rust : `validate`, `run`, `next`, `fill` (fait) ; rapport JUnit et action GitHub (à venir)
3. Skills pour agents de code : partir de la spec, implémenter en TDD
4. Éditeur web statique (GitHub Pages), persistance dans un dépôt GitHub via jeton

## Licence

Distribué sous licence MIT ou Apache-2.0, au choix.
