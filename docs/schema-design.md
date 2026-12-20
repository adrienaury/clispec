# clispec — Conception du DSL (brouillon v1, version minimale)

## Principe

Un test, c'est un **état initial**, les **arguments** passés au CLI testé et des
**attendus**. Rien de plus.

Une suite de specs décrit **un seul CLI**, et chaque test en isole **une
exécution** : toutes les frontières du CLI sont bouchonnées dans `given`, ses
sorties observées dans `then`. La vision complète est dans le
[README](../README.md#vision).

```yaml
name: wcl
tests:
  - name: compte les lignes lues sur stdin
    given:
      stdin: |
        a
        b
    when: [-l]
    then:
      exit: 0
      stdout: |
        2
```

## Mots-clés (la liste complète : 16)

| Niveau | Mot-clé | Rôle |
|---|---|---|
| fichier | `name` | nom de la spec |
| fichier | `description` | ce sur quoi se concentre cette spec (facultatif) |
| fichier | `tests` | liste des tests, du plus simple au plus complexe |
| test | `name` | description du comportement |
| test | `given` | état initial |
| test | `when` | arguments passés au CLI testé (liste ; absent : aucun argument) |
| test | `then` | attendus |
| given | `stdin` | entrée standard |
| given | `files` | fichiers présents avant l'exécution (chemin → contenu) |
| given | `env` | variables d'environnement, les seules que reçoit le CLI |
| then | `exit` | code retour |
| then | `stdout` | sortie standard |
| then | `stderr` | sortie d'erreur |
| then | `files` | fichiers attendus après l'exécution (chemin → contenu) |
| valeur | `contains` | la sortie contient ce texte |
| valeur | `regex` | la sortie correspond à l'expression |

## Règles

1. **Une valeur texte est comparée à l'identique.** C'est le cas normal.
2. Les blocs YAML gèrent le retour à la ligne final : `|` en ajoute un, `|-` n'en
   ajoute pas.
3. **Ce qui n'est pas écrit dans `then` n'est pas vérifié.**
4. Dans `then.files`, `null` signifie « ce fichier ne doit pas exister ».
5. Chaque test s'exécute dans un répertoire temporaire vide. Rien n'est hérité
   de l'environnement de l'hôte : le CLI reçoit exactement les variables de
   `env`, pas même `PATH`.
6. `when` est la liste des arguments du CLI testé, un élément par argument :
   `[--seed, "1", -c, masking.yml]`. Le nom du CLI n'y figure pas : il est
   donné au lancement (`--cli`). Pas de shell, donc ni pipe, ni redirection, ni
   expansion de variables. Les arguments sont des textes : un nombre s'écrit
   entre guillemets (`"1"`), sinon la spec est invalide.
7. Pour partager un contenu entre plusieurs tests, on utilise les ancres YAML
   (`&nom` / `*nom`). Aucun mot-clé n'est nécessaire.
8. `regex` cherche une correspondance n'importe où dans la sortie : on ancre
   avec `^` et `$`, et `(?m)` les fait porter sur chaque ligne.
9. YAML 1.2 : seuls `true` et `false` sont des booléens (`name: yes` reste un
   texte), et une clé en double est une erreur.

```yaml
then:
  exit: 2
  stdout: ""                       # doit être vide
  stderr: { contains: missing.txt }
  files:
    out.txt: "2\n"
    tmp.lock: null                 # ne doit pas exister
```

## Organisation et ordre des specs

Une spec par fichier, chaque fichier se concentre sur un aspect. La hiérarchie
et l'ordre reposent sur **l'arborescence**, pas sur des mots-clés :

- **un dossier = un thème** (masquage, logs, cache…) ;
- **un fichier = un aspect** du thème ;
- **un préfixe numérique fixe l'ordre** : on lit les chemins dans l'ordre
  alphabétique, et cet ordre est celui de l'implémentation, du plus simple au
  plus avancé ;
- **à l'intérieur d'un fichier**, les tests sont aussi ordonnés du plus simple
  au plus complexe.

```
spec/
  00-basics.clispec.yaml          # --help, option inconnue, lancement sans paramètre
  10-masking/
    00-constant.clispec.yaml
    20-random-choice.clispec.yaml
  20-logs/
    00-verbosity.clispec.yaml     # format des logs sur stderr selon --verbosity
  30-cache/
    00-dump.clispec.yaml
```

Les numéros vont de 10 en 10 pour pouvoir insérer un fichier sans tout
renuméroter.

Chaque fichier a un `name` et une `description` facultative : à quoi sert
cette spec, sur quoi elle se concentre. Avec `description`, le DSL compte
**16 mots-clés**.

Pour un agent en TDD, la règle est simple : **prendre les tests dans l'ordre,
faire passer le premier qui échoue, recommencer.** Le runner l'outille sans
rien ajouter au DSL :

- `clispec run spec/ --cli target/debug/pimo` exécute tout dans cet ordre ;
- `clispec run spec/20-logs/ --cli target/debug/pimo` ne lance qu'un thème ;
- `clispec run spec/ --cli target/debug/pimo --runs 10` relance chaque test
  10 fois pour détecter les tests instables ;
- `clispec next spec/ --cli target/debug/pimo` affiche uniquement le premier
  test en échec, avec son diff : c'est la prochaine chose à implémenter.

## Sorties pseudo-aléatoires déterministes (PIMO)

À graine fixée, la sortie est toujours la même : on l'écrit donc **à
l'identique**, comme n'importe quelle autre sortie. Le test garantit alors la
stabilité des valeurs.

Ces valeurs ne s'inventent pas à la main. C'est **l'outil** qui aide à les
remplir, sans rien ajouter au DSL : `clispec fill` exécute les tests dont un
attendu `stdout` ou `stderr` est vide (`stdout:`, `stdout: ~`) et y écrit la
sortie obtenue.

- Seule la ligne vide est remplacée : commentaires et mise en forme du reste
  du fichier sont conservés. Une sortie sur plusieurs lignes est écrite en bloc
  littéral (`|`), une sortie sur une ligne entre guillemets.
- Chaque test est exécuté plusieurs fois (`--runs`, 2 par défaut) : si la
  sortie change, rien n'est rempli.
- Si le test échoue déjà sur ses autres attendus (par exemple `exit`), rien
  n'est rempli.
- Le fichier modifié est relu avant d'être écrit : chaque valeur doit redonner
  exactement la sortie obtenue.

Les fichiers ne sont pas concernés : dans `then.files`, une valeur vide
signifie « ce fichier ne doit pas exister ».

Tant qu'un attendu n'est pas rempli, `clispec run` signale le test comme
« à remplir » sans le faire échouer.

## Hors périmètre de la v1

- Les sorties non déterministes (sans graine) : on ne les teste pas, ou
  seulement avec `regex`.
- Les processus serveur et les échanges réseau. S'ils entrent un jour dans le
  périmètre, ce sera comme une frontière bouchonnée de façon déclarative dans
  `given` (un faux serveur qui répond X), jamais comme un script.

## Exclu par principe

- **Les scénarios en plusieurs étapes.** Un test isole une exécution : chaque
  étape se teste séparément, l'état produit par l'une étant déclaré dans le
  `given` de la suivante.
- **Le shell, les pipes et les scripts dans `when`**, qui décrivent un pipeline
  et non le CLI testé. `when` ne contient que des arguments : ils sont
  inexprimables.
- **Les autres programmes que le CLI testé**, et plus largement tout ce qui
  relève des tests d'intégration.
