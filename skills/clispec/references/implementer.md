# Implémenter un CLI à partir de ses specs clispec

But : faire passer toutes les specs, une à une, dans l'ordre, en écrivant du code
qui implémente **le comportement décrit**, pas les cas de test. Lis d'abord
[dsl.md](dsl.md).

## Les règles du contrat

La spec fait foi. Ces règles en découlent :

- **Ne modifie jamais une spec pour faire passer un test.** Si un test te paraît
  faux, ambigu ou contradictoire, arrête-toi et pose la question à l'utilisateur,
  en citant le test. Il peut corriger la spec ; toi, tu ne le fais qu'avec son
  accord explicite.
- **Un test peut contredire la spec sans contredire un autre test** : sa sortie
  attendue peut aller contre la `description` du fichier ou contre un test
  d'un autre fichier (par exemple des octets ici, des caractères là). Avant de
  généraliser à partir d'un test, vérifie qu'il est cohérent avec le reste ;
  sinon, signale-le au lieu de choisir en silence.
- **Implémente le comportement, pas les exemples.** Un code qui reconnaît les
  entrées des tests pour renvoyer leurs sorties passe la spec mais ne construit
  rien. Généralise : le test « compte 2 lignes » demande de compter les lignes.
- **N'utilise pas `clispec fill` de toi-même.** Remplir un attendu revient à
  déclarer la sortie actuelle correcte : c'est une décision de l'utilisateur.
  Laisse les tests « à remplir » tels quels et signale-les.
- **Une variable de modèle (`{{nom}}`) n'est pas un joker.** Sa valeur doit
  respecter son domaine, être la même partout où elle apparaît dans le test, et
  rester la même d'une exécution à l'autre, sauf si elle cite une frontière non
  contrôlée avec `varies` (clispec lance ces tests au moins deux fois). Une graine ignorée se voit.
- **Rien n'est hérité de l'environnement.** Le CLI ne reçoit que `given.env`,
  sans `PATH`, `HOME` ni `TMPDIR`. Ne fais pas dépendre le comportement de ces
  variables, sauf si la spec les déclare.

## La boucle TDD

1. **Repère** le dossier des specs (souvent `spec/`), le langage et la façon de
   compiler le projet. Vérifie que `clispec` est installé (sinon, voir SKILL.md).
2. **Valide** : `clispec validate spec/`. Si une spec est invalide, signale-le :
   ce n'est pas à toi de la réécrire.
3. **Compile**, puis demande le prochain test :

   ```sh
   clispec next spec/ --cli <chemin-du-binaire>
   ```

   La commande affiche le premier test en échec, avec la commande lancée et le
   diff entre l'attendu et l'obtenu. Les specs sont ordonnées du plus simple au
   plus avancé : suis cet ordre. Si la cause n'est pas claire, relance avec
   `--trace` : environnement, sorties et fichiers écrits par le CLI.
4. **Fais passer ce test** avec le changement le plus simple qui implémente le
   comportement en général. Relis le `name` du test et la `description` du
   fichier : ils disent l'intention.
5. **Recompile et relance** `clispec next`. Si un test déjà vert repasse au
   rouge, corrige la régression avant d'avancer.
6. **Recommence** jusqu'à `All tests pass`.
7. **Vérifie la stabilité** : `clispec run spec/ --cli <binaire> --runs 5`
   (si `clispec run --help` ne la connaît pas, relance `clispec run` plusieurs fois). Un
   test instable signale un comportement non déterministe (ordre d'itération,
   date, aléatoire sans graine) : corrige-le, ou signale-le si la spec ne dit
   pas quel ordre est attendu.

Refactore quand le code le demande, toujours avec les specs vertes avant et après.

## Lire un échec

```
  ✗ un fichier absent est signalé
      $ outil -c absent.yml
      exit: expected 1, got 0
      stderr (unchecked):
        | warning: absent.yml ignored
```

- `exit: expected X, got Y` : code retour.
- `stderr (unchecked):` : fin d'une sortie que le test ne vérifie pas ; la cause
  y est souvent.
- `stdout: differs from expected` suivi d'un diff (`-` attendu, `+` obtenu) :
  attention aux retours à la ligne (« No newline at end of file »).
- `file F: missing` / `should not exist` / diff : fichiers en sortie.
- `cannot run` : le binaire passé à `--cli` est introuvable.
- `timed out` : le CLI attend probablement sur stdin ou boucle.
- `unstable value` : le CLI dépend de l'horloge, d'un
  aléa ou d'un ordre d'itération que la spec ne déclare pas. Rends la sortie
  déterministe, ou pose la question ; n'ajoute pas la dérogation toi-même.

## Rendre compte

À la fin, ou si tu t'arrêtes : nombre de tests verts sur le total, tests « à
remplir » restants, questions posées ou en suspens sur la spec, et tests
instables éventuels.
