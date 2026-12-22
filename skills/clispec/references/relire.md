# Relire une spec clispec

But : trouver ce qui empêcherait d'implémenter correctement le CLI à partir de
la spec seule — erreurs de format, ambiguïtés, oublis, contradictions — et
proposer des corrections. Lis d'abord [dsl.md](dsl.md).

Ne modifie pas les fichiers pendant la relecture : produis un rapport, puis
applique les corrections que l'utilisateur accepte. La spec est un contrat ;
c'est à lui de trancher.

## 1. Format

Lance `clispec validate <dossier>`. Une spec invalide n'exécute aucun test :
ces erreurs passent en premier dans le rapport.

## 2. Ce qu'il faut chercher

**Ambiguïtés** (un même texte de spec admet plusieurs implémentations) :
- `template` au domaine trop large (`.+`), ou variable qui couvre un texte fixe,
  là où la sortie est prévisible ;
- frontière déclarée (`uncontrolled`) pour cacher un défaut du CLI, comme un ordre
  de lignes instable : la spec doit exiger un ordre ;
- canal absent de `then` alors qu'il compte : un succès sans `stderr: ""`, une
  erreur sans `stdout: ""` ;
- fichier écrit par le CLI mais non vérifié, ou fichier qui ne devrait pas
  exister et n'est pas déclaré `null` ;
- code retour absent sur un cas d'erreur ;
- ordre de sortie non spécifié alors qu'il pourrait varier (lignes d'un
  dictionnaire, parcours de fichiers).

**Oublis** (comportements que la spec ne couvre pas) : passe en revue les cas
systématiques de [ecrire.md](ecrire.md), section 4, pour chaque fonctionnalité.

**Contradictions** : deux tests qui exigent des choses incompatibles, ou des
conventions qui changent d'un fichier à l'autre (codes retour, format des
messages d'erreur).

**Organisation** :
- `00-basics` présent et en tête ;
- un aspect par fichier, numérotation de 10 en 10, ordre du simple au complexe ;
- noms de tests qui décrivent un comportement ;
- `description` présente.

**Écarts à la vision** :
- un test qui enchaîne plusieurs exécutions, ou dépend d'un autre test ;
- un besoin de shell ou d'un autre programme (souvent visible dans les noms ou
  descriptions) ;
- une dépendance implicite à l'environnement de l'hôte : si le CLI a besoin de
  `PATH`, `HOME` ou `TMPDIR`, la spec doit les déclarer dans `given.env` ;
- une dérogation (`given.uncontrolled`) dont la raison ne convainc pas : l'heure
  ou un tirage sans enjeu de sécurité devraient plutôt être une entrée du CLI.

**Attendus à remplir** : liste les `stdout:`/`stderr:` vides restants.

## 3. Si une implémentation existe

- `clispec run <dossier> --cli <binaire>` : chaque échec est soit un défaut du
  CLI, soit un défaut de la spec. Signale-le sans présumer.
- `clispec run <dossier> --cli <binaire> --runs 10` : un test instable révèle
  une spec ambiguë ou un CLI non déterministe. Dans les deux cas, il faut trancher.

## 4. Prouver une ambiguïté

Une ambiguïté convainc mieux par l'exemple. Quand c'est possible, écris une
implémentation volontairement fausse mais qui passe la spec (un petit script
dans un dossier à part, jamais dans la spec), et montre-la : « un `wcl` qui
affiche `lignes: 20` passe le test, parce que le domaine `.*` l'accepte ». Après
correction, la même implémentation doit échouer.

Le script lancé par `--cli` doit être exécutable et ne pas dépendre de `PATH` :
utilise un chemin absolu dans son en-tête (`#!/bin/sh`, `#!/usr/bin/python3`).

## 5. Rapport

Classe les points du plus bloquant au moins grave, chacun avec le fichier, le
test, le problème en une phrase et une correction proposée en YAML :

```
## Bloquant
- 10-masking/00-constant.clispec.yaml, « remplace la valeur » : `then.exit`
  vaut "0" (texte) → spec invalide. Correction : `exit: 0`.

## Ambiguïtés
- …

## Oublis
- …

## Remarques
- …
```

Termine par une question : quelles corrections appliquer ?
