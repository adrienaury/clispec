# clispec

*[English version](README.md)*

Spécifier le comportement d'une application en ligne de commande avec un DSL
simple, lisible par les humains comme par les agents de code.

Un test, c'est un **état initial** (`stdin`, fichiers, environnement), les
**arguments** passés au CLI testé et des **attendus** (code retour, `stdout`,
`stderr`, fichiers).

```yaml
name: wc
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

## Démarrage rapide

Télécharge un binaire (Linux x86_64 et aarch64, Windows x86_64) depuis les
[releases GitHub](https://github.com/adrienaury/clispec/releases), ou
compile-le avec Rust :

```sh
cargo install --git https://github.com/adrienaury/clispec --locked
```

Enregistre le test ci-dessus dans `spec/wc.clispec.yaml`. Sous Linux, il
s'exécute contre le vrai `wc` :

```console
$ clispec run spec/ --cli wc
spec/wc.clispec.yaml — wc
  ✓ compte les lignes lues sur stdin

1 passed, 0 failed, 0 to fill, 1 total
```

## Vision

clispec spécifie le comportement observable d'**un seul CLI**. Ce n'est pas un
outil de tests d'intégration : pour enchaîner plusieurs programmes, interroger
un serveur ou une base de données, des outils comme
[venom](https://github.com/ovh/venom) existent déjà.

**Un test isole une exécution du CLI.** Toutes ses frontières sont bouchonnées
dans `given` (arguments, stdin, fichiers, environnement), et seules ses sorties
sont observées dans `then` (code retour, stdout, stderr, fichiers).

Il en découle trois principes :

- **Un test, une exécution.** Il n'y a pas d'étapes. Un enchaînement se teste
  étape par étape : l'état que produit la première (un fichier de cache, par
  exemple) est l'état initial de la seconde, déclaré dans son `given`.
- **Un test ne lance que le CLI testé.** `when` ne contient que ses arguments :
  ni nom de programme, ni shell, ni pipe, ni script. Le CLI est désigné au
  lancement, avec `--cli`.
- **La spec décrit ce qu'il faut construire.** Un humain ou un agent doit pouvoir
  implémenter le CLI à partir de ses specs seules.

Toute évolution de clispec passe ce test : **est-ce qu'elle décrit le
comportement du CLI testé, lors d'une exécution ?**

## Utilisation

```sh
clispec validate spec/                         # vérifie le format des fichiers
clispec run spec/ --cli target/debug/wcl       # exécute tous les tests, dans l'ordre des chemins
clispec next spec/ --cli target/debug/wcl      # affiche seulement le prochain test à faire passer
clispec next spec/ --cli target/debug/wcl --trace   # le même, avec le détail de son exécution
clispec fill spec/ --cli target/debug/wcl      # écrit les sorties des attendus laissés vides
clispec run spec/ --cli target/debug/wcl --runs 10   # relance chaque test 10 fois
clispec run spec/ --cli target/debug/wcl --junit rapport.xml   # rapport JUnit pour la CI
clispec run spec/ --cli target/debug/wcl --summary resume.md   # résumé Markdown (ajouté au fichier)
clispec schema                                 # affiche le JSON Schema du format des specs
```

`--cli` désigne le CLI testé : un chemin (`target/debug/wcl`, `./wcl`) ou un nom
seul, cherché dans le `PATH` de la session qui lance clispec (`wcl`). Chaque test
le lance avec les arguments de son `when`, sans shell.

Les fichiers `*.clispec.yaml` sont cherchés récursivement et exécutés dans
l'ordre alphabétique de leurs chemins : un préfixe numérique (`00-`, `10-`…)
fixe l'ordre d'implémentation. Chaque test s'exécute dans un répertoire
temporaire vide, et **rien n'est hérité de l'environnement de l'hôte** : le CLI
testé reçoit exactement les variables de `given.env`, pas même `PATH`. Si le CLI
lance d'autres programmes par leur nom ou a besoin d'un répertoire temporaire,
la spec déclare `PATH`, `TMPDIR`… dans `given.env` : ce sont des frontières
comme les autres. Seule exception, sous Windows : `SystemRoot` est transmis avec
sa valeur de l'hôte, sauf si `given.env` le déclare. Sans lui, beaucoup de
programmes ne démarrent pas (Node) ou ne peuvent pas ouvrir de socket (Python).

Le fuseau horaire est ce qu'un CLI lit encore sur la machine. Un test qui réussit
est donc relancé avec deux autres fuseaux, ajoutés dans `TZ` : si son résultat
change, il échoue (`depends on the time zone of the host`). Il faut rendre la
sortie indépendante du fuseau, ou déclarer `TZ` dans `given.env`
([conception, en anglais](docs/schema-design.md#hidden-boundaries-the-time-zone)).

`clispec schema` affiche le JSON Schema de la version installée. Les éditeurs qui
s'appuient sur le serveur de langage YAML (VS Code avec l'extension YAML,
Neovim…) s'en servent pour compléter les mots-clés et signaler les erreurs de
format. Enregistre-le à côté des specs
(`clispec schema > spec/clispec.schema.json`), puis cite-le à la première ligne
d'une spec du même dossier :

```yaml
# yaml-language-server: $schema=clispec.schema.json
```

Quand une valeur ne peut pas s'écrire dans la spec (un tirage pseudo-aléatoire,
un identifiant généré), on spécifie ses **propriétés** avec un modèle :
`template` compare la sortie à l'identique, sauf ses variables `{{nom}}`,
déclarées dans `then.vars` avec un domaine. Une variable a une seule valeur
dans tout le test (stdout, stderr et fichiers), et cette valeur est stable
d'une exécution à l'autre.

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

`run` et `next` exécutent au moins deux fois un test qui a une variable sans
`varies`, pour vérifier cette stabilité. La conception complète, avec
`distinct`, est dans [schema-design.md](docs/schema-design.md#values-the-spec-cannot-write-templates-and-variables)
(en anglais).

Certaines frontières ne doivent pas être contrôlées : offrir une graine à un
générateur de jetons serait une faille. Elles se déclarent dans
`given.uncontrolled`, avec une raison, et la variable qui en dépend les cite :

```yaml
given:
  uncontrolled:
    random: "jeton de sécurité : une graine serait une faille"
