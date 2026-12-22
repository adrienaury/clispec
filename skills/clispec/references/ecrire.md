# Écrire une spec clispec

But : produire des fichiers `*.clispec.yaml` qui décrivent assez précisément le
CLI pour qu'un humain ou un agent puisse l'implémenter **à partir d'eux seuls**.
Lis d'abord [dsl.md](dsl.md).

## 1. Comprendre le CLI avant d'écrire

Une spec se trompe surtout par ce qu'elle ne dit pas. Avant d'écrire, établis
avec l'utilisateur (ou à partir de ce qu'il a déjà fourni : README, `--help`,
implémentation existante, tests d'un autre outil) :

- ce que fait le CLI, en une phrase ;
- ses entrées : arguments et options, stdin, fichiers lus, variables d'environnement ;
- ses sorties : stdout, stderr, fichiers écrits ;
- ses **codes retour** et ses **messages d'erreur** ;
- ce qui est déterministe ou non (aléatoire, date, ordre de parcours).

Pose les questions par petits groupes, en proposant une réponse par défaut
quand elle est évidente. Ne bloque pas sur l'exhaustivité : une première spec
des cas nominaux, complétée ensuite, vaut mieux qu'un interrogatoire.

Si le CLI existe déjà, tu peux l'exécuter pour observer son comportement, mais
une spec n'est pas un enregistrement : demande-toi à chaque fois si le
comportement observé est **voulu**. Un comportement accidentel (ordre aléatoire,
message brut d'une exception) est une question à poser, pas une valeur à figer.

## 2. Découper en thèmes et en aspects

Propose l'arborescence avant d'écrire les tests : elle fixe l'ordre dans lequel
le CLI sera implémenté.

- `00-basics.clispec.yaml` d'abord : lancement sans argument, `--help`,
  `--version`, option inconnue. Ce sont les premiers tests qu'un agent fera passer.
- Puis un dossier par thème fonctionnel (`10-<thème>/`), un fichier par aspect,
  numérotés de 10 en 10 pour pouvoir insérer sans renuméroter.
- Une spec = un aspect. Si une spec mélange deux sujets, découpe-la.

## 3. Écrire chaque test

- **Un test = un comportement**, nommé comme une phrase qui le décrit
  (« un fichier absent est signalé sur stderr »), pas comme un identifiant.
- **Du simple au complexe** dans chaque fichier : cas nominal, variantes, erreurs.
- **`given` complet** : tout ce dont le CLI a besoin y figure. Rien n'est hérité
  de l'hôte, pas même `PATH` (sauf `SystemRoot` sous Windows, transmis d'office).
- **Valeurs exactes** : écris la sortie attendue entière. Si une
  partie varie vraiment, écris un `template` (section 5), et demande-toi d'abord
  si elle devrait varier. Un `--help` ou un
  message s'écrit aussi en entier, ou n'est pas vérifié.
- **Décris ce que le CLI doit faire**, pas ce qu'il fait : si son ordre de
  sortie est instable, exige un ordre et laisse le test échouer.
- **Exiger aussi ce qui doit être vide** : `stderr: ""` en cas de succès,
  `stdout: ""` en cas d'erreur, sinon ces canaux ne sont pas vérifiés.
- **Code retour exact** : `exit: 2`, pas « non nul ». Choisis une convention
  (par exemple 0 succès, 1 erreur de traitement, 2 erreur d'usage) et tiens-la.
- **Fichiers** : vérifie le contenu des fichiers écrits, et `null` pour ceux qui
  ne doivent pas exister (fichier temporaire nettoyé, sortie non écrite en cas
  d'erreur).
- **Une seule exécution** : un enchaînement (exporter puis réimporter) devient
  deux tests ; le fichier produit par le premier est écrit à la main dans le
  `given` du second.
- **Ancres YAML** pour un fichier de configuration répété (`&conf` / `*conf`).
- Ajoute un **`description`** à chaque fichier : sur quoi se concentre la spec.

## 4. Les cas à proposer systématiquement

Pour chaque fonctionnalité, passe en revue et propose ceux qui s'appliquent :

- argument obligatoire absent, valeur invalide, option inconnue ;
- entrée vide (stdin vide, fichier vide) ;
- fichier d'entrée absent, illisible, mal formé ;
- fichier de sortie déjà présent (écrasé ? refusé ?) ;
- caractères non ASCII, lignes très longues, absence de retour à la ligne final ;
- combinaisons d'options qui s'excluent.

## 5. Sorties qu'on ne peut pas écrire à la main

Une valeur pseudo-aléatoire ou générée ne se devine pas : l'écrire à
l'identique, c'est recopier une implémentation, pas la spécifier. Écris
d'abord ses **propriétés** avec un `template` et ses `vars` (voir
[dsl.md](dsl.md#modèles-et-variables)) :

- une variable **ne couvre que ce qui est libre** (l'heure, la durée, la valeur
  tirée) ; tout le reste s'écrit dans le modèle, même une longue ligne de log ;
- un **domaine** précis pour chaque variable (la liste des valeurs possibles,
  le format d'un UUID…) : c'est ce qui guide l'implémenteur ;
- la **même variable** partout où la même valeur doit réapparaître, y compris
  dans un fichier produit ;
- `distinct: true` si des valeurs doivent différer (identifiants uniques) ;
- si la valeur change d'une exécution à l'autre, demande d'abord à l'utilisateur
  si le CLI ne devrait pas exposer une entrée qui la contrôle (`--seed`,
  `SOURCE_DATE_EPOCH`…). Sinon, déclare la frontière dans `given.uncontrolled`
  avec **la raison donnée par l'utilisateur**, et cite-la : `varies: random`.
  Pour un aléa de sécurité (clé, jeton), c'est la bonne réponse : n'y propose
  pas de graine.

Si la reproductibilité d'une version à l'autre fait partie du contrat, ajoute
**un test séparé** de vecteurs de référence, nommé comme tel, avec `stdout:`
vide. Une fois qu'une implémentation de référence existe, `clispec fill` y
écrit la sortie obtenue, après avoir vérifié qu'elle est stable. Dis à
l'utilisateur quels attendus restent à remplir.

## 6. Valider

Lance `clispec validate spec/` et corrige jusqu'à ce que tous les fichiers
soient valides.

Si le CLI n'existe pas encore, tu peux vérifier la cohérence de la spec avec un
prototype jetable (un petit script dans un dossier à part, avec un chemin
absolu dans son en-tête puisque `PATH` n'est pas transmis) : une spec que
même un prototype ne peut pas satisfaire contient une erreur de calcul ou une
contradiction. Supprime le prototype ensuite, ou dis à l'utilisateur où il est. Si une implémentation existe, lance aussi
`clispec run spec/ --cli <binaire>` et présente les écarts à l'utilisateur
comme des questions : la spec a-t-elle tort, ou l'implémentation ?

## 7. Rendre compte

Résume pour l'utilisateur : l'arborescence créée, le nombre de tests par
fichier, les choix que tu as faits à sa place (codes retour, messages), et les
points restés ouverts. Liste les frontières non contrôlées et leur raison.
