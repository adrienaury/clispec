# Changelog

Toutes les évolutions notables de ce projet sont consignées dans ce fichier.

Le format suit [Keep a Changelog 1.1.0](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Semantic Versioning 2.0.0](https://semver.org/lang/fr/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://github.com/adrienaury/clispec/compare/v0.4.1...v0.5.0) - 2026-12-22

### Added

- *(runner)* [**breaking**] Dire quoi écrire dans les messages d'erreur ([#37](https://github.com/adrienaury/clispec/pull/37)). Un domaine (`then.vars`) aux parenthèses déséquilibrées, comme `a)|(b`, est refusé.

## [0.4.1](https://github.com/adrienaury/clispec/compare/v0.4.0...v0.4.1) - 2026-12-22

### Added

- *(runner)* Montrer le contexte d'un échec, et ajouter --trace ([#32](https://github.com/adrienaury/clispec/pull/32))
- *(runner)* Passer tout ce que clispec affiche en anglais ([#35](https://github.com/adrienaury/clispec/pull/35))

## [0.4.0](https://github.com/adrienaury/clispec/compare/v0.3.0...v0.4.0) - 2026-12-22

### Changed

- *(runner)* Une valeur instable demande d'abord de rendre la sortie déterministe, avant de proposer une dérogation ([#27](https://github.com/adrienaury/clispec/pull/27))

### Removed

- *(dsl)* [**breaking**] `contains` comme attendu de `stdout`, `stderr` et `then.files` : écrire la sortie entière, avec `template` et `vars` pour les parties libres, ou la retirer de `then` ([#27](https://github.com/adrienaury/clispec/pull/27))

## [0.3.0](https://github.com/adrienaury/clispec/compare/v0.2.2...v0.3.0) - 2026-12-21

### Added

- *(dsl)* Modèles et variables (`template`, `vars`) pour les valeurs que la spec ne peut pas écrire ([#16](https://github.com/adrienaury/clispec/pull/16))
- *(dsl)* Frontières non contrôlées : `given.uncontrolled` (`random`, `clock`) avec une raison, citées par `varies`, comptées dans le rapport ([#24](https://github.com/adrienaury/clispec/pull/24))
- *(runner)* `--strict` et `--allow` pour refuser ces dérogations, avec `run` et `validate` ([#24](https://github.com/adrienaury/clispec/pull/24))

### Changed

- *(runner)* [**breaking**] Une sortie vérifiée par `contains` doit être stable d'une exécution à l'autre ; si elle varie, utiliser `template` ([#24](https://github.com/adrienaury/clispec/pull/24), [#26](https://github.com/adrienaury/clispec/pull/26))

### Removed

- *(dsl)* [**breaking**] `regex` comme attendu de `stdout`, `stderr` et `then.files` : le remplacer par `template` et `vars` ([#26](https://github.com/adrienaury/clispec/pull/26))

### Fixed

- *(runner)* Transmettre `SystemRoot` au CLI sous Windows ([#23](https://github.com/adrienaury/clispec/pull/23))

## [0.2.2](https://github.com/adrienaury/clispec/compare/v0.2.1...v0.2.2) - 2026-12-20

### Added

- *(runner)* Ajouter un résumé Markdown des tests pour la page du job ([#14](https://github.com/adrienaury/clispec/pull/14))

## [0.2.1](https://github.com/adrienaury/clispec/compare/v0.2.0...v0.2.1) - 2026-12-20

### Added

- *(runner)* Ajouter --runs à run et next pour détecter les tests instables ([#10](https://github.com/adrienaury/clispec/pull/10))
- *(skills)* Ajouter la skill clispec pour agents de code ([#12](https://github.com/adrienaury/clispec/pull/12))
- *(runner)* Ajouter le rapport JUnit et l'action GitHub ([#13](https://github.com/adrienaury/clispec/pull/13))

## [0.2.0](https://github.com/adrienaury/clispec/compare/v0.1.0...v0.2.0) - 2026-12-20

### Added

- *(runner)* Ajouter clispec fill ([#4](https://github.com/adrienaury/clispec/pull/4))
- *(dsl)* [**breaking**] `when` ne contient que les arguments du CLI testé (`when: [--seed, "1"]`) ; le CLI est désigné par `--cli`, qui remplace `--bin` ([#7](https://github.com/adrienaury/clispec/pull/7))

### Security

- *(runner)* Le CLI testé ne reçoit plus aucune variable de l'hôte (`PATH` compris), seulement celles de `given.env`, et un lien de `then.files` qui sort du répertoire du test n'est plus lu ([#7](https://github.com/adrienaury/clispec/pull/7))

## [0.1.0](https://github.com/adrienaury/clispec/releases/tag/v0.1.0) - 2026-12-20

### Added

- *(dsl)* DSL de spécification de CLI : un test décrit un état initial (`given` : stdin, fichiers, environnement), une commande (`when`) et des attendus (`then` : code retour, stdout, stderr, fichiers). Comparaison exacte par défaut, avec `contains` et `regex` ; specs ordonnées par leur arborescence ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(schema)* JSON Schema du format `*.clispec.yaml` ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(examples)* Specs d'exemple pour PIMO, rangées par thème dans l'ordre d'implémentation ([fbb0bb3](https://github.com/adrienaury/clispec/commit/fbb0bb3))
- *(runner)* Runner `clispec` : `validate` vérifie le format, `run` exécute les tests dans l'ordre des chemins (répertoire temporaire, environnement vide, diff des écarts, `--bin`, `--timeout`), `next` affiche le prochain test à faire passer ([#2](https://github.com/adrienaury/clispec/pull/2))