when: [token, new]
then:
  vars:
    jeton: { regex: "[A-Za-z0-9_-]{43}", varies: random }
  stdout: { template: "{{jeton}}\n" }
```

Une valeur qui dépend de `random` doit changer : le test est relancé jusqu'à ce
qu'elle change, et échoue après 20 exécutions identiques. Un générateur qui
affiche toujours le même jeton ne passe pas.

Une frontière est ce qui vient de l'extérieur. Un ordre de lignes qui change
parce que le CLI parcourt une table de hachage n'en est pas une : c'est un
défaut du CLI, et la spec exige un ordre.

Les frontières sont `random` et `clock`. Le rapport compte ces dérogations, et
`--strict` (avec `run` ou `validate`) les refuse, sauf celles qu'admet
`--allow random` ([conception, en anglais](docs/schema-design.md#uncontrolled-boundaries)).

`clispec fill` sert aux **vecteurs de référence** : les valeurs exactes d'un
générateur à graine fixée, quand la reproductibilité entre versions fait partie
du contrat. On les écrit dans un test séparé, à côté du test à modèle qui reste
la spec du comportement. On laisse l'attendu vide (`stdout:`), `fill` exécute
le test et écrit la sortie obtenue dans la spec, sans toucher au reste du
fichier. Il refuse si la sortie change d'une exécution à l'autre (`--runs`, 2
par défaut) ou si le test échoue déjà sur ses autres attendus.

`--runs N` relance aussi chaque test N fois avec `run` et `next` (1 par défaut,
2 au moins pour un test à variables stables, et autant que nécessaire, jusqu'à 20,
pour voir changer une valeur aléatoire).
Un test échoue si une seule exécution échoue, et le rapport l'indique
(`unstable: failed 4 of 20 runs`). Un test instable révèle une
spec ambiguë ou un CLI non déterministe : dans les deux cas, il faut trancher.

Un échec montre aussi les 10 dernières lignes des sorties que le test ne vérifie
pas : c'est souvent là que se trouve la cause. `--trace`, avec `run` ou `next`,
détaille l'exécution : environnement, code retour, sorties, et liste des fichiers
du répertoire du test. Tout affichage est borné, car une sortie peut être énorme ;
un fichier n'est montré que par son diff avec l'attendu.

| Code de sortie | `validate` | `run`, `next` | `fill` |
|---|---|---|---|
| 0 | fichiers valides | tous les tests passent | tout est rempli, ou rien à remplir |
| 1 | au moins un fichier invalide | au moins un test échoue | au moins un attendu refusé |
| 2 | erreur d'usage, aucun fichier trouvé | idem, ou fichier invalide (aucun test exécuté) | idem |

## Intégration continue

`clispec run --junit rapport.xml` écrit aussi un rapport JUnit XML (une spec par
`testsuite`, un test par `testcase`, les attendus à remplir en `skipped`), que
GitLab ou Jenkins savent afficher.

`clispec run --summary resume.md` ajoute à la fin du fichier un résumé Markdown :
un tableau par spec, puis chaque échec avec sa commande, son diff et l'extrait des sorties non vérifiées. Sur GitHub
Actions, avec `--summary "$GITHUB_STEP_SUMMARY"`, il s'affiche sur la page du job.

Sur GitHub Actions, l'action du dépôt télécharge le binaire de clispec, vérifie
son empreinte et lance les specs :

```yaml
- run: cargo build --release
- uses: adrienaury/clispec@v0.4.0
  with:
    cli: target/release/wcl     # CLI testé
    specs: spec                 # fichiers ou dossiers de specs (défaut : spec)
    junit: rapport-clispec.xml  # facultatif
    runs: "3"                   # facultatif : détecte les tests instables
    summary: "true"             # défaut : résumé sur la page du job
