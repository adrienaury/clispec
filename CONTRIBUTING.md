# Contribuer à clispec

## Organisation du dépôt

| Dossier | Contenu | Portée de commit |
|---|---|---|
| `docs/` | conception du DSL | `dsl` |
| `schema/` | JSON Schema du format `*.clispec.yaml` | `schema` |
| `examples/` | specs d'exemple | `examples` |
| `runner/` | runner en Rust et ses specs | `runner` |
| `skills/` | skill pour agents de code (plugin Claude Code : `.claude-plugin/`) | `skills` |
| `editor/` (à venir) | éditeur web statique | `editor` |

## Environnement

La toolchain est épinglée dans `rust-toolchain.toml` : `rustup` l'installe
automatiquement au premier appel de `cargo`. La version minimale prise en
charge (MSRV) est la `rust-version` de `Cargo.toml`, vérifiée par la CI.

Le paquet Cargo est à la racine du dépôt et ses sources sont dans `runner/`.
release-plz tient ainsi compte de tous les commits, y compris ceux qui ne
touchent que le DSL, le schéma ou les exemples.

Avant d'ouvrir une PR :

```sh
cargo fmt --all
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo deny --all-features check   # si cargo-deny est installé
```

## Tests

Le comportement de clispec est lui-même spécifié en clispec, dans
`runner/tests/specs/`. `cargo test` les exécute avec le binaire compilé,
et vérifie que les specs de `examples/` sont valides.

