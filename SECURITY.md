# Sécurité

*English below.*

J Disk Doctor (`jdd`) déplace et supprime des fichiers : une faille peut
coûter des données. Les principes qu'il suit sont décrits dans
[docs/SCOPE.md](docs/SCOPE.md) (§ Principes non négociables et § Règles
de sécurité techniques) : rien n'est supprimé sans revue, tout passe par la corbeille,
chaque élément est revérifié juste avant d'agir, les éléments protégés
n'entrent jamais dans le panier, l'interface ne tourne jamais en root et
`jdd` ne se connecte jamais au réseau.

## Signaler une faille

**Pas de ticket public** pour une faille : utilisez le signalement privé
de GitHub, onglet **Security › Report a vulnerability** du dépôt. Dites ce
qui se passe, sur quel système (distribution, système de fichiers), et
comment le reproduire, sur un dossier jetable si possible.

Exemples de ce qui compte comme une faille :

- un fichier supprimé ou déplacé alors qu'il n'aurait pas dû l'être (élément
  protégé, autre fichier que celui revu, lien suivi, autre disque) ;
- un fichier de l'index, du journal ou d'un snapshot lisible par un autre
  compte ;
- des secrets d'un snapshot (`--secrets`) lisibles sans la phrase de passe.

Un bug sans risque pour les données se signale par un ticket ordinaire.

Le projet est tenu par une seule personne : la réponse peut prendre
quelques jours. Seule la dernière version publiée est corrigée.

## Reporting a vulnerability

J Disk Doctor moves and deletes files, so a flaw can cost data. **Do not
open a public issue** for it: use GitHub's private reporting, **Security ›
Report a vulnerability** on the repository. Say what happens, on which
system (distribution, file system), and how to reproduce it, on a
throwaway folder if possible. Examples: a file removed or moved that should
not have been, an index, log or snapshot readable by another account, or
snapshot secrets readable without the passphrase. Plain bugs that put no
data at risk go to ordinary issues. The project has a single maintainer:
an answer may take a few days. Only the latest release gets fixes.