```

L'action télécharge la version de clispec qui correspond à son tag
(`@v0.4.0` → clispec v0.4.0), ou celle de l'entrée `version`. Elle fonctionne
sur les runners Linux (x86_64, ARM64) et Windows (x86_64). Le job échoue si un
test échoue.

## Skill pour agents de code

Le dépôt est aussi un plugin Claude Code. Sa skill `clispec` apprend aux agents
à écrire une spec, à la relire et à implémenter un CLI en TDD à partir de ses
specs (boucle `clispec next`), sans jamais modifier la spec pour faire passer un
test.

```
/plugin install clispec --marketplace adrienaury/clispec
```

Avec une version de Claude Code antérieure à 2.1.275 :
`/plugin marketplace add adrienaury/clispec`, puis `/plugin install clispec@clispec`.

La skill est dans [skills/clispec/](skills/clispec/) : `SKILL.md`, et une
référence par parcours (`references/`). Elle suit le format standard des skills
(un `SKILL.md` avec son en-tête) et peut aussi servir à d'autres agents.

## Contenu du dépôt

La documentation autre que ce README est en anglais.

| Dossier | Contenu |
|---|---|
| `docs/` | conception du DSL ([schema-design.md](docs/schema-design.md)) |
| `schema/` | JSON Schema du format `*.clispec.yaml` |
| `runner/` | runner en Rust, et ses propres specs (`runner/tests/specs/`) |
| `skills/` | skill pour agents de code (plugin Claude Code, `.claude-plugin/`) |
| `action.yml` | action GitHub (testée par le job `action` de la CI, avec `.github/action-test/`) |
| `examples/` | specs d'exemple (PIMO, kspectrum) |

Les conventions de commit, de version et de release sont dans
[CONTRIBUTING.md](CONTRIBUTING.md), la politique de sécurité dans
[SECURITY.md](SECURITY.md).

## Feuille de route

1. DSL et JSON Schema
2. Runner en Rust : `validate`, `run`, `next`, `fill`, `--runs`, modèles et variables, rapport JUnit, action GitHub
3. Skill pour agents de code : écrire, relire, implémenter en TDD
4. Éditeur web statique (GitHub Pages), persistance dans un dépôt GitHub via jeton

## Licence

Distribué sous licence MIT ou Apache-2.0, au choix.
