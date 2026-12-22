---
name: clispec
description: Spécifier, relire et implémenter des applications en ligne de commande (CLI) avec clispec, un DSL YAML (fichiers *.clispec.yaml) qui décrit le comportement attendu d'un CLI — arguments, stdin, fichiers et environnement en entrée ; code retour, stdout, stderr et fichiers en sortie. Utilise cette skill dès qu'un projet contient des fichiers *.clispec.yaml ou un dossier de specs clispec, quand l'utilisateur veut écrire ou compléter la spec d'un CLI, faire relire une spec, ou implémenter (ou corriger) un CLI à partir de ses specs, même s'il ne prononce pas le mot « clispec » (« spécifie le comportement de mon outil en ligne de commande », « implémente ce CLI en TDD à partir des specs », « que manque-t-il à ma spec ? »).
---

# clispec

clispec spécifie le comportement observable d'**un seul CLI**. Chaque test isole
**une exécution** : toutes les frontières du CLI sont bouchonnées dans `given`
(arguments, stdin, fichiers, environnement) et seules ses sorties sont observées
dans `then` (code retour, stdout, stderr, fichiers). La spec décrit ce qu'il faut
construire : un humain ou un agent doit pouvoir implémenter le CLI à partir
d'elle seule.

## Choisir le parcours

| L'utilisateur veut… | Lire |
|---|---|
| écrire une spec, ou en ajouter une partie | [references/ecrire.md](references/ecrire.md) |
| faire relire une spec existante | [references/relire.md](references/relire.md) |
| implémenter ou corriger le CLI à partir des specs | [references/implementer.md](references/implementer.md) |

Lis aussi [references/dsl.md](references/dsl.md) avant d'écrire ou de modifier
le moindre fichier `*.clispec.yaml` : le format est strict, et une spec invalide
n'exécute aucun test.

## Le DSL en bref

```yaml
name: Comptage des lignes          # nom de la spec
description: Lecture sur stdin.    # facultatif : ce sur quoi elle se concentre
tests:                             # du plus simple au plus complexe
  - name: compte les lignes lues sur stdin
    given:                         # état initial, entièrement décrit
      stdin: |
        a
        b
    when: [-l]                     # arguments du CLI, un élément par argument
    then:                          # attendus ; ce qui n'est pas écrit n'est pas vérifié
      exit: 0
      stdout: |
        2
      stderr: ""
```

Vingt mots-clés en tout. Une valeur texte est comparée **à l'identique** ; la
seule alternative est `template` (identique à un modèle, aux variables
`{{nom}}` près, pour les valeurs que la spec ne peut pas écrire).

## Organisation des specs

Les specs vivent dans un dossier (par convention `spec/` à la racine du projet).
L'arborescence porte la hiérarchie et l'ordre, sans mot-clé :

```
spec/
  00-basics.clispec.yaml      # sans argument, --help, --version, option inconnue
  10-<thème>/
    00-<aspect>.clispec.yaml
    10-<aspect>.clispec.yaml
  20-<thème>/
    ...
```

Un dossier = un thème, un fichier = un aspect, un préfixe numérique (de 10 en 10)
= l'ordre d'implémentation, du plus simple au plus avancé. Les tests d'un fichier
suivent le même ordre.

## L'outil `clispec`

```sh
clispec validate spec/                 # vérifie le format (n'exécute rien)
clispec run  spec/ --cli <binaire>     # exécute tous les tests, dans l'ordre
clispec next spec/ --cli <binaire>     # n'affiche que le premier test en échec
clispec next spec/ --cli <binaire> --trace     # avec le détail de son exécution
clispec fill spec/ --cli <binaire>     # écrit les sorties des stdout:/stderr: laissés vides
clispec run  spec/ --cli <binaire> --runs 10   # détecte les tests instables
```

`--cli` est un chemin (`target/debug/outil`, `./outil`) ou un nom cherché dans le
`PATH`.

| Code | `validate` | `run`, `next` | `fill` |
|---|---|---|---|
| 0 | fichiers valides | tous les tests passent | tout est rempli, ou rien à remplir |
| 1 | au moins un fichier invalide | au moins un test échoue | au moins un attendu refusé |
| 2 | erreur d'usage, aucun fichier | idem, ou spec invalide (aucun test exécuté) | idem |

`--runs` et `--trace` n'existent que dans les versions récentes : vérifie leur
présence avec `clispec run --help`. Si `--runs` manque, relance simplement `clispec run` plusieurs fois.

Si `clispec` n'est pas installé, télécharge le binaire de la dernière release :
https://github.com/adrienaury/clispec/releases (archives Linux x86_64 et
aarch64, Windows x86_64, avec `SHA256SUMS`). Par exemple sous Linux x86_64 :

```sh
curl -sSfL -o clispec.tar.gz \
  https://github.com/adrienaury/clispec/releases/latest/download/clispec-v<VERSION>-x86_64-unknown-linux-musl.tar.gz
```

Le nom de l'archive contient la version : consulte la page des releases pour la
connaître.

## Ce que clispec ne fait pas, par principe

- **Pas d'étapes** : un enchaînement se teste étape par étape, l'état produit
  par l'une (un fichier) étant déclaré dans le `given` de la suivante.
- **Pas de shell** : `when` ne contient que des arguments, jamais de pipe ni de
  script, ni le nom d'un autre programme.
- **Pas de tests d'intégration** : serveurs, bases de données, plusieurs
  programmes qui coopèrent relèvent d'autres outils.

Si l'utilisateur demande l'une de ces choses, explique pourquoi et propose la
forme clispec équivalente (tests séparés, fichiers dans `given`…).
