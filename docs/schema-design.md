# clispec — Conception du DSL (brouillon v1, version minimale)

## Principe

Un test, c'est un **état initial**, les **arguments** passés au CLI testé et des
**attendus**. Rien de plus.

Une suite de specs décrit **un seul CLI**, et chaque test en isole **une
exécution** : toutes les frontières du CLI sont bouchonnées dans `given`, ses
sorties observées dans `then`. La vision complète est dans le
[README](../README.fr.md#vision).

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

## Mots-clés (la liste complète : 20)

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
| given | `uncontrolled` | frontières non contrôlées : `random` ou `clock` → raison |
| then | `exit` | code retour |
| then | `stdout` | sortie standard |
| then | `stderr` | sortie d'erreur |
| then | `files` | fichiers attendus après l'exécution (chemin → contenu) |
| valeur | `template` | la sortie est identique au modèle, aux variables `{{nom}}` près |
| then | `vars` | variables des modèles : nom → domaine |
| variable | `regex` | domaine : expression qui doit correspondre à la valeur entière |
| variable | `varies` | frontières non contrôlées dont dépend la valeur, qui peut alors changer d'une exécution à l'autre |
| variable | `distinct` | la valeur diffère de celle des autres variables `distinct` |

## Règles

1. **Une valeur texte est comparée à l'identique.** C'est le cas normal.
2. Les blocs YAML gèrent le retour à la ligne final : `|` en ajoute un, `|-` n'en
   ajoute pas.
3. **Ce qui n'est pas écrit dans `then` n'est pas vérifié.**
4. Dans `then.files`, `null` signifie « ce fichier ne doit pas exister ».
5. Chaque test s'exécute dans un répertoire temporaire vide. Rien n'est hérité
   de l'environnement de l'hôte : le CLI reçoit exactement les variables de
   `env`, pas même `PATH`. Seule exception, le socle d'exécution de Windows :
   `SystemRoot` y est transmis avec sa valeur de l'hôte, sauf si `env` le
   déclare, car Winsock et le générateur aléatoire du système en ont besoin.
6. `when` est la liste des arguments du CLI testé, un élément par argument :
   `[--seed, "1", -c, masking.yml]`. Le nom du CLI n'y figure pas : il est
   donné au lancement (`--cli`). Pas de shell, donc ni pipe, ni redirection, ni
   expansion de variables. Les arguments sont des textes : un nombre s'écrit
   entre guillemets (`"1"`), sinon la spec est invalide.
7. Pour partager un contenu entre plusieurs tests, on utilise les ancres YAML
   (`&nom` / `*nom`). Aucun mot-clé n'est nécessaire.
8. **Une sortie fait partie du contrat, ou n'en fait pas partie.** Si oui, elle
   est écrite en entier : texte exact, ou modèle dont chaque partie libre est
   nommée (la cause donnée par le système dans un message d'erreur). Sinon, elle
   est absente de `then`. Il n'y a pas de vérification partielle.
9. YAML 1.2 : seuls `true` et `false` sont des booléens (`name: yes` reste un
   texte), et une clé en double est une erreur.

```yaml
then:
  exit: 2
  stdout: ""                       # doit être vide
  stderr: "outil: missing.txt introuvable\n"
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
**14 mots-clés**, et 20 avec les modèles (`template`, `vars`, `regex`, `varies`,
`distinct`) et les frontières non contrôlées (`uncontrolled`, voir plus bas).

Pour un agent en TDD, la règle est simple : **prendre les tests dans l'ordre,
faire passer le premier qui échoue, recommencer.** Le runner l'outille sans
rien ajouter au DSL :

- `clispec run spec/ --cli target/debug/pimo` exécute tout dans cet ordre ;
- `clispec run spec/20-logs/ --cli target/debug/pimo` ne lance qu'un thème ;
- `clispec run spec/ --cli target/debug/pimo --runs 10` relance chaque test
  10 fois pour détecter les tests instables ;
- `clispec next spec/ --cli target/debug/pimo` affiche uniquement le premier
  test en échec, avec son diff : c'est la prochaine chose à implémenter.
  `--trace` y ajoute le détail de l'exécution.

Le contexte affiché sur un échec ne change ni le verdict, ni ce que reçoit le
CLI : ce qui n'est pas dans `then` reste non vérifié.

## Valeurs que la spec ne peut pas écrire : modèles et variables

### Le problème

À graine fixée, un masque `randomChoice: [Mickael, Mathieu, Marcel]` donne
toujours la même sortie. Mais **laquelle** ? Seule une implémentation peut le
dire : la valeur dépend du générateur, de la dérivation de la graine, de
l'ordre des tirages. Écrite dans la spec, `graine 1 → Mickael` est une
**observation d'une implémentation**, pas une spécification : personne ne peut
implémenter le CLI à partir d'elle.

Une spec distingue donc deux sortes de valeurs :

| Sorte | Exemple | Qui peut l'écrire ? |
|---|---|---|
| **propriété** | chaque nom vient de la liste ; la même entrée donne la même sortie ; c'est stable à graine fixée | l'auteur, avant tout code |
| **vecteur de référence** | graine 1 + `name=1` → `Mickael` | une implémentation de référence (`clispec fill`) |

Les propriétés s'écrivent avec un **modèle** (`template`) et ses **variables**
(`vars`). Les vecteurs de référence restent des valeurs exactes.

### Modèles

```yaml
- name: avec graine, le masquage est cohérent et le cache reprend les mêmes valeurs
  given:
    files:
      masking.yml: |
        version: "1"
        seed: 1
        masking:
          - selector: { jsonpath: name }
            mask: { randomChoice: [Mickael, Mathieu, Marcel] }
            cache: name
    stdin: |
      {"name":"Toto"}
      {"name":"Titi"}
      {"name":"Toto"}
  when: [--dump-cache, name=cache.jsonl]
  then:
    exit: 0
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
          {"key":"Titi","value":"{{titi}}"}
          {"key":"Toto","value":"{{toto}}"}
```

Règles :

1. **Un modèle est comparé à l'identique, sauf ses variables.** Il porte sur
   la sortie entière, comme une valeur exacte. Il s'utilise partout où une
   valeur texte est attendue : `stdout`, `stderr`, `then.files`.
2. **Dans un modèle, `{{identifiant}}` est toujours une variable** (lettres,
   chiffres et `_`, sans espace, ne commence pas par un chiffre). Toute autre
   forme reste du texte : `{{ }}`, `{{ nom }}`, `{{.Name}}`, un `{{` seul.
   Écrire littéralement `{{nom}}` dans un modèle demande une variable de
   domaine `\{\{nom\}\}`. C'est le prix d'une syntaxe sans échappement. Hors d'un modèle, `{{` n'a aucun sens particulier.
3. **Chaque variable est déclarée dans `then.vars`, avec un domaine `regex`.**
   Une variable non déclarée, ou déclarée mais jamais utilisée, rend la spec
   invalide. Le domaine porte sur la valeur entière (il est ancré). Une
   variable sans domaine laisserait passer un CLI qui écrit n'importe quoi :
   le domaine est ce qui guide l'implémenteur. **Une variable ne couvre que ce
   qui est libre ; tout le reste s'écrit dans le modèle.** Un domaine `.*` qui
   entoure un texte attendu est un `contains` déguisé : il cache ce que le CLI
   écrit autour. Les ancres YAML évitent de le
   répéter.
4. **Une variable a une seule valeur dans tout le test**, dans toutes les
   sorties où elle apparaît. Deux variables différentes peuvent avoir la même
   valeur : Toto et Titi peuvent tirer le même prénom.
5. **`distinct: true`** : toutes les variables marquées `distinct` du test ont
   des valeurs deux à deux différentes (identifiants générés, masque qui
   garantit l'unicité).
6. **Une valeur est stable d'une exécution à l'autre**, sauf si elle cite avec
   `varies` une frontière déclarée non contrôlée (voir
   [plus bas](#frontières-non-contrôlées)). C'est une conséquence directe du
   principe : `given` bouchonne toutes les frontières du CLI, la sortie n'a
   donc aucune raison de changer.
7. **La portée est le test, donc une exécution.** Aucune variable n'est
   partagée entre tests : « graine 1 et graine 2 donnent des résultats
   différents » oppose deux exécutions et ne s'écrit pas.

```yaml
given:
  uncontrolled:
    random: "identifiants uniques entre machines : une graine créerait des doublons"
then:
  vars:
    id1: &id { regex: "[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}", varies: random, distinct: true }
    id2: *id
  stdout:
    template: |
      créé {{id1}}
      créé {{id2}}
```

### Ce que fait le runner

- `run` et `next` exécutent **au moins deux fois** un test qui a une variable
  sans `varies`, et comparent les valeurs liées : la règle 6 est ainsi vérifiée
  par la commande par défaut. `--runs N` s'applique avec ce minimum de 2.
- En cas d'échec, le rapport nomme les variables : « toto vaut « Marcel »
  (stdout, ligne 1), mais « Mathieu » (fichier cache.jsonl, ligne 2) ».
- Un modèle n'est jamais « à remplir » : `fill` n'y touche pas.

Le matcher est un retour arrière (backtracking) sur les segments du modèle :
le texte littéral est comparé à l'identique, chaque variable essaie les
découpages compatibles avec son domaine et avec les valeurs déjà liées, y
compris d'une sortie à l'autre (stdout, stderr, puis les fichiers dans
l'ordre de leurs chemins).

### Vecteurs de référence : `clispec fill`

Quand la reproductibilité entre versions fait partie du contrat (un
utilisateur qui rejoue un masquage avec la même graine attend le même
résultat après une mise à jour), les valeurs exactes deviennent une spec à
part entière, comme les vecteurs de test d'une RFC. On les écrit dans **un
test séparé**, nommé comme tel, à côté du test à modèle qui reste la spec du
comportement :

```yaml
- name: vecteurs de référence, graine 1
  given: { files: { masking.yml: *conf }, stdin: *entrees }
  then:
    stdout:      # rempli par clispec fill
```

`clispec fill` exécute les tests dont un attendu `stdout` ou `stderr` est vide
(`stdout:`, `stdout: ~`) et y écrit la sortie obtenue.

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

Un vecteur de référence ne remplace jamais le modèle : une réimplémentation
avec un autre générateur échouerait aux vecteurs tout en respectant chaque
propriété. Les vecteurs disent seulement si elle est **identique** à
l'ancienne.

### Alternatives écartées

- **Un langage de templating existant** (Jinja, Go, Mustache) : ils servent à
  produire du texte, pas à le reconnaître. On n'en garde que les délimiteurs
  `{{ }}`, familiers ; leurs échappements (`{{ '{{' }}`, `{% raw %}`) sont
  illisibles.
- **`regex` comme attendu** (accepté jusqu'à la 0.2) : un modèle dit la même
  chose, en mieux. La partie variable a un nom et un domaine, le reste est
  comparé à l'identique, et l'échec donne un diff. `regex` ne désigne plus que
  le domaine d'une variable.
- **`contains`** (accepté jusqu'à la 0.3) : il vérifie un texte sans dire ce
  qu'est le reste, et évite ainsi de décider si la sortie fait partie du
  contrat. Exemple réel : des logs horodatés à la minute passaient presque
  toujours, puis échouaient quand la minute changeait entre deux exécutions. Un
  modèle oblige à voir l'heure, à la nommer et à déclarer `clock`.
- **`regex` avec groupes nommés et références arrière** : aucun mot-clé de
  plus, mais illisible sur du JSON, où chaque `{`, `"` et `.` s'échappe.
- **Imposer l'algorithme du générateur** : seulement quand la compatibilité
  l'exige, et cela s'exprime déjà par des vecteurs de référence.
- **Des assertions statistiques** (« chaque prénom apparaît sur 100
  entrées ») : instables par nature.
- **Des variables partagées entre tests** : elles cassent l'isolation.

## Frontières non contrôlées

**Toute frontière est contrôlée par `given`, ou déclarée non contrôlée avec une
raison.** Une valeur non reproductible reste spécifiable : « affiche un jeton de
43 caractères base64url » est une spec complète.

```yaml
- name: génère un jeton d'API
  given:
    uncontrolled:
      random: "jeton de sécurité : une graine serait une faille"
  when: [token, new]
  then:
    vars:
      jeton: { regex: "[A-Za-z0-9_-]{43}", varies: random }
    stdout:
      template: |
        {{jeton}}
```

1. **La liste des frontières est fermée** : `random` (aléa sans graine) et
   `clock` (horloge).
2. **La raison est obligatoire.** Elle s'adresse au lecteur : pourquoi la spec
   n'exige-t-elle pas que cette frontière soit une entrée ?
3. **Une variable qui varie cite sa frontière** : `varies: random`, ou une liste
   quand elle dépend de plusieurs (`varies: [clock, random]` pour un ULID ou un
   UUIDv7). Citer une frontière non déclarée rend la spec invalide, comme
   déclarer une frontière qui ne sert à rien.
4. **`uncontrolled` décrit le monde extérieur, jamais un manque de déterminisme
   du CLI.** Un ordre d'itération ou une concurrence interne ne vient pas de
   l'extérieur : c'est un défaut, même quand le langage le tire au hasard. La
   spec exige un ordre, et le test échoue tant que le CLI ne le respecte pas.
5. **La déclaration n'ouvre aucun accès.** Le CLI ne reçoit rien de plus : elle
   rend visible un écart qui existe déjà. L'isolation du test est inchangée.

### Quand déroger ?

- **Aléa de sécurité** (clé, jeton, sel) : la dérogation est la bonne réponse.
  Offrir une graine serait une faille.
- **Autre aléa** (tirage, échantillon, masquage) : préférer une entrée contrôlée
  (`--seed`, une variable d'environnement).
- **Horloge** : préférer une entrée contrôlée, par exemple `SOURCE_DATE_EPOCH`
  dans `given.env`. La dérogation `clock` sert aux CLI qui ne peuvent pas encore
  l'accepter : la spec dit alors seulement à quoi ressemble la date.

### Ce que fait le runner

- `run`, son résumé Markdown et `validate` comptent les dérogations, une par
  test et par frontière : `Uncontrolled boundaries: 2 (random: 1, clock: 1)`.
- `--strict` (`run` et `validate`) les refuse : une spec qui en déclare est
  invalide, et aucun test n'est exécuté. `--allow random`, répétable, admet une
  frontière malgré `--strict`.

### Alternatives écartées

- **`unordered`** (comparer des lignes sans tenir compte de leur ordre) : il
  s'accommoderait d'une sortie non déterministe au lieu de la faire corriger.
- **`varies: true`** : il ne dit ni quelle frontière n'est pas contrôlée, ni
  pourquoi.
- **`host`** : le nom ou les fichiers de la machine ne varient pas d'une
  exécution à l'autre, et les admettre affaiblirait l'isolation.
- **`network`** : hors du périmètre de la v1 (voir ci-dessous).

## Hors périmètre de la v1

- Les propriétés statistiques des sorties non déterministes : un modèle en
  vérifie la forme (`varies`), pas la distribution.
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
