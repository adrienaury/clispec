# Référence du DSL clispec

Format des fichiers `*.clispec.yaml`. Le JSON Schema officiel est
`schema/clispec.schema.json` dans le dépôt clispec ; `clispec validate` l'applique.

## Les 21 mots-clés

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
| given | `uncontrolled` | `random` ou `clock` → raison : frontière que le test ne contrôle pas |
| then | `exit` | entier de 0 à 255 |
| then | `stdout` | texte attendu, ou vide (à remplir) |
| then | `stderr` | texte attendu, ou vide (à remplir) |
| then | `files` | chemin relatif → texte attendu, ou vide (le fichier ne doit pas exister) |
| valeur | `contains` | `{ contains: "…" }` : la sortie contient ce texte |
| valeur | `template` | `{ template: "…" }` : identique au modèle, aux variables `{{nom}}` près |
| then | `vars` | nom → `{ regex: '…' }` : domaine de chaque variable des modèles |
| variable | `regex` | domaine : expression qui correspond à la valeur entière (crate Rust `regex`, sans lookahead) |
| variable | `varies` | `random`, `clock` ou une liste : la valeur dépend de ces frontières non contrôlées et peut changer d'une exécution à l'autre |
| variable | `distinct` | `true` : valeur différente de toute autre variable `distinct` |

Aucun autre mot-clé n'est accepté : une faute de frappe (`expect:` au lieu de
`then:`) rend le fichier invalide.

## Règles de comparaison

- **Égalité exacte par défaut**, octet pour octet. C'est la forme à préférer :
  elle dit précisément ce que le CLI doit produire.
- **Retour à la ligne final** : `|` le garde, `|-` le retire, `""` vaut une
  sortie vide. `stdout: "3\n"` et le bloc `|` contenant `3` sont équivalents.
- **Non vérifié** : un canal absent de `then` n'est pas vérifié. Écris
  `stderr: ""` pour exiger une sortie d'erreur vide.
- **`contains`** : ce texte doit y être, le reste n'est pas spécifié. À réserver
  aux textes qu'on ne veut pas figer (`--help`, message du système).
- **Pas de `regex` comme attendu** : `stdout: { regex: … }` est invalide. Nomme
  la partie variable avec un modèle, par exemple
  `vars: { version: { regex: '[0-9.]+' } }` et
  `stdout: { template: "outil {{version}}\n" }`.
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
  Seule exception, sous Windows : `SystemRoot` est transmis avec sa valeur de
  l'hôte, sauf si `given.env` le déclare (socle sans lequel Node ne démarre pas).
- Les chemins de `files` sont relatifs et restent dans le répertoire du test
  (pas de chemin absolu, pas de `..`).

## YAML

- YAML 1.2 : seuls `true`/`false` sont des booléens (`name: yes` est un texte).
- Une clé en double est une erreur.
- Ancres pour partager un contenu entre tests : `masking.yml: &conf |` puis
  `masking.yml: *conf`.

## Modèles et variables

Pour une valeur que la spec ne peut pas écrire (tirage pseudo-aléatoire,
identifiant généré), on écrit ses propriétés avec un modèle :

```yaml
then:
  vars:
    toto: &prenom { regex: "Mickael|Mathieu|Marcel" }
    titi: *prenom
  stdout:
    template: |
      {"name":"{{toto}}"}
      {"name":"{{titi}}"}
      {"name":"{{toto}}"}
  files:
    cache.jsonl:
      template: |
        {"key":"Toto","value":"{{toto}}"}
```

- Le modèle porte sur la **sortie entière**, comparée à l'identique hors variables.
- Dans un modèle, `{{identifiant}}` (lettres, chiffres, `_`) est **toujours** une
  variable ; `{{ x }}`, `{{.Name}}` ou un `{{` seul restent du texte.
- Chaque variable est **déclarée** dans `then.vars` avec un domaine `regex`,
  qui porte sur la valeur entière, et **utilisée** : sinon la spec est invalide.
- Une variable a **une seule valeur dans tout le test** (stdout, stderr,
  fichiers). Deux variables différentes peuvent avoir la même valeur, sauf si
  elles sont toutes deux `distinct: true`.
- La valeur est **stable d'une exécution à l'autre**, sauf si la variable cite une
  frontière non contrôlée (`varies`, ci-dessous). `run` et `next` exécutent au
  moins deux fois un test qui a une variable stable.
- Pas de variable partagée entre tests.

## Frontières non contrôlées

Toute frontière est contrôlée par `given`, ou déclarée non contrôlée avec une
raison :

```yaml
given:
  uncontrolled:
    random: "jeton de sécurité : une graine serait une faille"
then:
  vars:
    jeton: { regex: "[A-Za-z0-9_-]{43}", varies: random }
  stdout: { template: "{{jeton}}\n" }
```

- Deux frontières seulement : `random` et `clock`. La raison est obligatoire.
- `varies` cite une frontière déclarée, ou plusieurs : `varies: [clock, random]`.
  Une frontière citée sans être déclarée, ou déclarée sans servir, rend la spec
  invalide. `varies: true` n'existe pas.
- **`contains`** : la sortie entière doit rester la même d'une exécution à
  l'autre, même si le test déclare une frontière. Si elle varie, écris un
  `template`, qui dit quelle partie varie.
- `run` et `validate` comptent ces dérogations ; `--strict` les refuse, sauf
  celles admises par `--allow <frontière>`.

## Attendus « à remplir » : vecteurs de référence

`stdout:` ou `stderr:` sans valeur (ou `~`) signifie « valeur à remplir ».
`clispec run` signale le test comme « à remplir » sans le faire échouer, et
`clispec fill` y écrit la sortie obtenue (après l'avoir vérifiée stable sur
plusieurs exécutions). C'est réservé aux **vecteurs de référence** : les
valeurs exactes d'un générateur à graine fixée, quand la reproductibilité entre
versions fait partie du contrat. Ils vont dans un test séparé, à côté du test à
modèle qui spécifie le comportement. Un modèle n'est jamais « à remplir ».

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
