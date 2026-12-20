# Politique de sécurité

## Versions prises en charge

Seule la dernière version publiée reçoit des correctifs de sécurité.

## Signaler une vulnérabilité

Ne publiez pas de vulnérabilité dans une issue publique.

Utilisez le signalement privé de GitHub : onglet **Security** du dépôt, puis
**Report a vulnerability**. Décrivez le problème, la version concernée et, si
possible, un moyen de le reproduire (une spec `*.clispec.yaml` minimale).

## Ce qui est une vulnérabilité

`clispec run`, `next` et `fill` lancent le CLI désigné par `--cli`, avec les
arguments, l'entrée, les fichiers et l'environnement que décrivent les specs.
Une spec ne peut lancer aucun autre programme. En revanche, le CLI testé fait
ce que ces entrées lui demandent : ne testez avec des specs inconnues qu'un
CLI dont vous connaissez le comportement. Ce fonctionnement normal n'est pas
une vulnérabilité.

Sont en revanche considérés comme des vulnérabilités :

- un fichier écrit ou lu en dehors du répertoire temporaire d'un test à partir
  de `given.files` ou `then.files` (chemin absolu, `..`, lien symbolique) ;
- une variable d'environnement de l'hôte transmise à la commande testée alors
  qu'elle ne figure ni parmi les variables héritées (`PATH`, et sous Windows
  les variables système) ni dans `given.env` ;
- un répertoire temporaire de test laissé sur le disque après l'exécution ;
- un programme autre que le CLI désigné par `--cli` lancé à partir d'une spec ;
- une commande exécutée par `clispec validate`, qui ne doit jamais rien lancer.
