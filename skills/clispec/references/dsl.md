# Référence du DSL clispec

Format des fichiers `*.clispec.yaml`. Le JSON Schema officiel est
`schema/clispec.schema.json` dans le dépôt clispec ; `clispec validate` l'applique.

## Les 16 mots-clés

| Niveau | Mot-clé | Valeur |
|---|---|---|
| fichier | `name` | texte, obligatoire |
| fichier | `description` | texte, facultatif |
| fichier | `tests` | liste non vide de tests |
| test | `name` | texte, obligatoire : le comportement décrit |
| test | `given` | état initial (facultatif) |
| test | `when` | liste de textes : les arguments (facultatif ; absent = aucun argument) |
| test | `then` | attendus (facultatif) |
| given | `stdin` | texte |
| given | `files` | chemin relatif → contenu texte |
| given | `env` | nom → valeur (texte, nombre ou booléen) |
| then | `exit` | entier de 0 à 255 |
| then | `stdout` | texte attendu, ou vide (à remplir) |
| then | `stderr` | texte attendu, ou vide (à remplir) |
| then | `files` | chemin relatif → texte attendu, ou vide (le fichier ne doit pas exister) |
| valeur | `contains` | `{ contains: "…" }` : la sortie contient ce texte |
| valeur | `regex` | `{ regex: '…' }` : la sortie correspond à l'expression |

Aucun autre mot-clé n'est accepté : une faute de frappe (`expect:` au lieu de
`then:`) rend le fichier invalide.

## Règles de comparaison

- **Égalité exacte par défaut**, octet pour octet. C'est la forme à préférer :
  elle dit précisément ce que le CLI doit produire.
- **Retour à la ligne final** : `|` le garde, `|-` le retire, `""` vaut une
  sortie vide. `stdout: "3\n"` et le bloc `|` contenant `3` sont équivalents.
- **Non vérifié** : un canal absent de `then` n'est pas vérifié. Écris
  `stderr: ""` pour exiger une sortie d'erreur vide.
- **`regex`** cherche une correspondance n'importe où (syntaxe de la crate Rust
  `regex`, sans lookahead) : ancre avec `^`/`$`, et `(?m)` pour les ancres par
  ligne, `(?s)` pour que `.` traverse les lignes.
- **Un seul matcher par canal** : on ne peut pas combiner deux `contains`.
- **Fichiers** : `then.files.<chemin>` vide (`null`) exige que le fichier
  n'existe pas. Un fichier non cité n'est pas vérifié.

## `when`

- Un élément = un argument, transmis tel quel, **sans shell** : pas de pipe,
  de redirection, de `$VAR` ni de glob.
- Le nom du CLI n'y figure pas : il est donné à l'exécution (`--cli`).
- **Tout élément est un texte** : un nombre s'écrit entre guillemets (`"3"`),
  sinon la spec est invalide. De même `"true"`, `"null"`, `"1.0"`.
- Une valeur qui contient `:`, `#`, `{`, `[`, `,` ou commence par `-` suivi
  d'une espace se met entre guillemets : `[--mask, "name={constant: x}"]`.

```yaml
when: [--seed, "1", -c, masking.yml]
when: [--format=json, input.txt]
when: [--, -fichier-qui-commence-par-un-tiret]
```

## Environnement d'exécution

- Chaque test s'exécute dans un **répertoire temporaire vide**, qui est le
  répertoire courant du CLI. `given.files` y crée les fichiers (les dossiers
  intermédiaires sont créés).
- **Rien n'est hérité de l'hôte** : le CLI reçoit exactement `given.env`, pas
  même `PATH`, `HOME` ou `TMPDIR`. Si le CLI en a besoin (lancer un programme
  par son nom, écrire dans un dossier temporaire), la spec les déclare : ce sont
  des frontières comme les autres.
- Les chemins de `files` sont relatifs et restent dans le répertoire du test
  (pas de chemin absolu, pas de `..`).

## YAML

- YAML 1.2 : seuls `true`/`false` sont des booléens (`name: yes` est un texte).
- Une clé en double est une erreur.
- Ancres pour partager un contenu entre tests : `masking.yml: &conf |` puis
  `masking.yml: *conf`.

## Attendus « à remplir »

`stdout:` ou `stderr:` sans valeur (ou `~`) signifie « valeur à remplir ».
`clispec run` signale le test comme « à remplir » sans le faire échouer, et
`clispec fill` y écrit la sortie obtenue (après l'avoir vérifiée stable sur
plusieurs exécutions). C'est réservé aux sorties qu'on ne peut pas écrire à la
main, comme celles d'un générateur pseudo-aléatoire à graine fixée.

## Exemple complet

```yaml
name: Masque constant
description: Le masque le plus simple, sans aléatoire.
tests:
  - name: remplace la valeur par une constante
    given:
      files:
        masking.yml: |
          version: "1"
          masking:
            - selector: { jsonpath: name }
              mask: { constant: Benjamin }
      stdin: |
        {"name":"Toto"}
    then:
      exit: 0
      stdout: |
        {"name":"Benjamin"}
      stderr: ""

  - name: un fichier de masquage absent est une erreur
    when: [-c, absent.yml]
    then:
      exit: 1
      stdout: ""
      stderr: { contains: absent.yml }
      files:
        absent.yml:
```
