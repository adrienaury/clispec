<!--
Le titre et la description de la PR deviennent le message du commit (fusion en squash).
Le titre suit les Conventional Commits, avec un sujet en anglais et en minuscule :
il devient une entrée du changelog. Exemple : `feat(dsl): add the description keyword`.
-->

## Objet

<!--
Ce que change la PR, et pourquoi. Lien vers l'issue si utile.
En cas de rupture, termine par un paragraphe `BREAKING CHANGE: …` (sans les
accents graves), en anglais, qui dit comment migrer : il est repris dans le changelog.
-->

## Vérifications

- [ ] Le titre respecte les Conventional Commits (types et portées de CONTRIBUTING.md).
- [ ] Un changement visible du DSL, du runner ou de l'action est signalé (`feat`, `fix`, `!` et paragraphe `BREAKING CHANGE` en cas de rupture).
- [ ] Les specs d'exemple restent valides au regard du JSON Schema.
