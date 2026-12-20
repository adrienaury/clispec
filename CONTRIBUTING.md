# Contribuer à clispec

## Organisation du dépôt

| Dossier | Contenu | Portée de commit |
|---|---|---|
| `docs/` | conception du DSL | `dsl` |
| `schema/` | JSON Schema du format `*.clispec.yaml` | `schema` |
| `examples/` | specs d'exemple | `examples` |
| `runner/` (à venir) | runner en Rust | `runner` |
| `skills/` (à venir) | skills pour agents de code | `skills` |
| `editor/` (à venir) | éditeur web statique | `editor` |

## Workflow de PR

- `main` est protégée : on y arrive uniquement par PR, avec les checks verts.
- La fusion se fait **en squash**, et le **titre de la PR** devient le message
  du commit. C'est donc le titre qui doit respecter les conventions ci-dessous ;
  le workflow `pr-title` le vérifie.

## Conventional Commits 1.0.0

Format du titre : `type(portée): sujet`, sujet en minuscule, sans point final.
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
modifie que `docs/` et `schema/`.

Cas particuliers :

- **Sécurité** : `fix(security): …` va dans la section Security.
- **Rupture de compatibilité** : `!` après le type (`feat(dsl)!: …`), avec un
  pied de page `BREAKING CHANGE: <description>`.
- **Annulation** : `revert: <titre du commit annulé>`. Si le commit annulé
  figurait au changelog, on retire son entrée à la main dans la PR de release.
- **Suppression** : rupture dont le pied de page commence par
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
par [release-plz](https://release-plz.dev), comme pour kspectrum. Sa
configuration arrivera avec la crate du runner, dont il lit la version dans
`Cargo.toml` :

1. À chaque push sur `main`, release-plz ouvre ou met à jour la PR
   `chore: release vX.Y.Z` (version dans `Cargo.toml`, `CHANGELOG.md`).
2. On relit et retouche le changelog dans cette PR, puis on la fusionne.
3. release-plz crée le tag `vX.Y.Z`, qui déclenche la publication de la release.

## Réglages du dépôt (administrateurs)

Ces réglages se font dans l'interface GitHub ; ils ne sont pas versionnés.

**Règles de branche (ruleset sur `main`)** : PR obligatoire, check requis
`pr-title`, historique linéaire, pas de push direct ni de force-push.

**Fusion** (Settings → General → Pull Requests) : squash uniquement, avec
« Default commit message » réglé sur *Pull request title*.

**Actions** (Settings → Actions → General) : *Workflow permissions* en lecture
seule par défaut ; chaque workflow déclare les permissions dont il a besoin.