Pour tester `run`, `next` et `fill`, ces specs lancent un `clispec run`
imbriqué sur `cli-factice` (`runner/tests/cli-factice/`), un petit CLI de test
piloté par ses arguments : `--stdout TEXTE`, `--exit CODE`, `--write CHEMIN
TEXTE`, `--env`, `--random`, `--sleep`… C'est un `example` de cargo :
`cargo test` le compile, mais `cargo install` ne l'installe pas. `cargo test
--test specs` et `cargo test own_specs` ne le recompilent pas : place le filtre
après `--`, comme ci-dessous.

Tout ce que clispec affiche est en anglais (messages, aide, rapports,
descriptions du JSON Schema et de l'action), comme le `README.md` et le
changelog. Le reste de la documentation et les commentaires du code sont en
français. `README.fr.md` est la version française du README : un changement de
l'un se fait aussi dans l'autre.

Les erreurs des bibliothèques (`jsonschema`, YAML, `regex`, système) deviennent
du texte dans `runner/src/messages.rs`, et nulle part ailleurs. Un message dit ce
qui ne va pas, puis quoi écrire. Quand un message obscur est rencontré en vrai,
on y ajoute une ligne, et un cas dans ses tests.

Aucun `PATH` n'est transmis aux tests, et le chemin de `cli-factice` dépend de
la machine : les specs écrivent `__CLI_FACTICE__`, que le harnais
(`runner/tests/specs.rs`) remplace par ce chemin dans une copie des fichiers.
Elles ne se lancent donc pas directement avec `clispec run`.

```sh
cargo test -- own_specs                                      # specs de clispec seules
CLISPEC_BIN=target/release/clispec cargo test -- own_specs   # avec un autre binaire
```

## Workflow de PR

- `main` est protégée : on y arrive uniquement par PR, avec les checks verts.
- La fusion se fait **en squash** : le **titre de la PR** devient le titre du
  commit, et sa **description** en devient le corps. C'est donc le titre qui doit
  respecter les conventions ci-dessous ; le workflow `pr-title` le vérifie.

## Conventional Commits 1.0.0

Format du titre : `type(portée): sujet`, sujet en anglais, en minuscule, sans
point final : il devient une entrée du changelog, tout comme le paragraphe
`BREAKING CHANGE`.

Les types sont ceux de la convention usuelle (`@commitlint/config-conventional`),
sans exception propre au projet.

| Type       | Usage                                       | Section du changelog |
| ---------- | ------------------------------------------- | -------------------- |
| `feat`     | nouvelle fonctionnalité                     | Added                |
| `fix`      | correction de bug                           | Fixed                |
| `perf`     | performance                                 | Changed              |
| `refactor` | restructuration (retirée du changelog si invisible) | Changed |
| `test`     | tests seuls                                 | non publié           |
| `docs`     | documentation seule                         | non publié           |
| `build`    | build, dépendances                          | non publié           |
| `ci`       | intégration continue                        | non publié           |
| `chore`    | maintenance                                 | non publié           |
| `style`    | mise en forme, sans changement de sens      | non publié           |
| `revert`   | annulation d'un commit précédent            | non publié           |

Portées : `dsl`, `schema`, `runner`, `skills`, `editor`, `examples`, ainsi que
`security` et `deps`. La portée est facultative.

Une évolution du DSL (nouveau mot-clé, changement de sens) est une
fonctionnalité, pas de la documentation : `feat(dsl): …`, même si elle ne
modifie que `docs/` et `schema/`. Elle met aussi à jour la référence de la skill
(`skills/clispec/references/dsl.md`), que lisent les agents.

Cas particuliers :

- **Sécurité** : `fix(security): …` va dans la section Security.
- **Rupture de compatibilité** : `!` après le type (`feat(dsl)!: …`), avec un
  paragraphe `BREAKING CHANGE: <description>` dans la description de la PR, en
  début de ligne et sans mise en forme. Il est repris dans le changelog, à la
  suite du titre : il dit comment migrer.
- **Annulation** : `revert: <titre du commit annulé>`. Si le commit annulé
  figurait au changelog, on retire son entrée à la main dans la PR de release.
- **Suppression** : rupture dont ce paragraphe commence par
  `BREAKING CHANGE: suppression …` (ou `removed …`) ; elle va dans Removed.

Le changelog est généré à partir des commits, puis **relu et retouché à la
main** dans la PR de release : il s'écrit pour des humains.

## Versions (SemVer 2.0.0)

Tout le monorepo partage une seule version.

L'API publique comprend :

- **le DSL** : ses mots-clés, leur sens et le JSON Schema ;
- **le runner** : commandes, flags, codes de sortie, formats de rapport (JUnit…) ;
- **l'action GitHub** : ses entrées et sorties.

**Une spec qui passait et qui échoue, à implémentation égale, est une
rupture.** Il en va de même pour une spec valide qui devient invalide.

En 0.x, une rupture fait monter la mineure.

## Release

Aucune version n'est saisie à la main. Le changelog et les versions sont gérés
par [release-plz](https://release-plz.dev), comme pour kspectrum :

1. À chaque push sur `main`, release-plz ouvre ou met à jour la PR
   `chore: release vX.Y.Z` (version dans `Cargo.toml`, `CHANGELOG.md`).
2. On relit et retouche le changelog dans cette PR, puis on la fusionne.
   Tant qu'une version n'est pas prête, cette PR reste ouverte sans être fusionnée.
3. release-plz crée le tag `vX.Y.Z`, qui déclenche `release.yml` : vérification
   de la version et du changelog, compilation des cibles, suite de tests rejouée
   sur chaque binaire, archives, `SHA256SUMS`, attestation de provenance et
   release GitHub.

## Réglages du dépôt (administrateurs)

Ces réglages se font dans l'interface GitHub ; ils ne sont pas versionnés.

**GitHub App de release.** Un tag ou une PR créés avec `GITHUB_TOKEN` ne
déclenchent aucun workflow, d'où une App dédiée (celle de kspectrum convient) :

1. Installer l'App sur ce dépôt, avec les permissions de dépôt *Contents* et
   *Pull requests* en lecture-écriture.
2. Ajouter les secrets d'Actions `RELEASE_APP_CLIENT_ID` (Client ID de l'App)
   et `RELEASE_APP_PRIVATE_KEY` (contenu de la clé privée).

**Règles de branche (ruleset sur `main`)** : PR obligatoire, checks requis
`ci` et `pr-title`, historique linéaire, pas de push direct ni de force-push.

**Fusion** (Settings → General → Pull Requests) : squash uniquement, avec
« Default commit message » réglé sur *Pull request title and description*. Avec
*Pull request title* seul, le paragraphe `BREAKING CHANGE` est perdu.

**Tags (ruleset sur `v*`)** : création, mise à jour et suppression restreintes,
avec en liste de contournement l'App de release et le rôle administrateur.

**Actions** (Settings → Actions → General) : *Workflow permissions* en lecture
seule par défaut ; chaque workflow déclare les permissions dont il a besoin.
